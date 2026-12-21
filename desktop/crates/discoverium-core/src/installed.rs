//! Programs already installed on this machine, how they are matched to
//! tracked apps, and how an official repo is suggested for them.
//!
//! The OS-specific listing lives in `discoverium-platform`; everything here is
//! pure so it can be tested anywhere.

use serde::{Deserialize, Serialize};

use crate::catalog::CatalogEntry;
use crate::model::App;
use crate::target::Os;

/// Setting key under which a tracked app remembers which installed program
/// it is linked to (the registry key name on Windows).
pub const LINK_KEY: &str = "installedKey";

/// One installed program, as the OS reports it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InstalledProgram {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub quiet_uninstall_command: Option<String>,
    /// Links the installer recorded (Windows: URLInfoAbout, HelpLink,
    /// URLUpdateInfo). Often the project's GitHub page.
    pub links: Vec<String>,
    /// Stable id: registry key name (Windows) or package id.
    pub key: String,
}

/// Lower-cased letters and digits only: "OBS Studio (64-bit)" → "obsstudio64bit".
pub fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Display name without a trailing version or bitness, keeping its case:
/// "KeePassXC 2.7.9" → "KeePassXC".
pub fn display_base(display: &str) -> String {
    let mut s = display.to_string();
    if let Some(i) = s.find(" (") {
        s.truncate(i);
    }
    let is_version = |w: &str| {
        let w = w.strip_prefix(['v', 'V']).unwrap_or(w);
        w.starts_with(|c: char| c.is_ascii_digit())
    };
    let mut words: Vec<&str> = Vec::new();
    for (i, w) in s.split_whitespace().enumerate() {
        if i > 0 && is_version(w) {
            break;
        }
        words.push(w);
    }
    words.join(" ")
}

/// Display name without a trailing version or bitness, e.g.
/// "KeePassXC 2.7.9" → "keepassxc", "Neovim (x64)" → "neovim".
pub fn base_name(display: &str) -> String {
    squash(&display_base(display))
}

fn repo_name(app_url: &str) -> Option<String> {
    let mut seg = app_url.trim_end_matches('/').rsplit('/');
    let repo = seg.next()?;
    Some(squash(repo))
}

/// How sure a match between a tracked app and an installed program is.
fn match_score(app: &App, p: &InstalledProgram) -> Option<u8> {
    let url = app.url.trim_end_matches('/').to_lowercase();
    if p.links.iter().any(|l| l.to_lowercase().trim_end_matches('/').starts_with(&url)) {
        return Some(100);
    }
    let pn = base_name(&p.name);
    if pn.is_empty() {
        return None;
    }
    let an = squash(&app.name);
    if pn == an {
        return Some(90);
    }
    if repo_name(&app.url).is_some_and(|r| r == pn) {
        return Some(80);
    }
    if !an.is_empty() && (pn.starts_with(&an) || an.starts_with(&pn)) && pn.len().min(an.len()) >= 4 {
        return Some(60);
    }
    None
}

/// Links tracked apps for `os` to installed programs and refreshes their
/// installed versions. Apps already linked keep their link; the version is
/// re-read every time so updates made outside Discoverium show up.
/// Returns how many apps got a version.
pub fn reconcile(apps: &mut [App], installed: &[InstalledProgram], os: Os) -> usize {
    let mut n = 0;
    for app in apps.iter_mut().filter(|a| a.platform == os) {
        let linked = app
            .setting_str(LINK_KEY)
            .and_then(|k| installed.iter().find(|p| p.key == k));
        let program = linked.or_else(|| {
            installed
                .iter()
                .filter_map(|p| match_score(app, p).map(|s| (s, p)))
                .max_by_key(|(s, p)| (*s, std::cmp::Reverse(p.name.len())))
                .map(|(_, p)| p)
        });
        if let Some(p) = program {
            app.settings.insert(LINK_KEY.into(), p.key.clone().into());
            if let Some(v) = &p.version {
                app.installed_version = Some(v.clone());
                n += 1;
            }
        }
    }
    n
}

/// Where a suggested repo came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionOrigin {
    /// A link the installer recorded points at a code host.
    Installer,
    /// The Search catalog has an entry with the same name.
    Catalog,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoSuggestion {
    pub url: String,
    pub origin: SuggestionOrigin,
    /// Catalog name, when the suggestion came from the catalog.
    pub name: Option<String>,
}

const CODE_HOSTS: &[&str] = &["github.com", "gitlab.com", "codeberg.org", "sourceforge.net"];

/// `https://github.com/owner/repo` from any deeper link on a code host.
fn repo_root(link: &str) -> Option<String> {
    let u = url::Url::parse(link.trim()).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").to_lowercase();
    if !CODE_HOSTS.contains(&host.as_str()) {
        return None;
    }
    let mut seg = u.path_segments()?.filter(|s| !s.is_empty());
    let (a, b) = (seg.next()?, seg.next()?);
    if host == "sourceforge.net" {
        return (a == "projects").then(|| format!("https://sourceforge.net/projects/{b}"));
    }
    Some(format!("https://{host}/{a}/{}", b.trim_end_matches(".git")))
}

/// Suggests the official repo for an installed program: installer links
/// first, then a catalog entry with the same name.
pub fn suggest_repo(p: &InstalledProgram, catalog: &[CatalogEntry], os: Os) -> Option<RepoSuggestion> {
    if let Some(url) = p.links.iter().find_map(|l| repo_root(l)) {
        return Some(RepoSuggestion { url, origin: SuggestionOrigin::Installer, name: None });
    }
    let pn = base_name(&p.name);
    catalog
        .iter()
        .filter(|e| e.supports(os))
        .find(|e| squash(&e.name) == pn)
        .and_then(|e| {
            Some(RepoSuggestion {
                url: e.releases_url.clone()?,
                origin: SuggestionOrigin::Catalog,
                name: Some(e.name.clone()),
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::app_from_url;

    fn prog(name: &str, v: &str, key: &str, links: &[&str]) -> InstalledProgram {
        InstalledProgram {
            name: name.into(),
            version: Some(v.into()),
            key: key.into(),
            links: links.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn base_names() {
        assert_eq!(base_name("KeePassXC 2.7.9"), "keepassxc");
        assert_eq!(base_name("Neovim (x64)"), "neovim");
        assert_eq!(base_name("OBS Studio"), "obsstudio");
        assert_eq!(base_name("VSCodium (User)"), "vscodium");
        assert_eq!(base_name("7-Zip 24.08 (x64)"), "7zip");
        assert_eq!(base_name("PowerToys v0.96.1"), "powertoys");
    }

    #[test]
    fn reconciles_and_refreshes() {
        let mut apps = vec![
            app_from_url("https://github.com/keepassxreboot/keepassxc", Os::Windows).unwrap(),
            app_from_url("https://github.com/neovim/neovim", Os::Windows).unwrap(),
            app_from_url("https://github.com/obsproject/obs-studio", Os::Windows).unwrap(),
        ];
        apps[2].name = "OBS Studio".into();
        let installed = vec![
            prog("KeePassXC", "2.7.9", "{A}", &[]),
            prog("Neovim (x64)", "0.10.0", "{B}", &[]),
            prog("OBS Studio", "31.0", "OBS", &["https://github.com/obsproject/obs-studio/issues"]),
            prog("KeePassXC-Browser helper", "1.0", "{C}", &[]),
        ];
        assert_eq!(reconcile(&mut apps, &installed, Os::Windows), 3);
        assert_eq!(apps[0].installed_version.as_deref(), Some("2.7.9"));
        assert_eq!(apps[0].setting_str(LINK_KEY), Some("{A}"));
        assert_eq!(apps[1].installed_version.as_deref(), Some("0.10.0"));
        // Updated outside Discoverium: the linked version is re-read.
        let installed = vec![prog("KeePassXC", "2.8.0", "{A}", &[])];
        reconcile(&mut apps, &installed, Os::Windows);
        assert_eq!(apps[0].installed_version.as_deref(), Some("2.8.0"));
    }

    #[test]
    fn suggests_repos() {
        let catalog = crate::service::builtin_catalog();
        let p = prog("Foo", "1", "k", &["https://github.com/foo/bar/releases"]);
        let s = suggest_repo(&p, &catalog, Os::Windows).unwrap();
        assert_eq!((s.url.as_str(), s.origin), ("https://github.com/foo/bar", SuggestionOrigin::Installer));
        let p = prog("Syncthing 1.27", "1", "k", &["https://syncthing.net"]);
        let s = suggest_repo(&p, &catalog, Os::Windows).unwrap();
        assert_eq!(s.origin, SuggestionOrigin::Catalog);
        assert_eq!(s.url, "https://github.com/syncthing/syncthing/releases");
        assert!(suggest_repo(&prog("Some Driver", "1", "k", &[]), &catalog, Os::Windows).is_none());
    }
}
