//! Platform selection and release-asset matching.
//!
//! Replaces upstream's APK/ABI filtering (`apk_filter_service.dart`) with a
//! desktop equivalent: classify each release asset by OS, CPU architecture and
//! package kind, then rank the ones that fit the selected [`Target`].

use serde::{Deserialize, Serialize};

/// The platform the user is searching for (the "platform selector").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
    Android,
}

impl Os {
    /// The OS this binary is running on.
    pub fn current() -> Os {
        if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        }
    }

    pub fn all() -> [Os; 4] {
        [Os::Windows, Os::Macos, Os::Linux, Os::Android]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    X64,
    Arm64,
    X86,
    Armv7,
    /// Universal / fat binary (macOS universal, "noarch" packages).
    Universal,
}

impl Arch {
    pub fn current() -> Arch {
        if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else if cfg!(target_arch = "x86") {
            Arch::X86
        } else if cfg!(target_arch = "arm") {
            Arch::Armv7
        } else {
            Arch::X64
        }
    }
}

/// What kind of file a release asset is, which decides how it gets installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    Msi,
    Msix,
    /// Windows `.exe`: an installer or a portable binary.
    Exe,
    Dmg,
    Pkg,
    AppImage,
    Deb,
    Rpm,
    Flatpak,
    /// `.zip`, `.7z`, `.tar.gz`, ... (portable builds).
    Archive,
    Apk,
}

impl PackageKind {
    pub fn native_os(self) -> Option<Os> {
        use PackageKind::*;
        match self {
            Msi | Msix | Exe => Some(Os::Windows),
            Dmg | Pkg => Some(Os::Macos),
            AppImage | Deb | Rpm | Flatpak => Some(Os::Linux),
            Apk => Some(Os::Android),
            Archive => None,
        }
    }
}

/// What a release asset was classified as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetInfo {
    pub kind: PackageKind,
    pub os: Option<Os>,
    pub arch: Option<Arch>,
}

/// The selected platform and CPU architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub os: Os,
    pub arch: Arch,
}

impl Target {
    pub fn current() -> Target {
        Target {
            os: Os::current(),
            arch: Arch::current(),
        }
    }
}

const IGNORED_SUFFIXES: &[&str] = &[
    ".sha256", ".sha512", ".sha1", ".md5", ".sig", ".asc", ".minisig", ".pem", ".sbom",
    ".spdx.json", ".blockmap", ".yml", ".yaml", ".txt", ".json", ".zsync", ".delta",
];

/// Splits a lower-cased file name into alphanumeric words for matching.
fn words(name: &str) -> Vec<&str> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

fn has_any(words: &[&str], needles: &[&str]) -> bool {
    words.iter().any(|w| needles.contains(w))
}

/// Classifies a release asset by its file name. Returns `None` for checksums,
/// signatures, source archives and other files that aren't installable.
pub fn classify_asset(file_name: &str) -> Option<AssetInfo> {
    let name = file_name.to_ascii_lowercase();
    if IGNORED_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return None;
    }
    let w = words(&name);
    if has_any(&w, &["source", "src", "sources"]) && !name.ends_with(".exe") {
        return None;
    }
    use PackageKind::*;
    let kind = if name.ends_with(".msi") {
        Msi
    } else if name.ends_with(".msix") || name.ends_with(".msixbundle") || name.ends_with(".appx") {
        Msix
    } else if name.ends_with(".exe") {
        Exe
    } else if name.ends_with(".dmg") {
        Dmg
    } else if name.ends_with(".pkg") {
        Pkg
    } else if name.ends_with(".appimage") {
        AppImage
    } else if name.ends_with(".deb") {
        Deb
    } else if name.ends_with(".rpm") {
        Rpm
    } else if name.ends_with(".flatpak") || name.ends_with(".flatpakref") {
        Flatpak
    } else if name.ends_with(".apk") || name.ends_with(".apks") || name.ends_with(".xapk") {
        Apk
    } else if [".zip", ".7z", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tar.zst"]
        .iter()
        .any(|s| name.ends_with(s))
    {
        Archive
    } else {
        return None;
    };

    let os = kind.native_os().or_else(|| os_from_words(&w));
    Some(AssetInfo {
        kind,
        os,
        arch: arch_from_words(&w, &name),
    })
}

fn os_from_words(w: &[&str]) -> Option<Os> {
    if has_any(w, &["windows", "win", "win64", "win32", "msvc", "mingw"]) {
        Some(Os::Windows)
    } else if has_any(w, &["macos", "mac", "osx", "darwin", "apple"]) {
        Some(Os::Macos)
    } else if has_any(w, &["linux", "gnu", "musl", "ubuntu", "debian", "fedora"]) {
        Some(Os::Linux)
    } else if has_any(w, &["android"]) {
        Some(Os::Android)
    } else {
        None
    }
}

fn arch_from_words(w: &[&str], name: &str) -> Option<Arch> {
    if has_any(w, &["arm64", "aarch64", "armv8"]) || name.contains("arm64") {
        Some(Arch::Arm64)
    } else if has_any(w, &["x64", "amd64", "win64"]) || name.contains("x86_64") || name.contains("x86-64") {
        Some(Arch::X64)
    } else if has_any(w, &["universal", "universal2", "noarch", "all"]) {
        Some(Arch::Universal)
    } else if has_any(w, &["armv7", "armhf", "armv7l", "arm"]) {
        Some(Arch::Armv7)
    } else if has_any(w, &["x86", "i386", "i686", "win32", "ia32", "386"]) {
        Some(Arch::X86)
    } else {
        None
    }
}

/// How well an asset fits `target`; `None` means it doesn't fit at all.
/// Higher is better. `preferred` lists package kinds in the user's order of
/// preference (earlier wins).
pub fn score_asset(info: &AssetInfo, target: Target, preferred: &[PackageKind]) -> Option<i32> {
    match info.os {
        Some(os) if os != target.os => return None,
        // An archive with no OS hint might be for anything; keep it as a
        // last resort only on desktop.
        None if target.os == Os::Android => return None,
        _ => {}
    }
    let mut score = 0;
    score += match info.arch {
        Some(a) if a == target.arch => 100,
        Some(Arch::Universal) => 80,
        // x64 builds run under emulation on Windows-on-ARM and Apple Silicon.
        Some(Arch::X64) if target.arch == Arch::Arm64 && target.os != Os::Linux => 30,
        Some(Arch::X86) if target.os == Os::Windows && target.arch != Arch::Armv7 => 20,
        None => 50,
        Some(_) => return None,
    };
    if info.os.is_none() {
        score -= 40;
    }
    if let Some(pos) = preferred.iter().position(|k| *k == info.kind) {
        score += 50 - (pos as i32 * 5).min(45);
    }
    Some(score)
}

/// Picks the best-fitting asset from `(file_name, url)` pairs.
pub fn best_asset<'a>(
    assets: &'a [(String, String)],
    target: Target,
    preferred: &[PackageKind],
) -> Option<(&'a (String, String), AssetInfo)> {
    assets
        .iter()
        .filter_map(|a| {
            let info = classify_asset(&a.0)?;
            let s = score_asset(&info, target, preferred)?;
            Some((s, a, info))
        })
        .max_by_key(|(s, _, _)| *s)
        .map(|(_, a, i)| (a, i))
}

/// How many files fit the target as well as the best one (ties at the top
/// score). More than one means the pick may not be the file the user wants.
pub fn top_candidates(assets: &[(String, String)], target: Target, preferred: &[PackageKind]) -> usize {
    let scores: Vec<_> = assets
        .iter()
        .filter_map(|a| score_asset(&classify_asset(&a.0)?, target, preferred))
        .collect();
    scores.iter().max().map_or(0, |top| scores.iter().filter(|s| *s == top).count())
}

/// Default package-kind preference per OS: installers that can run silently
/// first, then portable builds.
pub fn default_preference(os: Os) -> Vec<PackageKind> {
    use PackageKind::*;
    match os {
        Os::Windows => vec![Msi, Exe, Msix, Archive],
        Os::Macos => vec![Dmg, Pkg, Archive],
        Os::Linux => vec![AppImage, Deb, Rpm, Flatpak, Archive],
        Os::Android => vec![Apk],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(os: Os, arch: Arch) -> Target {
        Target { os, arch }
    }

    #[test]
    fn counts_equally_good_files() {
        let pairs = |names: &[&str]| names.iter().map(|n| (n.to_string(), format!("https://x/{n}"))).collect::<Vec<_>>();
        let t = t(Os::Windows, Arch::X64);
        let pref = default_preference(Os::Windows);
        assert_eq!(top_candidates(&pairs(&["PowerToysSetup-x64.exe", "PowerToysUserSetup-x64.exe", "PowerToysSetup-arm64.exe"]), t, &pref), 2);
        assert_eq!(top_candidates(&pairs(&["app-x64.msi", "app-x64.exe"]), t, &pref), 1);
        assert_eq!(top_candidates(&pairs(&["notes.txt"]), t, &pref), 0);
    }

    #[test]
    fn classifies() {
        let i = classify_asset("App-Setup-1.2.3-x64.exe").unwrap();
        assert_eq!((i.kind, i.os, i.arch), (PackageKind::Exe, Some(Os::Windows), Some(Arch::X64)));
        let i = classify_asset("tool-v2-aarch64-apple-darwin.tar.gz").unwrap();
        assert_eq!((i.kind, i.os, i.arch), (PackageKind::Archive, Some(Os::Macos), Some(Arch::Arm64)));
        let i = classify_asset("tool_2.0_amd64.deb").unwrap();
        assert_eq!((i.os, i.arch), (Some(Os::Linux), Some(Arch::X64)));
        assert!(classify_asset("app.exe.sha256").is_none());
        assert!(classify_asset("Source code.zip").is_none());
        assert!(classify_asset("latest.yml").is_none());
    }

    #[test]
    fn picks_best_for_target() {
        let assets: Vec<(String, String)> = [
            "app-1.0-arm64.msi",
            "app-1.0-x64.msi",
            "app-1.0-x64-portable.zip",
            "app-1.0-universal.dmg",
            "app-1.0-x86_64.AppImage",
            "app-1.0.apk",
            "app-1.0.exe.sha256",
        ]
        .iter()
        .map(|n| (n.to_string(), format!("https://x/{n}")))
        .collect();
        let pick = |tg: Target| best_asset(&assets, tg, &default_preference(tg.os)).map(|(a, _)| a.0.clone());
        assert_eq!(pick(t(Os::Windows, Arch::X64)).unwrap(), "app-1.0-x64.msi");
        assert_eq!(pick(t(Os::Windows, Arch::Arm64)).unwrap(), "app-1.0-arm64.msi");
        assert_eq!(pick(t(Os::Macos, Arch::Arm64)).unwrap(), "app-1.0-universal.dmg");
        assert_eq!(pick(t(Os::Linux, Arch::X64)).unwrap(), "app-1.0-x86_64.AppImage");
        assert_eq!(pick(t(Os::Android, Arch::Arm64)).unwrap(), "app-1.0.apk");
        assert!(pick(t(Os::Linux, Arch::Arm64)).is_none());
    }
}
