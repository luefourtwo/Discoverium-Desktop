//! Detecting apps that are already installed (upstream: Android
//! PackageManager). On Windows this reads the registry's Uninstall keys.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub quiet_uninstall_command: Option<String>,
    /// Registry key name (Windows) or package id.
    pub key: String,
}

/// Lists installed apps on this machine.
pub fn list() -> anyhow::Result<Vec<InstalledApp>> {
    imp::list()
}

#[cfg(windows)]
mod imp {
    use super::InstalledApp;
    use winreg::enums::*;
    use winreg::RegKey;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_WOW: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    pub fn list() -> anyhow::Result<Vec<InstalledApp>> {
        let mut out = Vec::new();
        let roots = [
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL_WOW),
            (HKEY_CURRENT_USER, UNINSTALL),
        ];
        for (hive, path) in roots {
            let Ok(key) = RegKey::predef(hive).open_subkey(path) else { continue };
            for name in key.enum_keys().flatten() {
                let Ok(sub) = key.open_subkey(&name) else { continue };
                let get = |v: &str| sub.get_value::<String, _>(v).ok().filter(|s| !s.is_empty());
                let Some(display) = get("DisplayName") else { continue };
                // Skip updates/components that hide themselves from Apps & Features.
                if sub.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                    || get("ParentKeyName").is_some()
                {
                    continue;
                }
                out.push(InstalledApp {
                    name: display,
                    version: get("DisplayVersion"),
                    publisher: get("Publisher"),
                    install_location: get("InstallLocation"),
                    uninstall_command: get("UninstallString"),
                    quiet_uninstall_command: get("QuietUninstallString"),
                    key: name,
                });
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out.dedup_by(|a, b| a.name == b.name && a.version == b.version);
        Ok(out)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::InstalledApp;

    // TODO(macOS): scan /Applications/*.app Info.plist (CFBundleShortVersionString).
    // TODO(Linux): dpkg-query / rpm -qa / flatpak list / ~/Applications AppImages.
    pub fn list() -> anyhow::Result<Vec<InstalledApp>> {
        Ok(Vec::new())
    }
}

/// Finds the installed program that best matches an app name: exact
/// (case-insensitive) first, then the shortest display name that starts with
/// it ("KeePassXC" matches "KeePassXC 2.7.9").
pub fn find<'a>(installed: &'a [InstalledApp], app_name: &str) -> Option<&'a InstalledApp> {
    let n = app_name.to_lowercase();
    installed
        .iter()
        .find(|i| i.name.to_lowercase() == n)
        .or_else(|| {
            installed
                .iter()
                .filter(|i| i.name.to_lowercase().starts_with(&n))
                .min_by_key(|i| i.name.len())
        })
}

/// Fills in installed versions for desktop apps that don't have one yet,
/// from what's installed on this machine. Returns how many were filled.
pub fn apply_detected(apps: &mut [discoverium_core::model::App], installed: &[InstalledApp]) -> usize {
    let current = discoverium_core::target::Os::current();
    let mut n = 0;
    for app in apps.iter_mut().filter(|a| a.platform == current && a.installed_version.is_none()) {
        if let Some(v) = find(installed, &app.name).and_then(|i| i.version.clone()) {
            app.installed_version = Some(v);
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ia(name: &str, v: &str) -> InstalledApp {
        InstalledApp {
            name: name.into(),
            version: Some(v.into()),
            publisher: None,
            install_location: None,
            uninstall_command: None,
            quiet_uninstall_command: None,
            key: name.into(),
        }
    }

    #[test]
    fn finds_by_name() {
        let list = vec![ia("KeePassXC 2.7.9", "2.7.9"), ia("Neovim", "0.10.2"), ia("KeePassXC Browser", "1")];
        assert_eq!(find(&list, "keepassxc").unwrap().version.as_deref(), Some("2.7.9"));
        assert_eq!(find(&list, "Neovim").unwrap().name, "Neovim");
        assert!(find(&list, "OBS Studio").is_none());
    }
}
