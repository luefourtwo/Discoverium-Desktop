//! OS integration: installed-app detection and installers.
//!
//! Replaces upstream's Android `installers/` and `MainActivity.kt`.

pub mod installed;

pub mod files;

pub mod secrets;

pub mod instance;
pub mod schedule;
pub mod notify;

/// "sha, date" of the build, plus "(with local changes)" (see build.rs).
pub const BUILD: &str = env!("DISCOVERIUM_BUILD");

/// Windows' Settings › Personalization › Colors › "Transparency effects".
/// On when unknown; always off outside Windows (no glass there yet).
pub fn windows_transparency() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        let key = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        if let Ok(k) = key {
            if let Ok(v) = k.get_value::<u32, _>("EnableTransparency") {
                return v != 0;
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Puts Windows' own see-through material behind a window: Mica on
/// Windows 11 (nothing on Windows 10). Only what the window
/// leaves transparent shows it. Returns what was applied: "mica" or
/// "none". `hwnd` is the window's HWND.
pub fn apply_glass(hwnd: isize, dark: bool) -> &'static str {
    apply_backdrop(hwnd, dark, "glass")
}

/// The style's backdrop: "glass" and "mica" are Mica (Windows 11 only)
/// so Windows 10 keeps a solid window. Returns what was applied.
pub fn apply_backdrop(hwnd: isize, dark: bool, kind: &str) -> &'static str {
    #[cfg(windows)]
    {
        let Some(h) = glass::Hwnd::new(hwnd) else { return "none" };
        if kind == "none" {
            return "none";
        }
        if window_vibrancy::apply_mica(&h, Some(dark)).is_ok() {
            return "mica";
        }
        // No blur fallback: on Windows 10 the blur also fills the invisible
        // resize borders, so it shows past the window's edge. Without Mica
        // the window stays solid.
        let _ = kind;
        "none"
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, dark, kind);
        "none"
    }
}

/// Removes what [`apply_glass`] put behind the window.
pub fn clear_glass(hwnd: isize) {
    #[cfg(windows)]
    if let Some(h) = glass::Hwnd::new(hwnd) {
        let _ = window_vibrancy::clear_mica(&h);
        let _ = window_vibrancy::clear_blur(&h);
    }
    #[cfg(not(windows))]
    let _ = hwnd;
}

#[cfg(windows)]
mod glass {
    use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
    use std::num::NonZeroIsize;

    pub struct Hwnd(Win32WindowHandle);

    impl Hwnd {
        pub fn new(hwnd: isize) -> Option<Hwnd> {
            NonZeroIsize::new(hwnd).map(|h| Hwnd(Win32WindowHandle::new(h)))
        }
    }

    impl HasWindowHandle for Hwnd {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            // Safety: the caller passes a live window of this process.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(self.0)) })
        }
    }
}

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
