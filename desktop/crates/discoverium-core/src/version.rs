//! Version extraction, standard-format classification, comparison and
//! reconciliation.
//!
//! Port of upstream `lib/services/version_service.dart` and
//! `lib/utils/version_normalization.dart`. Everything here is pure: no I/O,
//! no state beyond lazily compiled patterns.

use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

use regex::Regex;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VersionError {
    #[error("invalid regular expression: {0}")]
    InvalidRegex(String),
    #[error("no version found")]
    NoVersion,
}

// ===========================================================================
// Extraction
// ===========================================================================

/// Applies `regex` to `input` and returns the requested match group of the
/// last match (`$0`, i.e. the whole match, when `match_group` is empty).
///
/// User-supplied patterns are compiled with `fancy-regex`, so lookarounds and
/// backreferences written for the Dart app keep working.
///
/// Returns `Ok(None)` when no extraction regex is configured.
pub fn extract_version(
    regex: Option<&str>,
    match_group: Option<&str>,
    input: &str,
) -> Result<Option<String>, VersionError> {
    let Some(pattern) = regex.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let re = fancy_regex::Regex::new(pattern)
        .map_err(|e| VersionError::InvalidRegex(e.to_string()))?;
    let last = re
        .captures_iter(input)
        .filter_map(Result::ok)
        .last()
        .ok_or(VersionError::NoVersion)?;
    let group = match match_group.map(str::trim) {
        None | Some("") => "0",
        Some(g) => g,
    };
    match replace_match_groups(&last, group) {
        Some(v) if !v.is_empty() => Ok(Some(v)),
        _ => Err(VersionError::NoVersion),
    }
}

/// Replaces `$N` references in `template` with capture groups. A bare number
/// means `$N`. A `\` before a reference keeps it literal.
fn replace_match_groups(caps: &fancy_regex::Captures<'_>, template: &str) -> Option<String> {
    let template = if template.chars().all(|c| c.is_ascii_digit()) {
        format!("${template}")
    } else {
        template.to_string()
    };
    let refs: Vec<String> = re(r"\$\d+")
        .find_iter(&template)
        .map(|m| m.as_str().to_string())
        .collect();
    if refs.is_empty() {
        return None;
    }
    let mut out = template.clone();
    for r in refs {
        let n: usize = r[1..].parse().ok()?;
        let value = caps.get(n).map(|m| m.as_str()).unwrap_or("");
        let escaped = format!("\\{r}");
        if out.contains(&escaped) {
            out = out.replace(&escaped, &r);
        } else {
            out = out.replace(&r, value);
        }
    }
    Some(out)
}

// ===========================================================================
// Standard version formats
// ===========================================================================

struct Formats {
    patterns: Vec<String>,
    strict: Vec<Regex>,
    loose: Vec<Regex>,
}

fn formats() -> &'static Formats {
    static F: OnceLock<Formats> = OnceLock::new();
    F.get_or_init(|| {
        let basics = [
            r"[0-9]+",
            r"[0-9]+\.[0-9]+",
            r"[0-9]+\.[0-9]+\.[0-9]+",
            r"[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+",
        ];
        let pre_suffixes = ["-", r"\+"];
        let suffixes = [
            "alpha", "beta", "rc", "pre", "dev", "snapshot", "nightly", "ose", "[0-9]+",
        ];
        let finals = [r"\+[0-9]+", "[0-9]+"];
        let mut set: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |s: String| {
            if seen.insert(s.clone()) {
                set.push(s);
            }
        };
        for basic in basics {
            add(basic.to_string());
            for pre in pre_suffixes {
                for suf in suffixes {
                    add(format!("{basic}{suf}"));
                    add(format!("{basic}{pre}{suf}"));
                    for fin in finals {
                        add(format!("{basic}{suf}{fin}"));
                        add(format!("{basic}{pre}{suf}{fin}"));
                    }
                }
            }
        }
        let strict = set
            .iter()
            .map(|p| Regex::new(&format!("^(?:{p})$")).unwrap())
            .collect();
        let loose = set.iter().map(|p| Regex::new(p).unwrap()).collect();
        Formats {
            patterns: set,
            strict,
            loose,
        }
    })
}

/// The standard format patterns `version` matches. Strict patterns must match
/// the whole string; loose ones any substring.
pub fn find_standard_formats(version: &str, strict: bool) -> BTreeSet<&'static str> {
    let f = formats();
    let regexes = if strict { &f.strict } else { &f.loose };
    regexes
        .iter()
        .zip(&f.patterns)
        .filter(|(r, _)| r.is_match(version))
        .map(|(_, p)| p.as_str())
        .collect()
}

/// Whether the first match of `pattern` is identical in both strings.
fn strings_match_under(pattern: &str, a: &str, b: &str) -> bool {
    let r = Regex::new(pattern).expect("standard pattern");
    match (r.find(a), r.find(b)) {
        (Some(x), Some(y)) => x.as_str() == y.as_str(),
        _ => false,
    }
}

/// Compares two versions numerically when they share a loose standard format.
/// `Some(Ordering)` when comparable, `None` otherwise.
pub fn compare_versions_numerically(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let fa = find_standard_formats(a, false);
    let fb = find_standard_formats(b, false);
    let common: Vec<&str> = fa.intersection(&fb).copied().collect();
    if common.is_empty() {
        return None;
    }
    let digits = re("[0-9]+");
    // Upstream iterates a Dart Set (insertion order); pick the most specific
    // by digit-run count, then pattern length. Ties are broken by generation
    // order so results stay deterministic.
    let f = formats();
    let order = |p: &str| f.patterns.iter().position(|x| x == p).unwrap_or(usize::MAX);
    let mut common = common;
    common.sort_by_key(|p| order(p));
    let mut best = common[0];
    let mut best_runs = digits.find_iter(best).count();
    for &p in &common {
        let runs = digits.find_iter(p).count();
        if runs > best_runs || (runs == best_runs && p.len() > best.len()) {
            best = p;
            best_runs = runs;
        }
    }
    let best_re = Regex::new(best).ok()?;
    let runs = |v: &str| -> Vec<u64> {
        let m = best_re.find(v).map(|m| m.as_str()).unwrap_or("");
        digits
            .find_iter(m)
            .map(|d| d.as_str().parse().unwrap_or(u64::MAX))
            .collect()
    };
    let (ra, rb) = (runs(a), runs(b));
    for (x, y) in ra.iter().zip(&rb) {
        if x != y {
            return Some(x.cmp(y));
        }
    }
    Some(std::cmp::Ordering::Equal)
}

/// Result of [`reconcile_version_differences`]: `version` is the one to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionComparison {
    pub are_equal: bool,
    pub version: String,
}

/// Reconciles two version strings that share a standard format.
pub fn reconcile_version_differences(template: &str, comparison: &str) -> Option<VersionComparison> {
    let tf = find_standard_formats(template, true);
    let mut cf = find_standard_formats(comparison, true);
    if cf.is_empty() {
        cf = find_standard_formats(comparison, false);
    }
    let common: Vec<&str> = tf.intersection(&cf).copied().collect();
    if common.is_empty() {
        return None;
    }
    if common
        .iter()
        .any(|p| strings_match_under(p, comparison, template))
    {
        return Some(VersionComparison {
            are_equal: true,
            version: comparison.to_string(),
        });
    }
    Some(VersionComparison {
        are_equal: false,
        version: template.to_string(),
    })
}

// ===========================================================================
// Cosmetic normalization
// ===========================================================================

const IGNORABLE: &[&str] = &[
    "strip", "debug", "release", "stable", "final", "standard", "build", "signed", "unsigned",
    "universal", "nogms",
];
const PRE_RELEASE: &[&str] = &[
    "alpha", "beta", "rc", "pre", "dev", "snapshot", "nightly", "ose",
];

fn re(p: &'static str) -> &'static Regex {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: OnceLock<Mutex<HashMap<&'static str, &'static Regex>>> = OnceLock::new();
    let mut map = CACHE.get_or_init(Default::default).lock().unwrap();
    map.entry(p)
        .or_insert_with(|| Box::leak(Box::new(Regex::new(p).unwrap())))
}

/// Removes a leading `v` that is directly followed by a digit.
fn strip_leading_v(s: &str) -> &str {
    match s.strip_prefix('v') {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => s,
    }
}

struct Parts {
    core: Vec<String>,
    packaging: HashSet<String>,
    metadata: Vec<String>,
}

fn segment(token: &str) -> Vec<String> {
    re(r"\p{L}+|\p{N}+")
        .find_iter(token)
        .map(|m| m.as_str().to_string())
        .collect()
}

fn tokens(value: &str) -> Vec<&str> {
    re(r"[^\p{L}\p{N}]+")
        .split(value)
        .filter(|t| !t.is_empty())
        .collect()
}

fn analyze(version: &str) -> Parts {
    let lowered = version.trim().to_lowercase().replace('_', "-");
    let value = strip_leading_v(&lowered);
    let (version_part, metadata_part) = match value.find('+') {
        Some(i) => (&value[..i], &value[i + 1..]),
        None => (value, ""),
    };
    let mut core = Vec::new();
    let mut packaging = HashSet::new();
    for t in tokens(version_part) {
        if IGNORABLE.contains(&t) {
            packaging.insert(t.to_string());
        } else {
            core.extend(segment(t));
        }
    }
    let mut metadata = Vec::new();
    for t in tokens(metadata_part) {
        if !IGNORABLE.contains(&t) {
            metadata.extend(segment(t));
        }
    }
    Parts {
        core,
        packaging,
        metadata,
    }
}

/// Canonical key keeping numeric core and ordering words, dropping packaging.
pub fn normalize_version_for_comparison(version: &str) -> String {
    analyze(version).core.join(".")
}

/// Whether `a` and `b` are the same release once packaging words are ignored.
pub fn versions_are_cosmetically_equal(a: &str, b: &str) -> bool {
    let (pa, pb) = (analyze(a), analyze(b));
    if pa.core.is_empty() || pb.core.is_empty() || pa.core != pb.core {
        return false;
    }
    !(!pa.metadata.is_empty() && !pb.metadata.is_empty() && pa.metadata != pb.metadata)
}

/// Whether the installed build is the same release as the published one; only
/// the installed side may carry extra packaging words or build metadata.
pub fn installed_matches_remote(installed: &str, remote: &str) -> bool {
    let (pi, pr) = (analyze(installed), analyze(remote));
    if pi.core.is_empty() || pr.core.is_empty() {
        return false;
    }
    if pi.core != pr.core && pi.core != without_leading_channel_label(&pr.core) {
        return false;
    }
    if !pr.packaging.is_subset(&pi.packaging) {
        return false;
    }
    !(!pr.metadata.is_empty() && pi.metadata != pr.metadata)
}

fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

fn without_leading_channel_label(core: &[String]) -> Vec<String> {
    let mut start = 0;
    while start < core.len() && PRE_RELEASE.contains(&core[start].as_str()) {
        start += 1;
    }
    if start > 0 && start + 1 < core.len() && core[start] == "v" && has_digit(&core[start + 1]) {
        start += 1;
    }
    if start == 0 || start == core.len() || !has_digit(&core[start]) {
        return core.to_vec();
    }
    core[start..].to_vec()
}

/// Whether `tag` is a major-only pre-release tag (e.g. `v151_beta`) for the
/// same major version as `installed` (e.g. `151.0.7922.47`).
pub fn is_pre_release_major_match(tag: &str, installed: &str) -> bool {
    let lowered = tag.trim().to_lowercase().replace('_', "-");
    let normalized = strip_leading_v(&lowered);
    let major_only = re(r"^(\d+)(?:[._\-\s]?(alpha|beta|rc|pre|dev|snapshot|nightly|ose)\w*)$");
    let Some(caps) = major_only.captures(normalized) else {
        return false;
    };
    let core = analyze(installed).core;
    if core.is_empty() {
        return false;
    }
    let joined = core.join(".");
    re(r"\d+")
        .find(&joined)
        .is_some_and(|m| m.as_str() == &caps[1])
}

// ===========================================================================
// Reconciliation
// ===========================================================================

/// Inputs to [`version_detection_possible`].
#[derive(Debug, Clone, Default)]
pub struct DetectionInputs<'a> {
    pub track_only: bool,
    pub release_date_as_version: bool,
    pub is_html_with_no_version_detection: bool,
    pub version_detection_disallowed: bool,
    pub real_installed_version: Option<&'a str>,
    pub tracked_version: Option<&'a str>,
    pub latest_version: &'a str,
    pub naive_standard_version_detection: bool,
}

/// Whether reconciling the tracked version with the OS-reported one can work.
pub fn version_detection_possible(i: &DetectionInputs<'_>) -> bool {
    if i.track_only
        || i.release_date_as_version
        || i.is_html_with_no_version_detection
        || i.version_detection_disallowed
    {
        return false;
    }
    let (Some(real), Some(tracked)) = (i.real_installed_version, i.tracked_version) else {
        return false;
    };
    let rolling = is_pre_release_major_match(i.latest_version, real)
        || is_pre_release_major_match(i.latest_version, tracked);
    if rolling && !i.naive_standard_version_detection {
        return false;
    }
    reconcile_version_differences(real, tracked).is_some()
        || versions_are_cosmetically_equal(real, tracked)
        || versions_are_cosmetically_equal(real, i.latest_version)
        || i.naive_standard_version_detection
}

/// Applies the version-string reconciliation steps. Returns the corrected
/// tracked version, or `None` when nothing changes.
pub fn reconcile_tracked_version(
    tracked_version: Option<&str>,
    real_installed_version: Option<&str>,
    latest_version: &str,
    version_detection_is_standard: bool,
    naive_standard_version_detection: bool,
) -> Option<String> {
    let mut current = tracked_version?.to_string();
    let mut changed = false;
    let mut collapse = |current: &mut String, candidate: &str, changed: &mut bool| {
        if current != latest_version && installed_matches_remote(candidate, latest_version) {
            *current = latest_version.to_string();
            *changed = true;
        }
    };
    let c = current.clone();
    collapse(&mut current, &c, &mut changed);
    if let Some(real) = real_installed_version {
        collapse(&mut current, real, &mut changed);
        if current != real && version_detection_is_standard {
            match reconcile_version_differences(real, &current) {
                Some(r) if !r.are_equal => {
                    current = r.version;
                    changed = true;
                }
                _ if naive_standard_version_detection
                    && !versions_are_cosmetically_equal(real, &current) =>
                {
                    current = real.to_string();
                    changed = true;
                }
                _ => {}
            }
        }
    }
    let c = current.clone();
    collapse(&mut current, &c, &mut changed);
    changed.then_some(current)
}

/// Whether an update should be shown.
pub fn is_updateable(
    installed: Option<&str>,
    latest: &str,
    skipped: Option<&str>,
    hide_downgrades: bool,
    track_only: bool,
) -> bool {
    let Some(installed) = installed else {
        return false;
    };
    if installed == latest || skipped == Some(latest) {
        return false;
    }
    if !hide_downgrades || track_only {
        return true;
    }
    !matches!(
        compare_versions_numerically(installed, latest),
        Some(std::cmp::Ordering::Greater)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn extraction() {
        assert_eq!(extract_version(None, None, "x").unwrap(), None);
        assert_eq!(
            extract_version(Some(r"v(\d+\.\d+)"), Some("1"), "App v1.2 / v1.3").unwrap(),
            Some("1.3".into())
        );
        assert_eq!(
            extract_version(Some(r"(\d+)-(\d+)"), Some("$1.$2"), "build 4-7").unwrap(),
            Some("4.7".into())
        );
        assert_eq!(
            extract_version(Some(r"\d+(?=-beta)"), None, "12-beta").unwrap(),
            Some("12".into())
        );
        assert_eq!(extract_version(Some("zzz"), None, "abc"), Err(VersionError::NoVersion));
    }

    #[test]
    fn numeric_compare() {
        assert_eq!(compare_versions_numerically("1.2.3", "1.2.10"), Some(Less));
        assert_eq!(compare_versions_numerically("2.0", "1.9.9"), Some(Greater));
        assert_eq!(compare_versions_numerically("v1.2.3", "1.2.3"), Some(Equal));
        assert_eq!(compare_versions_numerically("abc", "1.0"), None);
    }

    #[test]
    fn reconcile() {
        let r = reconcile_version_differences("1.2.3", "v1.2.3").unwrap();
        assert!(r.are_equal);
        let r = reconcile_version_differences("1.2.3", "1.2.4").unwrap();
        assert!(!r.are_equal);
        assert_eq!(r.version, "1.2.3");
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize_version_for_comparison("v1.2.3"), "1.2.3");
        assert_eq!(normalize_version_for_comparison("0.9.108 strip"), "0.9.108");
        assert_eq!(normalize_version_for_comparison("1.6.15-debug"), "1.6.15");
        assert_eq!(normalize_version_for_comparison("1.2.3-beta.1"), "1.2.3.beta.1");
        assert_eq!(normalize_version_for_comparison("1.2.3稳定版"), "1.2.3.稳定版");
    }

    #[test]
    fn installed_vs_remote() {
        assert!(installed_matches_remote("1.6.15-debug", "1.6.15"));
        assert!(!installed_matches_remote("1.6.15", "1.6.15-debug"));
        assert!(!installed_matches_remote("1.6.15-debug", "1.6.15-release"));
        assert!(installed_matches_remote("1.81", "beta-1.81"));
        assert!(installed_matches_remote("1.0.5+26090410", "1.0.5"));
        assert!(!installed_matches_remote("1.0.5", "1.0.5+2"));
    }

    #[test]
    fn rolling_tags() {
        assert!(is_pre_release_major_match("v151_beta", "151.0.7922.47"));
        assert!(!is_pre_release_major_match("v152_beta", "151.0.7922.47"));
        assert!(!is_pre_release_major_match("v151.0.1", "151.0.7922.47"));
    }

    #[test]
    fn tracked_reconciliation() {
        assert_eq!(
            reconcile_tracked_version(Some("v2.0"), None, "2.0", true, false),
            Some("2.0".into())
        );
        assert_eq!(reconcile_tracked_version(Some("2.0"), Some("2.0"), "2.0", true, false), None);
        assert_eq!(
            reconcile_tracked_version(Some("1.0"), Some("2.0"), "2.0", true, false),
            Some("2.0".into())
        );
    }

    #[test]
    fn updateable() {
        assert!(is_updateable(Some("1.0"), "1.1", None, true, false));
        assert!(!is_updateable(Some("1.1"), "1.1", None, true, false));
        assert!(!is_updateable(Some("1.2"), "1.1", None, true, false));
        assert!(is_updateable(Some("1.2"), "1.1", None, false, false));
        assert!(!is_updateable(Some("1.0"), "1.1", Some("1.1"), true, false));
        assert!(!is_updateable(None, "1.1", None, true, false));
    }
}
