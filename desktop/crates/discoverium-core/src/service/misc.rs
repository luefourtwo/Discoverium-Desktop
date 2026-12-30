//! Misc: scripts, mods and other files from a repo that are not installed
//! the usual way. Each item watches a release, a tag, a branch's commits or
//! one file, and on an update does what its owner chose: only tell, download
//! the new files to a folder, or update the files in a linked folder after
//! backing them up.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

use super::versions::save_verified;
use super::{downloads_dir, Backend};
use crate::model::Asset;
use crate::sources::{self, CommonSettings, Revision, Watch};

/// What counts as an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// A new release (pre-releases only when asked for).
    Release {
        #[serde(default)]
        prereleases: bool,
    },
    Tag,
    /// A new commit on a branch (`None`: the default branch).
    Commit { branch: Option<String> },
    /// One file changed, compared by its blob SHA.
    File { branch: Option<String>, path: String },
}

impl What {
    pub fn label(&self) -> String {
        match self {
            What::Release { .. } => "New release".into(),
            What::Tag => "New tag".into(),
            What::Commit { branch: None } => "New commit on the default branch".into(),
            What::Commit { branch: Some(b) } => format!("New commit on {b}"),
            What::File { path, .. } => format!("{path} changed"),
        }
    }
}

/// What to do on an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnUpdate {
    /// Only tell me, and show what changed.
    #[default]
    Notify,
    /// Save the new files to a folder (Downloads when none is chosen).
    Download,
    /// Back up the linked folder, then replace its files.
    Replace,
}

pub const ON_UPDATE_CHOICES: [(OnUpdate, &str); 3] = [
    (OnUpdate::Notify, "Only tell me"),
    (OnUpdate::Download, "Download the new files"),
    (OnUpdate::Replace, "Update the files in a linked folder (backed up first)"),
];

/// A copy of the linked folder taken before it was updated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub path: PathBuf,
    pub at: DateTime<Utc>,
    /// The version the backup holds, when it was known.
    pub version: Option<Revision>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MiscItem {
    /// Repo URL, standardized.
    pub url: String,
    pub name: String,
    pub what: What,
    #[serde(default)]
    pub on_update: OnUpdate,
    /// Download or linked folder.
    #[serde(default)]
    pub folder: Option<PathBuf>,
    /// The version you have: `None` until known. The first check then
    /// records the current one as a baseline, not as an update.
    #[serde(default)]
    pub current: Option<Revision>,
    /// What the last check found.
    #[serde(default)]
    pub latest: Option<Revision>,
    #[serde(default)]
    pub checked_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub error: Option<String>,
    /// A neutral word from the last check, such as a repo with no tags yet:
    /// not a failure, so it never counts for notifications or Update health.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub backups: Vec<Backup>,
}

impl MiscItem {
    pub fn has_update(&self) -> bool {
        matches!((&self.current, &self.latest), (Some(c), Some(l)) if c.id != l.id)
    }

    /// Records a check's answer; returns whether it is an update.
    pub fn found(&mut self, rev: Revision) -> bool {
        self.checked_at = Some(Utc::now());
        self.error = None;
        self.note = None;
        if self.current.is_none() {
            self.current = Some(rev.clone());
        }
        self.latest = Some(rev);
        self.has_update()
    }

    /// Counts the latest as what you have.
    pub fn mark_seen(&mut self) {
        if let Some(l) = self.latest.clone() {
            self.current = Some(l);
        }
    }
}

/// A Misc action from the list or the item's details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MiscAction {
    /// Count the latest as seen (Only tell me).
    MarkSeen,
    /// Download or replace, as the item says.
    Apply,
    /// Put a backup back into the linked folder.
    Restore { index: usize },
    Remove,
}

fn owner_repo(url: &Url) -> anyhow::Result<(String, String)> {
    let mut seg = url.path_segments().ok_or_else(|| anyhow!("not a repo URL"))?;
    match (seg.next(), seg.next()) {
        (Some(o), Some(r)) if !o.is_empty() && !r.is_empty() => Ok((o.into(), r.trim_end_matches(".git").into())),
        _ => bail!("not a repo URL: {url}"),
    }
}

/// The files an update brings, as (file name, URL). Releases are listed by
/// the caller from the release's assets; this covers the rest: the file
/// itself, or the source archive (.tar.gz) of a tag or commit.
pub fn file_urls(repo: &str, what: &What, rev: &Revision) -> anyhow::Result<Vec<(String, String)>> {
    let url = Url::parse(repo)?;
    let host = url.host_str().unwrap_or("");
    let path_part = url.path().trim_matches('/').to_string();
    let r = rev.id.as_str();
    Ok(match what {
        What::Release { .. } => Vec::new(),
        What::File { branch, path } => {
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            let p = path.trim_matches('/');
            let at = branch.as_deref().unwrap_or("HEAD");
            let u = match host {
                "github.com" => {
                    let (o, n) = owner_repo(&url)?;
                    format!("https://raw.githubusercontent.com/{o}/{n}/{at}/{p}")
                }
                "gitlab.com" => format!("https://gitlab.com/{path_part}/-/raw/{at}/{p}"),
                "codeberg.org" => match branch {
                    Some(b) => format!("https://codeberg.org/{path_part}/raw/branch/{b}/{p}"),
                    None => format!("https://codeberg.org/{path_part}/raw/{p}"),
                },
                _ => bail!("can't download files from {host}"),
            };
            vec![(name, u)]
        }
        What::Tag | What::Commit { .. } => {
            let repo_name = path_part.rsplit('/').next().unwrap_or("source").to_string();
            let name = format!("{repo_name}-{}.tar.gz", rev.label);
            let u = match host {
                "github.com" => {
                    let (o, n) = owner_repo(&url)?;
                    format!("https://codeload.github.com/{o}/{n}/tar.gz/{r}")
                }
                "gitlab.com" => format!("https://gitlab.com/{path_part}/-/archive/{r}/{repo_name}-{r}.tar.gz"),
                "codeberg.org" => format!("https://codeberg.org/{path_part}/archive/{r}.tar.gz"),
                _ => bail!("can't download from {host}"),
            };
            vec![(name, u)]
        }
    })
}

/// Copies `dir` (recursively) next to itself as
/// `<name>.backup-<YYYYMMDD-HHMMSS>` and returns the copy's path.
pub fn back_up(dir: &Path, at: DateTime<Utc>) -> anyhow::Result<PathBuf> {
    let name = dir.file_name().ok_or_else(|| anyhow!("the folder has no name"))?.to_string_lossy().to_string();
    let parent = dir.parent().ok_or_else(|| anyhow!("can't back up a drive's top folder"))?;
    let mut dest = parent.join(format!("{name}.backup-{}", at.format("%Y%m%d-%H%M%S")));
    let mut n = 2;
    while dest.exists() {
        dest = parent.join(format!("{name}.backup-{}-{n}", at.format("%Y%m%d-%H%M%S")));
        n += 1;
    }
    copy_dir(dir, &dest).with_context(|| format!("backing up {}", dir.display()))?;
    Ok(dest)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &t)?;
        } else {
            std::fs::copy(e.path(), t)?;
        }
    }
    Ok(())
}

/// Puts a backup back: the linked folder's files are replaced by the
/// backup's (the folder is first backed up again, so nothing is lost).
pub fn restore(backup: &Path, dir: &Path, at: DateTime<Utc>) -> anyhow::Result<PathBuf> {
    if !backup.is_dir() {
        bail!("the backup {} is gone", backup.display());
    }
    let safety = if dir.exists() { back_up(dir, at)? } else { PathBuf::new() };
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    copy_dir(backup, dir)?;
    Ok(safety)
}

/// Unpacks a .tar.gz into `dir`, dropping the archive's top folder. Uses the
/// system's `tar` (Windows 10 and later, macOS and Linux have it).
fn unpack(archive: &Path, dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut cmd = std::process::Command::new("tar");
    cmd.arg("-xzf").arg(archive).arg("-C").arg(dir).arg("--strip-components=1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().context("running tar")?;
    if !out.status.success() {
        bail!("couldn't unpack: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

impl Backend {
    pub fn misc_items(&self) -> Vec<MiscItem> {
        self.state.lock().unwrap().misc.clone()
    }

    /// Adds an item; `current` is the version you have, if you know it.
    pub fn add_misc(&self, raw_url: &str, what: What, on_update: OnUpdate, folder: Option<PathBuf>, current: Option<String>) -> anyhow::Result<()> {
        let url = Url::parse(raw_url.trim())?;
        let all = sources::all();
        let source = sources::select(&all, &url, None).ok_or_else(|| anyhow!("no source handles {url}"))?;
        let std_url = source.standardize_url(&url)?;
        let names = source.names(&std_url);
        if let What::File { path, .. } = &what {
            if path.trim().is_empty() {
                bail!("give the file's path in the repo");
            }
        }
        if on_update == OnUpdate::Replace && folder.is_none() {
            bail!("pick the folder to keep up to date");
        }
        let current = current.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).map(|c| match what {
            What::Commit { .. } | What::File { .. } => Revision::sha(&c, ""),
            _ => Revision::tag(&c),
        });
        let item = MiscItem { url: std_url.to_string(), name: names.name, what, on_update, folder, current, latest: None, checked_at: None, error: None, note: None, backups: Vec::new() };
        {
            let mut s = self.state.lock().unwrap();
            if s.misc.iter().any(|m| m.url == item.url && m.what == item.what) {
                bail!("{} is already watched that way", item.name);
            }
            s.misc.push(item.clone());
        }
        self.persist();
        self.notify();
        self.check_misc(Some(vec![item.url.clone()]));
        Ok(())
    }

    /// Changes an item (what counts as an update, what to do, the folder).
    pub fn edit_misc(&self, index: usize, f: impl FnOnce(&mut MiscItem)) {
        {
            let mut s = self.state.lock().unwrap();
            let Some(m) = s.misc.get_mut(index) else { return };
            let before = m.what.clone();
            f(m);
            // A different kind of version: start again from a baseline.
            if m.what != before {
                m.current = None;
                m.latest = None;
            }
        }
        self.persist();
        self.notify();
    }

    /// Checks some items (by URL) or all of them.
    pub fn check_misc(&self, only: Option<Vec<String>>) {
        let me = self.clone();
        self.job(async move {
            let items: Vec<(usize, MiscItem)> = me.misc_items().into_iter().enumerate().filter(|(_, m)| only.as_ref().is_none_or(|o| o.contains(&m.url))).collect();
            let mut updates = 0;
            let mut changed = Vec::new();
            let mut failed = Vec::new();
            for (i, item) in items {
                let res = latest_revision(&me.client, &item).await;
                let mut s = me.state.lock().unwrap();
                let Some(m) = s.misc.get_mut(i).filter(|m| m.url == item.url && m.what == item.what) else { continue };
                match res {
                    Ok((rev, _)) => {
                        if m.found(rev) {
                            updates += 1;
                            changed.push(m.name.clone());
                        }
                    }
                    Err(e) => {
                        if no_tags_yet(&e) {
                            m.checked_at = Some(Utc::now());
                            m.error = None;
                            m.note = Some("No tags yet; waiting for the first one".into());
                            drop(s);
                            me.notify();
                            continue;
                        }
                        failed.push(m.name.clone());
                        m.checked_at = Some(Utc::now());
                        m.error = Some(e.to_string());
                        let line = format!("Misc {}: {e}", m.name);
                        drop(s);
                        me.log(true, &line);
                        me.notify();
                        continue;
                    }
                }
                drop(s);
                me.notify();
            }
            me.persist();
            me.alert(super::alerts::NOTIFY_MISC, (!changed.is_empty()).then(|| ("Misc: new version".to_string(), super::alerts::list_text(&changed))));
            me.alert(super::alerts::NOTIFY_ERRORS, super::alerts::errors_alert(&failed));
            if updates > 0 {
                me.set_status(format!("Misc: {updates} update{} found", if updates == 1 { "" } else { "s" }));
            }
        });
    }

    pub fn misc_action(&self, index: usize, action: MiscAction) {
        let Some(item) = self.misc_items().get(index).cloned() else { return };
        match action {
            MiscAction::MarkSeen => self.edit_misc(index, MiscItem::mark_seen),
            MiscAction::Remove => {
                self.state.lock().unwrap().misc.remove(index);
                self.persist();
                self.notify();
            }
            MiscAction::Restore { index: b } => {
                let (Some(backup), Some(dir)) = (item.backups.get(b), item.folder.as_ref()) else { return };
                match restore(&backup.path, dir, Utc::now()) {
                    Ok(_) => {
                        let v = backup.version.clone();
                        let label = v.as_ref().map_or("an unknown version".to_string(), |r| r.label.clone());
                        self.edit_misc(index, |m| m.current = v);
                        self.set_status(format!("{}: restored the backup of {label}", item.name));
                    }
                    Err(e) => self.set_status(format!("{}: {e}", item.name)),
                }
            }
            MiscAction::Apply => {
                let me = self.clone();
                self.job(async move {
                    me.set_status(format!("Updating {}…", item.name));
                    match me.apply_misc(&item).await {
                        Ok((rev, backup)) => {
                            let label = rev.label.clone();
                            me.edit_misc(index, |m| {
                                if let Some(b) = backup {
                                    m.backups.push(b);
                                }
                                m.current = Some(rev);
                            });
                            me.set_status(format!("{}: now on {label}", item.name));
                        }
                        Err(e) => me.set_status(format!("{}: {e}", item.name)),
                    }
                });
            }
        }
    }

    async fn apply_misc(&self, item: &MiscItem) -> anyhow::Result<(Revision, Option<Backup>)> {
        let (rev, assets) = latest_revision(&self.client, item).await?;
        let files: Vec<Asset> = if assets.is_empty() {
            file_urls(&item.url, &item.what, &rev)?.into_iter().map(|(name, url)| Asset { name, url, size: None, digest: None }).collect()
        } else {
            assets
        };
        if files.is_empty() {
            bail!("the release has no files");
        }
        let archive = matches!(item.what, What::Tag | What::Commit { .. });
        match item.on_update {
            OnUpdate::Notify => Ok((rev, None)),
            OnUpdate::Download => {
                let dir = item.folder.clone().unwrap_or_else(downloads_dir);
                for f in &files {
                    let bytes = self.client.get(sources::download_url(&self.client, &item.url, None, &f.url).await?).send().await?.error_for_status()?.bytes().await?;
                    save_verified(&bytes, f, &dir)?;
                }
                Ok((rev, None))
            }
            OnUpdate::Replace => {
                let dir = item.folder.clone().ok_or_else(|| anyhow!("no linked folder"))?;
                // Fetch everything first, so a failed download changes nothing.
                let mut fetched = Vec::new();
                for f in &files {
                    fetched.push((f.clone(), self.client.get(sources::download_url(&self.client, &item.url, None, &f.url).await?).send().await?.error_for_status()?.bytes().await?));
                }
                let now = Utc::now();
                let backup = if dir.exists() {
                    Some(Backup { path: back_up(&dir, now)?, at: now, version: item.current.clone() })
                } else {
                    None
                };
                for (f, bytes) in fetched {
                    if archive {
                        let tmp = std::env::temp_dir().join(format!("discoverium-misc-{}.tar.gz", now.timestamp_millis()));
                        std::fs::write(&tmp, &bytes)?;
                        let r = unpack(&tmp, &dir);
                        let _ = std::fs::remove_file(&tmp);
                        r?;
                    } else {
                        save_verified(&bytes, &f, &dir)?;
                    }
                }
                Ok((rev, backup))
            }
        }
    }
}

/// Whether a check failed only because the repo has no tags yet.
fn no_tags_yet(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<crate::sources::NoTagsYet>())
}

/// The newest version an item watches, and a release's files.
async fn latest_revision(client: &reqwest::Client, item: &MiscItem) -> anyhow::Result<(Revision, Vec<Asset>)> {
    let url = Url::parse(&item.url)?;
    let all = sources::all();
    let source = sources::select(&all, &url, None).ok_or_else(|| anyhow!("no source handles {url}"))?;
    let watch = match &item.what {
        What::Release { prereleases } => {
            let settings = CommonSettings { include_prereleases: *prereleases, fallback_to_older_releases: true, ..Default::default() };
            let r = source.latest_release(client, &url, &settings).await?;
            let mut rev = Revision::tag(&r.version);
            rev.note = r.title.unwrap_or_default();
            return Ok((rev, r.assets));
        }
        What::Tag => Watch::Tag,
        What::Commit { branch } => Watch::Commit { branch: branch.clone() },
        What::File { branch, path } => Watch::File { branch: branch.clone(), path: path.clone() },
    };
    Ok((source.revision(client, &url, &watch).await?, Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(what: What) -> MiscItem {
        MiscItem { url: "https://github.com/o/r".into(), name: "r".into(), what, on_update: OnUpdate::Notify, folder: None, current: None, latest: None, checked_at: None, error: None, note: None, backups: vec![] }
    }

    #[test]
    fn first_check_is_a_baseline_then_changes_are_updates() {
        let mut m = item(What::Tag);
        assert!(!m.found(Revision::tag("v1")), "unknown version: the first answer is the baseline");
        assert!(!m.found(Revision::tag("v1")));
        assert!(m.found(Revision::tag("v2")));
        m.mark_seen();
        assert!(!m.has_update());
        let mut typed = item(What::Tag);
        typed.current = Some(Revision::tag("v0.9"));
        assert!(typed.found(Revision::tag("v1")), "a typed-in version is compared at once");
    }

    #[test]
    fn no_tags_yet_is_a_note_not_a_failure() {
        assert!(no_tags_yet(&anyhow::Error::new(crate::sources::NoTagsYet)));
        assert!(no_tags_yet(&anyhow::Error::new(crate::sources::NoTagsYet).context("Tags")));
        assert!(!no_tags_yet(&anyhow!("HTTP 404")));
        let mut m = item(What::Tag);
        m.note = Some("No tags yet; waiting for the first one".into());
        assert_eq!(crate::view::misc_status(&m), "No tags yet; waiting for the first one");
        assert!(m.error.is_none());
        m.found(Revision::tag("v1"));
        assert!(m.note.is_none(), "the first tag clears the note");
        assert_eq!(crate::view::misc_status(&m), "Up to date (v1)");
    }

    #[test]
    fn download_urls_per_host() {
        let sha = Revision::sha("0123456789abcdef", "Fix");
        let file = What::File { branch: None, path: "/scripts/run.ps1".into() };
        assert_eq!(file_urls("https://github.com/o/r", &file, &sha).unwrap(), [("run.ps1".to_string(), "https://raw.githubusercontent.com/o/r/HEAD/scripts/run.ps1".to_string())]);
        let on = What::File { branch: Some("dev".into()), path: "a.lua".into() };
        assert_eq!(file_urls("https://codeberg.org/o/r", &on, &sha).unwrap()[0].1, "https://codeberg.org/o/r/raw/branch/dev/a.lua");
        assert_eq!(file_urls("https://gitlab.com/g/sub/r", &on, &sha).unwrap()[0].1, "https://gitlab.com/g/sub/r/-/raw/dev/a.lua");
        let c = What::Commit { branch: None };
        assert_eq!(file_urls("https://github.com/o/r", &c, &sha).unwrap(), [("r-0123456.tar.gz".to_string(), "https://codeload.github.com/o/r/tar.gz/0123456789abcdef".to_string())]);
        assert!(file_urls("https://github.com/o/r", &What::Release { prereleases: false }, &sha).unwrap().is_empty());
    }

    #[test]
    fn backup_and_restore_keep_everything() {
        let root = std::env::temp_dir().join(format!("discoverium-misc-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("mods");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "old").unwrap();
        std::fs::write(dir.join("sub/b.txt"), "old b").unwrap();
        let t = DateTime::parse_from_rfc3339("2026-12-27T10:00:00Z").unwrap().with_timezone(&Utc);
        let b = back_up(&dir, t).unwrap();
        assert_eq!(b.file_name().unwrap(), "mods.backup-20261227-100000");
        assert_eq!(std::fs::read_to_string(b.join("sub/b.txt")).unwrap(), "old b");
        assert_ne!(back_up(&dir, t).unwrap(), b, "a second backup in the same second gets its own folder");
        std::fs::write(dir.join("a.txt"), "new").unwrap();
        let safety = restore(&b, &dir, t + chrono::Duration::seconds(5)).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(safety.join("a.txt")).unwrap(), "new", "restoring backs up what was there");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn saved_shape_round_trips() {
        let mut m = item(What::File { branch: Some("main".into()), path: "x.cfg".into() });
        m.on_update = OnUpdate::Replace;
        let j = serde_json::to_value(&m).unwrap();
        assert_eq!(j["what"]["kind"], "file");
        assert_eq!(j["on_update"], "replace");
        assert_eq!(serde_json::from_value::<MiscItem>(j).unwrap(), m);
    }
}
