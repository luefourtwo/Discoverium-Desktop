//! Core data types (port of upstream `lib/models/app.dart`, desktop-shaped).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::target::{AssetInfo, Os};

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: Option<u64>,
    /// Checksum the source publishes, e.g. "sha256:…" (GitHub asset digests).
    #[serde(default)]
    pub digest: Option<String>,
}

/// A release as reported by a source (upstream `APKDetails`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// Title of the release (GitHub release name, etc.).
    pub title: Option<String>,
    pub assets: Vec<Asset>,
    pub date: Option<DateTime<Utc>>,
    pub changelog: Option<String>,
    pub url: Option<String>,
    pub prerelease: bool,
    /// Newer releases the title filter left out (upstream
    /// `newerReleasesFilteredOut`), for Update health.
    #[serde(default)]
    pub newer_filtered_out: u32,
}

/// Name and author of an app as reported by a source.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppNames {
    pub author: String,
    pub name: String,
}

/// A tracked app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// Stable identifier (package id, winget id or a URL-derived id).
    pub id: String,
    /// Standardized source URL.
    pub url: String,
    pub author: String,
    pub name: String,
    /// The platform this entry tracks releases for.
    pub platform: Os,
    pub installed_version: Option<String>,
    pub latest_version: String,
    pub latest_asset: Option<Asset>,
    pub latest_asset_info: Option<AssetInfo>,
    /// Every file of the latest release (for choosing one by hand).
    #[serde(default)]
    pub release_assets: Vec<Asset>,
    pub skipped_version: Option<String>,
    pub release_date: Option<DateTime<Utc>>,
    pub changelog: Option<String>,
    pub release_url: Option<String>,
    pub last_update_check: Option<DateTime<Utc>>,
    /// Pinned to the top of the list (upstream `pinned`).
    pub pinned: bool,
    /// Held at the installed version ("Stay on this version"): no update
    /// badge, left out of bulk updates. Desktop-only, so it has its own key.
    #[serde(default)]
    pub held: bool,
    /// Update checks that failed in a row (upstream `consecutiveFailedChecks`).
    #[serde(default)]
    pub consecutive_failed_checks: u32,
    /// Why the last check failed, if it did.
    #[serde(default)]
    pub last_check_error: Option<String>,
    /// What Update health looks at, and whether it is ignored.
    #[serde(default)]
    pub health: HealthState,
    /// Where the source says the project moved (upstream
    /// `pendingRepoRenameUrl`), until the user accepts or dismisses it.
    #[serde(default)]
    pub pending_repo_rename_url: Option<String>,
    pub disabled: bool,
    pub categories: Vec<String>,
    /// Source-specific and common settings (upstream `additionalSettings`).
    pub settings: BTreeMap<String, serde_json::Value>,
}

impl App {
    pub fn setting_bool(&self, key: &str) -> bool {
        matches!(self.settings.get(key), Some(serde_json::Value::Bool(true)))
            || matches!(self.settings.get(key), Some(serde_json::Value::String(s)) if s == "true")
    }

    /// Like [`App::setting_bool`], but `default` when the key is missing (as
    /// upstream's form defaults do for apps added without the form).
    pub fn setting_bool_or(&self, key: &str, default: bool) -> bool {
        if self.settings.contains_key(key) { self.setting_bool(key) } else { default }
    }

    pub fn setting_str(&self, key: &str) -> Option<&str> {
        self.settings.get(key).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
    }

    pub fn track_only(&self) -> bool {
        self.setting_bool("trackOnly")
    }
}

/// Update health bookkeeping for an app (upstream keeps these on the app:
/// `latestVersionChangedAt`, `isArchived`, `newerReleasesFilteredOut`,
/// `updateHealthEnabled`, `updateHealthDismissedVersion`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HealthState {
    /// When the latest version last changed (first check counts).
    pub latest_version_changed_at: Option<DateTime<Utc>>,
    /// Whether the source says the repo is archived (or disabled).
    pub is_archived: Option<bool>,
    /// When `is_archived` was last asked (it costs a request).
    pub archived_checked_at: Option<DateTime<Utc>>,
    pub newer_releases_filtered_out: Option<u32>,
    /// Files that fit this platform equally well (more than one means the
    /// pick may be wrong).
    pub latest_candidates: u32,
    /// False: ignored permanently.
    pub enabled: bool,
    /// Ignored while the latest version is this one.
    pub dismissed_version: Option<String>,
}

impl Default for HealthState {
    fn default() -> Self {
        HealthState {
            latest_version_changed_at: None,
            is_archived: None,
            archived_checked_at: None,
            newer_releases_filtered_out: None,
            latest_candidates: 0,
            enabled: true,
            dismissed_version: None,
        }
    }
}
