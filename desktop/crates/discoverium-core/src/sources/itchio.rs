//! itch.io (port of upstream `itchio.dart`). No API key: the game page is
//! read like a browser would, with its CSRF token and cookies. When the
//! download buttons sit behind "Name your price", the page's own
//! `download_url` call gives the download page. Each file's real link is
//! only made when it is downloaded, since itch.io's links expire.

use anyhow::{anyhow, bail};
use async_trait::async_trait;
use chrono::NaiveDateTime;
use url::Url;

use super::{web, CommonSettings, Source};
use crate::model::{AppNames, Asset, Release};

pub const ITCH: &str = "itch.io";

#[derive(Debug, Clone, Default)]
pub struct ItchIo;

/// One upload on a game page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Upload {
    pub name: String,
    pub id: String,
    /// "Windows", "macOS", "Linux", "Android" from the platform icons.
    pub platforms: Vec<&'static str>,
}

/// The CSRF token, from the form input or the page's JSON.
pub(crate) fn find_csrf(body: &str) -> Option<String> {
    for p in [r#"name="csrf_token" value="([^"]+)""#, r#"csrf_token":"([^"]+)""#] {
        if let Some(c) = regex::Regex::new(p).unwrap().captures(body) {
            return Some(c[1].to_string());
        }
    }
    None
}

/// The uploads in `div.upload` blocks that have a download button.
pub(crate) fn uploads(body: &str) -> Vec<Upload> {
    let all = web::tags(body);
    let starts: Vec<usize> = all.iter().enumerate().filter(|(_, t)| !t.closing && t.name == "div" && t.has_class("upload")).map(|(i, _)| i).collect();
    let mut out = Vec::new();
    for (n, &i) in starts.iter().enumerate() {
        let stop = starts.get(n + 1).copied().unwrap_or(all.len());
        let block = &all[i..stop];
        let name = block.iter().find(|t| t.name == "strong" && t.has_class("name")).and_then(|t| t.attr("title")).unwrap_or("App title").to_string();
        let Some(id) = block.iter().find(|t| t.name == "a" && t.has_class("download_btn")).and_then(|t| t.attr("data-upload_id")) else { continue };
        let mut platforms = Vec::new();
        for (class, p) in [("icon-windows8", "Windows"), ("icon-apple", "macOS"), ("icon-tux", "Linux"), ("icon-android", "Android")] {
            if block.iter().any(|t| t.name == "span" && t.has_class(class)) {
                platforms.push(p);
            }
        }
        out.push(Upload { name, id: id.to_string(), platforms });
    }
    out
}

/// The highest "v1.2" / "Version 1.2" in the game's info box.
pub(crate) fn page_version(body: &str) -> Option<String> {
    let all = web::tags(body);
    let i = all.iter().position(|t| !t.closing && t.name == "div" && t.has_class("page_widget"))?;
    let area = web::inner_html(body, &all, i);
    let mut found: Vec<String> = Vec::new();
    for p in [r"[vV](\d+\.\d+(?:\.\d+)*)", r"Version (\d+\.\d+(?:\.\d+)*)"] {
        for c in regex::Regex::new(p).unwrap().captures_iter(area) {
            found.push(c[1].to_string());
        }
    }
    let parts = |v: &str| v.split('.').map(|s| s.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    found.into_iter().max_by(|a, b| {
        let (x, y) = (parts(a), parts(b));
        let n = x.len().max(y.len());
        (0..n).map(|i| x.get(i).unwrap_or(&0).cmp(y.get(i).unwrap_or(&0))).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// The latest `<abbr title="24 December 2026 @ 12:00 UTC">` date as YYYYMMDD.
pub(crate) fn date_version(body: &str) -> Option<String> {
    web::tags(body)
        .iter()
        .filter(|t| t.name == "abbr" && !t.closing)
        .filter_map(|t| NaiveDateTime::parse_from_str(t.attr("title")?.trim(), "%d %B %Y @ %H:%M UTC").ok())
        .max()
        .map(|d| d.format("%Y%m%d").to_string())
}

/// "GAME by AUTHOR" in the page title.
fn title(body: &str) -> String {
    let all = web::tags(body);
    all.iter()
        .position(|t| t.name == "title" && !t.closing)
        .map(|i| web::text_of(web::inner_html(body, &all, i)))
        .map(|t| t.split(" by ").next().unwrap_or("").trim().to_string())
        .unwrap_or_default()
}

/// `Set-Cookie` headers as one `Cookie` header.
fn cookies(res: &reqwest::Response) -> Option<String> {
    let c: Vec<String> = res
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next().map(|s| s.trim().to_string()))
        .filter(|s| s.contains('='))
        .collect();
    (!c.is_empty()).then(|| c.join("; "))
}

fn form(csrf: &str) -> String {
    format!("csrf_token={}", url::form_urlencoded::byte_serialize(csrf.as_bytes()).collect::<String>())
}

/// The name a file shows, with its platform in front when the name doesn't
/// say it, so the right file is picked for each system.
pub(crate) fn asset_name(name: &str, platforms: &[&str]) -> String {
    let lower = name.to_lowercase();
    let says = ["win", "mac", "osx", "linux", "android", "apk", "exe", "msi", "dmg", "appimage", "deb", "rpm"].iter().any(|w| lower.contains(w));
    match platforms {
        [p] if !says => format!("{p} · {name}"),
        _ => name.to_string(),
    }
}

impl ItchIo {
    fn base(url: &Url) -> anyhow::Result<String> {
        let host = url.host_str().unwrap_or("").to_ascii_lowercase();
        let sub = host.strip_suffix(".itch.io").filter(|s| !s.is_empty() && !s.contains('.')).ok_or_else(|| anyhow!("not an itch.io game page: {url}"))?;
        let game = url.path_segments().and_then(|mut s| s.next()).filter(|s| !s.is_empty()).ok_or_else(|| anyhow!("not an itch.io game page: {url}"))?;
        Ok(format!("https://{sub}.itch.io/{game}"))
    }

    async fn get(client: &reqwest::Client, url: &str, cookie: Option<&str>) -> anyhow::Result<(String, Option<String>)> {
        let mut req = client.get(url).timeout(std::time::Duration::from_secs(30));
        if let Some(c) = cookie {
            req = req.header("Cookie", c);
        }
        let res = req.send().await?;
        if !res.status().is_success() {
            bail!("itch.io returned HTTP {}", res.status().as_u16());
        }
        let c = cookies(&res);
        Ok((res.text().await.unwrap_or_default(), c))
    }

    async fn post_json(client: &reqwest::Client, url: &str, csrf: &str, cookie: Option<&str>, referer: Option<&str>) -> anyhow::Result<serde_json::Value> {
        let mut req = client
            .post(url)
            .timeout(std::time::Duration::from_secs(30))
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form(csrf));
        if let Some(c) = cookie {
            req = req.header("Cookie", c);
        }
        if let Some(r) = referer {
            req = req.header("Referer", r);
        }
        let res = req.send().await?;
        if !res.status().is_success() {
            bail!("itch.io returned HTTP {}", res.status().as_u16());
        }
        Ok(res.json().await?)
    }

    /// A fresh token and cookies from the game page.
    async fn session(client: &reqwest::Client, base: &str) -> anyhow::Result<(String, Option<String>)> {
        let (body, cookie) = Self::get(client, base, None).await?;
        Ok((find_csrf(&body).ok_or_else(|| anyhow!("itch.io sent no download token"))?, cookie))
    }

    /// The short-lived link for upload `id`.
    async fn file_url(client: &reqwest::Client, base: &str, id: &str) -> anyhow::Result<String> {
        let (csrf, cookie) = Self::session(client, base).await?;
        let v = Self::post_json(client, &format!("{base}/file/{id}?as_props=1&source=game_download"), &csrf, cookie.as_deref(), Some(&format!("{base}/download/{id}"))).await?;
        v.get("url").and_then(|u| u.as_str()).map(String::from).ok_or_else(|| anyhow!("itch.io gave no link for this file"))
    }

    /// The real file name, from the link's Content-Disposition.
    async fn real_name(client: &reqwest::Client, base: &str, id: &str) -> Option<String> {
        let url = Self::file_url(client, base, id).await.ok()?;
        let res = client.get(&url).header("Referer", format!("{base}?download")).timeout(std::time::Duration::from_secs(30)).send().await.ok()?;
        let cd = res.headers().get("content-disposition")?.to_str().ok()?.to_string();
        drop(res);
        let c = regex::Regex::new(r#"filename="?([^";]+)"?"#).unwrap().captures(&cd)?;
        Some(c[1].to_string())
    }
}

#[async_trait]
impl Source for ItchIo {
    fn name(&self) -> &'static str {
        "itch.io"
    }
    fn id(&self) -> &'static str {
        "ItchIO"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[ITCH]
    }
    fn matches_host(&self, host: &str) -> bool {
        host == ITCH || host.ends_with(".itch.io")
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        Ok(Url::parse(&Self::base(url)?)?)
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        AppNames {
            author: standard_url.host_str().unwrap_or("").split('.').next().unwrap_or("").to_string(),
            name: standard_url.path_segments().and_then(|mut s| s.next()).unwrap_or("").to_string(),
        }
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, _settings: &CommonSettings) -> anyhow::Result<Release> {
        let base = Self::base(standard_url)?;
        let (body, cookie) = Self::get(client, &base, None).await?;
        let mut version = page_version(&body);
        let mut dated = date_version(&body);
        let mut list = uploads(&body);
        if list.is_empty() {
            // "Name your price": ask for the download page, as the button does.
            if let Some(csrf) = find_csrf(&body) {
                if let Ok(v) = Self::post_json(client, &format!("{base}/download_url"), &csrf, cookie.as_deref(), None).await {
                    if let Some(u) = v.get("url").and_then(|u| u.as_str()) {
                        if let Ok((page, _)) = Self::get(client, u, cookie.as_deref()).await {
                            version = version.or_else(|| page_version(&page));
                            dated = dated.or_else(|| date_version(&page));
                            list = uploads(&page);
                        }
                    }
                }
            }
        }
        if list.is_empty() {
            bail!("itch.io shows no downloadable files for this game");
        }
        let mut assets = Vec::new();
        for u in &list {
            let name = Self::real_name(client, &base, &u.id).await.unwrap_or_else(|| u.name.clone());
            assets.push(Asset { name: asset_name(&name, &u.platforms), url: format!("{base}/download/{}", u.id), size: None, digest: None });
        }
        Ok(Release {
            version: version.or(dated).unwrap_or_else(|| "latest".into()),
            title: Some(title(&body)).filter(|t| !t.is_empty()),
            assets,
            date: None,
            changelog: None,
            url: Some(base),
            prerelease: false,
            newer_filtered_out: 0,
        })
    }
    /// Files are `<game>/download/<upload id>`; the real link is made now.
    async fn download_url(&self, client: &reqwest::Client, standard_url: &Url, asset_url: &str) -> anyhow::Result<String> {
        let base = Self::base(standard_url)?;
        match asset_url.strip_prefix(&format!("{base}/download/")) {
            Some(id) if !id.is_empty() => Self::file_url(client, &base, id).await,
            _ => Ok(asset_url.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hand-written in the shape of an itch.io game page.
    const PAGE: &str = r#"<html><head><title>Star Tool by Some Dev</title>
      <meta name="csrf_token" value="tok/en+1=" /></head><body>
      <div class="page_widget"><div class="info">
        <span class="on_follow"><span class="full_label">Follow Some Dev</span></span>
        <table><tr><td>Updated</td><td><abbr title="24 December 2026 @ 12:00 UTC">3 days ago</abbr></td></tr>
        <tr><td>Published</td><td><abbr title="01 March 2025 @ 09:30 UTC">Mar 01, 2025</abbr></td></tr>
        <tr><td>Notes</td><td>Now v1.10.2 (was v1.9)</td></tr></table></div>
        <div class="upload"><div class="info_column"><div class="upload_name"><strong title="star-tool.zip" class="name">star-tool.zip</strong></div>
          <span class="download_platforms"><span title="Download for Windows" class="icon icon-windows8"></span></span></div>
          <a class="button download_btn" data-upload_id="9001" href="javascript:void(0)">Download</a></div>
        <div class="upload"><div class="upload_name"><strong title="star-tool-linux.tar.gz" class="name">star-tool-linux.tar.gz</strong></div>
          <span class="download_platforms"><span class="icon icon-tux"></span></span>
          <a class="button download_btn" data-upload_id="9002">Download</a></div>
        <div class="upload"><div class="upload_name"><strong title="soundtrack" class="name">soundtrack</strong></div></div>
      </div></body></html>"#;

    #[test]
    fn reads_a_game_page() {
        assert_eq!(find_csrf(PAGE).as_deref(), Some("tok/en+1="));
        assert_eq!(find_csrf(r#"{"csrf_token":"abc"}"#).as_deref(), Some("abc"));
        assert_eq!(form("tok/en+1="), "csrf_token=tok%2Fen%2B1%3D");
        let u = uploads(PAGE);
        assert_eq!(u, [
            Upload { name: "star-tool.zip".into(), id: "9001".into(), platforms: vec!["Windows"] },
            Upload { name: "star-tool-linux.tar.gz".into(), id: "9002".into(), platforms: vec!["Linux"] },
        ], "uploads without a download button are left out");
        assert_eq!(asset_name(&u[0].name, &u[0].platforms), "Windows · star-tool.zip");
        assert_eq!(asset_name(&u[1].name, &u[1].platforms), "star-tool-linux.tar.gz");
        assert_eq!(crate::target::classify_asset(&asset_name(&u[0].name, &u[0].platforms)).unwrap().os, Some(crate::target::Os::Windows));
        assert_eq!(page_version(PAGE).as_deref(), Some("1.10.2"));
        assert_eq!(date_version(PAGE).as_deref(), Some("20261224"));
        assert_eq!(title(PAGE), "Star Tool");
        let url = Url::parse("https://somedev.itch.io/star-tool/devlog/1").unwrap();
        let std = ItchIo.standardize_url(&url).unwrap();
        assert_eq!(std.as_str(), "https://somedev.itch.io/star-tool");
        assert!(ItchIo.matches_host("somedev.itch.io"));
        assert!(ItchIo.standardize_url(&Url::parse("https://itch.io/games").unwrap()).is_err());
    }
}
