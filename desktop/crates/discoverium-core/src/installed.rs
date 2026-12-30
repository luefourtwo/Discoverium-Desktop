//! Programs already installed on this machine, how they are matched to
//! tracked apps, and how repos are suggested for them.
//!
//! The OS-specific listing lives in `discoverium-platform`; everything here is
//! pure (apart from the on-demand [`find_repos`]) so it can be tested anywhere.
//!
//! Two kinds of match:
//! - **Automatic**: by name (or an installer link pointing at the app's repo).
//!   Never saved; re-evaluated on every scan, so a wrong guess fixes itself.
//! - **Picked**: the user chose a repo for a program ("Track official repo",
//!   "Add another repo"). Saved on the tracked app under [`LINK_KEY`]. Several
//!   tracked apps can be linked to the same program.

use std::sync::OnceLock;
use std::time::Duration;

use anyhow::Context;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::catalog::CatalogEntry;
use crate::model::App;
use crate::target::Os;

/// Setting key under which a tracked app remembers the installed program the
/// user linked it to (the registry key name on Windows).
pub const LINK_KEY: &str = "installedKey";
/// Marks [`LINK_KEY`] as picked by the user. Links without it were saved
/// automatically by an earlier build and are dropped on the next scan.
pub const LINK_PICKED: &str = "installedKeyPicked";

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
    /// URLUpdateInfo). Often the project's homepage or GitHub page.
    pub links: Vec<String>,
    /// Stable id: registry key name (Windows) or package id.
    pub key: String,
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid regex"))
}

/// Lower-cased letters and digits only: "OBS Studio (64-bit)" → "obsstudio64bit".
pub fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Display name without versions, bitness or bracketed editions, keeping its
/// case: "PowerToys (Preview) x64" → "PowerToys", "7-Zip 24.08 (x64)" → "7-Zip",
/// "KeePassXC 2.7.9" → "KeePassXC".
pub fn display_base(display: &str) -> String {
    static PARENS: OnceLock<Regex> = OnceLock::new();
    static NOISE: OnceLock<Regex> = OnceLock::new();
    static SPACES: OnceLock<Regex> = OnceLock::new();
    let s = re(&PARENS, r"\([^)]*\)|\[[^\]]*\]").replace_all(display, " ");
    let s = re(
        &NOISE,
        r"(?i)\b(v?\d+(\.\d+)+[a-z0-9.+-]*|x64|x86|x86_64|amd64|arm64|aarch64|win64|win32|64-bit|32-bit|64bit|32bit)\b",
    )
    .replace_all(&s, " ");
    let s = re(&SPACES, r"\s+").replace_all(&s, " ");
    let s = s.trim().trim_matches(|c: char| c == '-' || c == '–' || c.is_whitespace());
    if s.is_empty() {
        display.trim().to_string()
    } else {
        s.to_string()
    }
}

/// [`display_base`], squashed: "OBS Studio" and "obs-studio" both become
/// "obsstudio".
pub fn base_name(display: &str) -> String {
    squash(&display_base(display))
}

fn repo_name(app_url: &str) -> Option<String> {
    let repo = app_url.trim_end_matches('/').rsplit('/').next()?;
    Some(squash(repo))
}

/// How well a program name matches a wanted name (0 = no match). Short names
/// only match exactly, so "obs" doesn't grab "OBS Studio" and "git" doesn't
/// grab "GitHub Desktop".
fn name_score(program: &str, wanted: &str) -> u8 {
    let (p, w) = (base_name(program), squash(&display_base(wanted)));
    if p.is_empty() || w.is_empty() {
        return 0;
    }
    let extra = p.len().abs_diff(w.len()).min(30) as u8;
    if p == w {
        90
    } else if w.len() >= 4 && p.starts_with(&w) {
        70 - extra
    } else if w.len() >= 5 && p.contains(&w) {
        60 - extra
    } else if p.len() >= 5 && w.contains(&p) {
        50 - extra
    } else {
        0
    }
}

/// Whether a publisher and an author look like the same party
/// ("Microsoft Corporation" / "microsoft").
fn same_party(publisher: Option<&str>, author: &str) -> bool {
    let (p, a) = (squash(publisher.unwrap_or("")), squash(author));
    p.len() >= 3 && a.len() >= 3 && (p.contains(&a) || a.contains(&p))
}

const MIN_SCORE: u8 = 50;

/// How sure an automatic match between a tracked app and an installed
/// program is, if it's a match at all.
fn match_score(app: &App, p: &InstalledProgram) -> Option<u8> {
    let url = app.url.trim_end_matches('/').to_lowercase();
    if p.links.iter().any(|l| l.to_lowercase().trim_end_matches('/').starts_with(&url)) {
        return Some(120);
    }
    let names = [Some(app.name.clone()), repo_name(&app.url)];
    let best = names.iter().flatten().map(|n| name_score(&p.name, n)).max().unwrap_or(0);
    if best < MIN_SCORE {
        return None;
    }
    Some(best + if same_party(p.publisher.as_deref(), &app.author) { 10 } else { 0 })
}

/// The program a tracked app is linked to (picked link) or matches
/// (automatic), if any.
pub fn program_for<'a>(app: &App, installed: &'a [InstalledProgram]) -> Option<&'a InstalledProgram> {
    if let Some(k) = picked_link(app) {
        return installed.iter().find(|p| p.key == k);
    }
    installed
        .iter()
        .filter_map(|p| match_score(app, p).map(|s| (s, p)))
        // Highest score, then the shorter name ("KeePassXC" over "KeePassXC Browser").
        .max_by_key(|(s, p)| (*s, std::cmp::Reverse(p.name.len())))
        .map(|(_, p)| p)
}

/// The program key the user linked this app to, if they did.
pub fn picked_link(app: &App) -> Option<&str> {
    app.setting_bool(LINK_PICKED).then(|| app.setting_str(LINK_KEY)).flatten()
}

/// Saves a user-picked link from `app` to `program` and takes its version.
pub fn pick_link(app: &mut App, program: &InstalledProgram) {
    app.settings.insert(LINK_KEY.into(), program.key.clone().into());
    app.settings.insert(LINK_PICKED.into(), true.into());
    if program.version.is_some() {
        app.installed_version = program.version.clone();
    }
}

/// Refreshes installed versions of tracked apps for `os` from what's
/// installed; the OS is the source of truth. Picked links are followed; an
/// app whose picked program was uninstalled becomes not installed. Other apps
/// are matched by name each time, and nothing about those matches is saved
/// (links saved automatically by older builds are dropped). Returns how many
/// apps changed.
pub fn reconcile(apps: &mut [App], installed: &[InstalledProgram], os: Os) -> usize {
    let mut changed = 0;
    for app in apps.iter_mut().filter(|a| a.platform == os) {
        if app.setting_str(LINK_KEY).is_some() && picked_link(app).is_none() {
            app.settings.remove(LINK_KEY);
            changed += 1;
        }
        let new = match (picked_link(app), program_for(app, installed)) {
            (_, Some(p)) => p.version.clone().or_else(|| app.installed_version.clone()),
            (Some(_), None) => None,
            // Not reported by the OS (e.g. a portable app): keep what we have.
            (None, None) => continue,
        };
        if new != app.installed_version {
            app.installed_version = new;
            changed += 1;
        }
    }
    changed
}

/// Where a suggested repo came from, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionOrigin {
    /// A link the installer recorded points at a code host.
    Installer,
    /// The Search catalog has an entry with the same name.
    Catalog,
    /// The program's homepage links to the repo ("Find repo").
    Homepage,
    /// GitHub repository search by name ("Find repo").
    Search,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoSuggestion {
    /// Repo root, e.g. `https://github.com/obsproject/obs-studio`.
    pub url: String,
    pub origin: SuggestionOrigin,
    /// Catalog name, when the suggestion came from the catalog.
    pub name: Option<String>,
    /// Strong evidence that this is the program's official repo.
    pub likely_official: bool,
    /// GitHub stars, for search results.
    pub stars: Option<u64>,
    pub description: Option<String>,
}

impl RepoSuggestion {
    pub(crate) fn new(url: String, origin: SuggestionOrigin, likely_official: bool) -> Self {
        RepoSuggestion { url, origin, name: None, likely_official, stars: None, description: None }
    }
}

const CODE_HOSTS: &[&str] = &["github.com", "gitlab.com", "codeberg.org", "sourceforge.net"];

/// First path segments that aren't repo owners.
const NOT_OWNERS: &[&str] = &[
    "about", "apps", "blog", "collections", "contact", "customer-stories", "enterprise", "events",
    "explore", "features", "help", "join", "login", "marketplace", "notifications", "orgs", "pricing",
    "readme", "search", "security", "settings", "signup", "site", "sponsors", "topics", "trending",
    "users", "users.noreply",
];

/// Repo root (`https://github.com/owner/repo`) from any deeper link on a code
/// host, or `None` if the link isn't a repo.
pub fn repo_root(link: &str) -> Option<String> {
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
    let b = b.trim_end_matches(".git");
    if NOT_OWNERS.contains(&a.to_lowercase().as_str()) || b.starts_with('.') || b.is_empty() || b == "-" {
        return None;
    }
    Some(format!("https://{host}/{a}/{b}"))
}

/// Whether a program is part of Windows, a driver or a runtime: things
/// with no releases of their own to track, which "Find repo" skips unless
/// asked to include them.
pub fn is_component(p: &InstalledProgram) -> bool {
    static NAME: OnceLock<Regex> = OnceLock::new();
    let name = re(
        &NAME,
        r"(?ix)
        redistributable | \bvc_?redist | \bruntime\b | \bdrivers?(\s*$ | \s+package | \s*[-(0-9])
        | \bsdk\b | software\s+development\s+kit | \bhotfix\b | \(kb\d{6,}\) | \bupdate\s+for\b | security\s+update
        | \bwebview2\b | visual\s+c\+\+ | \.net\s+(framework|desktop|host|core|runtime|sdk)
        | microsoft\s+(edge\s+update|update\s+health|windows\s+desktop\s+runtime|gameinput)
        | windows\s+(app\s+certification|subsystem|driver|software\s+development|pc\s+health|setup\s+remediations)
        | \bdirectx\b | \bphysx\b | \bchipset\b | \bfirmware\b | management\s+engine
        | \bvulkan\s+runtime | openal | \bbonjour\b",
    );
    static VENDOR: OnceLock<Regex> = OnceLock::new();
    // Hardware makers' Windows software has no public releases to track.
    let vendor = re(&VENDOR, r"(?i)^(intel|realtek|nvidia|advanced micro devices|amd|synaptics|elan|conexant|qualcomm|broadcom|dolby)\b");
    name.is_match(&p.name) || p.publisher.as_deref().is_some_and(|x| vendor.is_match(x.trim()))
}

/// Suggestions that need no network: installer links first, then catalog
/// entries with the same name. Best first.
pub fn local_suggestions(p: &InstalledProgram, catalog: &[CatalogEntry], os: Os) -> Vec<RepoSuggestion> {
    let mut out: Vec<RepoSuggestion> = Vec::new();
    for url in p.links.iter().filter_map(|l| repo_root(l)) {
        push(&mut out, RepoSuggestion::new(url, SuggestionOrigin::Installer, true));
    }
    let pn = base_name(&p.name);
    for e in catalog.iter().filter(|e| e.supports(os) && squash(&e.name) == pn) {
        if let Some(url) = e.releases_url.as_deref().and_then(repo_root) {
            let mut s = RepoSuggestion::new(url, SuggestionOrigin::Catalog, true);
            s.name = Some(e.name.clone());
            s.description = Some(e.description.clone()).filter(|d| !d.is_empty());
            push(&mut out, s);
        }
    }
    out
}

/// The best suggestion that needs no network.
pub fn suggest_repo(p: &InstalledProgram, catalog: &[CatalogEntry], os: Os) -> Option<RepoSuggestion> {
    local_suggestions(p, catalog, os).into_iter().next()
}

/// Adds `s` unless the same repo is already listed (then merges the evidence).
fn push(out: &mut Vec<RepoSuggestion>, s: RepoSuggestion) {
    match out.iter_mut().find(|o| o.url.eq_ignore_ascii_case(&s.url)) {
        Some(o) => {
            o.likely_official |= s.likely_official;
            o.stars = o.stars.or(s.stars);
            o.description = o.description.take().or(s.description);
            o.name = o.name.take().or(s.name);
        }
        None => out.push(s),
    }
}

/// Repos linked from a web page, most-linked first.
pub fn repos_in_page(html: &str) -> Vec<(String, usize)> {
    static LINK: OnceLock<Regex> = OnceLock::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    let r = re(
        &LINK,
        r"(?i)https?://(?:www\.)?(?:github\.com|gitlab\.com|codeberg\.org)/[a-z0-9][a-z0-9_.-]{0,38}/[a-z0-9._-]{1,100}",
    );
    for m in r.find_iter(html) {
        let Some(root) = repo_root(m.as_str().trim_end_matches(['.', '-', '_'])) else { continue };
        match counts.iter_mut().find(|c| c.0.eq_ignore_ascii_case(&root)) {
            Some(c) => c.1 += 1,
            None => counts.push((root, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    counts
}

async fn fetch_page(client: &reqwest::Client, url: &str) -> anyhow::Result<String> {
    const MAX: usize = 3 << 20;
    let mut res = client
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()?;
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[derive(Deserialize)]
struct SearchResult {
    items: Vec<SearchRepo>,
}

#[derive(Deserialize)]
struct SearchOwner {
    login: String,
}

#[derive(Deserialize)]
struct SearchRepo {
    name: String,
    html_url: String,
    owner: SearchOwner,
    description: Option<String>,
    stargazers_count: Option<u64>,
    homepage: Option<String>,
    #[serde(default)]
    fork: bool,
    #[serde(default)]
    archived: bool,
}

fn host_of(link: &str) -> Option<String> {
    let h = url::Url::parse(link).ok()?.host_str()?.to_lowercase();
    Some(h.strip_prefix("www.").unwrap_or(&h).to_string())
}

/// The program's homepage (its first installer link that isn't a code host).
fn homepage(p: &InstalledProgram) -> Option<&str> {
    p.links
        .iter()
        .map(String::as_str)
        .find(|l| l.starts_with("http") && host_of(l).is_some_and(|h| !CODE_HOSTS.contains(&h.as_str())))
}

/// Repos linked from the program's homepage.
pub async fn scrape_homepage(client: &reqwest::Client, p: &InstalledProgram) -> anyhow::Result<Vec<RepoSuggestion>> {
    let Some(page) = homepage(p) else { return Ok(vec![]) };
    let html = fetch_page(client, page).await?;
    let found = repos_in_page(&html);
    let top = found.first().map(|f| f.1).unwrap_or(0);
    let pn = base_name(&p.name);
    Ok(found
        .into_iter()
        .take(4)
        .map(|(url, n)| {
            // The most-linked repo, or one named like the program.
            let named = repo_name(&url).is_some_and(|r| r == pn);
            RepoSuggestion::new(url, SuggestionOrigin::Homepage, n == top || named)
        })
        .collect())
}

/// GitHub said to slow down; `wait` is how long, when it said.
#[derive(Debug, thiserror::Error)]
#[error("GitHub search is rate limited; try again in a minute")]
pub struct RateLimited {
    pub wait: Option<Duration>,
}

/// GitHub repository search by the program's name. Search allows 10 requests
/// a minute without a token and 30 with one; callers space them out
/// ([`crate::sources::config::github_search_spacing`]).
pub async fn search_github(client: &reqwest::Client, p: &InstalledProgram) -> anyhow::Result<Vec<RepoSuggestion>> {
    let term = display_base(&p.name);
    if squash(&term).len() < 2 {
        return Ok(vec![]);
    }
    let mut url = url::Url::parse("https://api.github.com/search/repositories")?;
    url.query_pairs_mut()
        .append_pair("q", &format!("{term} in:name"))
        .append_pair("per_page", "6");
    let res = crate::sources::config::github_get(client, url.as_str()).await.context("GitHub search failed")?;
    if matches!(res.status, 403 | 429) && (res.status == 429 || res.remaining == Some(0) || res.body.contains("rate limit")) {
        return Err(RateLimited { wait: res.retry_after }.into());
    }
    let found: SearchResult = res.json("GitHub search")?;
    let home = homepage(p).and_then(host_of);
    let pn = base_name(&p.name);
    Ok(found
        .items
        .into_iter()
        .filter(|r| !r.fork && !r.archived)
        .filter_map(|r| {
            let url = repo_root(&r.html_url)?;
            let same_home = home.is_some() && r.homepage.as_deref().and_then(host_of) == home;
            let named = squash(&r.name) == pn;
            let official = same_home || (named && same_party(p.publisher.as_deref(), &r.owner.login));
            if !keep_search_result(&pn, &r.name, r.stargazers_count.unwrap_or(0), official) {
                return None;
            }
            let mut s = RepoSuggestion::new(url, SuggestionOrigin::Search, official);
            s.stars = r.stargazers_count;
            s.description = r.description;
            Some(s)
        })
        .collect())
}

/// Stars a search result needs unless it's likely official.
const MIN_SEARCH_STARS: u64 = 25;

/// Whether to offer a GitHub search result. Search turns up lookalike repos
/// ("Some-App-2025-Download-latest", often malware lures) and unrelated
/// projects, so a result must be named like the program (apart from a word
/// or two) and be either likely official or well starred.
fn keep_search_result(program_base: &str, repo: &str, stars: u64, official: bool) -> bool {
    let r = squash(repo);
    let named = !program_base.is_empty()
        && (r == program_base
            || (r.starts_with(program_base) && r.len() <= program_base.len() + 6)
            || (program_base.starts_with(&r) && r.len() >= 4));
    named && (official || stars >= MIN_SEARCH_STARS)
}

/// Sorts suggestions best first: likely official, then by origin, then stars.
pub fn rank(out: &mut [RepoSuggestion]) {
    out.sort_by(|a, b| {
        b.likely_official
            .cmp(&a.likely_official)
            .then(a.origin.cmp(&b.origin))
            .then(b.stars.cmp(&a.stars))
    });
}

/// Merges two suggestion lists (evidence for the same repo is combined).
pub fn merge(into: &mut Vec<RepoSuggestion>, more: Vec<RepoSuggestion>) {
    for s in more {
        push(into, s);
    }
    rank(into);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::app_from_url;

    #[test]
    fn components_are_told_apart_from_apps() {
        let with = |name: &str, publisher: Option<&str>| InstalledProgram { publisher: publisher.map(String::from), ..prog(name, "1", "k", &[]) };
        for c in [
            "Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38.33135",
            "Microsoft .NET Desktop Runtime - 8.0.1 (x64)",
            "Microsoft Edge WebView2 Runtime",
            "Windows Software Development Kit - Windows 10.0.22621.755",
            "Microsoft Update Health Tools",
            "Update for Windows 10 for x64-based Systems (KB5001716)",
            "Java(TM) SE Runtime Environment 8",
            "NVIDIA PhysX System Software 9.23.1019",
            "Realtek High Definition Audio Driver",
            "Vulkan Runtime Libraries",
        ] {
            assert!(is_component(&with(c, None)), "{c}");
        }
        assert!(is_component(&with("Intel(R) Chipset Device Software", Some("Intel Corporation"))));
        assert!(is_component(&with("NVIDIA app", Some("NVIDIA Corporation"))));
        for a in ["OBS Studio", "Windows Terminal", "PowerToys (Preview) x64", "Visual Studio Code", "MKVToolNix 89.0 (64-bit)", "Rufus", "Node.js", "7-Zip 24.08 (x64)", "Driver Booster"] {
            assert!(!is_component(&with(a, Some("Microsoft Corporation"))), "{a}");
        }
    }

    fn prog(name: &str, v: &str, key: &str, links: &[&str]) -> InstalledProgram {
        InstalledProgram {
            name: name.into(),
            version: Some(v.into()),
            key: key.into(),
            links: links.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn app(url: &str, name: &str) -> App {
        let mut a = app_from_url(url, Os::Windows).unwrap();
        a.name = name.into();
        a
    }

    #[test]
    fn base_names() {
        assert_eq!(base_name("KeePassXC 2.7.9"), "keepassxc");
        assert_eq!(base_name("Neovim (x64)"), "neovim");
        assert_eq!(base_name("OBS Studio"), "obsstudio");
        assert_eq!(base_name("obs-studio"), "obsstudio");
        assert_eq!(base_name("VSCodium (User)"), "vscodium");
        assert_eq!(base_name("7-Zip 24.08 (x64)"), "7zip");
        assert_eq!(base_name("PowerToys v0.96.1"), "powertoys");
        assert_eq!(display_base("PowerToys (Preview) x64"), "PowerToys");
        assert_eq!(display_base("Mozilla Firefox (x64 en-US)"), "Mozilla Firefox");
        assert_eq!(display_base("SoundSwitch 7.5.0.0"), "SoundSwitch");
    }

    #[test]
    fn matches_real_names() {
        let list = vec![
            prog("KeePassXC 2.7.9", "2.7.9", "a", &[]),
            prog("KeePassXC Browser", "1", "b", &[]),
            prog("OBS Studio", "32.1.0", "c", &[]),
            prog("PowerToys (Preview) x64", "0.102.3290.0", "d", &[]),
            prog("7-Zip 24.08 (x64)", "24.08", "e", &[]),
            prog("Git", "2.56.1", "f", &[]),
            prog("GitHub Desktop", "3.4", "g", &[]),
        ];
        let find = |url: &str, name: &str| program_for(&app(url, name), &list).map(|p| p.key.clone());
        assert_eq!(find("https://github.com/keepassxreboot/keepassxc", "KeePassXC").as_deref(), Some("a"));
        // An app added by URL is named after the repo.
        assert_eq!(find("https://github.com/obsproject/obs-studio", "obs-studio").as_deref(), Some("c"));
        assert_eq!(find("https://github.com/microsoft/PowerToys", "PowerToys").as_deref(), Some("d"));
        assert_eq!(find("https://github.com/ip7z/7zip", "7-Zip").as_deref(), Some("e"));
        assert_eq!(find("https://github.com/git-for-windows/git", "git").as_deref(), Some("f"));
        assert_eq!(find("https://github.com/localsend/localsend", "LocalSend"), None);
        // Short names never match by prefix.
        assert_eq!(find("https://github.com/foo/obs", "obs"), None);
    }

    #[test]
    fn automatic_matches_are_not_saved() {
        let mut apps = vec![
            app("https://github.com/keepassxreboot/keepassxc", "KeePassXC"),
            app("https://github.com/neovim/neovim", "neovim"),
            app("https://github.com/obsproject/obs-studio", "OBS Studio"),
        ];
        // A link an older build saved automatically.
        apps[1].settings.insert(LINK_KEY.into(), "{OLD}".into());
        let installed = vec![
            prog("KeePassXC", "2.7.9", "{A}", &[]),
            prog("Neovim (x64)", "0.10.0", "{B}", &[]),
            prog("OBS Studio", "31.0", "OBS", &["https://github.com/obsproject/obs-studio/issues"]),
        ];
        assert_eq!(reconcile(&mut apps, &installed, Os::Windows), 4);
        assert_eq!(apps[0].installed_version.as_deref(), Some("2.7.9"));
        assert_eq!(apps[1].installed_version.as_deref(), Some("0.10.0"));
        assert!(apps.iter().all(|a| a.setting_str(LINK_KEY).is_none()));
        // Updated outside Discoverium: re-read on the next scan.
        let installed = vec![prog("KeePassXC", "2.8.0", "{A}", &[])];
        assert_eq!(reconcile(&mut apps, &installed, Os::Windows), 1);
        assert_eq!(apps[0].installed_version.as_deref(), Some("2.8.0"));
        // Not reported any more and not picked: version kept (portable app).
        assert_eq!(apps[2].installed_version.as_deref(), Some("31.0"));
    }

    #[test]
    fn picked_links_win_and_follow_uninstalls() {
        let installed = vec![prog("OBS Studio", "32.1.0", "obs", &[]), prog("OBS Studio Beta", "33.0.0-beta1", "beta", &[])];
        let mut apps = vec![
            app("https://github.com/obsproject/obs-studio", "OBS Studio"),
            app("https://github.com/someone/obs-fork", "OBS fork"),
        ];
        pick_link(&mut apps[0], &installed[1]);
        pick_link(&mut apps[1], &installed[1]);
        assert_eq!(reconcile(&mut apps, &installed, Os::Windows), 0);
        assert_eq!(apps[0].installed_version.as_deref(), Some("33.0.0-beta1"));
        assert_eq!(picked_link(&apps[1]), Some("beta"));
        // Picked program uninstalled → not installed, link kept.
        assert_eq!(reconcile(&mut apps, &installed[..1], Os::Windows), 2);
        assert_eq!(apps[0].installed_version, None);
        assert_eq!(picked_link(&apps[0]), Some("beta"));
        // Other platforms are left alone.
        let mut android = vec![app("https://github.com/obsproject/obs-studio", "OBS Studio")];
        android[0].platform = Os::Android;
        assert_eq!(reconcile(&mut android, &installed, Os::Windows), 0);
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
        assert_eq!(s.url, "https://github.com/syncthing/syncthing");
        let s = suggest_repo(&prog("PowerToys (Preview) x64", "1", "k", &[]), &catalog, Os::Windows).unwrap();
        assert_eq!(s.url, "https://github.com/microsoft/PowerToys");
        assert!(suggest_repo(&prog("Some Driver", "1", "k", &[]), &catalog, Os::Windows).is_none());
        assert_eq!(repo_root("https://github.com/sponsors/foo"), None);
        assert_eq!(repo_root("https://gitlab.com/inkscape/inkscape/-/releases").as_deref(), Some("https://gitlab.com/inkscape/inkscape"));
    }

    #[test]
    fn scrapes_repo_links() {
        let html = r#"<a href="https://github.com/sponsors/obsproject">s</a>
            <a href="https://github.com/obsproject/obs-studio">code</a>
            <a href="https://github.com/obsproject/obs-studio/releases">dl</a>
            <a href="https://codeberg.org/someone/thing.git">mirror</a>"#;
        let r = repos_in_page(html);
        assert_eq!(r[0], ("https://github.com/obsproject/obs-studio".into(), 2));
        assert_eq!(r[1].0, "https://codeberg.org/someone/thing");
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn search_results_need_a_real_match() {
        // Lookalike "download" repos and unrelated projects are dropped.
        assert!(!keep_search_result("adobeaftereffects", "Adobe-After-Effects-2025-Download-latest", 3, false));
        assert!(!keep_search_result("absolutedrift", "Absolute-Drift-Save-Editor", 40, false));
        assert!(!keep_search_result("absolutedrift", "AbsoluteDrift", 2, false));
        assert!(keep_search_result("7zip", "7zip", 900, false));
        assert!(keep_search_result("7zip", "7-Zip-zstd", 6000, false));
        assert!(keep_search_result("obsstudio", "obs", 30, false) == false);
        assert!(keep_search_result("foo", "foo", 0, true));
    }

    #[test]
    fn merges_and_ranks() {
        let mut list = vec![RepoSuggestion::new("https://github.com/a/b".into(), SuggestionOrigin::Search, false)];
        merge(
            &mut list,
            vec![
                RepoSuggestion::new("https://github.com/x/y".into(), SuggestionOrigin::Homepage, true),
                RepoSuggestion::new("https://github.com/A/B".into(), SuggestionOrigin::Homepage, false),
            ],
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].url, "https://github.com/x/y");
    }
}
