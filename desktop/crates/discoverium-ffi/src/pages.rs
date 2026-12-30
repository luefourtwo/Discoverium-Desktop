//! What the native front ends draw, worked out here so they only lay it out:
//! the Apps list rows and the Settings › Updates page.

use discoverium_core::service::{self, alerts, records, Backend};
use discoverium_core::view;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Ui = BTreeMap<String, Value>;

/// The Apps page: its rows (in the saved order), the Show chips and the status line.
pub fn apps(b: &Backend) -> Value {
    let mut s = b.snapshot();
    let groups = s.order_apps();
    let rows: Vec<Value> = s
        .apps
        .iter()
        .zip(groups)
        .map(|(a, group)| {
            let custom = |k: &str| a.setting_str(k).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
            let update = service::has_update(a);
            let health = discoverium_core::health::report_now(a, &s.ui);
            json!({
                "url": a.url,
                "os": a.platform,
                "name": custom("appName").unwrap_or_else(|| a.name.clone()),
                "author": custom("appAuthor").unwrap_or_else(|| a.author.clone()),
                "platform": view::os_label(a.platform),
                "installed": a.installed_version.clone().unwrap_or_default(),
                "latest": a.latest_version,
                "update": update,
                "held": a.held,
                "current": !a.latest_version.is_empty()
                    && a.installed_version.as_deref().is_some_and(|i| service::same_release(i, &a.latest_version)),
                "can_download": a.latest_asset.is_some(),
                "failure": a.last_check_error.clone().unwrap_or_else(|| {
                    if a.consecutive_failed_checks > 0 { "Update check failed".into() } else { String::new() }
                }),
                "tags": s.app_tags(a).tags,
                "group": group,
                "show": view::app_show_keys(a, update, health.has_issues()),
            })
        })
        .collect();
    json!({
        "apps": rows,
        "show": view::SHOW_APPS,
        "busy": s.busy,
        "status": s.status,
    })
}

/// The four styles, as Settings › Appearance lists them.
pub fn styles() -> Value {
    json!(view::STYLES)
}

/// A switch row.
fn toggle(ui: &Ui, key: &str, label: &str) -> Value {
    json!({
        "key": key, "kind": "toggle", "label": label,
        "help": view::setting_help(key),
        "on": ui.get(key).and_then(Value::as_bool).unwrap_or(false),
        "enabled": true,
    })
}

/// A drop-down row.
fn choice(key: &str, label: &str, choices: Vec<String>, index: usize) -> Value {
    json!({
        "key": key, "kind": "choice", "label": label,
        "help": view::setting_help(key),
        "choices": choices, "index": index,
        "enabled": true,
    })
}

/// Settings › Updates, as groups of rows: the same rows and order as Slint and Tauri.
pub fn updates_page(ui: &Ui) -> Value {
    let hours = ui.get(view::MIN_AGE_HOURS_KEY).and_then(Value::as_i64).unwrap_or(0);
    let every = records::interval_minutes(ui);
    let mut task = toggle(ui, records::SCHEDULED_TASK, "Check even when Discoverium is closed (Windows scheduled task)");
    // The switch makes a real Windows task; the prototype only shows it.
    task["enabled"] = json!(false);
    task["note"] = json!("Not in this prototype: use Slint or Tauri for this one.");
    let mut tray = toggle(ui, view::CLOSE_TO_TRAY, view::CLOSE_TO_TRAY_LABEL);
    tray["note"] = json!(view::CLOSE_TO_TRAY_NOTE);
    json!({
        "title": "Updates",
        "groups": [
            { "heading": "Versions", "rows": [
                toggle(ui, "show_prereleases", "Show pre-releases (betas, release candidates) in version lists"),
                choice(
                    view::MIN_AGE_HOURS_KEY,
                    view::MIN_AGE_HOURS_LABEL,
                    service::MIN_AGE_HOUR_OPTIONS.iter().map(|h| view::min_age_hours_label(*h)).collect(),
                    service::MIN_AGE_HOUR_OPTIONS.iter().position(|h| *h == hours).unwrap_or(0),
                ),
            ]},
            { "heading": "Checking", "rows": [
                choice(
                    records::CHECK_INTERVAL,
                    "Check for updates",
                    records::INTERVALS.iter().map(|(_, l)| l.to_string()).collect(),
                    records::INTERVALS.iter().position(|(m, _)| *m == every).unwrap_or(0),
                ),
                toggle(ui, records::CHECK_ON_START, "Check for updates when Discoverium opens"),
                task,
            ]},
            { "heading": "Notifications", "rows": [
                toggle(ui, alerts::NOTIFY_UPDATES, alerts::SWITCHES[0].1),
                toggle(ui, alerts::NOTIFY_ERRORS, alerts::SWITCHES[1].1),
                toggle(ui, alerts::NOTIFY_MISC, alerts::SWITCHES[2].1),
                toggle(ui, alerts::NOTIFY_DOWNLOADS, alerts::SWITCHES[3].1),
            ]},
            { "heading": view::CLOSE_TO_TRAY_HEADING, "rows": [tray] },
        ],
    })
}

/// Only the keys this page shows can be set through the library, and not the
/// scheduled task (it creates a real Windows task).
pub fn settable(key: &str) -> Result<(), String> {
    let pages = [updates_page(&Ui::new()), appearance_page(&Ui::new())];
    let row = pages
        .iter()
        .flat_map(|p| p["groups"].as_array().into_iter().flatten())
        .flat_map(|g| g["rows"].as_array().into_iter().flatten())
        .find(|r| r["key"] == key);
    match row {
        Some(r) if r["enabled"] == true => Ok(()),
        Some(_) => Err(format!("{key} can't be changed here")),
        None => Err(format!("{key} isn't a setting on this page")),
    }
}

/// Settings › Appearance: the style, the theme and the accent.
pub fn appearance_page(ui: &Ui) -> Value {
    let saved = |k: &str| ui.get(k).and_then(Value::as_str).unwrap_or("");
    let style = view::STYLES.iter().position(|s| s.key == saved("style")).unwrap_or(0);
    let theme = view::THEMES.iter().position(|t| t.key == saved("theme")).unwrap_or(0);
    let mut style_row = choice("style", view::STYLE_HEADING, view::STYLES.iter().map(|s| s.name.to_string()).collect(), style);
    style_row["help"] = json!(view::STYLE_NOTE);
    let theme_row = choice("theme", "Theme", view::THEMES.iter().map(|t| t.name.to_string()).collect(), theme);
    json!({
        "title": "Appearance",
        "groups": [
            { "heading": "Look", "rows": [style_row, theme_row] },
            { "heading": "Accent color", "rows": [{
                "key": "accent", "kind": "swatches", "label": "Accent",
                "help": view::setting_help("accent"),
                "choices": view::ACCENT_PRESETS,
                "value": saved("accent"),
                "enabled": true,
            }]},
        ],
    })
}

/// The value saved for choice `index` of a drop-down on these pages.
pub fn choice_value(key: &str, index: usize) -> Result<Value, String> {
    match key {
        "style" => view::STYLES.get(index).map(|s| json!(s.key)).ok_or_else(|| format!("no style {index}")),
        "theme" => view::THEMES.get(index).map(|t| json!(t.key)).ok_or_else(|| format!("no theme {index}")),
        _ => Ok(service::pref_value(key, index)),
    }
}
