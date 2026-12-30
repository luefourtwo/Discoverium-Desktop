//! Listing installed programs (upstream: Android PackageManager). On Windows
//! this reads the registry's Uninstall keys. Matching and repo suggestions
//! live in `discoverium_core::installed`.

pub use discoverium_core::installed::InstalledProgram;

/// Lists installed programs on this machine.
pub fn list() -> anyhow::Result<Vec<InstalledProgram>> {
    imp::list()
}

/// A provider for `Backend::set_installed_provider`.
pub fn provider() -> std::sync::Arc<dyn Fn() -> Vec<InstalledProgram> + Send + Sync> {
    std::sync::Arc::new(|| list().unwrap_or_default())
}

#[cfg(windows)]
mod imp {
    use super::InstalledProgram;
    use winreg::enums::*;
    use winreg::RegKey;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_WOW: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    pub fn list() -> anyhow::Result<Vec<InstalledProgram>> {
        let mut out = Vec::new();
        // The same key name can be in more than one root (a 64-bit entry and
        // a leftover 32-bit one); the first keeps it, later ones get the root.
        let mut seen = std::collections::HashSet::new();
        let roots = [
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL_WOW),
            (HKEY_CURRENT_USER, UNINSTALL),
        ];
        for (n, (hive, path)) in roots.into_iter().enumerate() {
            let Ok(key) = RegKey::predef(hive).open_subkey(path) else { continue };
            for name in key.enum_keys().flatten() {
                let Ok(sub) = key.open_subkey(&name) else { continue };
                let get = |v: &str| sub.get_value::<String, _>(v).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                let Some(display) = get("DisplayName") else { continue };
                // Skip updates/components that hide themselves from Apps & Features.
                if sub.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                    || get("ParentKeyName").is_some()
                    || get("ReleaseType").is_some_and(|t| t.contains("Update") || t == "Hotfix")
                {
                    continue;
                }
                let links = ["URLInfoAbout", "HelpLink", "URLUpdateInfo"]
                    .iter()
                    .filter_map(|v| get(v))
                    .filter(|l| l.starts_with("http"))
                    .collect();
                out.push(InstalledProgram {
                    name: display,
                    version: get("DisplayVersion"),
                    publisher: get("Publisher"),
                    install_location: get("InstallLocation"),
                    uninstall_command: get("UninstallString"),
                    quiet_uninstall_command: get("QuietUninstallString"),
                    links,
                    key: super::unique_key(&mut seen, ["hklm", "wow6432", "hkcu"][n], name),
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
    use super::InstalledProgram;

    // TODO(macOS): scan /Applications/*.app Info.plist (CFBundleShortVersionString).
    // TODO(Linux): dpkg-query / rpm -qa / flatpak list / ~/Applications AppImages.
    // Set DISCOVERIUM_FAKE_INSTALLED to a JSON file of programs to test the UI.
    pub fn list() -> anyhow::Result<Vec<InstalledProgram>> {
        match std::env::var("DISCOVERIUM_FAKE_INSTALLED") {
            Ok(p) => Ok(serde_json::from_str(&std::fs::read_to_string(p)?)?),
            Err(_) => Ok(Vec::new()),
        }
    }
}

/// A program's key: its registry key name, unless an earlier root already
/// had that name (a 64-bit entry plus a leftover 32-bit one share it), then
/// `root\name`. Front ends key rows by it, so it must be unique.
#[cfg_attr(not(windows), allow(dead_code))]
fn unique_key(seen: &mut std::collections::HashSet<String>, root: &str, name: String) -> String {
    if seen.insert(name.clone()) {
        name
    } else {
        let key = format!("{root}\\{name}");
        seen.insert(key.clone());
        key
    }
}

#[cfg(test)]
mod key_tests {
    #[test]
    fn same_key_in_two_roots_stays_unique() {
        let mut seen = std::collections::HashSet::new();
        assert_eq!(super::unique_key(&mut seen, "hklm", "MKVToolNix".into()), "MKVToolNix");
        assert_eq!(super::unique_key(&mut seen, "wow6432", "MKVToolNix".into()), r"wow6432\MKVToolNix");
        assert_eq!(super::unique_key(&mut seen, "hkcu", "MKVToolNix".into()), r"hkcu\MKVToolNix");
        assert_eq!(super::unique_key(&mut seen, "hkcu", "7-Zip".into()), "7-Zip");
    }
}
