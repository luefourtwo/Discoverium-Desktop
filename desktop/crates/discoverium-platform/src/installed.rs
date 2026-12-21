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
