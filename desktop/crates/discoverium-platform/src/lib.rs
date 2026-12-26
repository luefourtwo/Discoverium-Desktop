//! OS integration: installed-app detection and installers.
//!
//! Replaces upstream's Android `installers/` and `MainActivity.kt`.

pub mod installed;

pub mod files;

pub mod secrets;

pub mod instance;

/// "sha, date" of the build, plus "(with local changes)" (see build.rs).
pub const BUILD: &str = env!("DISCOVERIUM_BUILD");

/// Whether Windows apps are set to dark mode (for "Follow Windows" in
/// toolkits that don't report it). Cheap: one registry read; poll it to
/// follow changes live. Dark when unknown or not on Windows.
pub fn windows_dark() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        let key = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        if let Ok(k) = key {
            if let Ok(v) = k.get_value::<u32, _>("AppsUseLightTheme") {
                return v == 0;
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}
