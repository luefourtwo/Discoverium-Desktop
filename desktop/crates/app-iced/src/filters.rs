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

fn show_segment(
    s: &State,
    label: &str,
    count: usize,
    selected: bool,
    index: usize,
    last: usize,
    message: Message,
) -> controls::Button<'static> {
    let scale = s.look.scale;
    let style = s.look.style;
    let liquid = look::liquid(s);
    let material = look::material(s);
    let base = chip_skin(
        s,
        if selected {
            ButtonKind::Primary
        } else {
            ButtonKind::Normal
        },
    );
    let transparent = look::paint(Color::TRANSPARENT, color(s.look.palette.muted), 7.0, None);
    let line = color(if material {
        &s.look.roles.outline
    } else {
        s.look.palette.border
    });
    let radius = if material {
        scale.control_small / 2.0
    } else {
        style.radius_chip
    };
    let corners = border::Radius::default()
        .left(if index == 0 { radius } else { 0.0 })
        .right(if index == last { radius } else { 0.0 });
    let label = format!("{label}  {count}");
    button(
        s,
        container(text(s, label).size(scale.font_small)).center_y(scale.control_small),
    )
    .height(scale.control_small)
    .padding([0.0, scale.gap])
    .style(move |theme, status| {
        let mut skin = if liquid && !selected {
            transparent(theme, status)
        } else {
            base(theme, status)
        };
        if liquid {
            skin.border = border::rounded(7);
            if selected {
                skin.shadow = iced::Shadow {
                    color: Color::BLACK.scale_alpha(0.25),
                    offset: iced::Vector::new(0.0, 1.0),
                    blur_radius: 2.0,
                };
            }
        } else {
            skin.border = border::rounded(corners).width(1).color(line);
        }
        skin
    })
    .on_press(message)
}

/// The same spacing and margin in every style, so nothing moves when the
/// style changes; only Liquid fills the container.
fn show_spacing(s: &State) -> f32 {
    s.look.scale.gap / 4.0
}

fn show_group<'a>(s: &State, segments: iced::widget::Row<'a, Message>) -> Element<'a, Message> {
    let segments = segments.align_y(iced::Center).wrap();
    let fill = if look::liquid(s) { color(s.look.palette.text).scale_alpha(0.08) } else { iced::Color::TRANSPARENT };
    container(segments)
        .padding(s.look.scale.gap / 4.0)
        .style(move |_| container::Style::default().background(fill).border(border::rounded(9)))
        .into()
}

pub fn preview_show(s: &State) -> Element<'static, Message> {
    let segments = row(["All", "Updates", "Held"]
        .into_iter()
        .zip([3, 1, 0])
        .enumerate()
        .map(|(i, (label, count))| {
            show_segment(s, label, count, i == 0, i, 2, Message::Preview).into()
        }))
    .spacing(show_spacing(s));
    row![muted(s, "Show"), show_group(s, segments)]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center)
        .wrap()
        .into()
}

fn tag_choice(
    s: &State,
    label: &str,
    count: usize,
    selected: bool,
    message: Message,
) -> Element<'static, Message> {
    let gap = s.look.scale.gap;
    let (skin, ink) = look::tag_skin(s, label);
    container(
        checkbox(s, selected)
            .label(format!("{label}  {count}"))
            .on_toggle(move |_| message.clone()),
    )
    .center_y(s.look.scale.control_small)
    .padding([0.0, gap])
    .style(move |_| skin.color(ink))
    .into()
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
    let gap = s.look.scale.gap;
    let mut segments = row![show_segment(
        s,
        "All",
        keys.len(),
        picked.is_empty(),
        0,
        chips.len(),
        Message::Show(tab, None)
    )]
    .spacing(show_spacing(s));
    for (i, (spec, count)) in chips.iter().zip(counts).enumerate() {
        segments = segments.push(tip(
            s,
            show_segment(
                s,
                spec.label,
                count,
                picked.iter().any(|p| p == spec.key),
                i + 1,
                chips.len(),
                Message::Show(tab, Some(spec.key)),
            ),
            spec.tip,
        ));
    }
    let mut bar = row![muted(s, "Show"), show_group(s, segments)]
        .spacing(gap)
        .align_y(iced::Center);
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
    let change = move |filter| Message::Filter(search, filter);
    let mut bar = row![muted(s, "Tags")]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center);
    if !counts.counts.is_empty() || counts.untagged > 0 {
        let all = v::tags_select_all(&counts);
        let selected = all.tags.is_subset(&filter.tags) && (!all.untagged || filter.untagged);
        bar = bar.push(tip(
            s,
            checkbox(s, selected)
                .label("All")
                .on_toggle(move |checked| {
                    change(if checked {
                        all.clone()
                    } else {
                        v::tags_select_none(filter)
                    })
                }),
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
        bar = bar.push(tag_choice(
            s,
            tag,
            *count,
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
            tag_choice(
                s,
                "Untagged",
                counts.untagged,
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
