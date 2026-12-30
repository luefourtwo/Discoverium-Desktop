//! The Search catalog: Discoverium's curated `apps.yml`, extended with a
//! `platforms` field, merged with public desktop catalogs (winget, Scoop).
//!
//! Curated entries come first; public-catalog entries fill in the rest.

use serde::{Deserialize, Serialize};

use crate::target::Os;

/// Where a catalog entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogOrigin {
    Curated,
    Winget,
    Scoop,
}

/// One searchable app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub name: String,
    pub description: String,
    pub id: Option<String>,
    pub author: Option<String>,
    pub icon: Option<String>,
    pub releases_url: Option<String>,
    pub categories: Vec<String>,
    pub platforms: Vec<Os>,
    pub verified: bool,
    pub commercial: bool,
    pub release_title_filter: Option<String>,
    pub origin: CatalogOrigin,
    /// winget package ID (WinUtil entries).
    #[serde(default)]
    pub winget: Option<String>,
    /// Project homepage, when it is not the repo.
    #[serde(default)]
    pub homepage: Option<String>,
}

impl CatalogEntry {
    pub fn supports(&self, os: Os) -> bool {
        self.platforms.contains(&os)
    }

    pub fn matches_search(&self, query: &str) -> bool {
        let q = query.to_lowercase();
        self.name.to_lowercase().contains(&q)
            || self.description.to_lowercase().contains(&q)
            || self.author.as_deref().is_some_and(|a| a.to_lowercase().contains(&q))
            || self.categories.iter().any(|c| c.to_lowercase().contains(&q))
    }
}

#[derive(Debug, Deserialize)]
struct RawReleases {
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawRelease {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawFilters {
    release: Option<RawRelease>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s],
            OneOrMany::Many(v) => v,
        }
    }
}

/// A curated `apps.yml` entry. Field quirks match upstream: `author` or
/// `authors`, `category` or `categories`.
#[derive(Debug, Deserialize)]
struct RawEntry {
    name: Option<String>,
    #[serde(default)]
    description: String,
    id: Option<String>,
    #[serde(alias = "authors")]
    author: Option<String>,
    icon: Option<String>,
    #[serde(alias = "categories")]
    category: Option<OneOrMany>,
    #[serde(default)]
    verified: bool,
    #[serde(default)]
    commercial: bool,
    releases: Option<RawReleases>,
    filters: Option<RawFilters>,
    /// New field for desktop. Missing means the entry predates it, which in
    /// upstream's repo means Android.
    platforms: Option<OneOrMany>,
}

fn parse_os(s: &str) -> Option<Os> {
    match s.trim().to_ascii_lowercase().as_str() {
        "windows" | "win" => Some(Os::Windows),
        "macos" | "mac" | "osx" => Some(Os::Macos),
        "linux" => Some(Os::Linux),
        "android" => Some(Os::Android),
        _ => None,
    }
}

/// Parses a curated `apps.yml`. Malformed entries are skipped.
pub fn parse_curated(yaml: &str) -> anyhow::Result<Vec<CatalogEntry>> {
    let values: Vec<serde_yaml::Value> = serde_yaml::from_str(yaml)?;
    Ok(values
        .into_iter()
        .filter_map(|v| serde_yaml::from_value::<RawEntry>(v).ok())
        .map(|r| {
            let platforms = r
                .platforms
                .map(|p| p.into_vec().iter().filter_map(|s| parse_os(s)).collect())
                .unwrap_or_else(|| vec![Os::Android]);
            CatalogEntry {
                name: r.name.or_else(|| r.id.clone()).unwrap_or_else(|| "?".into()),
                description: r.description,
                id: r.id,
                author: r.author,
                icon: r.icon,
                releases_url: r.releases.and_then(|x| x.url),
                categories: r.category.map(OneOrMany::into_vec).unwrap_or_default(),
                platforms,
                verified: r.verified,
                commercial: r.commercial,
                release_title_filter: r.filters.and_then(|f| f.release).and_then(|r| r.title),
                origin: CatalogOrigin::Curated,
                winget: None,
                homepage: None,
            }
        })
        .collect())
}

/// Merges catalogs: earlier lists win when two entries point at the same
/// releases URL or share a name (case-insensitive).
pub fn merge(lists: Vec<Vec<CatalogEntry>>) -> Vec<CatalogEntry> {
    let mut seen_urls = std::collections::HashSet::new();
    let mut seen_names = std::collections::HashSet::new();
    let mut out = Vec::new();
    for entry in lists.into_iter().flatten() {
        let url = entry.releases_url.as_ref().map(|u| u.trim_end_matches('/').to_lowercase());
        let name = entry.name.to_lowercase();
        if url.as_ref().is_some_and(|u| seen_urls.contains(u)) || seen_names.contains(&name) {
            continue;
        }
        if let Some(u) = url {
            seen_urls.insert(u);
        }
        seen_names.insert(name);
        out.push(entry);
    }
    out
}

/// Entries for the selected platform matching `query` (empty = all).
pub fn search<'a>(entries: &'a [CatalogEntry], os: Os, query: &str) -> Vec<&'a CatalogEntry> {
    entries
        .iter()
        .filter(|e| e.supports(os) && (query.is_empty() || e.matches_search(query)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
- name: Aegis
  authors: Alexander Bakker
  category: security
  description: 2FA app
  id: com.beemdevelopment.aegis
  verified: true
  releases:
    url: https://github.com/beemdevelopment/Aegis/releases
- name: KeePassXC
  author: KeePassXC Team
  categories: [security, tools]
  description: Password manager
  platforms: [windows, macos, linux]
  releases:
    url: https://github.com/keepassxreboot/keepassxc/releases
  filters:
    release:
      title: '^Release'
- just a string
"#;

    #[test]
    fn parses_and_searches() {
        let entries = parse_curated(SAMPLE).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].platforms, vec![Os::Android]);
        assert_eq!(entries[1].categories, vec!["security", "tools"]);
        assert_eq!(entries[1].release_title_filter.as_deref(), Some("^Release"));
        assert_eq!(search(&entries, Os::Windows, "").len(), 1);
        assert_eq!(search(&entries, Os::Android, "2fa").len(), 1);
        assert_eq!(search(&entries, Os::Linux, "password")[0].name, "KeePassXC");
    }

    #[test]
    fn merge_prefers_first() {
        let curated = parse_curated(SAMPLE).unwrap();
        let mut other = curated[1].clone();
        other.origin = CatalogOrigin::Winget;
        other.description = "dup".into();
        let merged = merge(vec![curated, vec![other]]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1].origin, CatalogOrigin::Curated);
    }
}

/// WinUtil's `config/applications.json` (MIT, CT Tech Group LLC): an object
/// of entries keyed like `WPFInstall7zip`.
#[derive(Debug, Deserialize)]
struct WinUtilEntry {
    content: Option<String>,
    #[serde(default)]
    description: String,
    category: Option<String>,
    link: Option<String>,
    winget: Option<String>,
    #[serde(default)]
    foss: bool,
}

/// The tag WinUtil's free and open-source entries get.
pub const FOSS_TAG: &str = "foss";

/// Parses WinUtil's app list into Windows catalog entries. Only entries whose
/// link is a GitHub, GitLab or Codeberg project can be tracked, so only those
/// are kept; the category (and "foss") become tags. Malformed entries are
/// skipped.
pub fn parse_winutil(json: &str) -> anyhow::Result<Vec<CatalogEntry>> {
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json)?;
    let mut out: Vec<CatalogEntry> = map
        .into_values()
        .filter_map(|v| serde_json::from_value::<WinUtilEntry>(v).ok())
        .filter_map(|w| {
            let name = w.content.filter(|n| !n.trim().is_empty())?;
            let link = w.link.unwrap_or_default();
            let repo = crate::installed::repo_root(&link)?;
            let mut categories: Vec<String> = w.category.into_iter().filter(|c| !c.trim().is_empty()).collect();
            if w.foss {
                categories.push(FOSS_TAG.into());
            }
            Some(CatalogEntry {
                name: name.trim().to_string(),
                description: w.description,
                id: None,
                author: None,
                icon: None,
                releases_url: Some(repo),
                categories,
                platforms: vec![Os::Windows],
                verified: false,
                commercial: false,
                release_title_filter: None,
                origin: CatalogOrigin::Winget,
                winget: w.winget.map(|w| w.trim().to_string()).filter(|w| !w.is_empty() && w != "na"),
                homepage: None,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

#[cfg(test)]
mod winutil_tests {
    use super::*;

    // Hand-written in WinUtil's format (not a copy of its data).
    const SAMPLE: &str = r#"{
      "WPFInstallzed": { "category": "Development", "choco": "na", "content": "Zed Editor", "description": "An editor.", "link": "https://github.com/zed-industries/zed", "winget": "ZedIndustries.Zed", "foss": true },
      "WPFInstallshop": { "category": "Multimedia Tools", "content": "Shop Tool", "description": "Closed.", "link": "https://example.com/shop", "winget": "Example.Shop", "foss": false },
      "WPFInstallaa": { "category": "Utilities", "content": "Aa Tool", "description": "", "link": "https://codeberg.org/aa/aa-tool", "winget": "na" },
      "broken": 7
    }"#;

    #[test]
    fn keeps_trackable_entries_with_tags() {
        let e = parse_winutil(SAMPLE).unwrap();
        assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Aa Tool", "Zed Editor"]);
        assert_eq!(e[1].releases_url.as_deref(), Some("https://github.com/zed-industries/zed"));
        assert_eq!(e[1].categories, ["Development", FOSS_TAG]);
        assert_eq!(e[1].winget.as_deref(), Some("ZedIndustries.Zed"));
        assert_eq!(e[0].winget, None, "\"na\" means none");
        assert!(e.iter().all(|e| e.platforms == [Os::Windows] && e.origin == CatalogOrigin::Winget));
    }

    #[test]
    fn shipped_copy_parses() {
        let e = parse_winutil(crate::service::WINUTIL_CATALOG).unwrap();
        assert!(e.len() >= 10, "the real list, not a placeholder");
        assert!(e.iter().all(|e| e.releases_url.is_some() && !e.categories.is_empty()));
    }
}
