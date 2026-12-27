use super::*;
use discoverium_core::service::{app_key, LaunchKind};
use iced::widget::column;

#[derive(Default)]
pub struct DetailState {
    pub versions: bool,
    pub overrides: bool,
    pub rollback: Option<String>,
    pub notes: Option<String>,
    pub open_error: String,
}

pub fn view<'a>(s: &'a State, app: &'a App) -> Element<'a, Message> {
    let id = app_id(app);
    let gap = s.look.density.gap;
    let mut actions = row![].spacing(gap).align_y(iced::Center);
    if app.latest_asset.is_some() {
        actions = actions.push(
            // The arrow from Segoe UI Symbol: the default fallback picks the
            // colour emoji.
            button(s, row![text("⬇").font(iced::Font::with_name("Segoe UI Symbol")), text("Download")].spacing(4))
                .style(button_skin(s, ButtonKind::Primary, 6.0))
                .on_press(Message::Download(id.0.clone(), id.1)),
        );
    }
    actions = actions
        .push(button(s, "Check").on_press(Message::Check(id.0.clone(), id.1)))
        .push(tip(button(s, "Guess tags").on_press(Message::GuessTags(TagTarget::App { url: id.0.clone(), os: id.1 })),
            "Guess again from the catalog and the repo's GitHub topics; tags you removed stay removed"))
        .push(
            button(s, "Versions")
                .style(button_skin(s, if s.detail.versions { ButtonKind::Primary } else { ButtonKind::Normal }, 6.0))
                .on_press(Message::ToggleVersions(id.clone())),
        )
        .push(button(s, "Remove").style(button_skin(s, ButtonKind::Danger, 6.0)).on_press(Message::Remove(id.0.clone(), id.1)));

    let facts = [
        ("Platform", shared::os_label(app.platform).into()),
        (
            "Installed",
            app.installed_version
                .clone()
                .unwrap_or_else(|| "not installed".into()),
        ),
        ("Latest", app.latest_version.clone()),
        (
            "Released",
            app.release_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
        ),
        ("Download", shared::asset_text(app)),
    ];
    let facts = column(facts.into_iter().map(|(key, value)| {
        row![
            muted(s, key).width(66),
            text(value)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Fill)
        ]
        .spacing(gap)
        .into()
    }))
    .spacing(7);
    let mut body = column![
        row![
            app_icon(s, s.backend.repo_icon_url(&app.url), &app.name, 64),
            bold(&app.name).size(20).width(Fill),
            button(s, "✕")
                .padding([3, 7])
                .style(button_style::text)
                .on_press(Message::Select(None)),
        ]
        .spacing(gap)
        .align_y(iced::Center),
        column![
            muted(s, format!("by {}", app.author)),
            linked_text(s, "", &app.url, app.url.clone(), s.look.density.font),
        ]
        .spacing(2),
        facts,
        actions.wrap(),
        health_box(s, app),
    ]
    .spacing(gap);
    if app.held {
        body = body.push(panel(
            s,
            column![
                text(shared::held_text(app.installed_version.as_deref())),
                button(s, "Release hold").on_press(Message::Hold(id.clone(), false)),
            ]
            .spacing(gap),
            true,
        ));
    }
    if let Some(dl) = s.snap.downloads.get(&app_key(&id.0, id.1)) {
        let file = dl
            .path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        let opener = button(
            s,
            if dl.kind == LaunchKind::Installer {
                "Run installer"
            } else {
                "Show in folder"
            },
        )
        .on_press(Message::OpenDownload(id.clone()));
        let mut open = row![].spacing(gap).align_y(iced::Center);
        if dl.kind == LaunchKind::Installer {
            open = open.push(tip(
                opener.style(button_skin(s, ButtonKind::Primary, 6.0)),
                shared::RUN_INSTALLER_TIP,
            ));
        } else {
            open = open.push(opener);
        }
        if dl.kind == LaunchKind::Archive {
            open = open.push(muted(
                s,
                "Portable: unpack it where you like; nothing to install.",
            ));
        }
        if !app.held && dl.version != app.latest_version {
            open = open.push(tip(
                button(s, "Stay on this version").on_press(Message::Hold(id.clone(), true)),
                "Hide the update badge for this app until you release it",
            ));
        }
        let mut downloaded = column![
            bold(format!("Downloaded {}: {file}", dl.version)),
            muted(s, shared::checksum_text(dl.verified)),
            open.wrap(),
        ]
        .spacing(gap);
        if !s.detail.open_error.is_empty() {
            downloaded = downloaded.push(panel(s, text(&s.detail.open_error), true));
        }
        body = body.push(panel(s, downloaded, false));
    }
    body = if s.detail.versions {
        body.push(versions(s, app))
    } else {
        body.push(bold("Changelog").size(16)).push(panel(
            s,
            notes(app.changelog.as_deref().unwrap_or("—")),
            false,
        ))
    };
    let surface = color(s.look.palette.surface);
    let line = color(s.look.palette.line);
    container(scrollable(body.padding([14.0, s.look.density.main_pad_x])).height(Fill))
        .width(detail_width(s))
        .height(Fill)
        .style(move |_| {
            container::Style::default()
                .background(surface)
                .border(border::rounded(0).width(1).color(line))
        })
        .into()
}

fn health_box<'a>(s: &'a State, app: &'a App) -> Element<'a, Message> {
    let id = app_id(app);
    let hr = health::report_now(app, &s.snap.ui);
    let gap = s.look.density.gap;
    let mut body = column![].spacing(gap);
    if hr.has_issues() {
        let labels = column(hr.labels.into_iter().map(|l| text(format!("• {l}")).into()));
        body = body.push(panel(
            s,
            column![
                row![
                    bold("Update health"),
                    button(s, "Open in Settings")
                        .style(button_style::text)
                        .on_press(Message::Settings("health"))
                ]
                .spacing(gap)
                .align_y(iced::Center)
                .wrap(),
                labels,
                row![
                    button(s, "Ignore for this version").on_press(Message::HealthIgnore(
                        vec![id.clone()],
                        HealthIgnore::Version
                    )),
                    button(s, "Ignore permanently").on_press(Message::HealthIgnore(
                        vec![id.clone()],
                        HealthIgnore::Always
                    )),
                ]
                .spacing(gap)
                .wrap(),
            ]
            .spacing(gap),
            true,
        ));
    } else if hr.ignored {
        let how = if app.health.enabled {
            "for the current version"
        } else {
            "permanently"
        };
        body = body.push(
            row![
                muted(
                    s,
                    format!("Update health checks are ignored for this app ({how}).")
                ),
                button(s, "Restore")
                    .on_press(Message::HealthIgnore(vec![id.clone()], HealthIgnore::Watch)),
            ]
            .spacing(gap)
            .align_y(iced::Center)
            .wrap(),
        );
    }
    let disclosure = if s.detail.overrides { "▾" } else { "▸" };
    body = body.push(
        button(
            s,
            text(format!("{disclosure}  Update health settings for this app")),
        )
        .padding([2, 0])
        .style(button_style::text)
        .on_press(Message::HealthOverrides),
    );
    if s.detail.overrides {
        for check in &shared::HEALTH_CHECKS {
            let selected = shared::health_override(app, check);
            let choices: Vec<_> = shared::health_override_choices(&s.snap.ui, check)
                .into_iter()
                .map(settings::Choice::from)
                .collect();
            let current = choices.iter().find(|c| c.0 == selected).cloned();
            let id = id.clone();
            body = body.push(
                column![
                    muted(s, check.label),
                    pick_list(choices, current, move |c| Message::HealthOverride(
                        id.clone(),
                        check.per_app,
                        c.0
                    )),
                ]
                .spacing(3),
            );
        }
    }
    body.into()
}

fn notes(value: &str) -> iced::widget::Text<'_> {
    text(value)
        .font(iced::Font::MONOSPACE)
        .size(12)
        .wrapping(text::Wrapping::WordOrGlyph)
}

fn versions<'a>(s: &'a State, app: &'a App) -> Element<'a, Message> {
    let id = app_id(app);
    let pre = ui_bool(s, "show_prereleases");
    let gap = s.look.density.gap;
    let mut body = column![bold("Versions").size(16)].spacing(gap);
    if let Some(version) = &s.detail.rollback {
        body = body.push(panel(
            s,
            column![
                bold(format!(
                    "Going back from {} to {version}.",
                    app.installed_version.as_deref().unwrap_or_default()
                )),
                text(shared::ROLLBACK_INSTALLER),
                text(shared::ROLLBACK_SETTINGS),
                row![
                    button(s, text(format!("Download {version}")))
                        .style(button_skin(s, ButtonKind::Primary, 6.0))
                        .on_press(Message::DownloadVersion(id.clone(), version.clone())),
                    button(s, "Cancel").on_press(Message::Rollback(None)),
                ]
                .spacing(gap)
                .wrap(),
            ]
            .spacing(gap),
            true,
        ));
    }
    if let Some(list) = s.snap.versions.get(&app_key(&id.0, id.1)) {
        if let Some(error) = &list.error {
            body = body.push(panel(s, text(error), true));
        }
        for release in list
            .items
            .iter()
            .filter(|r| pre || !r.prerelease || r.installed)
        {
            let mut heading = row![bold(&release.version)]
                .spacing(4)
                .align_y(iced::Center);
            for (active, warning, label) in [
                (release.installed, false, "installed"),
                (release.latest, false, "latest"),
                (release.prerelease, true, "pre-release"),
            ] {
                if active {
                    heading = heading.push(badge(s, label, warning));
                }
            }
            let mut metadata = release
                .date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let mut help = release.no_file.clone().unwrap_or_default();
            if let Some(asset) = &release.asset {
                metadata.push_str(&format!(" · {}", asset.name));
                if asset.digest.is_some() {
                    metadata.push_str(" · checksum");
                }
                help = format!("Download {}", asset.name);
            }
            let is_open = s.detail.notes.as_ref() == Some(&release.version);
            let mut info = column![
                heading.wrap(),
                muted(s, metadata).wrapping(text::Wrapping::WordOrGlyph)
            ]
            .spacing(3)
            .width(Fill);
            if release.asset.is_none() {
                info = info.push(muted(s, help.clone()));
            }
            if is_open {
                info = info.push(notes(
                    release
                        .notes
                        .as_deref()
                        .filter(|n| !n.is_empty())
                        .unwrap_or("No release notes."),
                ));
            }
            let download = release.asset.as_ref().map(|_| {
                if release.older {
                    Message::Rollback(Some(release.version.clone()))
                } else {
                    Message::DownloadVersion(id.clone(), release.version.clone())
                }
            });
            body = body.push(
                column![
                    divider(s),
                    row![
                        info,
                        mini(s, if is_open { "Hide notes" } else { "Notes" })
                            .on_press(Message::ToggleNotes(release.version.clone())),
                        tip(mini(s, "Download").on_press_maybe(download), help),
                    ]
                    .spacing(gap)
                    .align_y(iced::Center),
                ]
                .spacing(6),
            );
        }
        if list.loading {
            body = body.push(row![spinner(s), muted(s, "Loading releases…")].spacing(gap));
        } else if list.more {
            body = body.push(
                button(s, "Load more (one GitHub request)").on_press(Message::Versions(id, true)),
            );
        } else if list.items.is_empty() && list.error.is_none() {
            body = body.push(muted(s, "No releases found."));
        }
        if !pre && list.items.iter().any(|r| r.prerelease && !r.installed) {
            body = body.push(muted(
                s,
                "Pre-releases are hidden; turn them on in Settings.",
            ));
        }
    }
    body.into()
}
