//! The Misc page: scripts, mods and files watched in a repo.

use super::*;
use discoverium_core::service::misc::{MiscAction, MiscItem, OnUpdate, ON_UPDATE_CHOICES};
use settings::model;

fn on_index(o: OnUpdate) -> i32 {
    ON_UPDATE_CHOICES.iter().position(|(v, _)| *v == o).unwrap_or(0) as i32
}

fn on_update(i: i32) -> OnUpdate {
    ON_UPDATE_CHOICES.get(i.max(0) as usize).map_or(OnUpdate::Notify, |(v, _)| *v)
}

fn what_key(i: i32) -> &'static str {
    view::MISC_WHAT_CHOICES.get(i.max(0) as usize).map_or("release", |(k, _)| k)
}

fn row(m: &MiscItem) -> MiscRow {
    use discoverium_core::service::misc::What;
    let (branch, path, pre) = match &m.what {
        What::Release { prereleases } => (None, "", *prereleases),
        What::Tag => (None, "", false),
        What::Commit { branch } => (branch.as_deref(), "", false),
        What::File { branch, path } => (branch.as_deref(), path.as_str(), false),
    };
    let key = view::misc_what_key(&m.what);
    MiscRow {
        name: m.name.clone().into(),
        url: m.url.clone().into(),
        what_label: m.what.label().into(),
        status: view::misc_status(m).into(),
        has_update: m.has_update(),
        error: m.error.is_some(),
        on_index: on_index(m.on_update),
        apply_label: if m.on_update == OnUpdate::Replace { "Update the folder" } else { "Download" }.into(),
        what_index: view::MISC_WHAT_CHOICES.iter().position(|(k, _)| *k == key).unwrap_or(0) as i32,
        branch: branch.unwrap_or("").into(),
        path: path.into(),
        pre,
        folder: m.folder.as_ref().map(|f| f.display().to_string()).unwrap_or_default().into(),
        backups: model(
            m.backups
                .iter()
                .map(|b| {
                    let v = b.version.as_ref().map_or("unknown version", |r| r.label.as_str());
                    format!("{} · {v} · {}", b.at.format("%Y-%m-%d %H:%M UTC"), b.path.display()).into()
                })
                .collect(),
        ),
    }
}

pub(super) fn refresh(ui: &MainWindow, snap: &Snapshot) {
    let data = ui.global::<MiscData>();
    let rows: Vec<MiscRow> = snap.misc.iter().map(row).collect();
    let old = data.get_rows();
    if let Some(old) = old.as_any().downcast_ref::<VecModel<MiscRow>>() {
        update_rows(old, rows);
    }
}

pub(super) fn wire(ui: &MainWindow, backend: &Backend) {
    let data = ui.global::<MiscData>();
    data.set_rows(model(Vec::<MiscRow>::new()));
    data.set_intro(view::MISC_INTRO.into());
    data.set_current_help(view::MISC_CURRENT_HELP.into());
    data.set_what_choices(model(view::MISC_WHAT_CHOICES.iter().map(|(_, l)| (*l).into()).collect()));
    data.set_on_update_choices(model(ON_UPDATE_CHOICES.iter().map(|(_, l)| (*l).into()).collect()));
    let b = backend.clone();
    data.on_add(move |url, what, branch, path, pre, on, folder, current| {
        let folder = Some(folder.to_string()).filter(|f| !f.trim().is_empty()).map(Into::into);
        let current = Some(current.to_string()).filter(|c| !c.trim().is_empty());
        match b.add_misc(&url, view::misc_what(what_key(what), &branch, &path, pre), on_update(on), folder, current) {
            Ok(()) => SharedString::default(),
            Err(e) => e.to_string().into(),
        }
    });
    let b = backend.clone();
    data.on_edit(move |i, what, branch, path, pre, on, folder| {
        let what = view::misc_what(what_key(what), &branch, &path, pre);
        let folder = Some(folder.to_string()).filter(|f| !f.trim().is_empty()).map(Into::into);
        b.edit_misc(i.max(0) as usize, |m| {
            m.what = what;
            m.on_update = on_update(on);
            m.folder = folder;
        });
    });
    let b = backend.clone();
    data.on_action(move |i, action, backup| {
        let action = match action.as_str() {
            "apply" => MiscAction::Apply,
            "mark_seen" => MiscAction::MarkSeen,
            "remove" => MiscAction::Remove,
            "restore" => MiscAction::Restore { index: backup.max(0) as usize },
            _ => return,
        };
        b.misc_action(i.max(0) as usize, action);
    });
    let b = backend.clone();
    data.on_check(move |i| {
        let only = (i >= 0).then(|| b.misc_items().get(i as usize).map(|m| vec![m.url.clone()]).unwrap_or_default());
        b.check_misc(only);
    });
    data.on_pick_folder(|replace| {
        files::pick_folder_titled(if replace { "Pick the folder to keep up to date" } else { "Pick where to save the files" })
            .map(|p| p.display().to_string())
            .unwrap_or_default()
            .into()
    });
}
