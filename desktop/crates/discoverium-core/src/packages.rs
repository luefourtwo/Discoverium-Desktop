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
