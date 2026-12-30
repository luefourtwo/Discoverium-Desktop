//! Tags: short labels such as `game`, `retro`, `n64` or `recompilation`.
//!
//! Every tracked app and installed program has a [`TagSet`]. Tags are
//! guessed from what is known about the item (catalog categories, names,
//! descriptions, GitHub topics, publishers, install folders) and applied
//! marked "auto"; the user can add any tag and remove any tag, and a removed
//! tag stays removed when tags are guessed again. A [`Group`] is a saved tag
//! filter, shown like a bookmark folder.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The tags of one item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagSet {
    /// Applied tags, sorted.
    pub tags: BTreeSet<String>,
    /// The applied tags that were guessed (not added by the user).
    #[serde(default)]
    pub auto: BTreeSet<String>,
    /// Tags the user removed: never guessed again for this item.
    #[serde(default)]
    pub hidden: BTreeSet<String>,
}

impl TagSet {
    /// Applies guessed tags, except hidden ones and ones already applied.
    /// Returns whether anything changed.
    pub fn apply_guess(&mut self, guessed: impl IntoIterator<Item = String>) -> bool {
        let mut changed = false;
        for t in guessed.into_iter().filter_map(|t| normalize(&t)) {
            if !self.hidden.contains(&t) && self.tags.insert(t.clone()) {
                self.auto.insert(t);
                changed = true;
            }
        }
        changed
    }

    /// Adds a tag by hand (also un-hides it). Returns whether it was new.
    pub fn add(&mut self, tag: &str) -> bool {
        let Some(t) = normalize(tag) else { return false };
        self.hidden.remove(&t);
        self.auto.remove(&t);
        self.tags.insert(t)
    }

    /// Removes a tag; guessing won't bring it back.
    pub fn remove(&mut self, tag: &str) -> bool {
        let Some(t) = normalize(tag) else { return false };
        self.auto.remove(&t);
        self.hidden.insert(t.clone());
        self.tags.remove(&t)
    }

    pub fn is_auto(&self, tag: &str) -> bool {
        self.auto.contains(tag)
    }
}

/// A saved tag filter ("group"), like a bookmark folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub tags: BTreeSet<String>,
    /// Items must have every tag (true) or any of them (false).
    pub match_all: bool,
    /// Also show items without any tag ("Untagged"). Kept apart from
    /// `tags`, so it is never a real tag.
    #[serde(default)]
    pub untagged: bool,
}

/// A tag filter: which tags, and whether all or any must match. No tags
/// matches everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagFilter {
    pub tags: BTreeSet<String>,
    pub match_all: bool,
    /// Also matches items without any tag.
    #[serde(default)]
    pub untagged: bool,
}

impl TagFilter {
    /// No tags and no "Untagged" matches everything. "Untagged" adds items
    /// without tags to whatever the tags match.
    pub fn matches(&self, tags: &BTreeSet<String>) -> bool {
        if self.tags.is_empty() && !self.untagged {
            true
        } else if self.untagged && tags.is_empty() {
            true
        } else if self.tags.is_empty() {
            false
        } else if self.match_all {
            self.tags.iter().all(|t| tags.contains(t))
        } else {
            self.tags.iter().any(|t| tags.contains(t))
        }
    }
}

/// Lower case, words joined by `-`, at most 40 characters; `None` if empty.
/// "Nintendo 64" → "nintendo-64", "  Game " → "game".
pub fn normalize(tag: &str) -> Option<String> {
    let t: String = tag
        .trim()
        .trim_start_matches('#')
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let t: String = t.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '+' | '.')).take(40).collect();
    let t = t.trim_matches('-').to_string();
    (!t.is_empty()).then_some(t)
}

/// Keyword rules: if any word on the left is found, the tags on the right
/// are guessed. Words match whole words (or word prefixes where they end in
/// `*`) in lower-cased text.
const RULES: &[(&[&str], &[&str])] = &[
    (&["recomp", "recompilation", "recompiled", "static-recompilation", "n64recomp"], &["recompilation", "game"]),
    (&["decomp", "decompilation", "decompiled"], &["decompilation", "game"]),
    (&["port", "pc-port", "source-port", "sourceport"], &["port"]),
    (&["emulator", "emulation", "emu"], &["emulator", "retro"]),
    (&["n64", "nintendo-64", "nintendo64"], &["n64", "nintendo", "retro"]),
    (&["snes", "super-nintendo"], &["snes", "nintendo", "retro"]),
    (&["nes", "famicom"], &["nes", "nintendo", "retro"]),
    (&["gba", "game-boy-advance", "gameboy-advance"], &["gba", "nintendo", "retro"]),
    (&["gbc", "game-boy-color", "gameboy", "game-boy"], &["game-boy", "nintendo", "retro"]),
    (&["nds", "nintendo-ds", "3ds"], &["nintendo-ds", "nintendo"]),
    (&["gamecube", "wii", "dolphin"], &["gamecube", "nintendo"]),
    (&["switch", "yuzu", "ryujinx"], &["switch", "nintendo"]),
    (&["ps1", "psx", "playstation", "duckstation"], &["playstation", "retro"]),
    (&["ps2", "pcsx2"], &["ps2", "playstation", "retro"]),
    (&["psp", "ppsspp"], &["psp", "playstation"]),
    (&["sega", "genesis", "mega-drive", "dreamcast", "saturn"], &["sega", "retro"]),
    (&["dos", "dosbox", "ms-dos"], &["dos", "retro"]),
    (&["arcade", "mame"], &["arcade", "retro"]),
    (&["retro", "retroarch", "libretro"], &["retro"]),
    (&["game", "games", "gaming", "videogame", "video-game", "steam", "gog", "epic-games", "launcher"], &["game"]),
    (&["mod", "mods", "modding", "mod-manager", "modloader"], &["modding", "game"]),
    (&["password", "passwords", "keepass", "vault", "2fa", "otp"], &["security", "passwords"]),
    (&["encryption", "security", "antivirus", "firewall", "vpn"], &["security"]),
    (&["backup", "sync", "syncthing"], &["backup"]),
    (&["video", "player", "mpv", "vlc", "media-player"], &["media"]),
    (&["audio", "music", "sound", "equalizer", "audacity"], &["audio", "media"]),
    (&["streaming", "obs", "recording", "screen-recorder"], &["streaming", "media"]),
    (&["image", "photo", "photos", "screenshot", "editor-image", "paint", "gimp", "krita"], &["graphics"]),
    (&["3d", "blender", "cad", "modeling"], &["3d", "graphics"]),
    (&["editor", "ide", "code", "vscode", "neovim", "vim", "text-editor"], &["development"]),
    (&["terminal", "shell", "cli", "command-line", "powershell"], &["terminal", "development"]),
    (&["git", "github", "compiler", "sdk", "devtools", "debugger"], &["development"]),
    (&["browser", "web-browser", "firefox", "chromium"], &["browser", "internet"]),
    (&["download", "downloader", "torrent", "youtube-dl", "yt-dlp"], &["downloader", "internet"]),
    (&["chat", "messenger", "discord", "telegram", "matrix", "irc"], &["chat", "internet"]),
    (&["remote-desktop", "rustdesk", "vnc", "rdp"], &["remote-desktop"]),
    (&["archive", "zip", "7-zip", "7zip", "compression", "rar"], &["archiver", "utilities"]),
    (&["utility", "utilities", "tool", "tools", "tweak", "tweaks", "powertoys"], &["utilities"]),
    (&["driver", "drivers", "controller", "gamepad", "vigem"], &["drivers"]),
    (&["wallet", "crypto", "bitcoin", "ledger"], &["crypto"]),
    (&["office", "pdf", "notes", "note-taking", "markdown", "obsidian"], &["productivity"]),
    (&["ai", "llm", "machine-learning", "stable-diffusion"], &["ai"]),
];

/// Words of `text`, lower case, split on anything that isn't a letter, a
/// digit or `-`; hyphenated words count both whole and by part.
fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let lower = text.to_lowercase();
    for w in lower.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|w| !w.is_empty()) {
        let w = w.trim_matches('-');
        if w.is_empty() {
            continue;
        }
        out.insert(w.to_string());
        for part in w.split('-').filter(|p| !p.is_empty()) {
            out.insert(part.to_string());
        }
    }
    // Two-word phrases joined by "-", so "Nintendo 64" matches "nintendo-64".
    let plain: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    for pair in plain.windows(2) {
        out.insert(format!("{}-{}", pair[0], pair[1]));
    }
    out
}

/// Guesses tags from free text (names, descriptions, publishers, folders)
/// using the keyword rules.
pub fn guess_from_text<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for t in texts {
        seen.extend(words(t));
    }
    let mut out = BTreeSet::new();
    for (keys, tags) in RULES {
        if keys.iter().any(|k| seen.contains(*k)) {
            out.extend(tags.iter().map(|t| t.to_string()));
        }
    }
    out
}

/// Tags taken as they are (catalog categories, GitHub topics), normalized,
/// plus what the keyword rules make of them.
pub fn guess_from_labels<'a>(labels: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let labels: Vec<&str> = labels.into_iter().collect();
    let mut out: BTreeSet<String> = labels.iter().filter_map(|l| normalize(l)).collect();
    out.extend(guess_from_text(labels.iter().copied()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn normalizes() {
        assert_eq!(normalize("  Nintendo 64 ").as_deref(), Some("nintendo-64"));
        assert_eq!(normalize("#Retro_Games").as_deref(), Some("retro-games"));
        assert_eq!(normalize("C++").as_deref(), Some("c++"));
        assert_eq!(normalize("  - "), None);
    }

    #[test]
    fn guesses_from_text() {
        let g = guess_from_text(["Zelda64Recomp", "Static recompilation of Majora's Mask for N64 to PC"]);
        assert!(g.is_superset(&set(&["recompilation", "game", "n64", "nintendo", "retro"])), "{g:?}");
        let g = guess_from_text(["Absolute Drift", "GOG.com"]);
        assert!(g.contains("game"), "{g:?}");
        let g = guess_from_text(["KeePassXC", "Cross-platform password manager"]);
        assert!(g.contains("passwords") && !g.contains("game"), "{g:?}");
        // Whole words only: "nest" is not "nes", "emulsion" is not "emu".
        assert!(guess_from_text(["Nest thermostat emulsion"]).is_empty());
        assert!(guess_from_text(["Nintendo 64 tools"]).contains("n64"));
    }

    #[test]
    fn labels_and_rules() {
        let g = guess_from_labels(["N64", "Game Engine", "decompilation"]);
        assert!(g.is_superset(&set(&["n64", "game-engine", "decompilation", "game", "retro"])), "{g:?}");
    }

    #[test]
    fn removed_tags_stay_removed() {
        let mut t = TagSet::default();
        assert!(t.apply_guess(["game".into(), "retro".into()]));
        assert!(t.is_auto("game"));
        t.remove("retro");
        assert!(!t.apply_guess(["retro".into()]));
        assert!(!t.tags.contains("retro"));
        // Added by hand: not auto, and un-hidden.
        t.add("Retro");
        assert!(t.tags.contains("retro") && !t.is_auto("retro") && t.hidden.is_empty());
        t.add("game");
        assert!(!t.is_auto("game"));
    }

    #[test]
    fn filters() {
        let tags = set(&["game", "n64", "windows"]);
        assert!(TagFilter::default().matches(&tags));
        assert!(TagFilter { tags: set(&["n64", "snes"]), match_all: false, untagged: false }.matches(&tags));
        assert!(!TagFilter { tags: set(&["n64", "snes"]), match_all: true, untagged: false }.matches(&tags));
        assert!(TagFilter { tags: set(&["n64", "game"]), match_all: true, untagged: false }.matches(&tags));
        let none = BTreeSet::new();
        let untagged = TagFilter { untagged: true, ..Default::default() };
        assert!(untagged.matches(&none) && !untagged.matches(&tags), "Untagged alone: only items without tags");
        let all = TagFilter { tags: set(&["n64", "game", "snes"]), match_all: false, untagged: true };
        assert!(all.matches(&tags) && all.matches(&none), "All (every tag + Untagged, any): everything");
        assert!(TagFilter { tags: set(&["snes"]), match_all: true, untagged: true }.matches(&none));
        assert!(!TagFilter { tags: set(&["snes"]), match_all: true, untagged: true }.matches(&tags));
        let g: Group = serde_json::from_str(r#"{"name":"Old","tags":["game"],"match_all":true}"#).unwrap();
        assert!(!g.untagged, "groups saved before Untagged load without it");
    }
}
