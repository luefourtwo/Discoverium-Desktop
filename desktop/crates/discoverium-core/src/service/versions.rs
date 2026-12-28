//! Choosing a version: listing an app's releases, downloading one exactly
//! (checked against the checksum the source publishes), opening what was
//! downloaded, and holding an app at the version it is on.
//!
//! Nothing here installs or uninstalls anything by itself: opening a
//! downloaded installer is a separate call the user makes, and it goes
//! through the launcher the front end sets (from `discoverium-platform`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, bail};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

use super::{downloads_dir, same_release, settings_for, Backend};
use crate::installed as inst;
use crate::model::{App, Asset, Release};
use crate::sources::{self, ReleasePage};
use crate::target::{best_asset, classify_asset, default_preference, AssetInfo, Os, PackageKind, Target};
use crate::version::compare_versions_numerically;

/// Key of an app in [`super::Snapshot::versions`] and
/// [`super::Snapshot::downloads`].
pub fn app_key(url: &str, os: Os) -> String {
    format!("{url}|{os:?}")
}

/// One release offered in an app's version list.
#[derive(Debug, Clone, Serialize)]
pub struct VersionChoice {
    pub version: String,
    pub title: Option<String>,
    pub date: Option<DateTime<Utc>>,
    pub prerelease: bool,
    /// Release notes.
    pub notes: Option<String>,
    /// The release's web page.
    pub url: Option<String>,
    /// The file that would be downloaded for this app's platform.
    pub asset: Option<Asset>,
    pub asset_info: Option<AssetInfo>,
    /// Why there is no file, when `asset` is `None`.
    pub no_file: Option<String>,
    /// The version the app is on now.
    pub installed: bool,
    /// The newest release the update check found.
    pub latest: bool,
    /// Older than the installed version (choosing it is a rollback).
    pub older: bool,
}

/// An app's version list as loaded so far.
#[derive(Debug, Clone, Default, Serialize)]
pub struct VersionList {
    pub loading: bool,
    pub items: Vec<VersionChoice>,
    /// Pages loaded (each is one request to the source).
    pub pages: u32,
    /// Whether "Load more" can fetch another page.
    pub more: bool,
    pub error: Option<String>,
}

/// What opening a downloaded file does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchKind {
    /// Runs an installer (exe, msi, msix, dmg, pkg, deb, rpm).
    Installer,
    /// Shows a portable archive in its folder; nothing is installed.
    Archive,
    /// Any other file: shown in its folder.
    File,
}

impl LaunchKind {
    pub fn of(kind: Option<PackageKind>) -> LaunchKind {
        use PackageKind::*;
        match kind {
            Some(Exe | Msi | Msix | Dmg | Pkg | Deb | Rpm) => LaunchKind::Installer,
            Some(Archive) => LaunchKind::Archive,
            _ => LaunchKind::File,
        }
    }
}

/// The last file downloaded for an app.
#[derive(Debug, Clone, Serialize)]
pub struct DownloadedFile {
    pub version: String,
    pub path: PathBuf,
    pub kind: LaunchKind,
    /// `Some(true)`: matched the published SHA-256. `None`: the source
    /// published no checksum. (A mismatch is never recorded: the file is not
    /// kept.)
    pub verified: Option<bool>,
}

/// Opens a downloaded file: runs an installer, or shows a file in its folder.
pub type Launcher = Arc<dyn Fn(&Path, LaunchKind) -> anyhow::Result<()> + Send + Sync>;

/// The version list entries for `releases` of `app`, with the file each
/// would download for the app's platform.
pub fn choices(app: &App, target: Target, releases: Vec<Release>) -> Vec<VersionChoice> {
    let target = Target { os: app.platform, ..target };
    let prefs = default_preference(target.os);
    releases
        .into_iter()
        .map(|r| {
            let pairs: Vec<(String, String)> = r.assets.iter().map(|a| (a.name.clone(), a.url.clone())).collect();
            let pick = best_asset(&pairs, target, &prefs);
            let asset = pick.as_ref().and_then(|(p, _)| r.assets.iter().find(|a| a.url == p.1).cloned());
            let no_file = match (&asset, r.assets.len()) {
                (Some(_), _) => None,
                (None, 0) => Some("This release has no files".to_string()),
                (None, n) => Some(format!(
                    "None of its {n} file{} is for {:?} {:?}",
                    if n == 1 { "" } else { "s" },
                    target.os,
                    target.arch
                )),
            };
            let installed = app.installed_version.as_deref().is_some_and(|i| same_release(i, &r.version));
            let older = !installed
                && app
                    .installed_version
                    .as_deref()
                    .and_then(|i| compare_versions_numerically(&r.version, i))
                    .is_some_and(|o| o == std::cmp::Ordering::Less);
            VersionChoice {
                latest: !app.latest_version.is_empty() && same_release(&app.latest_version, &r.version),
                installed,
                older,
                asset_info: pick.map(|(_, i)| i),
                asset,
                no_file,
                version: r.version,
                title: r.title,
                date: r.date,
                prerelease: r.prerelease,
                notes: r.changelog,
                url: r.url,
            }
        })
        .collect()
}

/// Checks `bytes` against a published digest such as `"sha256:ab12…"`.
/// `Ok(Some(true))`: it matches. `Ok(None)`: nothing to check (no digest,
/// or an algorithm other than SHA-256). `Err`: it doesn't match.
pub fn verify_digest(bytes: &[u8], digest: Option<&str>) -> anyhow::Result<Option<bool>> {
    let Some((algo, want)) = digest.and_then(|d| d.split_once(':')) else {
        return Ok(None);
    };
    if !algo.trim().eq_ignore_ascii_case("sha256") {
        return Ok(None);
    }
    let got = hex::encode(Sha256::digest(bytes));
    if got.eq_ignore_ascii_case(want.trim()) {
        Ok(Some(true))
    } else {
        bail!("checksum mismatch: the file's SHA-256 is {got}, but the release says {}; the file was not kept", want.trim())
    }
}

/// Saves a downloaded asset into `dir` after checking its digest. On a
/// mismatch nothing is written.
pub fn save_verified(bytes: &[u8], asset: &Asset, dir: &Path) -> anyhow::Result<(PathBuf, Option<bool>)> {
    let verified = verify_digest(bytes, asset.digest.as_deref())?;
    // Only the file name: a name with folders in it can't escape `dir`.
    let name = Path::new(&asset.name)
        .file_name()
        .filter(|n| !n.is_empty())
        .ok_or_else(|| anyhow!("the file has no usable name"))?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(name);
    std::fs::write(&path, bytes)?;
    Ok((path, verified))
}

async fn fetch_page(client: &reqwest::Client, app: &App, page: u32) -> anyhow::Result<ReleasePage> {
    let url = Url::parse(&app.url)?;
    let all = sources::all();
    let source = super::source_of(&all, app, &url)?;
    source.releases(client, &url, &settings_for(app), page).await
}

impl Backend {
    /// Sets how downloaded files are opened (from `discoverium-platform`).
    pub fn set_launcher(&self, l: Launcher) {
        *self.launcher.lock().unwrap() = Some(l);
    }

    fn find_app(&self, url: &str, os: Os) -> Option<App> {
        self.state.lock().unwrap().apps.iter().find(|a| a.url == url && a.platform == os).cloned()
    }

    /// Loads the first page of an app's releases (or, with `more`, the next
    /// page) into [`super::Snapshot::versions`].
    pub fn load_versions(&self, url: &str, os: Os, more: bool) {
        let Some(app) = self.find_app(url, os) else { return };
        let key = app_key(url, os);
        let page = {
            let mut s = self.state.lock().unwrap();
            let list = s.versions.entry(key.clone()).or_default();
            if list.loading {
                return;
            }
            if !more {
                *list = VersionList::default();
            }
            list.loading = true;
            list.error = None;
            list.pages + 1
        };
        self.notify();
        let me = self.clone();
        let target = self.target;
        self.job(async move {
            let res = fetch_page(&me.client, &app, page).await;
            {
                let mut s = me.state.lock().unwrap();
                let list = s.versions.entry(key).or_default();
                list.loading = false;
                match res {
                    Ok(p) => {
                        list.items.extend(choices(&app, target, p.releases));
                        list.pages = page;
                        list.more = p.more;
                    }
                    Err(e) => list.error = Some(e.to_string()),
                }
            }
            me.notify();
        });
    }

    /// Downloads exactly `version` of an app (from its loaded version list),
    /// checking the published checksum. Nothing is installed: see
    /// [`Backend::open_download`].
    pub fn download_version(&self, url: &str, os: Os, version: &str) {
        let Some(app) = self.find_app(url, os) else { return };
        let key = app_key(url, os);
        let choice = self
            .state
            .lock()
            .unwrap()
            .versions
            .get(&key)
            .and_then(|l| l.items.iter().find(|c| c.version == version).cloned());
        let Some(choice) = choice else {
            return self.set_status(format!("{}: version {version} isn't in the loaded list", app.name));
        };
        let Some(asset) = choice.asset.clone() else {
            return self.set_status(format!("{} {version}: {}", app.name, choice.no_file.unwrap_or_default()));
        };
        let me = self.clone();
        self.job(async move {
            me.set_status(format!("Downloading {} {}…", app.name, choice.version));
            let kind = LaunchKind::of(choice.asset_info.as_ref().map(|i| i.kind));
            match me.fetch_and_save(&app, &asset).await {
                Ok((path, verified)) => {
                    me.alert(super::alerts::NOTIFY_DOWNLOADS, Some((format!("Downloaded {} {}", app.name, choice.version), path.display().to_string())));
                    me.record_download(&app, &choice.version, path.clone(), kind, verified);
                    me.set_status(saved_text(&path, verified));
                }
                Err(e) => me.set_status(format!("{} {}: {e}", app.name, choice.version)),
            }
        });
    }

    pub(super) async fn fetch_and_save(&self, app: &App, asset: &Asset) -> anyhow::Result<(PathBuf, Option<bool>)> {
        let link = sources::download_url(&self.client, &app.url, app.setting_str(sources::OVERRIDE_KEY), &asset.url).await?;
        let bytes = self.client.get(&link).send().await?.error_for_status()?.bytes().await?;
        save_verified(&bytes, asset, &downloads_dir())
    }

    /// Remembers the file for "Run installer" / "Show in folder". A portable
    /// file (archive or other) of an app the OS doesn't report counts as
    /// being on that version once downloaded; an installer doesn't, because
    /// downloading it installs nothing. The version then comes from the OS
    /// scan after the user runs it.
    pub(super) fn record_download(&self, app: &App, version: &str, path: PathBuf, kind: LaunchKind, verified: Option<bool>) {
        {
            let mut s = self.state.lock().unwrap();
            let detected = inst::program_for(app, &s.installed).is_some();
            if let Some(a) = s.apps.iter_mut().find(|a| a.url == app.url && a.platform == app.platform) {
                if !detected && kind != LaunchKind::Installer {
                    a.installed_version = Some(version.to_string());
                }
            }
            let key = app_key(&app.url, app.platform);
            s.downloads.insert(key, DownloadedFile { version: version.to_string(), path, kind, verified });
        }
        self.persist();
        self.notify();
    }

    /// Opens the app's last download: runs an installer, or shows an archive
    /// or other file in its folder. Only when the user asks.
    pub fn open_download(&self, url: &str, os: Os) -> anyhow::Result<()> {
        let file = self
            .state
            .lock()
            .unwrap()
            .downloads
            .get(&app_key(url, os))
            .cloned()
            .ok_or_else(|| anyhow!("nothing downloaded for this app yet"))?;
        if !file.path.exists() {
            bail!("{} is gone (moved or deleted)", file.path.display());
        }
        let launcher = self.launcher.lock().unwrap().clone().ok_or_else(|| anyhow!("opening files isn't supported here"))?;
        launcher(&file.path, file.kind)
    }

    /// Holds an app at the version it is on: no update badge, and "With
    /// updates" / "Update selected" leave it out, until released.
    pub fn set_hold(&self, url: &str, os: Os, hold: bool) {
        self.update_apps(|apps| {
            if let Some(a) = apps.iter_mut().find(|a| a.url == url && a.platform == os) {
                a.held = hold;
            }
        });
    }
}

fn saved_text(path: &Path, verified: Option<bool>) -> String {
    let check = match verified {
        Some(true) => "; checksum verified",
        _ => "; the release publishes no checksum to verify",
    };
    format!("Saved to {}{check}", path.display())
}

/// The kind of file `name` is, for an asset without classification.
pub fn kind_of_name(name: &str) -> LaunchKind {
    LaunchKind::of(classify_asset(name).map(|i| i.kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::{app_from_url, has_update};
    use crate::target::Arch;

    fn asset(name: &str, digest: Option<&str>) -> Asset {
        Asset { name: name.into(), url: format!("https://example.com/{name}"), size: None, digest: digest.map(Into::into) }
    }

    fn release(version: &str, pre: bool, assets: Vec<Asset>) -> Release {
        Release { version: version.into(), title: None, assets, date: None, changelog: None, url: None, prerelease: pre, newer_filtered_out: 0 }
    }

    fn app() -> App {
        let mut a = app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        a.installed_version = Some("1.2.0".into());
        a.latest_version = "1.3.0".into();
        a
    }

    #[test]
    fn lists_versions_with_files_and_marks() {
        let target = Target { os: Os::Windows, arch: Arch::X64 };
        let list = choices(
            &app(),
            target,
            vec![
                release("1.4.0-beta", true, vec![asset("bar-1.4.0-beta-win-x64.zip", None)]),
                release("1.3.0", false, vec![asset("bar-1.3.0-setup-x64.exe", None), asset("bar-1.3.0.dmg", None)]),
                release("1.2.0", false, vec![asset("bar-1.2.0-win-x64.zip", None)]),
                release("1.1.0", false, vec![asset("bar-1.1.0-linux.AppImage", None)]),
                release("1.0.0", false, vec![]),
            ],
        );
        assert_eq!(list.len(), 5);
        assert!(list[0].prerelease && !list[0].older);
        assert!(list[1].latest && list[1].asset.as_ref().unwrap().name.ends_with(".exe"));
        assert!(list[2].installed && !list[2].older);
        assert!(list[3].older && list[3].asset.is_none() && list[3].no_file.as_deref().unwrap().contains("None of its 1 file is for"));
        assert_eq!(list[4].no_file.as_deref(), Some("This release has no files"));
        assert_eq!(LaunchKind::of(list[1].asset_info.as_ref().map(|i| i.kind)), LaunchKind::Installer);
        assert_eq!(LaunchKind::of(list[2].asset_info.as_ref().map(|i| i.kind)), LaunchKind::Archive);
    }

    #[test]
    fn digest_mismatch_keeps_nothing() {
        let dir = std::env::temp_dir().join(format!("discoverium-digest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let body = b"hello";
        // sha256("hello")
        let good = "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let (path, v) = save_verified(body, &asset("ok.exe", Some(good)), &dir).unwrap();
        assert_eq!(v, Some(true));
        assert!(path.exists());
        let bad = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
        let err = save_verified(body, &asset("bad.exe", Some(bad)), &dir).unwrap_err();
        assert!(err.to_string().contains("checksum mismatch"));
        assert!(!dir.join("bad.exe").exists());
        // No digest, or one we can't check: kept, marked unverified.
        assert_eq!(save_verified(body, &asset("none.exe", None), &dir).unwrap().1, None);
        assert_eq!(verify_digest(body, Some("md5:abc")).unwrap(), None);
        // Folders in a name can't escape the download folder.
        let (p, _) = save_verified(body, &asset("../../evil.exe", None), &dir).unwrap();
        assert_eq!(p, dir.join("evil.exe"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hold_hides_the_update_until_released() {
        let dir = std::env::temp_dir().join(format!("discoverium-hold-{}", std::process::id()));
        let path = dir.join("apps.json");
        let _ = std::fs::remove_file(&path);
        let b = Backend::new(path.clone());
        b.set_auto_check(false);
        let a = app();
        b.update_apps(|apps| apps.push(a.clone()));
        assert!(has_update(&b.snapshot().apps[0]));
        b.set_hold(&a.url, a.platform, true);
        let held = b.snapshot().apps[0].clone();
        assert!(held.held && !has_update(&held));
        // Saved: a restart keeps the hold.
        assert!(Backend::new(path.clone()).snapshot().apps[0].held);
        b.set_hold(&a.url, a.platform, false);
        assert!(has_update(&b.snapshot().apps[0]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_portable_downloads_count_as_installed() {
        // Both Download paths (the normal one and Versions) go through
        // record_download with the kind of the file they fetched.
        for (file, kind, counts) in [
            ("bar-1.3.0-setup-x64.exe", LaunchKind::Installer, false),
            ("bar-1.3.0-x64.msi", LaunchKind::Installer, false),
            ("bar-1.3.0-win-x64.zip", LaunchKind::Archive, true),
            ("bar-1.3.0.AppImage", LaunchKind::File, true),
        ] {
            assert_eq!(kind_of_name(file), kind, "{file}");
            let dir = std::env::temp_dir().join(format!("discoverium-kind-{}-{kind:?}", std::process::id()));
            let path = dir.join("apps.json");
            let _ = std::fs::remove_file(&path);
            let b = Backend::new(path);
            b.set_auto_check(false);
            let mut a = app();
            // On 1.2.0 (from an earlier portable download); the OS scan doesn't report it.
            a.installed_version = Some("1.2.0".into());
            b.update_apps(|apps| apps.push(a.clone()));
            b.record_download(&a, "1.3.0", dir.join(file), kind, None);
            let after = b.snapshot().apps[0].clone();
            if counts {
                assert_eq!(after.installed_version.as_deref(), Some("1.3.0"), "{file}: portable, so it is on 1.3.0");
            } else {
                assert_eq!(after.installed_version.as_deref(), Some("1.2.0"), "{file}: downloading an installer installs nothing");
                assert!(has_update(&after), "{file}: the update stays visible until it is installed");
            }
            assert_eq!(b.snapshot().downloads.len(), 1, "{file}: the download is remembered either way");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn open_download_uses_the_launcher_only_when_asked() {
        let dir = std::env::temp_dir().join(format!("discoverium-open-{}", std::process::id()));
        let path = dir.join("apps.json");
        let _ = std::fs::remove_file(&path);
        let b = Backend::new(path);
        b.set_auto_check(false);
        let a = app();
        b.update_apps(|apps| apps.push(a.clone()));
        let opened = Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = opened.clone();
        b.set_launcher(Arc::new(move |p: &Path, k| {
            log.lock().unwrap().push((p.to_path_buf(), k));
            Ok(())
        }));
        assert!(b.open_download(&a.url, a.platform).is_err(), "nothing downloaded yet");
        let file = dir.join("bar-1.2.0-setup.exe");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, b"x").unwrap();
        b.record_download(&a, "1.2.0", file.clone(), kind_of_name("bar-1.2.0-setup.exe"), None);
        assert!(opened.lock().unwrap().is_empty(), "recording a download opens nothing");
        b.open_download(&a.url, a.platform).unwrap();
        assert_eq!(opened.lock().unwrap().as_slice(), &[(file, LaunchKind::Installer)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
