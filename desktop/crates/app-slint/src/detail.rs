use super::*;
use discoverium_core::service::{app_key, HealthIgnore, LaunchKind};
use settings::model;

pub(super) fn refresh(ui: &MainWindow, snap: &Snapshot, selected: Option<&App>) {
    let data = ui.global::<DetailData>();
    let Some(app) = selected else {
        data.set_identity("".into());
        return;
    };
    let key = app_key(&app.url, app.platform);
    if data.get_identity() != key.as_str() {
        data.set_identity(key.as_str().into());
        data.set_show_versions(false);
        data.set_error("".into());
    }
    let r = health::report_now(app, &snap.ui);
    data.set_health(if r.has_issues() {
        format!("• {}", r.labels.join("\n• ")).into()
    } else {
        "".into()
    });
    data.set_ignored(if r.ignored {
        let how = if app.health.enabled {
            "for the current version"
        } else {
            "permanently"
        };
        format!("Update health checks are ignored for this app ({how}).").into()
    } else {
        "".into()
    });
    let overrides = view::HEALTH_CHECKS
        .iter()
        .map(|check| {
            let choices = view::health_override_choices(&snap.ui, check);
            let current = view::health_override(app, check);
            Choice {
                key: check.per_app.into(),
                checked: if check.options.is_empty() && current != "on" && current != "off" {
                    view::health_bool(&snap.ui, check)
                } else {
                    current == "on"
                },
                label: check.label.into(),
                index: choices
                    .iter()
                    .position(|(value, _)| value == &current)
                    .unwrap_or(0) as i32,
                choices: if check.options.is_empty() {
                    ModelRc::default()
                } else {
                    model(choices.into_iter().map(|(_, label)| label.into()).collect())
                },
                help: view::setting_help(check.global).into(),
                ..Default::default()
            }
        })
        .collect();
    let rows = data.get_overrides();
    if let Some(rows) = rows.as_any().downcast_ref::<VecModel<Choice>>() {
        update_rows(rows, overrides);
    }
    data.set_moved_to(app.pending_repo_rename_url.clone().unwrap_or_default().into());
    data.set_disabled(app.disabled);
    data.set_skipped(app.skipped_version.clone().unwrap_or_default().into());
    data.set_pinned(app.pinned);
    data.set_has_update(discoverium_core::service::has_update(app));
    data.set_installed_known(app.installed_version.is_some());
    let mut last = "";
    let src = discoverium_core::service::source_id(app);
    let opts: Vec<AppOpt> = view::APP_OPTIONS
        .iter()
        .filter(|o| o.applies_to(src))
        .map(|o| {
            let (on, text) = view::app_option_value(&app.settings, o);
            let first = o.section != last;
            last = o.section;
            AppOpt {
                key: o.key.into(),
                section: o.section.into(),
                label: o.label.into(),
                kind: o.kind.into(),
                help: o.help.into(),
                placeholder: o.placeholder.into(),
                on,
                index: o.choices.iter().position(|(v, _)| *v == text).unwrap_or(0) as i32,
                text: text.into(),
                choices: model(o.choices.iter().map(|(_, l)| (*l).into()).collect()),
                first,
            }
        })
        .collect();
    let rows = data.get_options();
    if let Some(rows) = rows.as_any().downcast_ref::<VecModel<AppOpt>>() {
        update_rows(rows, opts);
    }
    data.set_hold(if app.held {
        view::held_text(app.installed_version.as_deref()).into()
    } else {
        "".into()
    });
    let dl = snap.downloads.get(&key);
    data.set_file(
        dl.map(|dl| {
            let filename = dl
                .path
                .file_name()
                .map(|f| f.to_string_lossy())
                .unwrap_or_default();
            format!("Downloaded {}: {filename}", dl.version)
        })
        .unwrap_or_default()
        .into(),
    );
    data.set_checksum(
        dl.map(|dl| view::checksum_text(dl.verified))
            .unwrap_or_default()
            .into(),
    );
    data.set_installer(dl.is_some_and(|d| d.kind == LaunchKind::Installer));
    data.set_archive(dl.is_some_and(|d| d.kind == LaunchKind::Archive));
    data.set_can_hold(dl.is_some_and(|d| !app.held && d.version != app.latest_version));

    let pre = snap
        .ui
        .get("show_prereleases")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let list = snap.versions.get(&key);
    let releases: Vec<_> = list
        .into_iter()
        .flat_map(|v| v.items.iter())
        .filter(|v| pre || v.installed || !v.prerelease)
        .map(|v| {
            let mut summary = v
                .date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            if let Some(asset) = &v.asset {
                summary.push_str(&format!(" · {}", asset.name));
                if asset.digest.is_some() {
                    summary.push_str(" · checksum");
                }
            }
            VersionItem {
                version: v.version.as_str().into(),
                summary: summary.into(),
                no_file: v.no_file.as_deref().unwrap_or("").into(),
                tip: v
                    .asset
                    .as_ref()
                    .map_or_else(
                        || v.no_file.clone().unwrap_or_default(),
                        |a| format!("Download {}", a.name),
                    )
                    .into(),
                notes: v
                    .notes
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("No release notes.")
                    .into(),
                can_download: v.asset.is_some(),
                older: v.older,
                installed: v.installed,
                latest: v.latest,
                pre: v.prerelease,
            }
        })
        .collect();
    if !data.get_releases().iter().eq(releases.iter().cloned()) {
        data.set_releases(model(releases));
    }
    data.set_load_more(list.is_some_and(|v| !v.loading && v.more));
    data.set_loading(list.is_some_and(|v| v.loading));
    data.set_hidden_pre(
        !pre && list.is_some_and(|v| v.items.iter().any(|x| x.prerelease && !x.installed)),
    );
    let message = list.map_or("", |v| {
        if let Some(error) = &v.error {
            error
        } else if v.items.is_empty() {
            "No releases found."
        } else {
            ""
        }
    });
    data.set_release_info(message.into());
}

pub(super) fn wire(
    ui: &MainWindow,
    backend: &Backend,
    state: &Rc<RefCell<State>>,
    key_of: Rc<impl Fn(i32) -> Option<AppId> + 'static>,
    refresh: Rc<impl Fn() + 'static>,
) {
    let data = ui.global::<DetailData>();
    data.set_overrides(model(Vec::<Choice>::new()));
    data.set_options(model(Vec::<AppOpt>::new()));
    data.set_options_heading(view::APP_OPTIONS_HEADING.into());
    let b = backend.clone();
    let st = state.clone();
    data.on_set_option(move |key, on, text| {
        let Some(id) = st.borrow().selected.clone() else { return };
        let Some(o) = view::APP_OPTIONS.iter().find(|o| o.key == key.as_str()) else { return };
        // A choice sends its index as the text.
        let text = if o.kind == "choice" {
            text.parse::<usize>().ok().and_then(|i| o.choices.get(i)).map(|(v, _)| v.to_string()).unwrap_or_default()
        } else {
            text.to_string()
        };
        let value = view::app_option_save(o, on, &text).unwrap_or_default();
        b.set_app_settings(&[id], &[(key.to_string(), value)].into());
    });
    let b = backend.clone();
    let st = state.clone();
    data.on_app_action(move |action| {
        let Some(id) = st.borrow().selected.clone() else { return };
        use discoverium_core::service::AppAction as A;
        let a = match action.as_str() {
            "skip_version" => A::SkipVersion,
            "unskip_version" => A::UnskipVersion,
            "mark_updated" => A::MarkUpdated,
            "reset_install_status" => A::ResetInstallStatus,
            "disable" => A::Disable,
            "enable" => A::Enable,
            "pin" => A::Pin,
            "unpin" => A::Unpin,
            "accept_rename" => A::AcceptRename,
            "dismiss_rename" => A::DismissRename,
            _ => return,
        };
        b.app_action(&[id], a);
    });
    data.set_installer_tip(view::RUN_INSTALLER_TIP.into());
    data.set_rollback_installer(view::ROLLBACK_INSTALLER.into());
    data.set_rollback_settings(view::ROLLBACK_SETTINGS.into());
    let weak = ui.as_weak();
    let st = state.clone();
    let b = backend.clone();
    ui.on_versions(move |i| {
        let Some(id) = key_of(i) else { return };
        st.borrow_mut().selected = Some(id.clone());
        refresh();
        if let Some(ui) = weak.upgrade() {
            ui.global::<DetailData>().set_show_versions(true);
        }
        b.load_versions(&id.0, id.1, false);
    });
    let weak = ui.as_weak();
    let b = backend.clone();
    let st = state.clone();
    data.on_action(move |action, arg| {
        let Some((url, os)) = st.borrow().selected.clone() else {
            return;
        };
        match action.as_str() {
            "url" => {
                let _ = files::open_url(&url);
            }
            "version" => b.set_health_ignore(&[(url, os)], HealthIgnore::Version),
            "always" => b.set_health_ignore(&[(url, os)], HealthIgnore::Always),
            "restore" => b.set_health_ignore(&[(url, os)], HealthIgnore::Watch),
            "release" => b.set_hold(&url, os, false),
            "hold" => b.set_hold(&url, os, true),
            "open" => {
                let error = b
                    .open_download(&url, os)
                    .err()
                    .map(|e| e.to_string())
                    .unwrap_or_default();
                if let Some(ui) = weak.upgrade() {
                    ui.global::<DetailData>().set_error(error.into());
                }
            }
            "more" => b.load_versions(&url, os, true),
            "download" => b.download_version(&url, os, &arg),
            _ => {}
        }
    });
    let b = backend.clone();
    let st = state.clone();
    data.on_set_override(move |key, index| {
        let Some(id) = st.borrow().selected.clone() else {
            return;
        };
        let snap = b.snapshot();
        if let Some(check) = view::HEALTH_CHECKS
            .iter()
            .find(|c| c.per_app == key.as_str())
        {
            if let Some((value, _)) =
                view::health_override_choices(&snap.ui, check).get(index as usize)
            {
                let value = if value.is_empty() {
                    Default::default()
                } else {
                    value.clone().into()
                };
                b.set_app_settings(&[id], &[(key.to_string(), value)].into());
            }
        }
    });
}
