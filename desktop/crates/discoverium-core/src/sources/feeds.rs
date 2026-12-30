//! Sources read from RSS feeds: SourceForge (a project's files) and
//! SourceHut (a repo's tags). Feed items become GitHub-shaped releases, so
//! the usual filters, minimum age and version options apply.

use anyhow::{anyhow, bail};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use url::Url;

use super::config::{self, Auth};
use super::github::{GhAsset, GhRelease, GitHub};
use super::{CommonSettings, ReleasePage, Source};
use crate::model::{AppNames, Release};

/// One `<item>` of a feed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeedItem {
    pub title: String,
    pub link: String,
    pub date: Option<DateTime<Utc>>,
    pub description: String,
}

fn tag_text(item: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let Some(start) = item.find(&open) else { return String::new() };
    let Some(gt) = item[start..].find('>') else { return String::new() };
    let body_start = start + gt + 1;
    if item[start..start + gt].ends_with('/') {
        return String::new();
    }
    let close = format!("</{tag}>");
    let Some(end) = item[body_start..].find(&close) else { return String::new() };
    let raw = item[body_start..body_start + end].trim();
    let raw = raw.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")).unwrap_or(raw);
    unescape(raw.trim())
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&amp;", "&")
}

/// An RSS date. The weekday is dropped first (feeds get it wrong), and
/// "UT" / "GMT" read as UTC.
fn feed_date(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    let s = s.split_once(", ").map_or(s, |(_, rest)| rest);
    let s = s.strip_suffix(" UT").or_else(|| s.strip_suffix(" GMT")).map_or_else(|| s.to_string(), |r| format!("{r} +0000"));
    DateTime::parse_from_str(&s, "%d %b %Y %H:%M:%S %z").ok().map(|d| d.with_timezone(&Utc))
}

/// Reads the items of an RSS 2.0 feed, in feed order.
pub fn parse_rss(xml: &str) -> Vec<FeedItem> {
    xml.split("<item")
        .skip(1)
        .filter_map(|chunk| {
            let item = &chunk[..chunk.find("</item>")?];
            let date = tag_text(item, "pubDate");
            Some(FeedItem {
                title: tag_text(item, "title"),
                link: tag_text(item, "link"),
                date: feed_date(&date),
                description: tag_text(item, "description"),
            })
        })
        .collect()
}

/// Pre-release words in a version or file name.
fn looks_pre(s: &str) -> bool {
    let l = s.to_lowercase();
    ["alpha", "beta", "-rc", ".rc", "rc1", "rc2", "preview", "nightly", "snapshot"].iter().any(|w| l.contains(w))
}

async fn get_feed(client: &reqwest::Client, url: &str, host: &str, source: &'static str) -> anyhow::Result<Vec<FeedItem>> {
    let res = config::api_get(client, url, host, None, Auth::Bearer, source).await?;
    res.check("Feed")?;
    let items = parse_rss(&res.body);
    if items.is_empty() {
        bail!("{source} lists nothing for this project yet");
    }
    Ok(items)
}

// ---- SourceForge ----------------------------------------------------------

pub const SOURCEFORGE: &str = "sourceforge.net";

#[derive(Debug, Clone, Default)]
pub struct SourceForge;

impl SourceForge {
    fn project(url: &Url) -> anyhow::Result<String> {
        let seg: Vec<&str> = url.path_segments().map(|s| s.filter(|s| !s.is_empty()).collect()).unwrap_or_default();
        match seg.as_slice() {
            ["projects", p, ..] | ["p", p, ..] => Ok(p.to_string()),
            _ => bail!("not a SourceForge project URL: {url}"),
        }
    }

    /// Groups the files feed into releases: a release is a folder (its
    /// path, e.g. `/1.2.3/`), newest first; files at the top level are each
    /// their own release, versioned from the file name.
    pub(crate) fn releases_from(items: Vec<FeedItem>) -> Vec<GhRelease> {
        let mut out: Vec<GhRelease> = Vec::new();
        for it in items {
            let path = it.title.trim_matches('/');
            if path.is_empty() {
                continue;
            }
            let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
            let tag = if folder.is_empty() { file.to_string() } else { folder.to_string() };
            let asset = GhAsset { name: file.to_string(), browser_download_url: it.link.clone(), size: None, digest: None };
            match out.iter_mut().find(|r| r.tag_name == tag) {
                Some(r) => {
                    r.assets.push(asset);
                    if r.published_at < it.date {
                        r.published_at = it.date;
                    }
                }
                None => out.push(GhRelease {
                    name: Some(tag.rsplit('/').next().unwrap_or(&tag).to_string()),
                    prerelease: looks_pre(&tag),
                    tag_name: tag,
                    body: None,
                    html_url: None,
                    draft: false,
                    published_at: it.date,
                    assets: vec![asset],
                }),
            }
        }
        out
    }

    async fn fetch(&self, client: &reqwest::Client, url: &Url) -> anyhow::Result<Vec<GhRelease>> {
        let p = Self::project(url)?;
        let feed = format!("https://{SOURCEFORGE}/projects/{p}/rss?path=/&limit=100");
        Ok(Self::releases_from(get_feed(client, &feed, SOURCEFORGE, "SourceForge").await?))
    }
}

#[async_trait]
impl Source for SourceForge {
    fn name(&self) -> &'static str {
        "SourceForge"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[SOURCEFORGE]
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        Ok(Url::parse(&format!("https://{SOURCEFORGE}/projects/{}", Self::project(url)?))?)
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        let p = Self::project(standard_url).unwrap_or_default();
        AppNames { author: p.clone(), name: p }
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        GitHub::pick(self.fetch(client, standard_url).await?, settings)
    }
    async fn releases(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings, page: u32) -> anyhow::Result<ReleasePage> {
        if page > 1 {
            return Ok(ReleasePage::default());
        }
        Ok(ReleasePage { releases: GitHub::list(self.fetch(client, standard_url).await?, settings), more: false })
    }
}

// ---- SourceHut ------------------------------------------------------------

pub const SOURCEHUT: &str = "git.sr.ht";

#[derive(Debug, Clone, Default)]
pub struct SourceHut;

impl SourceHut {
    fn owner_repo(url: &Url) -> anyhow::Result<(String, String)> {
        let mut seg = url.path_segments().ok_or_else(|| anyhow!("no path"))?;
        match (seg.next().filter(|s| s.starts_with('~')), seg.next().filter(|s| !s.is_empty())) {
            (Some(o), Some(r)) => Ok((o.to_string(), r.to_string())),
            _ => bail!("not a SourceHut repository URL: {url}"),
        }
    }

    /// Tags from the refs feed, newest first, as releases with no files.
    pub(crate) fn releases_from(items: Vec<FeedItem>) -> Vec<GhRelease> {
        items
            .into_iter()
            .filter(|i| !i.title.is_empty())
            .map(|i| GhRelease {
                prerelease: looks_pre(&i.title),
                name: Some(i.title.clone()),
                tag_name: i.title,
                body: Some(i.description).filter(|d| !d.is_empty()),
                html_url: Some(i.link).filter(|l| !l.is_empty()),
                draft: false,
                published_at: i.date,
                assets: Vec::new(),
            })
            .collect()
    }

    async fn fetch(&self, client: &reqwest::Client, url: &Url) -> anyhow::Result<Vec<GhRelease>> {
        let (o, r) = Self::owner_repo(url)?;
        let feed = format!("https://{SOURCEHUT}/{o}/{r}/refs/rss.xml");
        Ok(Self::releases_from(get_feed(client, &feed, SOURCEHUT, "SourceHut").await?))
    }
}

#[async_trait]
impl Source for SourceHut {
    fn name(&self) -> &'static str {
        "SourceHut"
    }
    fn hosts(&self) -> &'static [&'static str] {
        &[SOURCEHUT]
    }
    fn standardize_url(&self, url: &Url) -> anyhow::Result<Url> {
        let (o, r) = Self::owner_repo(url)?;
        Ok(Url::parse(&format!("https://{SOURCEHUT}/{o}/{r}"))?)
    }
    fn names(&self, standard_url: &Url) -> AppNames {
        let (o, r) = Self::owner_repo(standard_url).unwrap_or_default();
        AppNames { author: o.trim_start_matches('~').to_string(), name: r }
    }
    async fn latest_release(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings) -> anyhow::Result<Release> {
        GitHub::pick(self.fetch(client, standard_url).await?, settings)
    }
    async fn releases(&self, client: &reqwest::Client, standard_url: &Url, settings: &CommonSettings, page: u32) -> anyhow::Result<ReleasePage> {
        if page > 1 {
            return Ok(ReleasePage::default());
        }
        Ok(ReleasePage { releases: GitHub::list(self.fetch(client, standard_url).await?, settings), more: false })
    }
    async fn revision(&self, client: &reqwest::Client, standard_url: &Url, watch: &super::Watch) -> anyhow::Result<super::Revision> {
        match watch {
            super::Watch::Tag => {
                let r = self.fetch(client, standard_url).await?;
                r.first().map(|t| super::Revision::tag(&t.tag_name)).ok_or_else(|| anyhow::Error::new(super::NoTagsYet))
            }
            _ => bail!("SourceHut items can watch releases and tags"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hand-written in the shape of SourceForge's files feed.
    const SF: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0"><channel><title>Files</title>
<item><title><![CDATA[/2.1.0/tool-2.1.0-setup.exe]]></title><link>https://sourceforge.net/projects/tool/files/2.1.0/tool-2.1.0-setup.exe/download</link><pubDate>Sun, 20 Dec 2026 10:00:00 UT</pubDate></item>
<item><title><![CDATA[/2.1.0/tool-2.1.0.tar.gz]]></title><link>https://sourceforge.net/projects/tool/files/2.1.0/tool-2.1.0.tar.gz/download</link><pubDate>Sun, 20 Dec 2026 09:00:00 UT</pubDate></item>
<item><title><![CDATA[/2.1.0-beta1/tool-2.1.0-beta1-setup.exe]]></title><link>https://sourceforge.net/projects/tool/files/x/download</link><pubDate>Tue, 01 Dec 2026 10:00:00 UT</pubDate></item>
<item><title><![CDATA[/README.md]]></title><link>https://sourceforge.net/projects/tool/files/README.md/download</link><pubDate>Mon, 01 Jan 2024 10:00:00 UT</pubDate></item>
</channel></rss>"#;

    // Hand-written in the shape of a SourceHut refs feed.
    const HUT: &str = "<rss><channel><item><title>v1.4.0</title><link>https://git.sr.ht/~me/proj/refs/v1.4.0</link><description>Release &amp; notes</description><pubDate>Thu, 24 Dec 2026 12:00:00 +0000</pubDate></item><item><title>v1.4.0-rc1</title><link>https://git.sr.ht/~me/proj/refs/v1.4.0-rc1</link><pubDate>Thu, 10 Dec 2026 12:00:00 +0000</pubDate></item></channel></rss>";

    #[test]
    fn reads_rss() {
        let items = parse_rss(HUT);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].description, "Release & notes");
        assert_eq!(items[0].date.unwrap().to_rfc3339(), "2026-12-24T12:00:00+00:00");
        assert_eq!(parse_rss(SF)[0].title, "/2.1.0/tool-2.1.0-setup.exe");
    }

    #[test]
    fn sourceforge_groups_files_by_folder() {
        let r = SourceForge::releases_from(parse_rss(SF));
        assert_eq!(r.iter().map(|r| r.tag_name.as_str()).collect::<Vec<_>>(), ["2.1.0", "2.1.0-beta1", "README.md"]);
        assert_eq!(r[0].assets.len(), 2);
        assert!(r[1].prerelease && !r[0].prerelease);
        let latest = GitHub::pick(r, &CommonSettings { fallback_to_older_releases: true, ..Default::default() }).unwrap();
        assert_eq!(latest.version, "2.1.0");
        assert_eq!(latest.assets.len(), 2);
        let u = Url::parse("https://sourceforge.net/projects/tool/files/latest/download").unwrap();
        assert_eq!(SourceForge.standardize_url(&u).unwrap().as_str(), "https://sourceforge.net/projects/tool");
    }

    #[test]
    fn sourcehut_tags_as_releases() {
        let r = SourceHut::releases_from(parse_rss(HUT));
        assert!(r[1].prerelease);
        let latest = GitHub::pick(r, &CommonSettings::default()).unwrap();
        assert_eq!(latest.version, "v1.4.0");
        let u = Url::parse("https://git.sr.ht/~me/proj/tree/main").unwrap();
        assert_eq!(SourceHut.standardize_url(&u).unwrap().as_str(), "https://git.sr.ht/~me/proj");
        assert_eq!(SourceHut.names(&SourceHut.standardize_url(&u).unwrap()).author, "me");
        assert!(SourceHut.standardize_url(&Url::parse("https://git.sr.ht/me/proj").unwrap()).is_err());
    }
}
