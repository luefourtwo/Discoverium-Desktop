//! Tags, groups and manually added programs: the "library" side of the
//! backend.

use std::collections::BTreeSet;

use super::*;
use crate::tags::{self, Group, TagSet};

/// Tag key of a tracked app.
pub fn tag_key_app(url: &str, os: Os) -> String {
    format!("app:{url}|{os:?}")
}

/// Tag key of an installed (or manually added) program.
pub fn tag_key_program(key: &str) -> String {
    format!("program:{key}")
}

pub(super) fn is_manual(key: &str) -> bool {
    key.starts_with("manual:")
}

/// A program the user added because the scan missed it (portable apps,
/// programs without an uninstall entry).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualProgram {
    /// `manual:<name>`, unique.
    pub key: String,
    pub name: String,
    /// Typed version; used when the path gives none.
    pub version: Option<String>,
    pub publisher: Option<String>,
    /// The program's .exe or folder. An .exe's version is read on each scan.
    pub path: Option<String>,
}

/// Something that has tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TagTarget {
    App { url: String, os: Os },
    Program { key: String },
}

impl TagTarget {
    pub fn key(&self) -> String {
        match self {
            TagTarget::App { url, os } => tag_key_app(url, *os),
            TagTarget::Program { key } => tag_key_program(key),
        }
    }
}

fn os_tag(os: Os) -> &'static str {
    match os {
        Os::Windows => "windows",
        Os::Macos => "macos",
        Os::Linux => "linux",
        Os::Android => "android",
    }
}

fn entry_for<'a>(app: &App, catalog: &'a [CatalogEntry]) -> Option<&'a CatalogEntry> {
    catalog.iter().find(|e| app_from_entry(e, app.platform).is_ok_and(|c| c.url == app.url))
}

/// Tags guessed without going online: catalog categories and description,
/// the app's name and author, and its platform.
pub(super) fn guess_app_local(app: &App, catalog: &[CatalogEntry]) -> BTreeSet<String> {
    let entry = entry_for(app, catalog);
    let mut labels: Vec<&str> = app.categories.iter().map(String::as_str).collect();
    let mut text = vec![app.name.as_str(), app.author.as_str()];
    if let Some(e) = entry {
        labels.extend(e.categories.iter().map(String::as_str));
        text.push(e.description.as_str());
    }
    if let Some(repo) = app.url.rsplit('/').next() {
        text.push(repo);
    }
    let mut out = tags::guess_from_labels(labels);
    out.extend(tags::guess_from_text(text));
    out.insert(os_tag(app.platform).to_string());
    out
}

/// Tags guessed for an installed program from its name, publisher and
/// install folder (a Steam or GOG folder means a game, and so on).
pub(super) fn guess_program(p: &InstalledProgram) -> BTreeSet<String> {
    let mut text = vec![p.name.as_str()];
    text.extend(p.publisher.as_deref());
    text.extend(p.install_location.as_deref());
    let mut out = tags::guess_from_text(text);
    let folder = p.install_location.as_deref().unwrap_or("").to_lowercase();
    if ["steamapps", "gog galaxy", "gog games", "epic games", "\\games\\", "/games/"].iter().any(|s| folder.contains(s)) {
        out.insert("game".into());
    }
    out
}

/// Tags programs seen for the first time. Returns how many got tags.
pub(super) fn guess_new_programs(tags: &mut BTreeMap<String, TagSet>, list: &[InstalledProgram]) -> usize {
    let mut n = 0;
    for p in list {
        let key = tag_key_program(&p.key);
        if tags.contains_key(&key) {
            continue;
        }
        let guessed = guess_program(p);
        if !guessed.is_empty() {
            tags.entry(key).or_default().apply_guess(guessed);
            n += 1;
        }
    }
    n
}

/// Tags of a Search result: its categories plus what its name and
/// description suggest. Computed, not stored.
pub fn entry_tags(entry: &CatalogEntry) -> BTreeSet<String> {
    let mut out = tags::guess_from_labels(entry.categories.iter().map(String::as_str));
    out.extend(tags::guess_from_text([entry.name.as_str(), entry.description.as_str()]));
    out
}

/// The .exe to read a version from: the path itself, or in a folder the
/// .exe named most like the program (or the only one).
fn exe_for(path: &Path, name: &str) -> Option<PathBuf> {
    let is_exe = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if path.is_file() {
        return is_exe(path).then(|| path.to_path_buf());
    }
    let exes: Vec<PathBuf> = std::fs::read_dir(path)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_exe(p))
        .filter(|p| !p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().starts_with("unins"))
        .collect();
    let want = inst::squash(name);
    exes.iter()
        .find(|p| {
            let stem = inst::squash(p.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
            !stem.is_empty() && (want.contains(&stem) || stem.contains(&want))
        })
        .cloned()
        .or_else(|| (exes.len() == 1).then(|| exes[0].clone()))
}

impl Snapshot {
    pub fn app_tags(&self, app: &App) -> TagSet {
        self.tags.get(&tag_key_app(&app.url, app.platform)).cloned().unwrap_or_default()
    }

    pub fn program_tags(&self, key: &str) -> TagSet {
        self.tags.get(&tag_key_program(key)).cloned().unwrap_or_default()
    }

    /// Every tag on a tracked app or installed program, with how many items
    /// have it, most used first.
    pub fn tag_counts(&self) -> Vec<(String, usize)> {
        let mut keys: BTreeSet<String> = self.apps.iter().map(|a| tag_key_app(&a.url, a.platform)).collect();
        keys.extend(self.installed.iter().map(|p| tag_key_program(&p.key)));
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for k in &keys {
            for t in self.tags.get(k).map(|s| &s.tags).into_iter().flatten() {
                *counts.entry(t).or_default() += 1;
            }
        }
        let mut out: Vec<(String, usize)> = counts.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out
    }
}

impl Backend {
    /// Sets how an .exe's version is read (from `discoverium-platform`).
    pub fn set_file_version_reader(&self, f: FileVersion) {
        *self.file_version.lock().unwrap() = Some(f);
        self.refresh_installed();
    }

    /// Manual programs as installed programs, versions read from their .exe.
    pub(super) fn manual_programs(&self) -> Vec<InstalledProgram> {
        let manual = self.state.lock().unwrap().manual.clone();
        let reader = self.file_version.lock().unwrap().clone();
        manual
            .into_iter()
            .map(|m| {
                let read = m
                    .path
                    .as_deref()
                    .and_then(|p| exe_for(Path::new(p), &m.name))
                    .and_then(|exe| reader.as_ref().and_then(|r| r(&exe)));
                InstalledProgram {
                    name: m.name,
                    version: read.or(m.version),
                    publisher: m.publisher,
                    install_location: m.path,
                    key: m.key,
                    ..Default::default()
                }
            })
            .collect()
    }

    /// Adds a program the scan missed. Returns its key.
    pub fn add_manual(&self, name: &str, version: Option<String>, publisher: Option<String>, path: Option<String>) -> Option<String> {
        let name = name.trim();
        let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let path = clean(path);
        // Name from the file or folder when none was typed.
        let name = if name.is_empty() {
            path.as_deref()
                .and_then(|p| Path::new(p).file_stem().and_then(|s| s.to_str()).map(String::from))
                .unwrap_or_default()
        } else {
            name.to_string()
        };
        if name.is_empty() {
            self.set_status("Give the program a name or pick its .exe".into());
            return None;
        }
        let key = {
            let mut s = self.state.lock().unwrap();
            let base = format!("manual:{}", inst::squash(&name));
            let mut key = base.clone();
            let mut i = 2;
            while s.manual.iter().any(|m| m.key == key) {
                key = format!("{base}-{i}");
                i += 1;
            }
            s.manual.push(ManualProgram { key: key.clone(), name: name.clone(), version: clean(version), publisher: clean(publisher), path });
            s.status = format!("Added {name} to installed programs");
            key
        };
        self.persist();
        self.refresh_installed();
        Some(key)
    }

    /// Replaces a manual program's fields (matched by key).
    pub fn update_manual(&self, m: ManualProgram) {
        {
            let mut s = self.state.lock().unwrap();
            let Some(slot) = s.manual.iter_mut().find(|x| x.key == m.key) else { return };
            *slot = m;
        }
        self.persist();
        self.refresh_installed();
    }

    /// Removes a manual program (and its tags). Tracked apps stay.
    pub fn remove_manual(&self, key: &str) {
        {
            let mut s = self.state.lock().unwrap();
            s.manual.retain(|m| m.key != key);
            s.tags.remove(&tag_key_program(key));
        }
        self.persist();
        self.refresh_installed();
    }

    /// Mirrors app tags into `App::categories` (Obtainium's field), so
    /// exports carry them.
    fn sync_categories(s: &mut Snapshot) {
        let tags = s.tags.clone();
        for a in &mut s.apps {
            if let Some(t) = tags.get(&tag_key_app(&a.url, a.platform)) {
                a.categories = t.tags.iter().cloned().collect();
            }
        }
    }

    fn edit_tags(&self, targets: &[TagTarget], f: impl Fn(&mut TagSet) -> bool) -> usize {
        let n = {
            let mut s = self.state.lock().unwrap();
            let n = targets.iter().filter(|t| f(s.tags.entry(t.key()).or_default())).count();
            Self::sync_categories(&mut s);
            n
        };
        self.persist();
        self.notify();
        n
    }

    /// Adds `tag` to every target. Returns how many didn't have it.
    pub fn add_tag(&self, targets: &[TagTarget], tag: &str) -> usize {
        self.edit_tags(targets, |s| s.add(tag))
    }

    /// Removes `tag` from every target; guessing won't add it back.
    pub fn remove_tag(&self, targets: &[TagTarget], tag: &str) -> usize {
        self.edit_tags(targets, |s| s.remove(tag))
    }

    /// Guesses tags again: right away from what is known locally, then for
    /// GitHub apps from the repo's topics and description (one GitHub call
    /// per app). Removed tags stay removed.
    pub fn guess_tags(&self, targets: &[TagTarget]) {
        let snap = self.snapshot();
        let mut online = Vec::new();
        let n = {
            let mut s = self.state.lock().unwrap();
            let mut n = 0;
            for t in targets {
                let guessed = match t {
                    TagTarget::App { url, os } => {
                        let Some(app) = snap.apps.iter().find(|a| &a.url == url && a.platform == *os) else { continue };
                        if let Some(repo) = github_repo(url) {
                            online.push((t.key(), repo));
                        }
                        guess_app_local(app, &self.catalog)
                    }
                    TagTarget::Program { key } => {
                        let Some(p) = snap.installed.iter().find(|p| &p.key == key) else { continue };
                        guess_program(p)
                    }
                };
                n += usize::from(s.tags.entry(t.key()).or_default().apply_guess(guessed));
            }
            Self::sync_categories(&mut s);
            s.status = format!("Guessed tags for {} items", targets.len());
            n
        };
        let _ = n;
        self.persist();
        self.notify();
        if online.is_empty() {
            return;
        }
        let me = self.clone();
        self.job(async move {
            let total = online.len();
            let mut errors = Vec::new();
            for (i, (key, repo)) in online.iter().enumerate() {
                me.set_status(format!("Reading GitHub topics {}/{total}: {repo}", i + 1));
                match github_topics(&me.client, repo).await {
                    Ok(guessed) => {
                        let mut s = me.state.lock().unwrap();
                        s.tags.entry(key.clone()).or_default().apply_guess(guessed);
                        Self::sync_categories(&mut s);
                    }
                    Err(e) => errors.push(format!("{repo}: {e}")),
                }
            }
            me.persist();
            me.set_status(if errors.is_empty() {
                format!("Guessed tags for {total} apps from GitHub")
            } else {
                format!("Guessed tags; {}", errors.join("; "))
            });
        });
    }

    /// Saves a group (replacing one with the same name).
    pub fn save_group(&self, g: Group) {
        let name = g.name.trim().to_string();
        if name.is_empty() {
            return self.set_status("Give the group a name".into());
        }
        {
            let mut s = self.state.lock().unwrap();
            s.groups.retain(|x| !x.name.eq_ignore_ascii_case(&name));
            s.groups.push(Group { name: name.clone(), ..g });
            s.groups.sort_by_key(|x| x.name.to_lowercase());
            s.status = format!("Saved group {name}");
        }
        self.persist();
        self.notify();
    }

    /// Renames a group; refused if the new name is taken by another group.
    pub fn rename_group(&self, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() {
            return self.set_status("Give the group a name".into());
        }
        {
            let mut s = self.state.lock().unwrap();
            if s.groups.iter().any(|g| g.name.eq_ignore_ascii_case(new) && !g.name.eq_ignore_ascii_case(old)) {
                s.status = format!("There is already a group called {new}");
            } else if let Some(g) = s.groups.iter_mut().find(|g| g.name == old) {
                g.name = new.to_string();
                s.groups.sort_by_key(|x| x.name.to_lowercase());
                s.status = format!("Renamed {old} to {new}");
            }
        }
        self.persist();
        self.notify();
    }

    pub fn delete_group(&self, name: &str) {
        self.state.lock().unwrap().groups.retain(|g| g.name != name);
        self.persist();
        self.notify();
    }
}

/// "owner/repo" for a github.com URL.
fn github_repo(url: &str) -> Option<String> {
    let root = inst::repo_root(url)?;
    let rest = root.strip_prefix("https://github.com/")?;
    Some(rest.trim_end_matches('/').to_string())
}

/// Tags from a GitHub repo's topics and description.
async fn github_topics(client: &reqwest::Client, repo: &str) -> anyhow::Result<BTreeSet<String>> {
    #[derive(Deserialize)]
    struct Repo {
        #[serde(default)]
        topics: Vec<String>,
        description: Option<String>,
    }
    let resp = client
        .get(format!("https://api.github.com/repos/{repo}"))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(15))
        .send()
        .await?;
    if matches!(resp.status().as_u16(), 403 | 429) {
        return Err(anyhow!("GitHub rate limited; try again later"));
    }
    let r: Repo = resp.error_for_status()?.json().await?;
    let mut out = tags::guess_from_labels(r.topics.iter().map(String::as_str));
    out.extend(tags::guess_from_text(r.description.as_deref()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_apps_and_programs() {
        let dir = std::env::temp_dir().join(format!("discoverium-lib-{}", std::process::id()));
        let path = dir.join("apps.json");
        let _ = std::fs::remove_file(&path);
        let b = Backend::new(path.clone());
        b.set_auto_check(false);
        let steam_game = InstalledProgram {
            name: "Absolute Drift".into(),
            publisher: Some("GOG.com".into()),
            key: "drift".into(),
            ..Default::default()
        };
        b.set_installed_provider(Arc::new(move || vec![steam_game.clone()]));
        // Guessed on first sight.
        assert!(b.snapshot().program_tags("drift").tags.contains("game"));
        // Apps get guessed tags (catalog categories, platform) when added.
        let os = Os::Windows;
        let e = b.search(os, "keepassxc").remove(0);
        b.add_entry(&e, os);
        let app = b.snapshot().apps.remove(0);
        let t = b.snapshot().app_tags(&app);
        assert!(t.tags.contains("windows") && t.tags.contains("passwords"), "{t:?}");
        assert!(t.is_auto("windows"));
        // Edit: remove one, add one; mirrored into categories.
        let target = [TagTarget::App { url: app.url.clone(), os }];
        b.remove_tag(&target, "windows");
        b.add_tag(&target, "Favorites");
        let snap = b.snapshot();
        let t = snap.app_tags(&snap.apps[0]);
        assert!(!t.tags.contains("windows") && t.tags.contains("favorites") && !t.is_auto("favorites"));
        assert!(snap.apps[0].categories.contains(&"favorites".to_string()));
        // Guessing again (programs only: no network) keeps removals.
        b.guess_tags(&[TagTarget::Program { key: "drift".into() }]);
        let counts = b.snapshot().tag_counts();
        assert!(counts.iter().any(|(t, n)| t == "game" && *n == 1), "{counts:?}");
        // Groups.
        b.save_group(Group { name: "Games".into(), tags: ["game".to_string()].into(), match_all: true });
        b.save_group(Group { name: "games".into(), tags: ["retro".to_string()].into(), match_all: false });
        assert_eq!(b.snapshot().groups.len(), 1);
        b.save_group(Group { name: "Retro".into(), tags: ["retro".to_string()].into(), match_all: false });
        b.rename_group("Retro", "GAMES");
        assert!(b.snapshot().status.contains("already"));
        b.rename_group("Retro", "Old stuff");
        b.delete_group("Old stuff");
        // Saved and loaded back.
        let b2 = Backend::new(path.clone());
        let s2 = b2.snapshot();
        assert_eq!(s2.groups[0].name, "games");
        assert!(s2.app_tags(&s2.apps[0]).tags.contains("favorites"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn manual_programs() {
        let dir = std::env::temp_dir().join(format!("discoverium-manual-{}", std::process::id()));
        let path = dir.join("apps.json");
        let _ = std::fs::remove_file(&path);
        let exe_dir = dir.join("Ship of Harkinian");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::write(exe_dir.join("soh.exe"), b"MZ").unwrap();
        std::fs::write(exe_dir.join("unins000.exe"), b"MZ").unwrap();
        let b = Backend::new(path.clone());
        b.set_auto_check(false);
        b.set_installed_provider(Arc::new(Vec::new));
        // Version read from the exe in the folder; the reader is the platform's.
        b.set_file_version_reader(Arc::new(|p: &Path| p.ends_with("soh.exe").then(|| "9.0.2".to_string())));
        let key = b.add_manual("Ship of Harkinian", Some("1.0".into()), None, Some(exe_dir.display().to_string())).unwrap();
        let rows = b.installed_rows("harkinian");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].manual);
        assert_eq!(rows[0].program.version.as_deref(), Some("9.0.2"));
        // Second with the same name gets its own key; name from the path.
        let k2 = b.add_manual("", None, None, Some(exe_dir.join("soh.exe").display().to_string())).unwrap();
        assert_eq!(k2, "manual:soh");
        let k3 = b.add_manual("Ship of Harkinian", None, None, None).unwrap();
        assert_ne!(k3, key);
        // Edit and remove.
        let mut m = b.snapshot().manual.into_iter().find(|m| m.key == k3).unwrap();
        m.version = Some("2.0".into());
        b.update_manual(m);
        assert_eq!(b.snapshot().installed.iter().find(|p| p.key == k3).unwrap().version.as_deref(), Some("2.0"));
        b.remove_manual(&k3);
        assert!(b.snapshot().installed.iter().all(|p| p.key != k3));
        assert_eq!(b.snapshot().installed.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn search_entries_have_tags() {
        let c = builtin_catalog();
        let e = c.iter().find(|e| e.name == "KeePassXC").unwrap();
        assert!(entry_tags(e).contains("passwords"));
    }
}
