//! The build line Settings › About shows in every front end: commit, its
//! date, and "(with local changes)" when the desktop folder differs from it.
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let sha = git(&["rev-parse", "--short=8", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let date = git(&["log", "-1", "--format=%cs"]).unwrap_or_default();
    // The whole desktop workspace, not just this crate.
    let dirty = git(&["status", "--porcelain", "--untracked-files=no", "--", "../.."]).is_some_and(|s| !s.is_empty());
    let mut info = if date.is_empty() { sha } else { format!("{sha}, {date}") };
    if dirty {
        info.push_str(" (with local changes)");
    }
    println!("cargo:rustc-env=DISCOVERIUM_BUILD={info}");
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        println!("cargo:rerun-if-changed={dir}/index");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
