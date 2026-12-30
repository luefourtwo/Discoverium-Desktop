//! Per-app actions from the app's options (upstream's app page menu and
//! additional options): skip a version, mark updated, reset the install
//! status, disable, pin, choose the file, accept a moved repository.

use serde::{Deserialize, Serialize};

use super::{file_name_shape, library::tag_key_app, Backend};
use crate::target::Os;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppAction {
    /// Hide the current latest version's update (upstream "skip this version").
    SkipVersion,
    UnskipVersion,
    /// Count the latest version as installed (upstream "mark updated").
    MarkUpdated,
    /// Forget the installed version (upstream "reset install status").
    ResetInstallStatus,
    Disable,
    Enable,
    Pin,
    Unpin,
    /// Track the URL the source says the project moved to.
    AcceptRename,
    DismissRename,
}

impl Backend {
    pub fn app_action(&self, ids: &[(String, Os)], action: AppAction) {
        let mut renamed = Vec::new();
        self.update_apps(|apps| {
            let taken: Vec<(String, Os)> = apps.iter().map(|a| (a.url.clone(), a.platform)).collect();
            for a in apps.iter_mut().filter(|a| ids.iter().any(|(u, o)| &a.url == u && a.platform == *o)) {
                match action {
                    AppAction::SkipVersion if !a.latest_version.is_empty() => a.skipped_version = Some(a.latest_version.clone()),
                    AppAction::SkipVersion => {}
                    AppAction::UnskipVersion => a.skipped_version = None,
                    AppAction::MarkUpdated if !a.latest_version.is_empty() => {
                        a.installed_version = Some(a.latest_version.clone());
                        a.skipped_version = None;
                    }
                    AppAction::MarkUpdated => {}
                    AppAction::ResetInstallStatus => a.installed_version = None,
                    AppAction::Disable => a.disabled = true,
                    AppAction::Enable => a.disabled = false,
                    AppAction::Pin => a.pinned = true,
                    AppAction::Unpin => a.pinned = false,
                    AppAction::DismissRename => a.pending_repo_rename_url = None,
                    AppAction::AcceptRename => {
                        let Some(new) = a.pending_repo_rename_url.take() else { continue };
                        // Already tracked under the new URL: keep both as they are.
                        if taken.iter().any(|(u, o)| u.eq_ignore_ascii_case(&new) && *o == a.platform) {
                            continue;
                        }
                        renamed.push((a.url.clone(), new.clone(), a.platform));
                        if a.id == a.url {
                            a.id = new.clone();
                        }
                        a.url = new;
                    }
                }
            }
        });
        if !renamed.is_empty() {
            self.moved_urls(&renamed);
        }
    }

    /// Moves an app's tags and last download to its new URL.
    fn moved_urls(&self, moved: &[(String, String, Os)]) {
        {
            let mut s = self.state.lock().unwrap();
            for (old, new, os) in moved {
                if let Some(t) = s.tags.remove(&tag_key_app(old, *os)) {
                    s.tags.insert(tag_key_app(new, *os), t);
                }
                let (ko, kn) = (format!("{old}|{os:?}"), format!("{new}|{os:?}"));
                if let Some(d) = s.downloads.remove(&ko) {
                    s.downloads.insert(kn, d);
                }
                s.versions.remove(&ko);
            }
        }
        self.persist();
        self.notify();
    }

    /// Uses `name` from the latest release as the app's file, and remembers
    /// its shape for later releases (upstream "remember chosen APK").
    pub fn choose_file(&self, url: &str, os: Os, name: &str) {
        self.update_apps(|apps| {
            let Some(a) = apps.iter_mut().find(|a| a.url == url && a.platform == os) else { return };
            let Some(asset) = a.release_assets.iter().find(|x| x.name == name).cloned() else { return };
            a.latest_asset_info = crate::target::classify_asset(&asset.name);
            a.latest_asset = Some(asset);
            a.settings.insert("chosenFileShape".into(), file_name_shape(name).into());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Asset;

    fn backend() -> (Backend, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("disc-opts-{}-{}", std::process::id(), rand_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        let b = Backend::new(dir.join("apps.json"));
        b.set_auto_check(false);
        (b, dir)
    }
    fn rand_suffix() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    }

    #[test]
    fn actions_change_what_they_say() {
        let (b, dir) = backend();
        let mut a = super::super::app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        a.latest_version = "2.0".into();
        a.installed_version = Some("1.0".into());
        b.update_apps(|apps| apps.push(a));
        let id = [("https://github.com/foo/bar".to_string(), Os::Windows)];
        let get = || b.snapshot().apps[0].clone();
        assert!(super::super::has_update(&get()));
        b.app_action(&id, AppAction::SkipVersion);
        assert_eq!(get().skipped_version.as_deref(), Some("2.0"));
        assert!(!super::super::has_update(&get()), "a skipped version shows no update");
        b.app_action(&id, AppAction::UnskipVersion);
        b.app_action(&id, AppAction::Disable);
        assert!(!super::super::has_update(&get()), "disabled apps show no update");
        b.app_action(&id, AppAction::Enable);
        b.app_action(&id, AppAction::MarkUpdated);
        assert_eq!(get().installed_version.as_deref(), Some("2.0"));
        b.app_action(&id, AppAction::ResetInstallStatus);
        assert_eq!(get().installed_version, None);
        b.app_action(&id, AppAction::Pin);
        assert!(get().pinned);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn accepting_a_move_retargets_the_app() {
        let (b, dir) = backend();
        let mut a = super::super::app_from_url("https://github.com/old/tool", Os::Windows).unwrap();
        a.pending_repo_rename_url = Some("https://github.com/new/tool".into());
        b.update_apps(|apps| apps.push(a));
        b.app_action(&[("https://github.com/old/tool".into(), Os::Windows)], AppAction::AcceptRename);
        let a = b.snapshot().apps[0].clone();
        assert_eq!(a.url, "https://github.com/new/tool");
        assert_eq!(a.pending_repo_rename_url, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chosen_file_is_found_again_in_later_releases() {
        let (b, dir) = backend();
        let mut a = super::super::app_from_url("https://github.com/foo/bar", Os::Windows).unwrap();
        let asset = |n: &str| Asset { name: n.into(), url: format!("https://x/{n}"), size: None, digest: None };
        a.release_assets = vec![asset("Tool-1.2-x64-setup.exe"), asset("Tool-1.2-x64-portable.zip")];
        b.update_apps(|apps| apps.push(a));
        b.choose_file("https://github.com/foo/bar", Os::Windows, "Tool-1.2-x64-portable.zip");
        let a = b.snapshot().apps[0].clone();
        assert_eq!(a.latest_asset.unwrap().name, "Tool-1.2-x64-portable.zip");
        assert_eq!(file_name_shape("Tool-1.3-x64-portable.zip"), a.settings["chosenFileShape"].as_str().unwrap());
        std::fs::remove_dir_all(dir).ok();
    }
}
