//! A tray icon with "Open", "Check for updates" and "Quit", shown only while
//! the "Keep running in the tray when the window is closed" setting is on.
//!
//! Must be created on the main thread after the UI's event loop starts. On
//! Linux, tray-icon needs a running GTK main loop, which the native
//! prototypes don't have, so the tray is Windows/macOS only for now.

use std::sync::{Arc, Mutex, Once};

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Check,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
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

type Wake = Arc<dyn Fn() + Send + Sync>;

/// Shared by the tray-icon handlers, which can be installed only once per
/// process (the tray may be removed and added again as the setting changes).
static QUEUE: Mutex<Vec<TrayAction>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Wake>> = Mutex::new(None);
static IDS: Mutex<Option<(MenuId, MenuId, MenuId)>> = Mutex::new(None);
static HANDLERS: Once = Once::new();

fn push(action: TrayAction) {
    QUEUE.lock().unwrap().push(action);
    let wake = WAKE.lock().unwrap().clone();
    if let Some(wake) = wake {
        wake();
    }
}

fn install_handlers() {
    HANDLERS.call_once(|| {
        MenuEvent::set_event_handler(Some(Arc::new(|ev: MenuEvent| {
            let action = match &*IDS.lock().unwrap() {
                Some((open, _, _)) if ev.id == *open => TrayAction::Open,
                Some((_, check, _)) if ev.id == *check => TrayAction::Check,
                Some((_, _, quit)) if ev.id == *quit => TrayAction::Quit,
                _ => return,
            };
            push(action);
        })));
        // A left click on the icon opens the window; right click shows the menu.
        TrayIconEvent::set_event_handler(Some(|ev: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                push(TrayAction::Open);
            }
        }));
    });
}

impl Tray {
    /// `wake` is called (from the UI thread) after each click, so a UI that
    /// sleeps while idle or hidden knows to call [`Tray::poll`].
    pub fn new(tooltip: &str, wake: impl Fn() + Send + Sync + 'static) -> anyhow::Result<Tray> {
        let open = MenuItem::new("Open Discoverium", true, None);
        let check = MenuItem::new("Check for updates", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &check, &PredefinedMenuItem::separator(), &quit])?;
        install_handlers();
        *IDS.lock().unwrap() = Some((open.id().clone(), check.id().clone(), quit.id().clone()));
        *WAKE.lock().unwrap() = Some(Arc::new(wake));
        QUEUE.lock().unwrap().clear();
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(tooltip)
            .with_icon(icon())
            .build()?;
        Ok(Tray { _icon: icon })
    }

    /// Drains pending clicks.
    pub fn poll(&self) -> Vec<TrayAction> {
        std::mem::take(&mut *QUEUE.lock().unwrap())
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        *WAKE.lock().unwrap() = None;
        *IDS.lock().unwrap() = None;
        QUEUE.lock().unwrap().clear();
    }
}

/// Creates the tray where supported; `None` elsewhere or on failure.
pub fn create(tooltip: &str, wake: impl Fn() + Send + Sync + 'static) -> Option<Tray> {
    if cfg!(target_os = "linux") {
        return None;
    }
    Tray::new(tooltip, wake).ok()
}

/// Drains pending clicks without a [`Tray`] at hand (for a `wake` callback
/// that runs elsewhere on the UI thread).
pub fn pending() -> Vec<TrayAction> {
    std::mem::take(&mut *QUEUE.lock().unwrap())
}
