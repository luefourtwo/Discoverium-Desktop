//! Layout tests without a screen: `--render-shots <dir> <name>` draws the
//! window with Slint's software renderer into memory, saves the Apps page
//! and the current Settings page as BMP files, and exits. Nothing is shown
//! and the mouse and keyboard are never touched.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError};

pub const W: u32 = 1280;
pub const H: u32 = 800;

/// The window size: DISCOVERIUM_SHOT_SIZE=WxH, else W x H.
fn size() -> PhysicalSize {
    std::env::var("DISCOVERIUM_SHOT_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some(PhysicalSize::new(w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or(PhysicalSize::new(W, H))
}

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> std::time::Duration {
        self.start.elapsed()
    }
}

/// The folder and file prefix when asked for, after installing the
/// headless platform (before any window exists).
pub fn wanted() -> Option<(PathBuf, String, Rc<MinimalSoftwareWindow>)> {
    let mut args = std::env::args().skip_while(|a| a != "--render-shots").skip(1);
    let dir = PathBuf::from(args.next()?);
    let name = args.next().unwrap_or_else(|| "slint".into());
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(size());
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), start: Instant::now() })).ok()?;
    let _ = std::fs::create_dir_all(&dir);
    Some((dir, name, window))
}

fn settle(ms: u64) {
    let end = Instant::now() + std::time::Duration::from_millis(ms);
    while Instant::now() < end {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

fn save(window: &MinimalSoftwareWindow, path: &PathBuf) {
    settle(600);
    let (w, h) = (size().width, size().height);
    window.request_redraw();
    let mut buf = vec![Rgb565Pixel::default(); (w * h) as usize];
    window.draw_if_needed(|r| {
        r.render(&mut buf, w as usize);
    });
    // 24-bit BMP, bottom-up rows.
    let row = (w * 3 + 3) & !3;
    let size = 54 + row * h;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(b"BM");
    for v in [size, 0, 54, 40, w, h] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    for v in [0u32, row * h, 2835, 2835, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..h).rev() {
        for x in 0..w {
            let p = buf[(y * w + x) as usize];
            let (r, g, b) = (((p.0 >> 11) & 31) as u8, ((p.0 >> 5) & 63) as u8, (p.0 & 31) as u8);
            out.extend_from_slice(&[(b << 3) | (b >> 2), (g << 2) | (g >> 4), (r << 3) | (r >> 2)]);
        }
        out.resize(out.len() + (row - w * 3) as usize, 0);
    }
    let _ = std::fs::write(path, out);
}

/// Shows the window headless, saves Apps (page 0) and Settings (page 3).
pub fn run(ui: &crate::MainWindow, dir: PathBuf, name: String, window: Rc<MinimalSoftwareWindow>) {
    let _ = ui.show();
    window.set_size(size());
    ui.set_page(0);
    save(&window, &dir.join(format!("{name}-apps.bmp")));
    // The first app's details beside the list.
    ui.invoke_select(0);
    save(&window, &dir.join(format!("{name}-detail.bmp")));
    ui.invoke_close_detail();
    ui.set_page(1);
    save(&window, &dir.join(format!("{name}-search.bmp")));
    ui.set_page(2);
    save(&window, &dir.join(format!("{name}-installed.bmp")));
    ui.set_page(3);
    save(&window, &dir.join(format!("{name}-updates.bmp")));
    std::process::exit(0);
}
