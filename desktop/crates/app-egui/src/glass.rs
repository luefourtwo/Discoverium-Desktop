//! Native backdrop, gated on the renderer's surface alpha support.

use discoverium_core::view::Look;
use eframe::egui;

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[derive(Clone, Copy, PartialEq)]
#[cfg(windows)]
struct Request {
    hwnd: isize,
    dark: bool,
    kind: &'static str,
}

pub struct Glass {
    #[cfg(windows)]
    supports_alpha: bool,
    #[cfg(windows)]
    requested: Option<Request>,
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
            let style = _look.style;
            let requested = if self.supports_alpha && (style.backdrop == "mica"
                || (style.backdrop == "glass" && style.chrome_alpha < 1.0))
            {
                _frame.window_handle().ok().and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => Some(Request {
                        hwnd: handle.hwnd.get(), dark: _look.palette.dark, kind: style.backdrop,
                    }),
                    _ => None,
                })
            } else {
                None
            };
            if self.requested != requested {
                if let Some(previous) = self.requested {
                    discoverium_platform::clear_glass(previous.hwnd);
                }
                self.active = requested.is_some_and(|request| {
                    if self.requested.is_none_or(|old| old.hwnd != request.hwnd) {
                        discoverium_platform::clear_glass(request.hwnd);
                    }
                    discoverium_platform::apply_backdrop(request.hwnd, request.dark, request.kind) != "none"
                });
                self.requested = requested;
            }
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
