use super::*;

pub(super) fn show_bar<'a>(
    ui: &MainWindow,
    snap: &Snapshot,
    tab: &str,
    chips: &[view::ShowChip],
    keys: impl Iterator<Item = &'a [&'static str]>,
    other_filters: bool,
) -> Vec<String> {
    let picked = view::show_picked(&snap.ui, tab);
    let mut total = 0;
    let counts = view::show_counts(chips, keys.inspect(|_| total += 1));
    let mut rows = vec![FilterChip {
        label: "All".into(),
        count: total.to_string().into(),
        selected: picked.is_empty(),
        enabled: true,
        ..Default::default()
    }];
    rows.extend(chips.iter().zip(counts).map(|(chip, count)| FilterChip {
        tag: chip.key.into(),
        label: chip.label.into(),
        count: count.to_string().into(),
        tip: chip.tip.into(),
        selected: picked.iter().any(|k| k == chip.key),
        enabled: true,
        ..Default::default()
    }));
    let rows = ModelRc::new(VecModel::from(rows));
    let active = !picked.is_empty() || other_filters;
    match tab {
        "apps" => {
            ui.set_apps_show(rows);
            ui.set_apps_filtered(active);
        }
        "installed" => {
            ui.set_installed_show(rows);
            ui.set_installed_filtered(active);
        }
        _ => {
            ui.set_search_show(rows);
            ui.set_search_filtered(active);
        }
    }
    picked
}

pub(super) fn matching_group<'a>(groups: &'a [Group], filter: &TagFilter) -> Option<&'a str> {
    if !view::tag_filter_active(filter) {
        return None;
    }
    groups
        .iter()
        .find(|g| {
            g.tags == filter.tags
                && g.match_all == filter.match_all
                && g.untagged == filter.untagged
        })
        .map(|g| g.name.as_str())
}

pub(super) fn chips(info: &view::TagCounts, f: &TagFilter, expanded: bool) -> Vec<FilterChip> {
    let mut rows = Vec::new();
    let mut add =
        |action, tag: &str, label: String, tip: &str, selected, enabled, count: Option<usize>| {
            rows.push(FilterChip {
                action,
                tag: tag.into(),
                label: label.into(),
                count: count.map(|n| n.to_string()).unwrap_or_default().into(),
                tip: tip.into(),
                selected,
                enabled,
            });
        };
    if !info.counts.is_empty() || info.untagged > 0 {
        add(
            FilterAction::All,
            "",
            "All".into(),
            "Pick every tag here (and Untagged), then click off the ones you don't want",
            false,
            true,
            None,
        );
        add(
            FilterAction::None,
            "",
            "None".into(),
            "Clear the tag filter (Show and text filters stay)",
            false,
            view::tag_filter_active(f),
            None,
        );
    }
    let tags = view::visible_tags(info, f, view::TAG_ROW_LIMIT, expanded);
    for (tag, count) in &tags {
        add(
            FilterAction::ToggleTag,
            tag,
            tag.clone(),
            "",
            f.tags.contains(tag),
            true,
            Some(*count),
        );
    }
    if tags.is_empty() {
        add(
            FilterAction::Noop,
            "",
            "no tags yet".into(),
            "",
            false,
            false,
            None,
        );
    }
    if expanded || tags.len() < info.counts.len() {
        let label = if expanded {
            "Fewer".into()
        } else {
            format!("+{} more", info.counts.len() - tags.len())
        };
        add(FilterAction::Expand, "", label, "", false, true, None);
    }
    if info.untagged > 0 || f.untagged {
        add(
            FilterAction::Untagged,
            "",
            "Untagged".into(),
            "Items without any tag",
            f.untagged,
            true,
            Some(info.untagged),
        );
    }
    if f.tags.len() > 1 {
        add(
            FilterAction::ToggleMode,
            "",
            if f.match_all {
                "All of these"
            } else {
                "Any of these"
            }
            .into(),
            "Switch between items with all of the picked tags and items with any of them",
            false,
            true,
            None,
        );
    }
    if view::tag_filter_active(f) {
        add(
            FilterAction::Noop,
            "",
            format!("{} picked", f.tags.len() + usize::from(f.untagged)),
            "",
            false,
            false,
            None,
        );
    }
    rows
}

pub(super) fn change(
    filter: &mut TagFilter,
    info: &view::TagCounts,
    expanded: &mut bool,
    action: FilterAction,
    tag: &str,
) {
    match action {
        FilterAction::All => *filter = view::tags_select_all(info),
        FilterAction::None => *filter = view::tags_select_none(filter),
        FilterAction::Untagged => filter.untagged = !filter.untagged,
        FilterAction::Expand => *expanded = !*expanded,
        FilterAction::ToggleMode => filter.match_all = !filter.match_all,
        FilterAction::ToggleTag => {
            if !filter.tags.remove(tag) {
                filter.tags.insert(tag.to_owned());
            }
        }
        FilterAction::Noop => {}
    }
}
