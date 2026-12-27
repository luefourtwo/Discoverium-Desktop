//! Apps, Search, and Installed lists and their controls.

use super::*;
use iced::widget::column;

fn group_editor<'a>(s: &State, editor: &'a GroupEditor, can_save: bool) -> Element<'a, Message> {
    let save = (can_save && !editor.name.trim().is_empty()).then_some(Message::SaveGroup);
    row![
        text_input(s, "Group name", &editor.name)
            .size(s.look.scale.font_small)
            .width(135)
            .on_input(Message::GroupNameChanged)
            .on_submit_maybe(save.clone()),
        button(s, text(s, "Save").size(s.look.scale.font_small)).on_press_maybe(save),
        chip(s, "Cancel".into(), false, Message::CancelGroup),
    ]
    .spacing(s.look.scale.gap * 4.0 / 8.0)
    .align_y(iced::Center)
    .into()
}

fn groups_bar(s: &State) -> Element<'_, Message> {
    let mut groups = row![muted(s, "Groups")]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center);
    if s.snap.groups.is_empty() {
        groups = groups.push(muted(
            s,
            "none yet: pick tags below, then save them as a group",
        ));
    }
    for g in &s.snap.groups {
        if let Some(editor) = s
            .group_editor
            .as_ref()
            .filter(|e| e.original.as_ref() == Some(&g.name))
        {
            groups = groups.push(group_editor(s, editor, true));
        } else {
            let scope = if g.match_all { "All" } else { "Any" };
            let tags = g.tags.iter().cloned().collect::<Vec<_>>().join(", ");
            groups = groups.push(
                row![
                    tip(
                        s,
                        chip(
                            s,
                            format!("★ {}", g.name),
                            s.active_group.as_ref() == Some(&g.name),
                            Message::SelectGroup(g.name.clone())
                        ),
                        format!("{scope} of: {tags}")
                    ),
                    tip(
                        s,
                        button(s, text(s, "✎"))
                            .padding(control_padding(s, [2, 5], s.look.scale.font_body))
                            .on_press(Message::OpenGroupEditor(Some(g.name.clone()))),
                        "Rename"
                    ),
                    tip(
                        s,
                        button(s, text(s, "✕"))
                            .padding(control_padding(s, [2, 5], s.look.scale.font_body))
                            .style(button_skin(s, ButtonKind::Danger))
                            .on_press(Message::DeleteGroup(g.name.clone())),
                        "Delete group"
                    ),
                ]
                .spacing(s.look.scale.gap * 2.0 / 8.0)
                .align_y(iced::Center),
            );
        }
    }
    let can_save = shared::tag_filter_active(&s.library_filter);
    if let Some(editor) = s.group_editor.as_ref().filter(|e| e.original.is_none()) {
        groups = groups.push(group_editor(s, editor, can_save));
    } else if can_save && s.active_group.is_none() {
        groups = groups.push(chip(
            s,
            "+ Save filter as group".into(),
            false,
            Message::OpenGroupEditor(None),
        ));
    }
    column![
        groups
            .padding([s.look.scale.gap / 2.0, s.look.scale.gap])
            .wrap(),
        divider(s)
    ]
    .width(Fill)
    .into()
}

fn row_tags(s: &State, tags: &TagSet, target: TagTarget) -> Element<'static, Message> {
    let mut chips = row![]
        .spacing(s.look.scale.gap * 4.0 / 8.0)
        .align_y(iced::Center);
    for tag in &tags.tags {
        let (skin, ink) = look::tag_skin(s, tag);
        let auto = tags.is_auto(tag);
        let label = text(s, tag.clone())
            .size(s.look.scale.font_small)
            .font(if auto {
                iced::Font {
                    style: iced::font::Style::Italic,
                    ..s.font
                }
            } else {
                s.font
            });
        let label = label.color(ink);
        chips = chips.push(
            container(
                row![
                    tip(s, label, if auto { "guessed" } else { "added by you" }),
                    tip(
                        s,
                        button(s, text(s, "×").size(s.look.scale.font_small).color(ink))
                            .height(Length::Shrink)
                            .padding([0.0, s.look.scale.gap / 2.0])
                            .style(flat_button_skin(s))
                            .on_press(Message::RemoveTag(target.clone(), tag.clone())),
                        "Remove tag"
                    ),
                ]
                .spacing(s.look.scale.gap * 2.0 / 8.0)
                .align_y(iced::Center),
            )
            .center_y(s.look.scale.control_small)
            .padding([0.0, s.look.scale.gap * 0.875])
            .style(move |_| skin),
        );
    }
    if let Some(editor) = s.tag_editor.as_ref().filter(|e| e.target == target) {
        let save = normalize(&editor.value).map(|_| Message::AddTag);
        chips = chips.push(
            row![
                look::small_input(s, "New tag", &editor.value)
                    .width(112)
                    .on_input(Message::TagChanged)
                    .on_submit_maybe(save.clone()),
                button(s, text(s, "Add"))
                    .padding(control_padding(s, [3, 6], s.look.scale.font_body))
                    .style(button_skin(s, ButtonKind::Primary))
                    .on_press_maybe(save),
                chip(s, "Cancel".into(), false, Message::CancelTag),
            ]
            .spacing(s.look.scale.gap * 4.0 / 8.0)
            .align_y(iced::Center),
        );
    } else {
        chips = chips.push(tip(
            s,
            chip(s, "+".into(), false, Message::OpenTagEditor(target.clone())),
            "Add a tag",
        ));
    }
    chips.push(tip(s, chip(s, "Guess tags".into(), false, Message::GuessTags(target)),
        "Guess again from the catalog, the name and (for apps) the repo's GitHub topics; tags you removed stay removed")).wrap().into()
}

fn bulk_tag_bar<'a>(
    s: &State,
    value: &'a str,
    count: usize,
    installed: bool,
) -> Element<'a, Message> {
    let can_edit = count > 0 && normalize(value).is_some();
    row![
        text(s, "Tags"),
        text_input(s, "tag", value)
            .width(164)
            .on_input(move |v| Message::BulkTagChanged(installed, v)),
        mini(s, "Add tag to selected")
            .on_press_maybe(can_edit.then_some(Message::BulkTags(installed, BulkTagAction::Add))),
        mini(s, "Remove tag from selected").style(button_skin(s, ButtonKind::Danger)).on_press_maybe(
            can_edit.then_some(Message::BulkTags(installed, BulkTagAction::Remove))
        ),
        tip(
            s, mini(s, "Guess tags for selected").on_press_maybe(
                (count > 0).then_some(Message::BulkTags(installed, BulkTagAction::Guess)),
            ),
            if installed { "" } else { "Guess again from the catalog and GitHub topics (one GitHub call per app); tags you removed stay removed" },
        ),
    ]
    .spacing(s.look.scale.gap)
    .align_y(iced::Center)
    .wrap()
    .into()
}

// Match the reference column proportions while reserving room for all three actions.
struct AppColumns {
    identity: f32,
    platform: f32,
    installed: f32,
    actions: f32,
}

fn app_columns(s: &State) -> AppColumns {
    let width = main_width(s).max(600.0);
    AppColumns {
        identity: (width * 0.215).max(135.0),
        platform: (width * 0.09).max(68.0),
        installed: (width * 0.115).max(88.0),
        actions: if width < 700.0 {
            166.0
        } else if s.look.compact {
            220.0
        } else {
            258.0
        },
    }
}

fn right_actions<'a>(
    actions: iced::widget::Row<'a, Message>,
    width: impl Into<Length>,
) -> Element<'a, Message> {
    container(actions.wrap().align_x(iced::Right))
        .width(width)
        .align_x(iced::Right)
        .into()
}

fn app_row<'a>(s: &'a State, app: &'a App) -> Element<'a, Message> {
    let key = app_id(app);
    let columns = app_columns(s);
    let gap = s.look.scale.gap;
    let picked = s.selected.as_ref() == Some(&key);
    let accent = color(&s.look.accent_text);
    let mut latest = row![text(
        s,
        if app.latest_version.is_empty() {
            "…"
        } else {
            &app.latest_version
        }
    )
    .wrapping(text_widget::Wrapping::WordOrGlyph)
    .color(if has_update(app) {
        accent
    } else {
        color(s.look.palette.text)
    })]
    .spacing(s.look.scale.gap * 4.0 / 8.0)
    .align_y(iced::Center);
    if has_update(app) {
        latest = latest.push(look::status_badge(s, "update", look::BadgeKind::Update));
    } else if app.consecutive_failed_checks == 0
        && app.installed_version.is_some()
        && !app.latest_version.is_empty()
    {
        latest = latest.push(look::status_badge(
            s,
            "up to date",
            look::BadgeKind::Current,
        ));
    }
    if app.consecutive_failed_checks > 0 {
        latest = latest.push(look::status_badge(
            s,
            "check failed",
            look::BadgeKind::Failed,
        ));
    }
    let report = health::report_now(app, &s.snap.ui);
    if health::global_bool(&s.snap.ui, health::SHOW_INDICATOR) && report.has_issues() {
        latest = latest.push(tip(
            s,
            mini(s, "health")
                .style(look::badge_skin(s, look::BadgeKind::Failed))
                .on_press(Message::Settings("health")),
            format!(
                "{}\n(click for Settings › Update health)",
                report.labels.join("\n")
            ),
        ));
    }
    let mut installed = row![text(s, app.installed_version.as_deref().unwrap_or("—"))]
        .spacing(s.look.scale.gap * 4.0 / 8.0)
        .align_y(iced::Center);
    if app.held {
        installed = installed.push(tip(
            s,
            badge(s, "held", true),
            "Held at this version: updates are hidden until you release it",
        ));
    }
    let mut actions = row![
        action(s, "Check").on_press(Message::Check(key.0.clone(), key.1)),
        tip(
            s,
            action(s, "Versions").on_press(Message::Versions(key.clone(), false)),
            "Pick a version to download, older ones included"
        ),
    ]
    .spacing(gap)
    .align_y(iced::Center);
    if app.latest_asset.is_some() {
        actions =
            actions.push(action(s, "Download").on_press(Message::Download(key.0.clone(), key.1)));
    }
    let tags = row_tags(
        s,
        &s.snap.app_tags(app),
        TagTarget::App {
            url: key.0.clone(),
            os: key.1,
        },
    );
    let selected = picked || s.app_selection.contains(&key);
    let ink = color(if look::material(s) && selected {
        &s.look.roles.on_secondary_container
    } else {
        s.look.palette.text
    });
    let name = button(s, bold(s, &app.name))
        .height(Length::Shrink)
        .padding(0)
        .style(look::paint(Color::TRANSPARENT, ink, 4.0, None))
        .on_press(Message::Select(Some(key.clone())));
    let center = row![
        checkbox(s, s.app_selection.contains(&key))
            .width(s.look.scale.switch_h)
            .on_toggle({
                let key = key.clone();
                move |on| Message::AppToggled(key.clone(), on)
            }),
        row![
            app_icon(
                s,
                s.backend.repo_icon_url(&app.url),
                &app.name,
                s.look.scale.icon_large as u32
            ),
            column![name, muted(s, &app.author), tags]
                .spacing(s.look.scale.gap * 3.0 / 8.0)
                .width(Fill),
        ]
        .spacing(gap)
        .align_y(iced::Center)
        .width(columns.identity),
        text(s, shared::os_label(app.platform)).width(columns.platform),
        installed.width(columns.installed).wrap(),
        container(latest.wrap()).width(Fill),
        right_actions(actions, columns.actions),
    ]
    .spacing(gap)
    .align_y(iced::Center);
    iced::widget::mouse_area(list_row(s, center, selected))
        .on_press(Message::Select(Some(key)))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

fn action<'a>(s: &State, label: &'a str) -> controls::Button<'a> {
    button(s, text(s, label))
}

fn app_selection_bar(s: &State) -> Element<'_, Message> {
    let count = selected_apps(s).len();
    if s.confirming_removal {
        let label = format!("Remove {count} apps from the list? Their files and installs stay.");
        return selection_box(
            s,
            row![
                text(s, label),
                button(s, text(s, "Remove"))
                    .style(button_skin(s, ButtonKind::Danger))
                    .on_press_maybe((count > 0).then_some(Message::RemoveSelected)),
                button(s, text(s, "Cancel")).on_press(Message::CancelRemoveSelected),
            ]
            .spacing(s.look.scale.gap)
            .align_y(iced::Center)
            .wrap(),
        );
    }
    let updates = shown_apps(s)
        .filter(|app| {
            s.app_selection.contains(&app_id(app)) && has_update(app) && app.latest_asset.is_some()
        })
        .count();
    let visible = shown_apps(s).count();
    let selection = row![
        muted(s, "Select"),
        checkbox(s, count > 0 && count == visible)
            .label("All")
            .on_toggle_maybe((visible > 0).then_some(|checked| Message::SelectApps {
                updates_only: false,
                checked
            })),
        mini(s, "None").on_press(Message::ClearApps),
        mini(s, "With updates").on_press(Message::SelectApps {
            updates_only: true,
            checked: true
        }),
        selection_label(s, count, s.app_selection.len(), false),
    ]
    .spacing(s.look.scale.gap * 6.0 / 8.0)
    .align_y(iced::Center);
    let actions = row![
        button(s, text(s, "Check selected"))
            .on_press_maybe((count > 0).then_some(Message::CheckSelected)),
        button(s, text(s, format!("Update selected ({updates})")))
            .on_press_maybe((updates > 0).then_some(Message::UpdateSelected)),
        button(s, text(s, "Download selected"))
            .on_press_maybe((count > 0).then_some(Message::DownloadSelected)),
        button(s, text(s, "Remove selected"))
            .style(button_skin(s, ButtonKind::Danger))
            .on_press_maybe((count > 0).then_some(Message::ConfirmRemoveSelected)),
    ]
    .spacing(s.look.scale.gap * 6.0 / 8.0)
    .align_y(iced::Center);
    selection_box(
        s,
        column![
            selection_line(s, selection, actions),
            bulk_tag_bar(s, &s.app_bulk_tag, count, false),
        ]
        .spacing(s.look.scale.gap * 10.0 / 8.0),
    )
}

fn selection_line<'a>(
    s: &State,
    left: iced::widget::Row<'a, Message>,
    actions: iced::widget::Row<'a, Message>,
) -> Element<'a, Message> {
    let gap = s.look.scale.gap;
    if main_width(s) < 570.0 {
        column![left.wrap(), right_actions(actions, Fill)]
            .spacing(gap)
            .into()
    } else {
        let top = gap / 2.0;
        row![
            container(left).padding(iced::Padding {
                top,
                ..iced::Padding::ZERO
            }),
            right_actions(actions, Fill),
        ]
        .spacing(gap)
        .into()
    }
}

fn selection_label(
    s: &State,
    count: usize,
    total: usize,
    search: bool,
) -> Element<'static, Message> {
    let hidden = total.saturating_sub(count);
    let label = muted(s, shared::selection_text(count, hidden));
    if hidden == 0 {
        label.into()
    } else {
        tip(
            s,
            label,
            if search {
                "Hidden results stay selected, but Add selected only adds the ones shown"
            } else {
                "Hidden rows stay selected, but actions only act on the ones shown"
            },
        )
    }
}

pub(super) fn apps_tab(s: &State) -> Element<'_, Message> {
    let gap = s.look.scale.gap;
    let mut add = action(s, "Add").on_press(Message::AddUrl);
    if look::material(s) {
        add = add.style(button_skin(s, ButtonKind::Primary));
    }
    let url = text_input(s, "A GitHub, GitLab or Codeberg project URL", &s.add_url)
        .on_input(Message::AddUrlChanged)
        .on_submit(Message::AddUrl)
        .id(iced::widget::Id::new("add-url"));
    let toolbar = row![
        action(s, "⟳ Check all").on_press(Message::CheckAll),
        url,
        add,
    ]
    .spacing(gap)
    .align_y(iced::Center);
    let mut body = column![toolbar, groups_bar(s), tag_bar(s), show_bar(s)].spacing(gap);
    if s.snap.apps.is_empty() {
        body = body.push(muted(s, "No apps tracked yet. Find some in Search, or add a GitHub, GitLab or Codeberg URL above."));
    } else {
        body = body.push(app_selection_bar(s));
        let mut shown = shown_apps(s).peekable();
        if shown.peek().is_none() {
            body = body.push(nothing_matches(s));
        } else {
            let columns = app_columns(s);
            let headings = row![
                space::horizontal().width(s.look.scale.switch_h),
                column_label(s, "App", columns.identity),
                column_label(s, "Platform", columns.platform),
                column_label(s, "Installed", columns.installed),
                column_label(s, "Latest", Fill),
                space::horizontal().width(columns.actions),
            ]
            .spacing(gap)
            .padding([0.0, s.look.scale.pad]);
            let rows = column(shown.map(|app| app_row(s, app)));
            let contents = column![container(headings).center_y(s.look.scale.control), rows];
            body = body.push(table(s, contents));
        }
    }
    // The scrollbar gets its own gutter instead of covering the right edge.
    scrollable(body.push(space::vertical().height(s.look.scale.row + s.look.scale.gap)))
        .id(iced::widget::Id::new("apps-scroll"))
        .spacing(gap / 2.0)
        .height(Fill)
        .into()
}

pub(super) fn search_tab(s: &State) -> Element<'_, Message> {
    let bar = row![
        text(s, "Platform"),
        pick_list(s, PLATFORMS, Some(s.platform), Message::PlatformSelected),
        look::search_input(s, "Search apps…", &s.query, false).on_input(Message::QueryChanged),
        muted(s, format!("{} apps", s.results.len())),
    ]
    .spacing(s.look.scale.gap)
    .align_y(iced::Center);
    let selected = selected_results(s).count();
    let selectable = shown_results(s)
        .filter(|(_, e)| !s.backend.is_tracked(e, s.platform.0))
        .count();
    let selection = row![
        muted(s, "Select"),
        checkbox(s, selected > 0 && selected == selectable)
            .label("All")
            .on_toggle_maybe((selectable > 0).then_some(Message::SelectSearchResults)),
        mini(s, "None").on_press(Message::ClearSearchResults),
        selection_label(s, selected, s.search_selection.len(), true),
    ]
    .spacing(s.look.scale.gap * 6.0 / 8.0)
    .align_y(iced::Center);
    let actions = row![button(s, text(s, "Add selected"))
        .style(button_skin(s, ButtonKind::Primary))
        .on_press_maybe((selected > 0).then_some(Message::AddSelected)),]
    .align_y(iced::Center);
    let selection = selection_box(s, selection_line(s, selection, actions));
    let items = shown_results(s).map(|(i, e)| -> Element<'_, Message> {
        let tracked = s.backend.is_tracked(e, s.platform.0);
        let name = bold(s, &e.name);
        let mut title = row![name].spacing(s.look.scale.gap * 6.0 / 8.0);
        if e.verified {
            title = title.push(
                text(s, "✔ verified")
                    .size(s.look.scale.font_small)
                    .color(color(&s.look.accent_text)),
            );
        }
        let picked = s.search_selection.contains(&e.name);
        let bg = row_fill(s, picked);
        let content = row![
            tip(
                s,
                checkbox(s, tracked || s.search_selection.contains(&e.name)).on_toggle_maybe(
                    (!tracked).then(|| {
                        let name = e.name.clone();
                        move |checked| Message::SearchResultToggled(name.clone(), checked)
                    })
                ),
                if tracked { "Already tracked" } else { "Select" }
            ),
            app_icon(
                s,
                s.backend.entry_icon_url(e),
                &e.name,
                (s.look.scale.icon_large * 2.0) as u32
            ),
            column![
                title,
                muted(s, e.author.clone().unwrap_or_default()).size(s.look.scale.font_small),
                text(s, &e.description),
                text(s, e.categories.join(", "))
                    .size(s.look.scale.font_small)
                    .color(color(s.look.palette.muted)),
            ]
            .spacing(s.look.scale.gap * 2.0 / 8.0)
            .width(Fill),
            if tracked {
                button(s, text(s, "Added"))
            } else {
                let add = button(s, text(s, "Add")).on_press(Message::AddEntry(i));
                if look::material(s) {
                    add.style(button_skin(s, ButtonKind::Primary))
                } else {
                    add
                }
            },
        ]
        .spacing(s.look.scale.gap * 10.0 / 8.0)
        .align_y(iced::Center);
        let skin = card_skin(s, 10.0);
        container(content)
            .padding(s.look.scale.gap)
            .width(Fill)
            .style(move |_| skin.background(bg))
            .into()
    });
    let mut body = column![bar, tag_bar(s), show_bar(s)].spacing(s.look.scale.gap);
    if !s.results.is_empty() && shown_results(s).next().is_none() {
        body = body.push(nothing_matches(s));
    }
    let gap = s.look.scale.gap;
    let columns = ((main_width(s) + gap) / (420.0 + gap)).floor().max(1.0) as usize;
    let mut cards = column![].spacing(gap).width(Fill);
    let mut items = items.peekable();
    while items.peek().is_some() {
        let mut line = row![].spacing(gap).width(Fill);
        for _ in 0..columns {
            if let Some(card) = items.next() {
                line = line.push(card);
            } else {
                line = line.push(space::horizontal().width(Fill));
            }
        }
        cards = cards.push(line);
    }
    body = body.push(selection).push(cards);
    // The scrollbar gets its own gutter instead of covering the right edge.
    scrollable(body)
        .spacing(s.look.scale.gap * 4.0 / 8.0)
        .height(Fill)
        .into()
}

const PROGRAM_WIDTH: Length = Length::FillPortion(2);
const REPOS_WIDTH: Length = Length::FillPortion(3);
const VERSION_WIDTH: u32 = 120;
fn installed_actions_width(s: &State) -> u32 {
    if main_width(s) < 760.0 {
        140
    } else {
        220
    }
}
const PROGRAM_CHECKBOX_WIDTH: u32 = 20;

fn repo_is_tracked(p: &InstalledRow, url: &str) -> bool {
    p.tracked.iter().any(|t| shared::same_repo(&t.url, url))
}

fn repo_candidate<'a>(
    s: &'a State,
    p: &InstalledRow,
    suggestion: &'a RepoSuggestion,
) -> Element<'a, Message> {
    let mut heading = row![text(s, &suggestion.url)
        .size(s.look.scale.font_small)
        .wrapping(text_widget::Wrapping::WordOrGlyph)
        .width(Fill),]
    .spacing(s.look.scale.gap * 6.0 / 8.0)
    .align_y(iced::Center);
    if suggestion.likely_official {
        heading = heading.push(badge(s, "likely official", false));
    }
    if !repo_is_tracked(p, &suggestion.url) {
        heading = heading.push(
            button(s, text(s, "Track").size(s.look.scale.font_small))
                .padding(control_padding(s, [2, 6], s.look.scale.font_small))
                .on_press(Message::LinkInstalled(
                    p.program.key.clone(),
                    suggestion.url.clone(),
                )),
        );
    }
    let origin = shared::origin_text(suggestion.origin);
    let metadata = suggestion
        .stars
        .map_or_else(|| origin.into(), |stars| format!("{origin} · ★ {stars}"));
    let mut info = column![
        heading,
        text(s, metadata)
            .size(s.look.scale.font_small)
            .color(color(s.look.palette.muted))
    ]
    .spacing(s.look.scale.gap * 2.0 / 8.0);
    if let Some(description) = &suggestion.description {
        info = info.push(
            text(s, description)
                .size(s.look.scale.font_small)
                .color(color(s.look.palette.muted))
                .wrapping(text_widget::Wrapping::WordOrGlyph),
        );
    }
    column![rule::horizontal(1), info]
        .spacing(s.look.scale.gap * 4.0 / 8.0)
        .into()
}

fn installed_row<'a>(s: &'a State, p: &'a InstalledRow) -> Element<'a, Message> {
    let key = &p.program.key;
    let open = s.installed.candidates_for.as_ref() == Some(key);
    let mut repos = column![]
        .spacing(s.look.scale.gap * 6.0 / 8.0)
        .width(REPOS_WIDTH);
    for link in &p.tracked {
        repos = repos.push(
            row![
                column![
                    text(
                        s,
                        if link.picked {
                            "Linked"
                        } else {
                            "Matched by name"
                        }
                    )
                    .size(s.look.scale.font_small)
                    .color(color(&s.look.accent_text)),
                    text(s, &link.url)
                        .size(s.look.scale.font_small)
                        .wrapping(text_widget::Wrapping::WordOrGlyph),
                ]
                .width(Fill),
                tip(
                    s,
                    button(s, text(s, "Remove").size(s.look.scale.font_small))
                        .padding(control_padding(s, [2, 6], s.look.scale.font_small))
                        .style(button_skin(s, ButtonKind::Danger))
                        .on_press(Message::Remove(link.url.clone(), s.backend.target().os)),
                    "Stop tracking this repo",
                ),
            ]
            .spacing(s.look.scale.gap * 6.0 / 8.0)
            .align_y(iced::Center),
        );
    }
    if p.tracked.is_empty() {
        if let Some(best) = &p.suggestion {
            repos = repos.push(column![
                text(s, &best.url)
                    .size(s.look.scale.font_small)
                    .wrapping(text_widget::Wrapping::WordOrGlyph),
                text(s, shared::origin_text(best.origin))
                    .size(s.look.scale.font_small)
                    .color(color(s.look.palette.muted)),
            ]);
        } else {
            repos = repos.push(
                text(
                    s,
                    if p.searched {
                        "No repo found online"
                    } else {
                        "No repo found"
                    },
                )
                .size(s.look.scale.font_small)
                .color(color(s.look.palette.muted)),
            );
        }
    }
    if open {
        if p.suggestions.is_empty() {
            repos = repos.push(
                text(
                    s,
                    if p.searched {
                        "No candidates."
                    } else {
                        "No candidates yet: try Find repo."
                    },
                )
                .size(s.look.scale.font_small)
                .color(color(s.look.palette.muted)),
            );
        } else {
            repos = repos.push(
                column(
                    p.suggestions
                        .iter()
                        .map(|suggestion| repo_candidate(s, p, suggestion)),
                )
                .spacing(s.look.scale.gap * 6.0 / 8.0),
            );
        }
    }
    if s.installed.edit_repo_for.as_ref() == Some(key) {
        let url = s.installed.repo_url.trim();
        let link = (!url.is_empty()).then(|| Message::LinkInstalled(key.clone(), url.into()));
        repos = repos.push(
            row![
                text_input(s, "https://github.com/owner/repo", &s.installed.repo_url)
                    .size(s.look.scale.font_small)
                    .on_input(Message::RepoUrlChanged)
                    .on_submit_maybe(link.clone()),
                button(s, text(s, "Link").size(s.look.scale.font_small))
                    .style(button_skin(s, ButtonKind::Primary))
                    .on_press_maybe(link),
                button(s, text(s, "Cancel").size(s.look.scale.font_small))
                    .on_press(Message::CancelRepo),
            ]
            .spacing(s.look.scale.gap * 4.0 / 8.0)
            .align_y(iced::Center),
        );
    }

    let mut actions = row![]
        .spacing(s.look.scale.gap)
        .align_y(iced::Center)
        .width(installed_actions_width(s));
    if let Some(best) = &p.suggestion {
        if best.likely_official && !repo_is_tracked(p, &best.url) {
            actions = actions.push(
                button(
                    s,
                    text(s, "Track official repo").size(s.look.scale.font_small),
                )
                .style(button_skin(s, ButtonKind::Primary))
                .on_press(Message::LinkInstalled(key.clone(), best.url.clone())),
            );
        }
    }
    actions = actions.push(
        button(
            s,
            text(
                s,
                if p.searched {
                    "Find again"
                } else {
                    "Find repo"
                },
            )
            .size(s.look.scale.font_small),
        )
        .on_press(Message::FindRepos(key.clone())),
    );
    if !p.suggestions.is_empty() {
        let label = format!(
            "{} ({})",
            if open { "Hide" } else { "Candidates" },
            p.suggestions.len()
        );
        actions = actions.push(
            button(s, text(s, label).size(s.look.scale.font_small))
                .on_press(Message::ToggleCandidates(key.clone())),
        );
    }
    let edit_label = if p.tracked.is_empty() {
        "Use another repo"
    } else {
        "Add another repo"
    };
    actions = actions.push(
        button(s, text(s, edit_label).size(s.look.scale.font_small))
            .on_press(Message::EditRepo(key.clone())),
    );
    if p.manual {
        actions = actions
            .push(
                button(s, text(s, "Edit").size(s.look.scale.font_small))
                    .on_press(Message::OpenManual(Some(key.clone()))),
            )
            .push(
                button(s, text(s, "Remove program").size(s.look.scale.font_small))
                    .style(button_skin(s, ButtonKind::Danger))
                    .on_press(Message::RemoveManual(key.clone())),
            );
    }

    let repo = p
        .tracked_url
        .as_deref()
        .or_else(|| p.suggestion.as_ref().map(|best| best.url.as_str()));
    let icon_url = repo.and_then(|url| s.backend.repo_icon_url(url));
    let name = bold(s, &p.program.name);
    let mut identity = column![
        name.wrapping(text_widget::Wrapping::WordOrGlyph),
        text(s, p.program.publisher.as_deref().unwrap_or_default())
            .size(s.look.scale.font_small)
            .color(color(if look::material(s) {
                &s.look.roles.on_surface_variant
            } else {
                s.look.palette.muted
            })),
    ]
    .width(Fill);
    if p.manual {
        identity = identity.push(badge(s, "manual", false));
    }
    let tags = row_tags(s, &p.tags, TagTarget::Program { key: key.clone() });
    let program = row![
        app_icon(s, icon_url, &p.program.name, s.look.scale.icon_large as u32),
        identity.push(tags),
    ]
    .spacing(s.look.scale.gap)
    .align_y(iced::Center)
    .width(PROGRAM_WIDTH);
    let content = row![
        checkbox(s, s.installed.selection.contains(key))
            .width(PROGRAM_CHECKBOX_WIDTH)
            .on_toggle(|checked| Message::ProgramToggled(key.clone(), checked)),
        program,
        text(s, p.program.version.as_deref().unwrap_or("—"))
            .wrapping(text_widget::Wrapping::WordOrGlyph)
            .width(VERSION_WIDTH),
        repos,
        actions.wrap().align_x(iced::Right),
    ]
    .spacing(s.look.scale.gap)
    .align_y(iced::Center);
    list_row(s, content, s.installed.selection.contains(key))
}

fn manual_form<'a>(s: &State, editor: &'a ManualEditor) -> Element<'a, Message> {
    let editing = editor.key.is_some();
    let save = (!editor.name.trim().is_empty() || (!editing && !editor.path.trim().is_empty()))
        .then_some(Message::SaveManual);
    container(
        column![
            row![
                text_input(s, "Path to the .exe or folder", &editor.path)
                    .on_input(|v| Message::ManualChanged(ManualField::Path, v))
                    .on_submit_maybe(save.clone()),
                button(s, text(s, "Pick .exe…")).on_press(Message::PickManualPath(true)),
                button(s, text(s, "Pick folder…")).on_press(Message::PickManualPath(false)),
            ]
            .spacing(s.look.scale.gap),
            row![
                text_input(s, "Name", &editor.name)
                    .on_input(|v| Message::ManualChanged(ManualField::Name, v))
                    .on_submit_maybe(save.clone()),
                text_input(
                    s,
                    "Version (read from the .exe when it has one)",
                    &editor.version
                )
                .on_input(|v| Message::ManualChanged(ManualField::Version, v)),
                text_input(s, "Publisher", &editor.publisher)
                    .on_input(|v| Message::ManualChanged(ManualField::Publisher, v)),
            ]
            .spacing(s.look.scale.gap),
            row![
                button(s, text(s, if editing { "Save" } else { "Add" }))
                    .style(button_skin(s, ButtonKind::Primary))
                    .on_press_maybe(save),
                button(s, text(s, "Cancel")).on_press(Message::CancelManual),
            ]
            .spacing(s.look.scale.gap),
        ]
        .spacing(s.look.scale.gap),
    )
    .padding(s.look.scale.gap)
    .style(box_skin(s))
    .into()
}

pub(super) fn installed_tab(s: &State) -> Element<'_, Message> {
    let gap = s.look.scale.gap;
    let shown = shown_programs(s);
    let count = shown.clone().count();
    let find: Element<_> = match s.snap.finding {
        Some((done, total)) => button(s, text(s, format!("Stop finding ({done}/{total})")))
            .style(button_skin(s, ButtonKind::Danger)).on_press(Message::StopFinding).into(),
        None => tip(s, button(s, text(s, "Find repos for all")).on_press(Message::FindReposAll),
            "Looks up repos for programs without one: homepage links first, then GitHub search (10 a minute)"),
    };
    let toolbar =
        row![
        action(s, "⟳ Rescan").on_press(Message::Rescan),
        find,
        look::search_input(s, "Filter installed programs…", &s.installed.query, false)
            .on_input(Message::InstalledQueryChanged),
        muted(s, format!("{count} programs")),
        tip(s, action(s, "+ Add program").on_press(Message::OpenManual(None)),
            "Add a program the scan missed (portable apps, programs without an uninstall entry)"),
    ]
        .spacing(gap)
        .align_y(iced::Center);
    let selected = selected_programs(s).len();
    let selection = row![
        muted(s, "Select"),
        checkbox(s, selected > 0 && selected == count)
            .label("All")
            .on_toggle_maybe(
                (count > 0)
                    .then_some(|checked| Message::SelectPrograms(InstalledSelection::All(checked)))
            ),
        mini(s, "None").on_press(Message::SelectPrograms(InstalledSelection::None)),
        mini(s, "With a repo").on_press(Message::SelectPrograms(InstalledSelection::WithRepo)),
        mini(s, "Untracked").on_press(Message::SelectPrograms(InstalledSelection::Untracked)),
        selection_label(s, selected, s.installed.selection.len(), false),
    ]
    .spacing(s.look.scale.gap * 6.0 / 8.0)
    .align_y(iced::Center);
    let find_actions = row![
        tip(s, button(s, text(s, "Find repo for selected"))
            .on_press_maybe((selected > 0 && s.snap.finding.is_none()).then_some(Message::FindSelected)),
            "Homepage links first, then GitHub search (10 a minute). Stop it with the Stop button above."),
        tip(s, checkbox(s, s.installed.include_all).label("Include all").on_toggle(Message::IncludeAll),
            "Also look up programs that already have a repo, and Windows, driver and runtime components (skipped by default)"),
    ].spacing(s.look.scale.gap * 6.0 / 8.0).align_y(iced::Center);
    let track = tip(s, button(s, text(s, "Track official repo for selected"))
            .on_press_maybe((selected > 0).then_some(Message::TrackSelected)),
            "Only installer links, catalog matches and repos marked likely official are tracked; the rest are skipped");
    let selection = selection_box(
        s,
        column![
            selection_line(s, selection, find_actions),
            track,
            bulk_tag_bar(s, &s.installed.bulk_tag, selected, true),
        ]
        .spacing(s.look.scale.gap),
    );
    let mut body = column![toolbar].spacing(gap);
    if let Some(editor) = &s.installed.manual {
        let title = if editor.key.is_some() {
            "Edit program"
        } else {
            "Add a program the scan missed"
        };
        body = body.push(panel(
            s,
            column![bold(s, title), manual_form(s, editor)].spacing(gap),
            false,
        ));
    }
    body = body.push(groups_bar(s)).push(tag_bar(s)).push(show_bar(s));
    if count == 0 {
        body = if s.installed.rows.is_empty() && s.installed.query.is_empty() {
            body.push(muted(s, "No installed programs found. (Detection works on Windows; macOS and Linux are coming.)"))
        } else {
            body.push(nothing_matches(s))
        };
    }
    body = body.push(selection);
    if count > 0 {
        let headings = row![
            space::horizontal().width(PROGRAM_CHECKBOX_WIDTH),
            column_label(s, "Program", PROGRAM_WIDTH),
            column_label(s, "Version", VERSION_WIDTH),
            column_label(s, "Repos", REPOS_WIDTH),
            space::horizontal().width(installed_actions_width(s)),
        ]
        .spacing(gap);
        let rows = column(shown.map(|p| installed_row(s, p)));
        let headings = container(headings)
            .center_y(s.look.scale.control)
            .padding([0.0, s.look.scale.pad]);
        let contents = column![headings, rows];
        body = body.push(table(s, contents));
    }
    // The scrollbar gets its own gutter instead of covering the right edge.
    scrollable(body)
        .spacing(s.look.scale.gap * 4.0 / 8.0)
        .height(Fill)
        .into()
}

fn table<'a>(s: &State, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    const MIN_WIDTH: f32 = 600.0;
    let body = look::card(s, body);
    if main_width(s) < MIN_WIDTH {
        scrollable(container(body).width(MIN_WIDTH))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new(),
            ))
            .width(Fill)
            .into()
    } else {
        body.into()
    }
}

fn column_label<'a>(s: &State, label: &'a str, width: impl Into<Length>) -> Element<'a, Message> {
    muted(s, label).width(width).into()
}

fn row_fill(s: &State, selected: bool) -> Color {
    let base = look::card_fill(s);
    if !selected {
        return base;
    }
    match s.look.style.key {
        "material" => color(&s.look.roles.secondary_container),
        "redmond" => tint(base, color(s.look.palette.text), 0.07),
        _ => tint(base, color(&s.look.accent), 0.18),
    }
}

fn list_row<'a>(
    s: &State,
    body: impl Into<Element<'a, Message>>,
    selected: bool,
) -> Element<'a, Message> {
    let fill = row_fill(s, selected);
    let ink = (look::material(s) && selected).then(|| color(&s.look.roles.on_secondary_container));
    let scale = s.look.scale;
    let content = row![
        space::horizontal().width(0).height(scale.row),
        container(body)
            .width(Fill)
            .padding([scale.gap / 2.0, scale.pad]),
    ]
    .align_y(iced::Center);
    column![
        look::hairline(s, 0),
        container(content)
            .width(Fill)
            .style(move |_| container::Style {
                text_color: ink,
                ..container::Style::default().background(fill)
            }),
    ]
    .into()
}
