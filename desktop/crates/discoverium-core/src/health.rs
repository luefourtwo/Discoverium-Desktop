//! Update health: flags tracked apps that may have quietly stopped updating
//! (port of upstream `lib/utils/update_health.dart`).
//!
//! Global thresholds live in the store's settings map under upstream's keys
//! (`updateHealthStaleReleaseDays`, …); per-app overrides live in the app's
//! settings (`updateHealthStaleRelease`, …) as "" (use the global value),
//! "off", "on" or a number.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

use crate::model::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    StaleRelease,
    StaleVersion,
    FailedChecks,
    Archived,
    FilteredReleases,
    /// Upstream: no signing certificate hash. Here: the chosen file has no
    /// published checksum, so a swapped file wouldn't be noticed.
    MissingChecksum,
    /// Upstream: more than one APK. Here: several files fit equally well.
    MultipleFiles,
}

/// Global settings: (key, default). Defaults are upstream's.
pub const STALE_RELEASE_DAYS: (&str, i64) = ("updateHealthStaleReleaseDays", 180);
pub const STALE_VERSION_DAYS: (&str, i64) = ("updateHealthStaleVersionDays", 180);
pub const FAILED_CHECKS: (&str, i64) = ("updateHealthFailedChecksCount", 5);
pub const ARCHIVED: (&str, bool) = ("updateHealthArchivedEnabled", true);
pub const FILTERED_RELEASES: (&str, i64) = ("updateHealthFilteredReleasesCount", 5);
pub const MISSING_CHECKSUM: (&str, bool) = ("updateHealthMissingCertHashEnabled", false);
pub const MULTIPLE_FILES: (&str, bool) = ("updateHealthMultipleApksEnabled", false);
pub const HIDE_NON_INSTALLED: (&str, bool) = ("updateHealthHideNonInstalled", false);
pub const SHOW_INDICATOR: (&str, bool) = ("showUpdateHealthIndicator", true);

/// Choices the settings offer (0 = off), as upstream.
pub const DAY_OPTIONS: [i64; 7] = [0, 30, 60, 90, 180, 365, 730];
pub const COUNT_OPTIONS: [i64; 9] = [0, 1, 2, 3, 5, 8, 10, 15, 20];

/// Per-app override keys, in the order the reasons are listed.
pub const OVERRIDE_KEYS: [&str; 7] = [
    "updateHealthStaleRelease",
    "updateHealthStaleVersion",
    "updateHealthFailedChecks",
    "updateHealthArchived",
    "updateHealthFilteredReleases",
    "updateHealthMissingCertHash",
    "updateHealthMultipleApks",
];

/// Thresholds in effect for one app; `None` = that check is off.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Config {
    pub stale_release_days: Option<i64>,
    pub stale_version_days: Option<i64>,
    pub failed_checks: Option<i64>,
    pub archived: bool,
    pub filtered_releases: Option<i64>,
    pub missing_checksum: bool,
    pub multiple_files: bool,
}

fn global_int(globals: &BTreeMap<String, Value>, (key, default): (&str, i64)) -> i64 {
    globals.get(key).and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok())).unwrap_or(default)
}

pub fn global_bool(globals: &BTreeMap<String, Value>, (key, default): (&str, bool)) -> bool {
    globals.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn threshold(over: Option<&Value>, global: i64) -> Option<i64> {
    match over {
        Some(Value::String(s)) if s == "off" => return None,
        Some(Value::String(s)) if !s.is_empty() => {
            if let Ok(n) = s.parse::<i64>() {
                return (n >= 1).then_some(n);
            }
        }
        Some(Value::Number(n)) => {
            if let Some(n) = n.as_i64() {
                return (n >= 1).then_some(n);
            }
        }
        _ => {}
    }
    (global >= 1).then_some(global)
}

fn on_off(over: Option<&Value>, global: bool) -> bool {
    match over.and_then(Value::as_str) {
        Some("off") => false,
        Some("on") => true,
        _ => global,
    }
}

/// Upstream `resolveUpdateHealthConfig`.
pub fn config_for(app: &App, globals: &BTreeMap<String, Value>) -> Config {
    let o = |k: &str| app.settings.get(k);
    Config {
        stale_release_days: threshold(o(OVERRIDE_KEYS[0]), global_int(globals, STALE_RELEASE_DAYS)),
        stale_version_days: threshold(o(OVERRIDE_KEYS[1]), global_int(globals, STALE_VERSION_DAYS)),
        failed_checks: threshold(o(OVERRIDE_KEYS[2]), global_int(globals, FAILED_CHECKS)),
        archived: on_off(o(OVERRIDE_KEYS[3]), global_bool(globals, ARCHIVED)),
        filtered_releases: threshold(o(OVERRIDE_KEYS[4]), global_int(globals, FILTERED_RELEASES)),
        missing_checksum: on_off(o(OVERRIDE_KEYS[5]), global_bool(globals, MISSING_CHECKSUM)),
        multiple_files: on_off(o(OVERRIDE_KEYS[6]), global_bool(globals, MULTIPLE_FILES)),
    }
}

/// Ignored permanently, or for the current latest version.
pub fn is_ignored(app: &App) -> bool {
    !app.health.enabled || app.health.dismissed_version.as_deref().is_some_and(|v| v == app.latest_version)
}

/// Upstream `evaluateUpdateHealthReasons`.
pub fn reasons(app: &App, c: &Config, now: DateTime<Utc>) -> Vec<Reason> {
    let mut r = Vec::new();
    let days = |t: DateTime<Utc>| (now - t).num_days();
    if let (Some(n), Some(d)) = (c.stale_release_days, app.release_date) {
        if days(d) >= n {
            r.push(Reason::StaleRelease);
        }
    }
    if let (Some(n), Some(d)) = (c.stale_version_days, app.health.latest_version_changed_at) {
        if days(d) >= n {
            r.push(Reason::StaleVersion);
        }
    }
    if c.failed_checks.is_some_and(|n| i64::from(app.consecutive_failed_checks) >= n) {
        r.push(Reason::FailedChecks);
    }
    if c.archived && app.health.is_archived == Some(true) {
        r.push(Reason::Archived);
    }
    if let (Some(n), Some(f)) = (c.filtered_releases, app.health.newer_releases_filtered_out) {
        if i64::from(f) >= n {
            r.push(Reason::FilteredReleases);
        }
    }
    let track_only = app.setting_bool("trackOnly");
    if c.missing_checksum && !track_only && app.latest_asset.as_ref().is_some_and(|a| a.digest.is_none()) {
        r.push(Reason::MissingChecksum);
    }
    if c.multiple_files && !track_only && app.health.latest_candidates > 1 {
        r.push(Reason::MultipleFiles);
    }
    r
}

/// Reasons that come from the app's settings rather than from upstream going
/// quiet (upstream `isConfigRelatedUpdateHealthReason`).
pub fn is_config_related(r: Reason) -> bool {
    !matches!(r, Reason::StaleRelease | Reason::StaleVersion)
}

/// What the UI needs about one app.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub reasons: Vec<Reason>,
    /// Human text per reason, in order.
    pub labels: Vec<String>,
    pub ignored: bool,
    /// Left off the Update health page (hide non-installed is on).
    pub hidden: bool,
    pub config: Config,
}

impl Report {
    /// Shown as a problem in the list (upstream `hasUpdateHealthIssues`).
    pub fn has_issues(&self) -> bool {
        !self.ignored && !self.reasons.is_empty()
    }
}

pub fn label(r: Reason, app: &App, c: &Config) -> String {
    let plural = |n: i64, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    match r {
        Reason::StaleRelease => format!("Latest release is more than {} days old", c.stale_release_days.unwrap_or(0)),
        Reason::StaleVersion => format!("Not updated in over {} days", c.stale_version_days.unwrap_or(0)),
        Reason::FailedChecks => {
            format!("{} failed in a row", plural(app.consecutive_failed_checks.into(), "update check", "update checks"))
        }
        Reason::Archived => "Source is archived".into(),
        Reason::FilteredReleases => format!(
            "{} hidden by your filters",
            match app.health.newer_releases_filtered_out.unwrap_or(0) {
                1 => "1 newer release is".to_string(),
                n => format!("{n} newer releases are"),
            }
        ),
        Reason::MissingChecksum => "No checksum is published for the file, so a swapped file wouldn't be noticed".into(),
        Reason::MultipleFiles => format!("{} files fit equally well, so updates may pick the wrong one", app.health.latest_candidates),
    }
}

/// [`report`] as of now.
pub fn report_now(app: &App, globals: &BTreeMap<String, Value>) -> Report {
    report(app, globals, Utc::now())
}

pub fn report(app: &App, globals: &BTreeMap<String, Value>, now: DateTime<Utc>) -> Report {
    let config = config_for(app, globals);
    // Disabled apps aren't checked, so their data would only go stale.
    // Disabled apps aren't checked, and a moved repo is shown on its own
    // (upstream leaves both out).
    let reasons = if app.disabled || app.pending_repo_rename_url.is_some() { vec![] } else { reasons(app, &config, now) };
    Report {
        labels: reasons.iter().map(|r| label(*r, app, &config)).collect(),
        reasons,
        ignored: is_ignored(app),
        hidden: global_bool(globals, HIDE_NON_INSTALLED) && app.installed_version.is_none(),
        config,
    }
}

/// Upstream `shouldCountFailedCheck`: being offline or rate limited isn't
/// the app's fault, so it doesn't count towards "failed checks".
pub fn counts_as_failure(e: &anyhow::Error) -> bool {
    for cause in e.chain() {
        if cause.downcast_ref::<crate::installed::RateLimited>().is_some() {
            return false;
        }
        if let Some(re) = cause.downcast_ref::<reqwest::Error>() {
            if re.is_connect() || re.is_timeout() || re.status().is_some_and(|s| s.as_u16() == 429) {
                return false;
            }
        }
    }
    let text = e.to_string().to_lowercase();
    !(text.contains("rate limit") || text.contains("rate-limit"))
}

/// Stamps when the latest version changed (upstream
/// `recordLatestVersionChange`). Call after a check, with the version it had.
pub fn record_version_change(app: &mut App, previous_latest: &str, now: DateTime<Utc>) {
    if app.latest_version != previous_latest || app.health.latest_version_changed_at.is_none() {
        app.health.latest_version_changed_at = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Asset;
    use crate::target::Os;
    use chrono::Duration;
    use serde_json::json;

    fn app() -> App {
        let mut a = crate::service::app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        a.latest_version = "1.0".into();
        a
    }
    fn g(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    #[test]
    fn defaults_match_upstream() {
        let c = config_for(&app(), &BTreeMap::new());
        assert_eq!(
            c,
            Config {
                stale_release_days: Some(180),
                stale_version_days: Some(180),
                failed_checks: Some(5),
                archived: true,
                filtered_releases: Some(5),
                missing_checksum: false,
                multiple_files: false,
            }
        );
    }

    #[test]
    fn overrides_beat_globals() {
        let mut a = app();
        a.settings.insert("updateHealthStaleRelease".into(), json!("off"));
        a.settings.insert("updateHealthFailedChecks".into(), json!("2"));
        a.settings.insert("updateHealthArchived".into(), json!("off"));
        a.settings.insert("updateHealthMultipleApks".into(), json!("on"));
        a.settings.insert("updateHealthStaleVersion".into(), json!(""));
        let c = config_for(&a, &g(&[("updateHealthStaleVersionDays", json!(30)), ("updateHealthFilteredReleasesCount", json!(0))]));
        assert_eq!(c.stale_release_days, None);
        assert_eq!(c.stale_version_days, Some(30));
        assert_eq!(c.failed_checks, Some(2));
        assert!(!c.archived && c.multiple_files);
        assert_eq!(c.filtered_releases, None, "0 globally means off");
    }

    #[test]
    fn all_seven_checks() {
        let now = Utc::now();
        let mut a = app();
        let c = Config {
            stale_release_days: Some(180),
            stale_version_days: Some(90),
            failed_checks: Some(3),
            archived: true,
            filtered_releases: Some(2),
            missing_checksum: true,
            multiple_files: true,
        };
        assert!(reasons(&a, &c, now).is_empty(), "nothing known yet, nothing flagged");
        a.release_date = Some(now - Duration::days(200));
        a.health.latest_version_changed_at = Some(now - Duration::days(90));
        a.consecutive_failed_checks = 3;
        a.health.is_archived = Some(true);
        a.health.newer_releases_filtered_out = Some(2);
        a.latest_asset = Some(Asset { name: "x.exe".into(), url: "u".into(), size: None, digest: None });
        a.health.latest_candidates = 2;
        use Reason::*;
        assert_eq!(
            reasons(&a, &c, now),
            vec![StaleRelease, StaleVersion, FailedChecks, Archived, FilteredReleases, MissingChecksum, MultipleFiles]
        );
        a.release_date = Some(now - Duration::days(179));
        a.consecutive_failed_checks = 2;
        a.latest_asset.as_mut().unwrap().digest = Some("sha256:ab".into());
        a.health.latest_candidates = 1;
        assert_eq!(reasons(&a, &c, now), vec![StaleVersion, Archived, FilteredReleases]);
        // Track-only apps download nothing, so the file checks don't apply.
        a.latest_asset.as_mut().unwrap().digest = None;
        a.health.latest_candidates = 3;
        a.settings.insert("trackOnly".into(), json!(true));
        assert!(!reasons(&a, &c, now).contains(&MissingChecksum));
        assert!(!reasons(&a, &c, now).contains(&MultipleFiles));
    }

    #[test]
    fn ignoring_for_a_version_ends_when_it_changes() {
        let mut a = app();
        a.consecutive_failed_checks = 9;
        let r = report(&a, &BTreeMap::new(), Utc::now());
        assert!(r.has_issues());
        assert_eq!(r.labels, vec!["9 update checks failed in a row"]);
        a.health.dismissed_version = Some("1.0".into());
        assert!(!report(&a, &BTreeMap::new(), Utc::now()).has_issues());
        a.latest_version = "1.1".into();
        assert!(report(&a, &BTreeMap::new(), Utc::now()).has_issues());
        a.health.enabled = false;
        assert!(!report(&a, &BTreeMap::new(), Utc::now()).has_issues());
    }

    #[test]
    fn disabled_and_hidden() {
        let mut a = app();
        a.consecutive_failed_checks = 9;
        let hide = g(&[("updateHealthHideNonInstalled", json!(true))]);
        assert!(report(&a, &hide, Utc::now()).hidden);
        a.installed_version = Some("1.0".into());
        assert!(!report(&a, &hide, Utc::now()).hidden);
        a.disabled = true;
        assert!(!report(&a, &hide, Utc::now()).has_issues());
    }

    #[test]
    fn version_change_stamp() {
        let t0 = Utc::now() - Duration::days(10);
        let mut a = app();
        record_version_change(&mut a, "1.0", t0);
        assert_eq!(a.health.latest_version_changed_at, Some(t0), "first check counts");
        record_version_change(&mut a, "1.0", Utc::now());
        assert_eq!(a.health.latest_version_changed_at, Some(t0), "same version keeps the old stamp");
        let t1 = Utc::now();
        a.latest_version = "2.0".into();
        record_version_change(&mut a, "1.0", t1);
        assert_eq!(a.health.latest_version_changed_at, Some(t1));
    }

    #[test]
    fn offline_and_rate_limits_dont_count() {
        assert!(!counts_as_failure(&anyhow::Error::new(crate::installed::RateLimited { wait: None })));
        assert!(!counts_as_failure(&anyhow::anyhow!("GitHub API rate limit exceeded")));
        assert!(counts_as_failure(&anyhow::anyhow!("no matching release found")));
    }
}
