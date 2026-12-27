//! Native window backdrop, gated on the renderer's surface alpha support.

use discoverium_core::view::Look;
use eframe::egui;

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub struct Glass {
    #[cfg(windows)]
    supports_alpha: bool,
    #[cfg(windows)]
    requested: Option<(isize, bool)>,
    #[cfg(windows)]
    transparent: Option<bool>,
    active: bool,
}

impl Glass {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            #[cfg(windows)]
            supports_alpha: surface_supports_alpha(_cc),
            #[cfg(windows)]
            requested: None,
            #[cfg(windows)]
            transparent: None,
            active: false,
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn sync(&mut self, _ctx: &egui::Context, _frame: &eframe::Frame, _look: &Look) {
        #[cfg(windows)]
        {
            let requested = if self.supports_alpha && _look.style.backdrop == "glass" {
                _frame.window_handle().ok().and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => Some((handle.hwnd.get(), _look.palette.dark)),
                    _ => None,
                })
            } else {
                None
            };
            if let Some((hwnd, dark)) = requested {
                if self.requested != requested {
                    if self.requested.is_some() {
                        discoverium_platform::clear_glass(hwnd);
                    }
                    self.active = discoverium_platform::apply_glass(hwnd, dark) != "none";
                }
            } else if let Some((hwnd, _)) = self.requested {
                discoverium_platform::clear_glass(hwnd);
                self.active = false;
            }
            self.requested = requested;
            if self.transparent != Some(self.active) {
                _ctx.send_viewport_cmd(egui::ViewportCommand::Transparent(self.active));
                self.transparent = Some(self.active);
            }
        }
    }
}

#[cfg(windows)]
fn surface_supports_alpha(cc: &eframe::CreationContext<'_>) -> bool {
    use eframe::wgpu::{CompositeAlphaMode, SurfaceTargetUnsafe};

    let Some(render) = &cc.wgpu_render_state else { return false };
    // Like egui-wgpu's normal HWND surface. This temporary surface borrows
    // the live window for capability discovery only and is never configured.
    // SAFETY: both handles remain valid until the surface is dropped here.
    let surface = unsafe {
        SurfaceTargetUnsafe::from_window(cc).ok()
            .and_then(|target| render.instance.create_surface_unsafe(target).ok())
    };
    surface.is_some_and(|surface| {
        surface.get_capabilities(&render.adapter).alpha_modes.iter().any(|mode| {
            matches!(mode, CompositeAlphaMode::PreMultiplied | CompositeAlphaMode::PostMultiplied)
        })
    })
}
