//! Records and timing: the activity log, export and import, and update
//! checks on start and every so often while the window is open.

use std::collections::BTreeMap;
use std::io::Write as _;

use anyhow::{anyhow, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Backend, Store, STORE_SCHEMA};
use crate::model::App;
use crate::target::Os;

/// One line of the activity log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub at: DateTime<Utc>,
    pub error: bool,
    pub text: String,
}

/// Lines kept in memory (the log file keeps everything).
pub const LOG_KEEP: usize = 500;

/// Settings keys (upstream names where there is one).
pub const CHECK_ON_START: &str = "checkOnStart";
/// Minutes between checks while open; 0 or missing: off.
pub const CHECK_INTERVAL: &str = "updateInterval";
/// (minutes, label) for the interval choice.
pub const INTERVALS: [(i64, &str); 6] = [(0, "Off"), (60, "Every hour"), (180, "Every 3 hours"), (360, "Every 6 hours"), (720, "Every 12 hours"), (1440, "Once a day")];

/// Settings key: also check from a Windows scheduled task when closed.
pub const SCHEDULED_TASK: &str = "scheduledTask";
/// The scheduled task's name in Task Scheduler.
pub const TASK_NAME: &str = "Discoverium update check";
/// The command-line flag for a headless check.
pub const CHECK_ONLY_FLAG: &str = "--check-only";

/// Hours between scheduled-task runs: the in-app interval, else every 6 hours.
pub fn task_hours(ui: &BTreeMap<String, serde_json::Value>) -> i64 {
    match interval_minutes(ui) {
        0 => 6,
        m => (m / 60).max(1),
    }
}

/// `schtasks` arguments that create (or replace) the task running
/// `exe --check-only` every `hours` hours, as the signed-in user, without
/// raised rights.
pub fn task_create_args(exe: &std::path::Path, hours: i64) -> Vec<String> {
    let mut a: Vec<String> = ["/Create", "/F", "/TN", TASK_NAME].map(String::from).to_vec();
    if hours >= 24 {
        a.extend(["/SC", "DAILY", "/MO", "1"].map(String::from));
    } else {
        a.extend(["/SC".into(), "HOURLY".into(), "/MO".into(), hours.clamp(1, 23).to_string()]);
    }
    a.extend(["/RL".into(), "LIMITED".into(), "/TR".into(), format!("\"{}\" {CHECK_ONLY_FLAG}", exe.display())]);
    a
}

pub fn task_delete_args() -> Vec<String> {
    ["/Delete", "/F", "/TN", TASK_NAME].map(String::from).to_vec()
}

/// The formats Export can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// Everything Discoverium saves except tokens (never in the file anyway).
    Discoverium,
    /// Obtainium's / Discoverium for Android's `apps` list.
    Obtainium,
}

/// An app in Obtainium's export. Settings are a JSON string there.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ObtainiumApp {
    id: String,
    url: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    installed_version: Option<String>,
    #[serde(default)]
    latest_version: String,
    #[serde(default)]
    additional_settings: Option<String>,
    /// The source chosen under Override source, when one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    override_source: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    categories: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ObtainiumExport {
    apps: Vec<ObtainiumApp>,
    #[serde(default)]
    settings: BTreeMap<String, serde_json::Value>,
}

/// What an import added and skipped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportResult {
    pub added: usize,
    /// Already tracked.
    pub skipped: usize,
    /// URLs no source handles.
    pub failed: Vec<String>,
}

impl ImportResult {
    pub fn text(&self) -> String {
        let mut t = format!("Imported {} app{}", self.added, if self.added == 1 { "" } else { "s" });
        if self.skipped > 0 {
            t += &format!("; {} already tracked", self.skipped);
        }
        if !self.failed.is_empty() {
            t += &format!("; {} not supported ({})", self.failed.len(), self.failed.join(", "));
        }
        t
    }
}

/// Reads an export: Discoverium's own file or Obtainium's. Obtainium's apps
/// are Android apps, so they come in under Android.
pub fn parse_import(text: &str) -> anyhow::Result<(Vec<App>, Vec<String>)> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| anyhow!("not an export file: {e}"))?;
    let apps = v.get("apps").and_then(|a| a.as_array()).ok_or_else(|| anyhow!("the file has no app list"))?;
    let obtainium = apps.first().is_some_and(|a| a.get("additionalSettings").is_some() || a.get("platform").is_none());
    if !obtainium {
        let store: Store = serde_json::from_value(v)?;
        return Ok((store.apps, Vec::new()));
    }
    let export: ObtainiumExport = serde_json::from_value(v)?;
    let mut out = Vec::new();
    let mut failed = Vec::new();
    for o in export.apps {
        match crate::service::app_from_url_as(&o.url, Os::Android, o.override_source.as_deref()) {
            Ok(mut a) => {
                if !o.name.is_empty() {
                    a.name = o.name;
                }
                if !o.author.is_empty() {
                    a.author = o.author;
                }
                a.installed_version = o.installed_version.filter(|v| !v.is_empty());
                a.latest_version = o.latest_version;
                a.pinned = o.pinned;
                a.categories = o.categories;
                if let Some(s) = o.additional_settings.and_then(|s| serde_json::from_str::<BTreeMap<String, serde_json::Value>>(&s).ok()) {
                    a.settings = s;
                }
                if let Some(src) = o.override_source.filter(|s| !s.is_empty()) {
                    a.settings.insert(crate::sources::OVERRIDE_KEY.into(), src.into());
                }
                out.push(a);
            }
            Err(_) => failed.push(o.url),
        }
    }
    Ok((out, failed))
}

/// Writes `apps` in Obtainium's shape.
pub fn obtainium_json(apps: &[App]) -> anyhow::Result<String> {
    let export = ObtainiumExport {
        apps: apps
            .iter()
            .map(|a| ObtainiumApp {
                id: a.id.clone(),
                url: a.url.clone(),
                author: a.author.clone(),
                name: a.name.clone(),
                installed_version: a.installed_version.clone(),
                latest_version: a.latest_version.clone(),
                additional_settings: Some(serde_json::to_string(&a.settings).unwrap_or_else(|_| "{}".into())),
                override_source: a.setting_str(crate::sources::OVERRIDE_KEY).map(String::from),
                pinned: a.pinned,
                categories: a.categories.clone(),
            })
            .collect(),
        settings: BTreeMap::new(),
    };
    Ok(serde_json::to_string_pretty(&export)?)
}

/// A file name for an export made at `at`.
pub fn export_file_name(format: ExportFormat, at: DateTime<Utc>) -> String {
    let kind = match format {
        ExportFormat::Discoverium => "discoverium",
        ExportFormat::Obtainium => "obtainium",
    };
    format!("{kind}-export-{}.json", at.format("%Y-%m-%d-%H%M%S"))
}

/// Minutes between checks, from the saved setting (0: off).
pub fn interval_minutes(ui: &BTreeMap<String, serde_json::Value>) -> i64 {
    ui.get(CHECK_INTERVAL).and_then(|v| v.as_i64()).filter(|m| *m > 0).unwrap_or(0)
}

/// Whether a check is due: the interval has passed since the last one.
pub fn check_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>, minutes: i64) -> bool {
    minutes > 0 && last.is_none_or(|l| now - l >= chrono::Duration::minutes(minutes))
}

impl Backend {
    /// Adds a line to the activity log (and its file, next to the data).
    pub fn log(&self, error: bool, text: &str) {
        let entry = LogEntry { at: Utc::now(), error, text: text.to_string() };
        {
            let mut s = self.state.lock().unwrap();
            if s.log.last().is_some_and(|l| l.text == entry.text && l.error == entry.error) {
                return;
            }
            s.log.push(entry.clone());
            let extra = s.log.len().saturating_sub(LOG_KEEP);
            s.log.drain(..extra);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.log_path()) {
            let _ = writeln!(f, "{} {} {}", entry.at.format("%Y-%m-%d %H:%M:%S"), if error { "ERROR" } else { "info " }, entry.text.replace('\n', " "));
        }
    }

    /// The log file: `discoverium.log` beside the data file.
    pub fn log_path(&self) -> std::path::PathBuf {
        self.path.with_file_name("discoverium.log")
    }

    /// Tells the front end to redraw (e.g. after a filter it owns changed).
    pub fn poke(&self) {
        self.notify();
    }

    pub fn clear_log(&self) {
        self.state.lock().unwrap().log.clear();
        self.notify();
    }

    /// The export file's text.
    pub fn export(&self, format: ExportFormat) -> anyhow::Result<String> {
        let s = self.snapshot();
        Ok(match format {
            ExportFormat::Discoverium => {
                let store = Store { apps: s.apps, tags: s.tags, groups: s.groups, manual: s.manual, ui: s.ui, source_settings: s.source_settings, misc: s.misc, found: Default::default(), searched: Default::default(), schema: STORE_SCHEMA };
                serde_json::to_string_pretty(&store)?
            }
            ExportFormat::Obtainium => obtainium_json(&s.apps)?,
        })
    }

    /// Writes an export into `dir`; returns the file's path.
    pub fn export_to(&self, format: ExportFormat, dir: &std::path::Path) -> anyhow::Result<std::path::PathBuf> {
        let path = dir.join(export_file_name(format, Utc::now()));
        std::fs::write(&path, self.export(format)?)?;
        self.log(false, &format!("Exported to {}", path.display()));
        Ok(path)
    }

    /// Adds the apps of an export that aren't tracked yet.
    pub fn import(&self, text: &str) -> anyhow::Result<ImportResult> {
        let (apps, failed) = parse_import(text)?;
        if apps.is_empty() && failed.is_empty() {
            bail!("the file has no apps");
        }
        let mut res = ImportResult { failed, ..Default::default() };
        {
            let mut s = self.state.lock().unwrap();
            for a in apps {
                if s.apps.iter().any(|t| t.url.eq_ignore_ascii_case(&a.url) && t.platform == a.platform) {
                    res.skipped += 1;
                } else {
                    s.apps.push(a);
                    res.added += 1;
                }
            }
        }
        self.persist();
        self.notify();
        self.set_status(res.text());
        Ok(res)
    }

    /// The headless `--check-only` run: checks apps and Misc items, saves,
    /// and returns once every check has finished (or after `limit`).
    pub fn check_all_and_wait(&self, limit: std::time::Duration) {
        self.log(false, "Checking for updates (scheduled task)");
        self.check_many(None);
        self.check_misc(None);
        let start = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(300));
        while self.snapshot().busy > 0 && start.elapsed() < limit {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        self.persist();
    }

    /// Checks on start when asked to, then every interval while running.
    /// Call once, after the window is up.
    pub fn start_scheduler(&self) {
        let me = self.clone();
        let on_start = self.snapshot().ui.get(CHECK_ON_START).and_then(|v| v.as_bool()).unwrap_or(false);
        self.rt.spawn(async move {
            let mut last = None;
            if on_start {
                me.log(false, "Checking for updates (check on start)");
                me.check_many(None);
                me.check_misc(None);
                last = Some(Utc::now());
            } else {
                // The interval counts from start, not from the last run.
                last.get_or_insert(Utc::now());
            }
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let minutes = interval_minutes(&me.snapshot().ui);
                let now = Utc::now();
                if check_due(last, now, minutes) {
                    me.log(false, "Checking for updates (scheduled)");
                    me.check_many(None);
                    me.check_misc(None);
                    last = Some(now);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_obtainium_and_own_exports() {
        let obt = r#"{"apps":[
            {"id":"com.x","url":"https://github.com/o/x","author":"O","name":"X","installedVersion":"1.0","latestVersion":"1.1","additionalSettings":"{\"includePrereleases\":true}","pinned":true,"categories":["Tools"]},
            {"id":"y","url":"ftp://example.com/y","name":"Y"},
            {"id":"z","url":"https://ci.example.org/job/z","name":"Z","overrideSource":"Jenkins"}
        ],"settings":{}}"#;
        let (apps, failed) = parse_import(obt).unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(failed, ["ftp://example.com/y"]);
        assert_eq!(crate::service::source_id(&apps[1]), "Jenkins", "Override source comes along");
        assert!(obtainium_json(&apps[1..]).unwrap().contains(r#""overrideSource": "Jenkins""#));
        let a = &apps[0];
        assert_eq!((a.name.as_str(), a.platform, a.installed_version.as_deref(), a.pinned), ("X", Os::Android, Some("1.0"), true));
        assert_eq!(a.settings["includePrereleases"], true);
        // Round trip through Obtainium's shape.
        let back = obtainium_json(&apps).unwrap();
        assert_eq!(parse_import(&back).unwrap().0[0].url, a.url);
        // Discoverium's own file keeps the platform.
        let mut own = Store::default();
        let mut w = crate::service::app_from_url("https://github.com/o/w", Os::Windows).unwrap();
        w.name = "W".into();
        own.apps.push(w);
        let (apps, _) = parse_import(&serde_json::to_string(&own).unwrap()).unwrap();
        assert_eq!(apps[0].platform, Os::Windows);
        assert!(parse_import("[]").is_err());
    }

    #[test]
    fn scheduled_task_command_line() {
        let exe = std::path::Path::new(r"C:\Apps\Discoverium\discoverium-slint.exe");
        assert_eq!(
            task_create_args(exe, 3),
            ["/Create", "/F", "/TN", "Discoverium update check", "/SC", "HOURLY", "/MO", "3", "/RL", "LIMITED", "/TR", r#""C:\Apps\Discoverium\discoverium-slint.exe" --check-only"#]
        );
        assert_eq!(&task_create_args(exe, 24)[4..8], ["/SC", "DAILY", "/MO", "1"]);
        assert_eq!(task_delete_args(), ["/Delete", "/F", "/TN", "Discoverium update check"]);
        let mut ui = BTreeMap::new();
        assert_eq!(task_hours(&ui), 6, "off in the app: every 6 hours");
        ui.insert(CHECK_INTERVAL.into(), 720.into());
        assert_eq!(task_hours(&ui), 12);
    }

    #[test]
    fn interval_and_names() {
        let t = DateTime::parse_from_rfc3339("2026-12-27T10:00:00Z").unwrap().with_timezone(&Utc);
        assert!(!check_due(Some(t), t + chrono::Duration::minutes(59), 60));
        assert!(check_due(Some(t), t + chrono::Duration::minutes(60), 60));
        assert!(!check_due(None, t, 0), "off");
        let mut ui = BTreeMap::new();
        assert_eq!(interval_minutes(&ui), 0);
        ui.insert(CHECK_INTERVAL.into(), 180.into());
        assert_eq!(interval_minutes(&ui), 180);
        assert_eq!(export_file_name(ExportFormat::Obtainium, t), "obtainium-export-2026-12-27-100000.json");
    }
}
