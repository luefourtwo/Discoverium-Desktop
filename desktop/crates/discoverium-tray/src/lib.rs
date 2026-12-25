//! A tray icon with "Open", "Check for updates" and "Quit".
//!
//! Must be created on the main thread after the UI's event loop starts. On
//! Linux, tray-icon needs a running GTK main loop, which the native
//! prototypes don't have, so the tray is Windows/macOS only for now.

pub use tray_icon::menu::MenuEvent;
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Check,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    open: MenuItem,
    check: MenuItem,
    quit: MenuItem,
}

/// A simple generated icon (teal disc) so the prototypes need no assets.
fn icon() -> Icon {
    let size = 32u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let inside = dx * dx + dy * dy <= 15.0 * 15.0;
            rgba.extend_from_slice(if inside { &[0x1f, 0xa1, 0x9a, 0xff] } else { &[0, 0, 0, 0] });
        }
    }
    Icon::from_rgba(rgba, size, size).expect("icon")
}

impl Tray {
    pub fn new(tooltip: &str) -> anyhow::Result<Tray> {
        let open = MenuItem::new("Open Discoverium", true, None);
        let check = MenuItem::new("Check for updates", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &check, &PredefinedMenuItem::separator(), &quit])?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(tooltip)
            .with_icon(icon())
            .build()?;
        Ok(Tray { _icon: icon, open, check, quit })
    }

    /// Drains pending menu clicks.
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == *self.open.id() {
                out.push(TrayAction::Open);
            } else if ev.id == *self.check.id() {
                out.push(TrayAction::Check);
            } else if ev.id == *self.quit.id() {
                out.push(TrayAction::Quit);
            }
        }
        out
    }
}

/// Creates the tray where supported; `None` elsewhere or on failure.
pub fn create(tooltip: &str) -> Option<Tray> {
    if cfg!(target_os = "linux") {
        return None;
    }
    Tray::new(tooltip).ok()
}
