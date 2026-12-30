//! Package managers behind one trait: winget on Windows, Homebrew on macOS
//! (a placeholder until it can be tried on a Mac). A provider only says
//! which read-only commands to run and how to read their output; running
//! them, and anything that installs or upgrades, is left to the caller and
//! to the user's say-so.

use serde::Deserialize;

use crate::target::Os;

/// An installed package as a manager reports it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: String,
    /// A newer version the manager offers ("" when up to date or unknown).
    pub available: String,
    /// Held back by the manager (winget pin, brew pin): never upgraded.
    pub pinned: bool,
    pub homepage: String,
}

pub trait PackageManager: Send + Sync {
    fn name(&self) -> &'static str;
    fn os(&self) -> Os;
    /// Lists installed packages; read-only.
    fn list_command(&self) -> &'static [&'static str];
    /// Lists packages with updates; read-only.
    fn outdated_command(&self) -> &'static [&'static str];
    fn parse_list(&self, output: &str) -> Vec<Package>;
    fn parse_outdated(&self, output: &str) -> Vec<Package>;
    /// Lists the package sources (distro and third-party repos, remotes);
    /// read-only. Empty when the manager has no such listing.
    fn repos_command(&self) -> &'static [&'static str] {
        &[]
    }
    fn parse_repos(&self, _output: &str) -> Vec<Repo> {
        Vec::new()
    }
}

/// A package source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Repo {
    pub id: String,
    pub name: String,
    /// Comes with the distribution (not added by the user).
    pub official: bool,
}

pub struct Winget;

impl PackageManager for Winget {
    fn name(&self) -> &'static str {
        "winget"
    }
    fn os(&self) -> Os {
        Os::Windows
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["winget", "list", "--disable-interactivity"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        &["winget", "upgrade", "--include-unknown", "--disable-interactivity"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        crate::winget::parse_table(output).into_iter().map(from_winget).collect()
    }
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        self.parse_list(output)
    }
}

fn from_winget(r: crate::winget::Row) -> Package {
    Package { id: r.id, name: r.name, version: r.version, available: r.available, pinned: !r.pin.is_empty(), homepage: String::new() }
}

/// Scoop (Windows), from `scoop export` (JSON) and `scoop status`.
pub struct Scoop;

#[derive(Deserialize, Default)]
struct ScoopExport {
    #[serde(default, alias = "Apps")]
    apps: Vec<ScoopApp>,
}

#[derive(Deserialize)]
struct ScoopApp {
    #[serde(alias = "name")]
    #[serde(rename = "Name")]
    name: String,
    #[serde(default, rename = "Version", alias = "version")]
    version: String,
    #[serde(default, rename = "Info", alias = "info")]
    info: String,
}

impl PackageManager for Scoop {
    fn name(&self) -> &'static str {
        "Scoop"
    }
    fn os(&self) -> Os {
        Os::Windows
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["scoop", "export"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        // Compares with the local buckets; `scoop update` would refresh them.
        &["scoop", "status", "--local"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        let e: ScoopExport = serde_json::from_str(output).unwrap_or_default();
        e.apps
            .into_iter()
            .map(|a| Package { pinned: a.info.to_lowercase().contains("held"), name: a.name.clone(), id: a.name, version: a.version, ..Default::default() })
            .collect()
    }
    /// `scoop status` prints a table: Name, Installed Version, Latest
    /// Version, Missing Dependencies, Info ("Held package").
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        let lines: Vec<&str> = output.lines().collect();
        let Some(dash) = lines.iter().position(|l| l.trim_start().starts_with("----")) else { return Vec::new() };
        lines[dash + 1..]
            .iter()
            .filter_map(|l| match ws(l)[..] {
                [n, v, a, ..] if !a.is_empty() => Some(Package { id: n.into(), name: n.into(), version: v.into(), available: a.into(), pinned: l.to_lowercase().contains("held"), ..Default::default() }),
                _ => None,
            })
            .collect()
    }
    fn repos_command(&self) -> &'static [&'static str] {
        &["scoop", "bucket", "list"]
    }
    /// `Name  Source  Updated  Manifests` table; main and extras are Scoop's own.
    fn parse_repos(&self, output: &str) -> Vec<Repo> {
        let lines: Vec<&str> = output.lines().collect();
        let Some(dash) = lines.iter().position(|l| l.trim_start().starts_with("----")) else { return Vec::new() };
        lines[dash + 1..]
            .iter()
            .filter_map(|l| {
                let w = ws(l);
                let id = *w.first()?;
                Some(Repo { id: id.into(), name: w.get(1).copied().unwrap_or(id).into(), official: ["main", "extras", "versions", "java", "nerd-fonts", "nonportable", "php", "games"].contains(&id) })
            })
            .collect()
    }
}

/// Homebrew, read from its JSON (`--json=v2`) output. Not yet tried on a Mac.
pub struct Homebrew;

#[derive(Deserialize, Default)]
struct BrewInfo {
    #[serde(default)]
    formulae: Vec<BrewFormula>,
    #[serde(default)]
    casks: Vec<BrewCask>,
}

#[derive(Deserialize)]
struct BrewFormula {
    name: String,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    installed: Vec<BrewInstalled>,
    #[serde(default)]
    pinned: bool,
    // `brew outdated`
    #[serde(default)]
    installed_versions: Vec<String>,
    #[serde(default)]
    current_version: Option<String>,
}

#[derive(Deserialize)]
struct BrewInstalled {
    version: String,
}

#[derive(Deserialize)]
struct BrewCask {
    #[serde(alias = "name_token")]
    token: Option<String>,
    #[serde(default)]
    name: BrewNames,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    installed: Option<String>,
    #[serde(default)]
    installed_versions: Vec<String>,
    #[serde(default)]
    current_version: Option<String>,
}

/// A cask's `name` is a list in `info` and the token in `outdated`.
#[derive(Deserialize, Default)]
#[serde(untagged)]
enum BrewNames {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

impl BrewNames {
    fn first(&self) -> Option<&str> {
        match self {
            BrewNames::None => None,
            BrewNames::One(s) => Some(s),
            BrewNames::Many(v) => v.first().map(String::as_str),
        }
    }
}

impl PackageManager for Homebrew {
    fn name(&self) -> &'static str {
        "Homebrew"
    }
    fn os(&self) -> Os {
        Os::Macos
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["brew", "info", "--json=v2", "--installed"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        &["brew", "outdated", "--json=v2"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        let info: BrewInfo = serde_json::from_str(output).unwrap_or_default();
        let formulae = info.formulae.into_iter().map(|f| Package {
            version: f.installed.last().map(|i| i.version.clone()).unwrap_or_default(),
            name: f.name.clone(),
            id: f.name,
            pinned: f.pinned,
            homepage: f.homepage.unwrap_or_default(),
            available: String::new(),
        });
        let casks = info.casks.into_iter().filter_map(|c| {
            let id = c.token.clone()?;
            Some(Package {
                name: c.name.first().unwrap_or(&id).to_string(),
                version: c.installed.unwrap_or_default(),
                homepage: c.homepage.unwrap_or_default(),
                id,
                ..Default::default()
            })
        });
        formulae.chain(casks).collect()
    }
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        let info: BrewInfo = serde_json::from_str(output).unwrap_or_default();
        let formulae = info.formulae.into_iter().map(|f| Package {
            version: f.installed_versions.last().cloned().unwrap_or_default(),
            available: f.current_version.unwrap_or_default(),
            name: f.name.clone(),
            id: f.name,
            pinned: f.pinned,
            homepage: String::new(),
        });
        let casks = info.casks.into_iter().filter_map(|c| {
            let id = c.name.first().map(str::to_string).or(c.token)?;
            Some(Package {
                name: id.clone(),
                version: c.installed_versions.last().cloned().unwrap_or_default(),
                available: c.current_version.unwrap_or_default(),
                id,
                ..Default::default()
            })
        });
        formulae.chain(casks).collect()
    }
}

/// The package manager for `os`, if Discoverium knows one.
pub fn for_os(os: Os) -> Option<&'static dyn PackageManager> {
    match os {
        Os::Windows => Some(&Winget),
        Os::Macos => Some(&Homebrew),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hand-written in the shape of `brew info --json=v2 --installed`.
    const BREW_INFO: &str = r#"{
      "formulae": [
        { "name": "wget", "full_name": "wget", "desc": "Internet file retriever", "homepage": "https://www.gnu.org/software/wget/",
          "versions": { "stable": "1.24.5" }, "installed": [ { "version": "1.24.5" } ], "pinned": false, "outdated": false },
        { "name": "node", "homepage": "https://nodejs.org/", "installed": [ { "version": "22.1.0" } ], "pinned": true }
      ],
      "casks": [
        { "token": "firefox", "full_token": "firefox", "name": ["Mozilla Firefox"], "homepage": "https://www.mozilla.org/firefox/", "version": "133.0", "installed": "132.0" },
        { "name": ["No token"] }
      ]
    }"#;

    // Hand-written in the shape of `brew outdated --json=v2`.
    const BREW_OUTDATED: &str = r#"{
      "formulae": [ { "name": "node", "installed_versions": ["22.1.0"], "current_version": "23.3.0", "pinned": true, "pinned_version": "22.1.0" } ],
      "casks": [ { "name": "firefox", "installed_versions": ["132.0"], "current_version": "133.0" } ]
    }"#;

    #[test]
    fn homebrew_reads_installed_and_outdated() {
        let b = Homebrew;
        let list = b.parse_list(BREW_INFO);
        assert_eq!(list.len(), 3, "a cask with no token is skipped");
        assert_eq!(list[0], Package { id: "wget".into(), name: "wget".into(), version: "1.24.5".into(), homepage: "https://www.gnu.org/software/wget/".into(), ..Default::default() });
        assert!(list[1].pinned);
        assert_eq!((list[2].id.as_str(), list[2].name.as_str(), list[2].version.as_str()), ("firefox", "Mozilla Firefox", "132.0"));
        let out = b.parse_outdated(BREW_OUTDATED);
        assert_eq!((out[0].id.as_str(), out[0].available.as_str(), out[0].pinned), ("node", "23.3.0", true));
        assert_eq!((out[1].id.as_str(), out[1].version.as_str(), out[1].available.as_str()), ("firefox", "132.0", "133.0"));
        assert!(b.parse_list("not json").is_empty());
    }

    #[test]
    fn providers_by_platform() {
        assert_eq!(for_os(Os::Windows).unwrap().name(), "winget");
        assert_eq!(for_os(Os::Macos).unwrap().outdated_command(), ["brew", "outdated", "--json=v2"]);
        assert!(for_os(Os::Android).is_none());
        let up = "Name      Id                  Version Available Source\n------------------------------------------------------\nPowerToys Microsoft.PowerToys 0.86    0.87      winget\n";
        assert_eq!(Winget.parse_outdated(up)[0].available, "0.87");
    }
}

// ---- Linux: the distribution's manager plus Flatpak ----------------------

fn ws(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

/// Debian, Ubuntu, Mint and relatives.
pub struct Apt;

impl PackageManager for Apt {
    fn name(&self) -> &'static str {
        "APT"
    }
    fn os(&self) -> Os {
        Os::Linux
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["dpkg-query", "-W", "-f=${Package}\t${Version}\t${Homepage}\n"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        // Reads the cached package lists; does not refresh them.
        &["apt", "list", "--upgradable"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        output
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                let id = f.next()?.trim();
                let version = f.next()?.trim();
                (!id.is_empty()).then(|| Package { id: id.into(), name: id.into(), version: version.into(), homepage: f.next().unwrap_or("").trim().into(), ..Default::default() })
            })
            .collect()
    }
    /// `firefox/jammy-updates 133.0+build1 amd64 [upgradable from: 132.0+build1]`
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        output
            .lines()
            .filter_map(|l| {
                let (id, rest) = l.split_once('/')?;
                let w = ws(rest);
                let from = l.split("upgradable from: ").nth(1)?.trim_end_matches(']').trim();
                Some(Package { id: id.into(), name: id.into(), available: (*w.get(1)?).into(), version: from.into(), ..Default::default() })
            })
            .collect()
    }
    fn repos_command(&self) -> &'static [&'static str] {
        &["apt-cache", "policy"]
    }
    /// ` 500 http://archive.ubuntu.com/ubuntu jammy/main amd64 Packages`
    fn parse_repos(&self, output: &str) -> Vec<Repo> {
        let mut out: Vec<Repo> = Vec::new();
        for l in output.lines() {
            let w = ws(l);
            if w.len() >= 3 && w[0].parse::<i32>().is_ok() && w[1].contains("://") {
                let id = format!("{} {}", w[1], w[2]);
                if out.iter().all(|r| r.id != id) {
                    let host = w[1].split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
                    let official = ["ubuntu.com", "debian.org", "linuxmint.com", "launchpadcontent.net"].iter().any(|h| host.ends_with(h)) && !w[1].contains("/ppa/") && !host.starts_with("ppa.");
                    out.push(Repo { name: id.clone(), id, official });
                }
            }
        }
        out
    }
}

/// Fedora, RHEL and relatives.
pub struct Dnf;

/// `name.arch  version  repo` rows, after any header lines.
fn dnf_rows(output: &str) -> Vec<(String, String, String)> {
    output
        .lines()
        .filter_map(|l| {
            let w = ws(l);
            if w.len() != 3 || !w[0].contains('.') || !w[1].chars().next()?.is_ascii_digit() {
                return None;
            }
            let name = w[0].rsplit_once('.').map_or(w[0], |(n, _)| n);
            Some((name.to_string(), w[1].to_string(), w[2].trim_start_matches('@').to_string()))
        })
        .collect()
}

impl PackageManager for Dnf {
    fn name(&self) -> &'static str {
        "DNF"
    }
    fn os(&self) -> Os {
        Os::Linux
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["dnf", "list", "--installed", "--cacheonly"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        &["dnf", "check-update", "--cacheonly"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        dnf_rows(output).into_iter().map(|(n, v, _)| Package { id: n.clone(), name: n, version: v, ..Default::default() }).collect()
    }
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        dnf_rows(output).into_iter().map(|(n, v, _)| Package { id: n.clone(), name: n, available: v, ..Default::default() }).collect()
    }
    fn repos_command(&self) -> &'static [&'static str] {
        &["dnf", "repolist", "--enabled"]
    }
    /// `repo id   repo name` header, then `fedora  Fedora 41 - x86_64`.
    fn parse_repos(&self, output: &str) -> Vec<Repo> {
        output
            .lines()
            .filter(|l| !l.to_lowercase().starts_with("repo id") && !l.trim().is_empty())
            .filter_map(|l| {
                let (id, name) = l.trim().split_once(char::is_whitespace)?;
                let official = ["fedora", "updates", "baseos", "appstream", "extras", "crb"].iter().any(|o| id == *o || id.starts_with(&format!("{o}-")));
                Some(Repo { id: id.into(), name: name.trim().into(), official })
            })
            .collect()
    }
}

/// Arch, Manjaro, EndeavourOS.
pub struct Pacman;

impl PackageManager for Pacman {
    fn name(&self) -> &'static str {
        "pacman"
    }
    fn os(&self) -> Os {
        Os::Linux
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["pacman", "-Q"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        // Against the last synced database; does not sync.
        &["pacman", "-Qu"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        output
            .lines()
            .filter_map(|l| match ws(l)[..] {
                [n, v] => Some(Package { id: n.into(), name: n.into(), version: v.into(), ..Default::default() }),
                _ => None,
            })
            .collect()
    }
    /// `firefox 132.0-1 -> 133.0-1`, with `[ignored]` for held packages.
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        output
            .lines()
            .filter_map(|l| match ws(l)[..] {
                [n, v, "->", a, ..] => Some(Package { id: n.into(), name: n.into(), version: v.into(), available: a.into(), pinned: l.contains("[ignored]"), ..Default::default() }),
                _ => None,
            })
            .collect()
    }
    fn repos_command(&self) -> &'static [&'static str] {
        &["pacman-conf", "--repo-list"]
    }
    fn parse_repos(&self, output: &str) -> Vec<Repo> {
        output
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|id| Repo { id: id.into(), name: id.into(), official: ["core", "extra", "multilib", "community"].contains(&id) })
            .collect()
    }
}

/// Flatpak apps from any distribution's remotes (Flathub and others).
pub struct Flatpak;

impl PackageManager for Flatpak {
    fn name(&self) -> &'static str {
        "Flatpak"
    }
    fn os(&self) -> Os {
        Os::Linux
    }
    fn list_command(&self) -> &'static [&'static str] {
        &["flatpak", "list", "--app", "--columns=application,name,version,origin"]
    }
    fn outdated_command(&self) -> &'static [&'static str] {
        &["flatpak", "remote-ls", "--updates", "--app", "--columns=application,name,version"]
    }
    fn parse_list(&self, output: &str) -> Vec<Package> {
        output
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').map(str::trim).collect();
                let id = *f.first().filter(|id| id.contains('.'))?;
                Some(Package { id: id.into(), name: f.get(1).copied().unwrap_or(id).into(), version: f.get(2).copied().unwrap_or("").into(), ..Default::default() })
            })
            .collect()
    }
    fn parse_outdated(&self, output: &str) -> Vec<Package> {
        self.parse_list(output).into_iter().map(|mut p| { p.available = std::mem::take(&mut p.version); p }).collect()
    }
    fn repos_command(&self) -> &'static [&'static str] {
        &["flatpak", "remotes", "--columns=name,title"]
    }
    fn parse_repos(&self, output: &str) -> Vec<Repo> {
        output
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').map(str::trim).collect();
                let id = *f.first().filter(|s| !s.is_empty())?;
                Some(Repo { id: id.into(), name: f.get(1).copied().filter(|s| !s.is_empty()).unwrap_or(id).into(), official: false })
            })
            .collect()
    }
}

/// The distribution's own manager, from `/etc/os-release` (`ID` and
/// `ID_LIKE`), plus Flatpak, which any distribution can have.
pub fn for_linux(os_release: &str) -> Vec<&'static dyn PackageManager> {
    let field = |k: &str| {
        os_release.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").trim_matches('"').to_lowercase()
    };
    let ids = format!("{} {}", field("ID"), field("ID_LIKE"));
    let has = |names: &[&str]| ids.split_whitespace().any(|i| names.contains(&i));
    let mut out: Vec<&'static dyn PackageManager> = Vec::new();
    if has(&["debian", "ubuntu", "linuxmint", "pop", "elementary"]) {
        out.push(&Apt);
    } else if has(&["fedora", "rhel", "centos", "rocky", "almalinux", "nobara"]) {
        out.push(&Dnf);
    } else if has(&["arch", "manjaro", "endeavouros", "cachyos"]) {
        out.push(&Pacman);
    }
    out.push(&Flatpak);
    out
}

#[cfg(test)]
mod scoop_tests {
    use super::*;

    #[test]
    fn scoop_reads_export_status_and_buckets() {
        let export = r#"{"buckets":[{"Name":"main"}],"apps":[{"Name":"7zip","Version":"24.09","Source":"main","Info":""},{"Name":"nodejs","Version":"22.1.0","Source":"main","Info":"Held package"}]}"#;
        let list = Scoop.parse_list(export);
        assert_eq!((list[0].id.as_str(), list[0].version.as_str(), list[0].pinned), ("7zip", "24.09", false));
        assert!(list[1].pinned);
        let status = "Name    Installed Version Latest Version Missing Dependencies Info\n----    ----------------- -------------- -------------------- ----\ngit     2.46.0            2.47.1\nnodejs  22.1.0            23.3.0                              Held package\n";
        let up = Scoop.parse_outdated(status);
        assert_eq!((up[0].id.as_str(), up[0].available.as_str()), ("git", "2.47.1"));
        assert!(up[1].pinned);
        let buckets = "Name   Source                                   Updated            Manifests\n----   ------                                   -------            ---------\nmain   https://github.com/ScoopInstaller/Main   2026-12-20 10:00   1400\nmine   https://github.com/me/bucket             2026-12-01 09:00   3\n";
        assert_eq!(Scoop.parse_repos(buckets).iter().map(|r| r.official).collect::<Vec<_>>(), [true, false]);
    }
}

#[cfg(test)]
mod linux_tests {
    use super::*;

    #[test]
    fn apt_reads_packages_updates_and_repos() {
        let list = Apt.parse_list("firefox\t132.0+build1\thttps://www.mozilla.org\nlibc6\t2.35-0ubuntu3\t\n");
        assert_eq!((list[0].id.as_str(), list[0].version.as_str(), list[0].homepage.as_str()), ("firefox", "132.0+build1", "https://www.mozilla.org"));
        let up = Apt.parse_outdated("Listing... Done\nfirefox/jammy-updates 133.0+build1 amd64 [upgradable from: 132.0+build1]\n");
        assert_eq!((up[0].id.as_str(), up[0].version.as_str(), up[0].available.as_str()), ("firefox", "132.0+build1", "133.0+build1"));
        let policy = "Package files:\n 100 /var/lib/dpkg/status\n 500 http://archive.ubuntu.com/ubuntu jammy/main amd64 Packages\n     release v=22.04\n 500 https://ppa.launchpadcontent.net/obsproject/obs-studio/ubuntu jammy/main amd64 Packages\n 500 http://archive.ubuntu.com/ubuntu jammy/main amd64 Packages\n";
        let repos = Apt.parse_repos(policy);
        assert_eq!(repos.len(), 2, "the local status file and repeats are left out");
        assert!(repos[0].official && !repos[1].official, "a PPA is third-party");
    }

    #[test]
    fn dnf_pacman_flatpak() {
        let list = Dnf.parse_list("Installed Packages\nfirefox.x86_64   133.0-1.fc41   @updates\n");
        assert_eq!((list[0].id.as_str(), list[0].version.as_str()), ("firefox", "133.0-1.fc41"));
        let repos = Dnf.parse_repos("repo id            repo name\nfedora             Fedora 41 - x86_64\nrpmfusion-free     RPM Fusion for Fedora 41 - Free\n");
        assert_eq!(repos.iter().map(|r| r.official).collect::<Vec<_>>(), [true, false]);
        let up = Pacman.parse_outdated("firefox 132.0-1 -> 133.0-1\nlinux 6.12.1-1 -> 6.12.4-1 [ignored]\n");
        assert_eq!(up[0].available, "133.0-1");
        assert!(up[1].pinned);
        assert_eq!(Pacman.parse_repos("core\nextra\nchaotic-aur\n").iter().filter(|r| r.official).count(), 2);
        let fp = Flatpak.parse_list("org.mozilla.firefox\tFirefox\t133.0\tflathub\n");
        assert_eq!((fp[0].id.as_str(), fp[0].name.as_str(), fp[0].version.as_str()), ("org.mozilla.firefox", "Firefox", "133.0"));
        assert_eq!(Flatpak.parse_outdated("org.mozilla.firefox\tFirefox\t134.0\n")[0].available, "134.0");
        assert_eq!(Flatpak.parse_repos("flathub\tFlathub\n")[0].name, "Flathub");
    }

    #[test]
    fn picks_managers_from_os_release() {
        let names = |s: &str| for_linux(s).iter().map(|m| m.name()).collect::<Vec<_>>();
        assert_eq!(names("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"), ["APT", "Flatpak"]);
        assert_eq!(names("ID=fedora\n"), ["DNF", "Flatpak"]);
        assert_eq!(names("ID=endeavouros\nID_LIKE=arch\n"), ["pacman", "Flatpak"]);
        assert_eq!(names("ID=nixos\n"), ["Flatpak"]);
    }
}
