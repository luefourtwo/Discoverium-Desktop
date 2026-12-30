//! App icons: which image to show for an app, and a small in-memory cache of
//! decoded icons for the native front ends (Tauri's web view loads the URL
//! itself).
//!
//! An app shows the catalog's `icon:` when it has one, else the avatar of the
//! repo's owner on GitHub, GitLab or Codeberg (usually the project's logo).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Size icons are decoded to, in pixels (square).
pub const ICON_SIZE: u32 = 64;

/// A decoded icon: `ICON_SIZE`² straight RGBA pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

/// The icon URL to use: `explicit` (the catalog's) if set, else the owner
/// avatar of the repo at `repo_url`.
pub fn icon_url(explicit: Option<&str>, repo_url: &str) -> Option<String> {
    if let Some(e) = explicit.map(str::trim).filter(|e| e.starts_with("http")) {
        return Some(e.to_string());
    }
    let u = url::Url::parse(repo_url).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").to_lowercase();
    let owner = u.path_segments()?.find(|s| !s.is_empty())?.to_string();
    match host.as_str() {
        "github.com" => Some(format!("https://github.com/{owner}.png?size={ICON_SIZE}")),
        "codeberg.org" => Some(format!("https://codeberg.org/{owner}.png")),
        "gitlab.com" => Some(format!("https://gitlab.com/{owner}.png?width={ICON_SIZE}")),
        _ => None,
    }
}

/// Decodes PNG/JPEG/WebP/GIF/ICO bytes and scales them to fit
/// `ICON_SIZE`², centered on a transparent square.
pub fn decode(bytes: &[u8]) -> anyhow::Result<Icon> {
    let img = image::load_from_memory(bytes)?;
    let small = img.thumbnail(ICON_SIZE, ICON_SIZE).to_rgba8();
    let mut out = image::RgbaImage::new(ICON_SIZE, ICON_SIZE);
    let x = (ICON_SIZE - small.width()) / 2;
    let y = (ICON_SIZE - small.height()) / 2;
    image::imageops::overlay(&mut out, &small, x.into(), y.into());
    Ok(Icon { width: ICON_SIZE, height: ICON_SIZE, rgba: Arc::new(out.into_raw()) })
}

#[derive(Debug, Clone)]
enum Slot {
    Loading,
    Ready(Icon),
    Failed,
}

/// Icons by URL. [`IconCache::get`] starts a download the first time a URL
/// is asked for and returns `None` until it's decoded; `on_ready` runs when
/// one arrives so the UI can redraw.
#[derive(Clone)]
pub struct IconCache {
    slots: Arc<Mutex<HashMap<String, Slot>>>,
    /// Downloads in flight (at most [`MAX_PARALLEL`]); the rest queue up.
    queue: Arc<Mutex<(usize, Vec<String>)>>,
}

const MAX_PARALLEL: usize = 6;

impl Default for IconCache {
    fn default() -> Self {
        IconCache { slots: Arc::default(), queue: Arc::default() }
    }
}

impl IconCache {
    pub fn get(
        &self,
        url: &str,
        rt: &tokio::runtime::Runtime,
        client: &reqwest::Client,
        on_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> Option<Icon> {
        {
            let mut slots = self.slots.lock().unwrap();
            match slots.get(url) {
                Some(Slot::Ready(i)) => return Some(i.clone()),
                Some(_) => return None,
                None => {
                    slots.insert(url.to_string(), Slot::Loading);
                }
            }
        }
        self.queue.lock().unwrap().1.push(url.to_string());
        self.pump(rt.handle().clone(), client.clone(), on_ready);
        None
    }

    /// Starts queued downloads while there's room.
    fn pump(&self, rt: tokio::runtime::Handle, client: reqwest::Client, on_ready: Arc<dyn Fn() + Send + Sync>) {
        loop {
            let url = {
                let mut q = self.queue.lock().unwrap();
                if q.0 >= MAX_PARALLEL || q.1.is_empty() {
                    return;
                }
                q.0 += 1;
                q.1.remove(0)
            };
            let me = self.clone();
            let (rt2, client2, ready2) = (rt.clone(), client.clone(), on_ready.clone());
            rt.spawn(async move {
                let slot = match fetch(&client2, &url).await.and_then(|b| decode(&b)) {
                    Ok(icon) => Slot::Ready(icon),
                    Err(_) => Slot::Failed,
                };
                me.slots.lock().unwrap().insert(url, slot);
                me.queue.lock().unwrap().0 -= 1;
                ready2();
                me.pump(rt2, client2, ready2);
            });
        }
    }
}

async fn fetch(client: &reqwest::Client, url: &str) -> anyhow::Result<Vec<u8>> {
    const MAX: usize = 2 << 20;
    let res = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?;
    let bytes = res.bytes().await?;
    anyhow::ensure!(bytes.len() <= MAX, "icon too large");
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_icon_urls() {
        assert_eq!(
            icon_url(None, "https://github.com/obsproject/obs-studio").as_deref(),
            Some("https://github.com/obsproject.png?size=64")
        );
        assert_eq!(icon_url(Some("https://x/y.png"), "https://github.com/a/b").as_deref(), Some("https://x/y.png"));
        assert_eq!(icon_url(Some(""), "https://codeberg.org/a/b").as_deref(), Some("https://codeberg.org/a.png"));
        assert_eq!(icon_url(None, "https://example.com/a/b"), None);
    }

    #[test]
    fn decodes_and_letterboxes() {
        let mut png = Vec::new();
        let img = image::RgbaImage::from_pixel(100, 50, image::Rgba([255, 0, 0, 255]));
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let icon = decode(&png).unwrap();
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (64, 64, 64 * 64 * 4));
        // Top row is transparent padding, the middle is red.
        assert_eq!(icon.rgba[3], 0);
        let mid = ((32 * 64 + 32) * 4) as usize;
        assert_eq!(&icon.rgba[mid..mid + 4], &[255, 0, 0, 255]);
        assert!(decode(b"not an image").is_err());
    }
}
