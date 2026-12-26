//! OS integration: installed-app detection and installers.
//!
//! Replaces upstream's Android `installers/` and `MainActivity.kt`.

pub mod installed;

pub mod files;

pub mod secrets;

pub mod instance;

/// "sha, date" of the build, plus "(with local changes)" (see build.rs).
pub const BUILD: &str = env!("DISCOVERIUM_BUILD");
