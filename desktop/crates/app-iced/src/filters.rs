use super::*;
use crate::shared as v;

impl Tab {
    pub fn key(self) -> &'static str {
        match self {
            Self::Apps => "apps",
            Self::Search => "search",
            Self::Installed => "installed",
            Self::Settings => "settings",
        }
    }

    fn chips(self) -> &'static [v::ShowChip] {
        match self {
            Self::Apps => &v::SHOW_APPS,
            Self::Search => &v::SHOW_SEARCH,
            Self::Installed => &v::SHOW_INSTALLED,
            Self::Settings => &[],
        }
    }
}

pub fn apps_base(s: &State) -> impl Iterator<Item = &App> {
    s.snap
        .apps
        .iter()
        .filter(|app| s.library_filter.matches(&s.snap.app_tags(app).tags))
}

pub fn programs_base(s: &State) -> impl Iterator<Item = &InstalledRow> + Clone {
    s.installed
        .rows
        .iter()
        .filter(|p| s.library_filter.matches(&p.tags.tags))
}

pub fn results_base(s: &State) -> impl Iterator<Item = (usize, &CatalogEntry)> {
    s.results
        .iter()
        .enumerate()
        .filter(|(_, e)| s.search_filter.matches(&entry_tags(e)))
}

pub fn app_keys(s: &State, a: &App) -> Vec<&'static str> {
    v::app_show_keys(
        a,
        has_update(a),
        health::report_now(a, &s.snap.ui).has_issues(),
    )
}

pub fn search_keys(s: &State, e: &CatalogEntry) -> Vec<&'static str> {
    v::search_show_keys(s.backend.is_tracked(e, s.platform.0))
}

pub fn shown_programs(s: &State) -> impl Iterator<Item = &InstalledRow> + Clone {
    let picked = v::show_picked(&s.snap.ui, "installed");
    programs_base(s).filter(move |p| v::show_passes(&picked, &v::installed_show_keys(p)))
}

pub fn shown_apps(s: &State) -> impl Iterator<Item = &App> {
    let picked = v::show_picked(&s.snap.ui, "apps");
    apps_base(s).filter(move |a| v::show_passes(&picked, &app_keys(s, a)))
}

pub fn shown_results(s: &State) -> impl Iterator<Item = (usize, &CatalogEntry)> {
    let picked = v::show_picked(&s.snap.ui, "search");
    results_base(s).filter(move |(_, e)| v::show_passes(&picked, &search_keys(s, e)))
}

pub fn selected_apps(s: &State) -> Vec<AppId> {
    shown_apps(s)
        .map(app_id)
        .filter(|id| s.app_selection.contains(id))
        .collect()
}

pub fn selected_programs(s: &State) -> Vec<String> {
    shown_programs(s)
        .map(|p| &p.program.key)
        .filter(|key| s.installed.selection.contains(*key))
        .cloned()
        .collect()
}

pub fn selected_results(s: &State) -> impl Iterator<Item = &CatalogEntry> {
    shown_results(s)
        .map(|(_, e)| e)
        .filter(|e| s.search_selection.contains(&e.name) && !s.backend.is_tracked(e, s.platform.0))
}

fn counted_chip(
    s: &State,
    label: &str,
    count: usize,
    italic: bool,
    selected: bool,
    message: Message,
) -> controls::Button<'static> {
    let style = if italic {
        iced::font::Style::Italic
    } else {
        iced::font::Style::Normal
    };
    let m = look::material(s);
    let count_color = if m {
        color(if selected {
            &s.look.roles.on_secondary_container
        } else {
            &s.look.roles.on_surface_variant
        })
    } else if selected {
        color(s.look.on_accent).scale_alpha(0.8)
    } else {
        color(s.look.palette.muted)
    };
    let scale = s.look.scale;
    let caption = row![
        look::chip_check(s, selected),
        text(s, label.to_owned())
            .size(scale.font_small)
            .font(iced::Font { style, ..s.font }),
        text(s, count.to_string())
            .size(scale.font_small)
            .color(count_color),
    ]
    .spacing(scale.gap / 2.0)
    .align_y(iced::Center);
    button(s, container(caption).center_y(scale.control_small))
        .height(scale.control_small)
        .padding([0.0, scale.gap])
        .style(chip_skin(
            s,
            if selected {
                ButtonKind::Primary
            } else {
                ButtonKind::Normal
            },
        ))
        .on_press(message)
}

pub fn show_bar(s: &State) -> Element<'_, Message> {
    let tab = s.tab;
    let keys: Vec<_> = match tab {
        Tab::Apps => apps_base(s).map(|a| app_keys(s, a)).collect(),
        Tab::Installed => programs_base(s).map(v::installed_show_keys).collect(),
        Tab::Search => results_base(s).map(|(_, e)| search_keys(s, e)).collect(),
        Tab::Settings => Vec::new(),
    };
    let picked = v::show_picked(&s.snap.ui, tab.key());
    let chips = tab.chips();
    let counts = v::show_counts(chips, keys.iter().map(Vec::as_slice));
    let mut bar = row![
        muted(s, "Show"),
        counted_chip(
            s,
            "All",
            keys.len(),
            false,
            picked.is_empty(),
            Message::Show(tab, None)
        ),
    ]
    .spacing(s.look.scale.gap)
    .align_y(iced::Center);
    for (spec, count) in chips.iter().zip(counts) {
        bar = bar.push(tip(
            s,
            counted_chip(
                s,
                spec.label,
                count,
                false,
                picked.iter().any(|p| p == spec.key),
                Message::Show(tab, Some(spec.key)),
            ),
            spec.tip,
        ));
    }
    let filter = if tab == Tab::Search {
        &s.search_filter
    } else {
        &s.library_filter
    };
    if !picked.is_empty()
        || v::tag_filter_active(filter)
        || (tab == Tab::Installed && !s.installed.query.is_empty())
        || (tab == Tab::Search && !s.query.is_empty())
    {
        bar = bar.push(tip(
            s,
            button(s, text(s, "Clear filters")).on_press(Message::ClearFilters(tab)),
            "Show everything: clears Show, tag and text filters",
        ));
    }
    bar.wrap().into()
}

pub fn tag_bar(s: &State) -> Element<'_, Message> {
    let tab = s.tab;
    let search = tab == Tab::Search;
    let filter = if search {
        &s.search_filter
    } else {
        &s.library_filter
    };
    let counts = match tab {
        Tab::Apps => {
            let tags: Vec<_> = s.snap.apps.iter().map(|a| s.snap.app_tags(a)).collect();
            v::tag_counts(tags.iter().map(|t| &t.tags))
        }
        Tab::Installed => v::tag_counts(s.installed.rows.iter().map(|p| &p.tags.tags)),
        Tab::Search => {
            let tags: Vec<_> = s.results.iter().map(entry_tags).collect();
            v::tag_counts(tags.iter())
        }
        Tab::Settings => v::TagCounts::default(),
    };
    let expanded = s.tags_expanded.contains(&tab);
    let visible = v::visible_tags(&counts, filter, v::TAG_ROW_LIMIT, expanded);
    let more = counts.counts.len() - visible.len();
    let change = |filter| Message::Filter(search, filter);
    let mut bar = row![muted(s, "Tags")]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center);
    if !counts.counts.is_empty() || counts.untagged > 0 {
        bar = bar.push(tip(
            s,
            chip(s, "All".into(), false, change(v::tags_select_all(&counts))),
            "Pick every tag here (and Untagged), then click off the ones you don't want",
        ));
        let clear = mini(s, "None").style(chip_skin(s, ButtonKind::Normal));
        bar = bar.push(tip(
            s,
            clear.on_press_maybe(
                v::tag_filter_active(filter).then(|| change(v::tags_select_none(filter))),
            ),
            "Clear the tag filter (Show and text filters stay)",
        ));
    }
    if visible.is_empty() {
        bar = bar.push(muted(s, "no tags yet"));
    }
    for (tag, count) in visible {
        let mut next = filter.clone();
        if !next.tags.remove(tag) {
            next.tags.insert(tag.clone());
        }
        bar = bar.push(counted_chip(
            s,
            tag,
            *count,
            false,
            filter.tags.contains(tag),
            change(next),
        ));
    }
    if counts.counts.len() > v::TAG_ROW_LIMIT {
        let label = if expanded {
            "Fewer".into()
        } else {
            format!("+{more} more")
        };
        bar = bar.push(chip(s, label, false, Message::ExpandTags(tab)));
    }
    if counts.untagged > 0 || filter.untagged {
        let mut next = filter.clone();
        next.untagged = !next.untagged;
        bar = bar.push(tip(
            s,
            counted_chip(
                s,
                "Untagged",
                counts.untagged,
                true,
                filter.untagged,
                change(next),
            ),
            "Items without any tag",
        ));
    }
    if filter.tags.len() > 1 {
        let mut next = filter.clone();
        next.match_all = !next.match_all;
        bar = bar.push(tip(
            s,
            chip(
                s,
                if filter.match_all {
                    "All of these"
                } else {
                    "Any of these"
                }
                .into(),
                false,
                change(next),
            ),
            "Switch between items with all of the picked tags and items with any of them",
        ));
    }
    let picked = filter.tags.len() + usize::from(filter.untagged);
    if picked > 0 {
        bar = bar.push(muted(s, format!("{picked} picked")));
    }
    bar.wrap().into()
}

pub fn nothing_matches(s: &State) -> Element<'_, Message> {
    panel(
        s,
        row![
            text(s, "Nothing matches these filters."),
            button(s, text(s, "Clear filters")).on_press(Message::ClearFilters(s.tab)),
        ]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center)
        .wrap(),
        false,
    )
}
