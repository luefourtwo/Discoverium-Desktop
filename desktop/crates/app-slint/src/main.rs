//! Discoverium Desktop: Slint front-end prototype.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use discoverium_core::catalog::CatalogEntry;
use discoverium_core::installed::SuggestionOrigin;
use discoverium_core::model::App;
use discoverium_core::service::{entry_tags, has_update, Backend, InstalledRow, ManualProgram, Snapshot, Store, TagTarget};
use discoverium_core::tags::{normalize, Group, TagFilter, TagSet};
use discoverium_core::target::Os;
use discoverium_platform::files;
use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

slint::slint! {
    #[edition = "1.19"]
    import { Button, CheckBox, LineEdit, ComboBox, ListView, TabWidget, HorizontalBox, VerticalBox, GroupBox, ScrollView, Spinner, Palette } from "std-widgets.slint";

    export enum AppSelection { all, none, with-updates }
    export enum AppAction { check, update, download, remove }
    export enum ProgramSelection { all, none, with-repo, untracked }
    export enum ProgramAction { find, track }
    export enum TagAction { add, remove, guess }
    export enum FilterAction { toggle-tag, toggle-mode, clear }

    struct TagChip {
        name: string,
        guessed: bool,
    }

    export struct FilterChip {
        tag: string,
        label: string,
        selected: bool,
    }

    export struct GroupChip {
        name: string,
        active: bool,
    }

    export struct AppRow {
        key: int,
        identity: string,
        tags: [TagChip],
        selected: bool,
        name: string,
        author: string,
        platform: string,
        installed: string,
        latest: string,
        update: bool,
        can-download: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    export struct EntryRow {
        key: int,
        selected: bool,
        name: string,
        author: string,
        description: string,
        categories: string,
        verified: bool,
        tracked: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    export struct Detail {
        visible: bool,
        name: string,
        author: string,
        url: string,
        platform: string,
        installed: string,
        latest: string,
        released: string,
        asset: string,
        changelog: string,
        can-download: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    struct LinkedRepo {
        url: string,
        picked: bool,
    }

    struct CandidateRepo {
        url: string,
        metadata: string,
        description: string,
        likely-official: bool,
        tracked: bool,
    }

    export struct ProgramRow {
        key: string,
        tags: [TagChip],
        manual: bool,
        selected: bool,
        name: string,
        publisher: string,
        version: string,
        searched: bool,
        tracked: [LinkedRepo],
        candidates: [CandidateRepo],
        best-url: string,
        best-origin: string,
        can-track-official: bool,
        icon: image,
        has-icon: bool,
        initial: string,
    }

    component RowCheckBox inherits CheckBox {
        in property <bool> selected;
        width: 26px;
        checked: selected;
        // CheckBox assigns to checked when toggled, so sync it on model changes.
        changed selected => { self.checked = self.selected; }
    }

    component ProgramIcon inherits Rectangle {
        in property <length> size: 32px;
        in property <image> icon;
        in property <bool> has-icon;
        in property <string> initial;
        width: size;
        height: size;
        border-radius: size / 5;
        background: has-icon ? transparent : #202a2b;
        clip: true;

        if has-icon: Image { source: root.icon; width: root.width; height: root.height; image-fit: contain; }
        if !has-icon: Text {
            text: root.initial;
            color: #1fa19a;
            font-size: root.size / 2;
            font-weight: 700;
            horizontal-alignment: center;
            vertical-alignment: center;
            width: root.width;
            height: root.height;
        }
    }

    component ChipStrip inherits ScrollView {
        min-width: 0px;
        height: chips.preferred-height + (chips.preferred-width > self.visible-width ? 16px : 0px);
        vertical-stretch: 0;
        vertical-scrollbar-policy: always-off;
        content-height: self.visible-height;
        content-width: max(self.visible-width, chips.preferred-width);
        chips := HorizontalLayout {
            width: root.content-width;
            height: self.preferred-height;
            alignment: start;
            spacing: 4px;
            @children
        }
    }

    component TagFilterBar inherits HorizontalLayout {
        in property <[FilterChip]> chips;
        in property <bool> match-all;
        in property <bool> has-tags;
        callback action(FilterAction, string);
        spacing: 6px;
        ChipStrip {
            for chip in root.chips: Button {
                text: chip.label;
                primary: chip.selected;
                clicked => { root.action(FilterAction.toggle-tag, chip.tag); }
            }
        }
        Button {
            text: root.match-all ? "All of these" : "Any of these";
            clicked => { root.action(FilterAction.toggle-mode, ""); }
        }
        Button { text: "Clear"; enabled: root.has-tags || root.match-all; clicked => { root.action(FilterAction.clear, ""); } }
    }

    component GroupsBar inherits VerticalLayout {
        in property <[GroupChip]> groups;
        in property <bool> has-tags;
        callback activate(string);
        callback save(string) -> bool;
        callback rename(string, string) -> bool;
        callback remove(string);
        private property <bool> saving;
        private property <string> new-name;
        private property <string> renaming;
        private property <string> new-title;
        spacing: 4px;

        function save-new() {
            if root.has-tags && root.save(root.new-name) {
                root.saving = false;
            }
        }

        function save-rename() {
            if root.rename(root.renaming, root.new-title) { root.renaming = ""; }
        }

        if root.groups.length > 0 || root.has-tags: HorizontalLayout {
            spacing: 6px;
            ChipStrip {
                for group in root.groups: HorizontalLayout {
                    spacing: 2px;
                    if root.renaming == group.name: HorizontalLayout {
                        spacing: 4px;
                        LineEdit {
                            width: 140px;
                            accessible-label: "Rename " + group.name;
                            text <=> root.new-title;
                            accepted => { root.save-rename(); }
                        }
                        Button { text: "Save"; clicked => { root.save-rename(); } }
                        Button { text: "Cancel"; clicked => { root.renaming = ""; } }
                    }
                    if root.renaming != group.name: HorizontalLayout {
                        spacing: 2px;
                        Button { text: group.name; primary: group.active; clicked => { root.activate(group.name); } }
                        Button {
                            text: "✎";
                            accessible-label: "Rename " + group.name;
                            clicked => { root.new-title = group.name; root.renaming = group.name; }
                        }
                        Button {
                            text: "×";
                            accessible-label: "Delete " + group.name;
                            clicked => { root.remove(group.name); }
                        }
                    }
                }
            }
            if root.has-tags && !root.saving: Button {
                text: "+ Save filter as group";
                clicked => { root.new-name = ""; root.saving = true; }
            }
        }
        if root.has-tags && root.saving: HorizontalLayout {
            spacing: 6px;
            LineEdit { placeholder-text: "Group name"; text <=> root.new-name; accepted => { root.save-new(); } }
            Button { text: "Save"; enabled: root.new-name != ""; clicked => { root.save-new(); } }
            Button { text: "Cancel"; clicked => { root.saving = false; } }
        }
        changed has-tags => { if !root.has-tags { root.saving = false; } }
    }

    component RowTags inherits HorizontalLayout {
        in property <[TagChip]> tags;
        in property <string> identity;
        callback action(TagAction, string);
        private property <bool> editing;
        private property <string> new-tag;
        changed identity => { root.editing = false; }
        spacing: 6px;

        ChipStrip {
            for tag in root.tags: Rectangle {
                background: #8882;
                border-radius: 6px;
                Tooltip { text: tag.guessed ? @markdown("guessed") : @markdown(""); }
                HorizontalLayout {
                    padding-left: 6px;
                    spacing: 3px;
                    Text { text: tag.name; opacity: tag.guessed ? 0.65 : 1; font-size: 12px; vertical-alignment: center; }
                    Button {
                        text: "×";
                        accessible-label: "Remove tag " + tag.name;
                        clicked => { root.action(TagAction.remove, tag.name); }
                    }
                }
            }
        }
        if !root.editing: Button {
            text: "+";
            accessible-label: "Add tag";
            clicked => { root.new-tag = ""; root.editing = true; }
        }
        if root.editing: HorizontalLayout {
            spacing: 4px;
            LineEdit {
                width: 120px;
                placeholder-text: "New tag";
                text <=> root.new-tag;
                init => { self.focus(); }
                accepted => {
                    if root.new-tag != "" {
                        root.action(TagAction.add, root.new-tag);
                        root.editing = false;
                    }
                }
            }
            Button { text: "Cancel"; clicked => { root.editing = false; } }
        }
        Button { text: "Guess tags"; clicked => { root.action(TagAction.guess, ""); } }
    }

    component BulkTags inherits HorizontalBox {
        in property <bool> selected;
        callback action(TagAction, string);
        private property <string> tag;
        LineEdit { placeholder-text: "Tag"; text <=> root.tag; enabled: root.selected; }
        Button {
            text: "Add tag to selected";
            enabled: root.selected && root.tag != "";
            clicked => { root.action(TagAction.add, root.tag); }
        }
        Button {
            text: "Remove tag from selected";
            enabled: root.selected && root.tag != "";
            clicked => { root.action(TagAction.remove, root.tag); }
        }
        Button {
            text: "Guess tags for selected";
            enabled: root.selected;
            clicked => { root.action(TagAction.guess, ""); }
        }
    }

    export component MainWindow inherits Window {
        title: "Discoverium (Slint)";
        preferred-width: 1100px;
        preferred-height: 720px;

        in property <[AppRow]> apps;
        in property <[EntryRow]> results;
        in property <[ProgramRow]> programs;
        in property <Detail> detail;
        in property <string> status;
        in property <bool> busy;
        in-out property <int> platform-index;
        in-out property <string> query;
        in-out property <string> add-url;
        in-out property <string> installed-query;
        in-out property <bool> only-with-repo;
        in property <string> find-all-label: "Find repos for all";
        in property <bool> finding;
        in property <int> apps-selected;
        in property <int> updates-selected;
        in property <int> results-selected;
        in property <int> programs-selected;
        in property <[GroupChip]> groups;
        in property <[FilterChip]> library-tags;
        in property <[FilterChip]> search-tags;
        in property <bool> library-match-all;
        in property <bool> search-match-all;
        in property <bool> library-has-tags;
        in property <bool> search-has-tags;
        in-out property <bool> manual-open;
        in-out property <string> manual-key;
        in-out property <string> manual-name;
        in-out property <string> manual-version;
        in-out property <string> manual-publisher;
        in-out property <string> manual-path;
        private property <bool> confirm-remove;
        changed apps-selected => {
            if root.apps-selected == 0 { root.confirm-remove = false; }
        }
        private property <string> candidates-for;
        private property <string> other-repo-for;
        private property <string> other-repo-url;
        private property <length> program-width: 190px;
        private property <length> version-width: 90px;
        private property <length> actions-width: 146px;

        callback check-all();
        callback check(int);
        callback download(int);
        callback remove(int);
        callback select(int);
        callback close-detail();
        callback add-entry(int);
        callback add-url-clicked();
        callback search-changed();
        callback backend-changed();
        callback set-app-selected(int, bool);
        callback select-apps(AppSelection);
        callback act-on-apps(AppAction);
        callback set-result-selected(int, bool);
        callback select-results(bool);
        callback add-selected();
        callback set-program-selected(string, bool);
        callback select-programs(ProgramSelection);
        callback act-on-programs(ProgramAction);
        callback installed-filter-changed();
        callback rescan();
        callback find-all();
        callback find-repo(string);
        callback link-repo(string, string) -> bool;
        callback remove-repo(string);
        callback filter-tags(bool, FilterAction, string);
        callback activate-group(string);
        callback save-group(string) -> bool;
        callback rename-group(string, string) -> bool;
        callback delete-group(string);
        callback tag-app(int, TagAction, string);
        callback tag-program(string, TagAction, string);
        callback tag-selected(bool, TagAction, string);
        callback open-manual(string);
        callback pick-manual-path(bool);
        callback save-manual();
        callback remove-manual(string);

        function track-repo(key: string, url: string) {
            if root.link-repo(key, url) {
                root.other-repo-for = "";
                root.other-repo-url = "";
            }
        }

        VerticalBox {
            HorizontalBox {
                VerticalBox {
                    TabWidget {
                        Tab {
                            title: "Apps (" + apps.length + ")";
                            VerticalBox {
                                GroupsBar {
                                    groups: root.groups;
                                    has-tags: root.library-has-tags;
                                    activate(name) => { root.activate-group(name); }
                                    save(name) => { return root.save-group(name); }
                                    rename(old, name) => { return root.rename-group(old, name); }
                                    remove(name) => { root.delete-group(name); }
                                }
                                TagFilterBar {
                                    chips: root.library-tags;
                                    match-all: root.library-match-all;
                                    has-tags: root.library-has-tags;
                                    action(action, tag) => { root.filter-tags(false, action, tag); }
                                }
                                HorizontalBox {
                                    Button { text: "Check all"; clicked => { root.check-all(); } }
                                    LineEdit { placeholder-text: "https://github.com/owner/repo"; text <=> root.add-url; }
                                    Button { text: "Add"; clicked => { root.add-url-clicked(); } }
                                }
                                if root.confirm-remove: HorizontalBox {
                                    Text { text: "Remove " + root.apps-selected + " apps?"; vertical-alignment: center; }
                                    Button {
                                        text: "Remove";
                                        enabled: root.apps-selected > 0;
                                        clicked => { root.confirm-remove = false; root.act-on-apps(AppAction.remove); }
                                    }
                                    Button { text: "Cancel"; clicked => { root.confirm-remove = false; } }
                                }
                                if !root.confirm-remove: VerticalLayout {
                                    HorizontalBox {
                                        Button { text: "All"; clicked => { root.select-apps(AppSelection.all); } }
                                        Button { text: "None"; clicked => { root.select-apps(AppSelection.none); } }
                                        Button { text: "With updates"; clicked => { root.select-apps(AppSelection.with-updates); } }
                                        Text { text: root.apps-selected + " selected"; vertical-alignment: center; }
                                    }
                                    HorizontalBox {
                                        Button {
                                            text: "Check selected";
                                            enabled: root.apps-selected > 0;
                                            clicked => { root.act-on-apps(AppAction.check); }
                                        }
                                        Button {
                                            text: "Update selected (" + root.updates-selected + ")";
                                            enabled: root.updates-selected > 0;
                                            clicked => { root.act-on-apps(AppAction.update); }
                                        }
                                        Button {
                                            text: "Download selected";
                                            enabled: root.apps-selected > 0;
                                            clicked => { root.act-on-apps(AppAction.download); }
                                        }
                                        Button {
                                            text: "Remove selected";
                                            enabled: root.apps-selected > 0;
                                            clicked => { root.confirm-remove = true; }
                                        }
                                    }
                                    BulkTags {
                                        selected: root.apps-selected > 0;
                                        action(action, tag) => { root.tag-selected(false, action, tag); }
                                    }
                                }
                                if apps.length == 0: Text {
                                    text: root.library-has-tags ? "No apps match the tag filter." : "No apps tracked yet. Find some in Search, or add a GitHub URL above.";
                                }
                                ListView {
                                    for app in apps: VerticalLayout {
                                        HorizontalBox {
                                            RowCheckBox {
                                                accessible-label: "Select " + app.name;
                                                selected: app.selected;
                                                enabled: !root.confirm-remove;
                                                toggled => { root.set-app-selected(app.key, self.checked); }
                                            }
                                            TouchArea {
                                                min-width: 220px;
                                                clicked => { root.select(app.key); }
                                                HorizontalLayout {
                                                    spacing: 8px;
                                                    ProgramIcon { icon: app.icon; has-icon: app.has-icon; initial: app.initial; }
                                                    VerticalLayout {
                                                        Text { text: app.name; font-weight: 600; overflow: elide; }
                                                        Text { text: app.author; color: #888; overflow: elide; }
                                                    }
                                                }
                                            }
                                            Text { text: app.platform; min-width: 80px; vertical-alignment: center; }
                                            Text { text: app.installed == "" ? "—" : app.installed; min-width: 90px; vertical-alignment: center; }
                                            Text {
                                                text: app.update ? app.latest + "  ⬆ update" : (app.latest == "" ? "…" : app.latest);
                                                color: app.update ? #1fa19a : Palette.foreground;
                                                min-width: 140px; vertical-alignment: center;
                                            }
                                            Button { text: "Check"; clicked => { root.check(app.key); } }
                                            if app.can-download: Button { text: "Download"; clicked => { root.download(app.key); } }
                                        }
                                        RowTags {
                                            tags: app.tags;
                                            identity: app.identity;
                                            action(action, tag) => { root.tag-app(app.key, action, tag); }
                                        }
                                    }
                                }
                            }
                        }
                        Tab {
                            title: "Search";
                            VerticalBox {
                                HorizontalBox {
                                    Text { text: "Platform:"; vertical-alignment: center; }
                                    ComboBox {
                                        model: ["Windows", "macOS", "Linux", "Android"];
                                        current-index <=> root.platform-index;
                                        selected => { root.search-changed(); }
                                    }
                                    LineEdit {
                                        placeholder-text: "Search apps…";
                                        text <=> root.query;
                                        edited => { root.search-changed(); }
                                    }
                                    Text { text: results.length + " apps"; vertical-alignment: center; }
                                }
                                TagFilterBar {
                                    chips: root.search-tags;
                                    match-all: root.search-match-all;
                                    has-tags: root.search-has-tags;
                                    action(action, tag) => { root.filter-tags(true, action, tag); }
                                }
                                HorizontalBox {
                                    Button { text: "All"; clicked => { root.select-results(true); } }
                                    Button { text: "None"; clicked => { root.select-results(false); } }
                                    Text { text: root.results-selected + " selected"; vertical-alignment: center; }
                                    Button {
                                        text: "Add selected";
                                        enabled: root.results-selected > 0;
                                        clicked => { root.add-selected(); }
                                    }
                                }
                                ListView {
                                    for e in results: GroupBox {
                                        title: e.verified ? e.name + "  ✔" : e.name;
                                        HorizontalBox {
                                            RowCheckBox {
                                                accessible-label: "Select " + e.name;
                                                selected: e.selected;
                                                enabled: !e.tracked;
                                                toggled => { root.set-result-selected(e.key, self.checked); }
                                            }
                                            ProgramIcon { size: 48px; icon: e.icon; has-icon: e.has-icon; initial: e.initial; }
                                            VerticalLayout {
                                                horizontal-stretch: 1;
                                                Text { text: e.author; color: #888; }
                                                Text { text: e.description; wrap: word-wrap; }
                                                Text { text: e.categories; color: #888; font-size: 11px; }
                                            }
                                            Button {
                                                text: e.tracked ? "Added" : "Add";
                                                enabled: !e.tracked;
                                                clicked => { root.add-entry(e.key); }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Tab {
                            title: "Installed";
                            VerticalBox {
                                GroupsBar {
                                    groups: root.groups;
                                    has-tags: root.library-has-tags;
                                    activate(name) => { root.activate-group(name); }
                                    save(name) => { return root.save-group(name); }
                                    rename(old, name) => { return root.rename-group(old, name); }
                                    remove(name) => { root.delete-group(name); }
                                }
                                TagFilterBar {
                                    chips: root.library-tags;
                                    match-all: root.library-match-all;
                                    has-tags: root.library-has-tags;
                                    action(action, tag) => { root.filter-tags(false, action, tag); }
                                }
                                HorizontalBox {
                                    Button { text: "Add program"; clicked => { root.open-manual(""); } }
                                    Button { text: "Rescan"; clicked => { root.rescan(); } }
                                    Button { text: root.find-all-label; clicked => { root.find-all(); } }
                                    LineEdit {
                                        placeholder-text: "Filter installed programs…";
                                        text <=> root.installed-query;
                                        edited => { root.installed-filter-changed(); }
                                    }
                                    CheckBox {
                                        text: "With a repo";
                                        checked <=> root.only-with-repo;
                                        toggled => { root.installed-filter-changed(); }
                                    }
                                    Text { text: programs.length + " programs"; vertical-alignment: center; }
                                }
                                if root.manual-open: GroupBox {
                                    title: root.manual-key == "" ? "Add program" : "Edit program";
                                    VerticalLayout {
                                        spacing: 6px;
                                        HorizontalLayout {
                                            spacing: 6px;
                                            LineEdit { placeholder-text: "Name"; text <=> root.manual-name; }
                                            LineEdit { placeholder-text: "Version"; text <=> root.manual-version; }
                                            LineEdit { placeholder-text: "Publisher"; text <=> root.manual-publisher; }
                                        }
                                        HorizontalLayout {
                                            spacing: 6px;
                                            LineEdit { placeholder-text: "Path"; text <=> root.manual-path; }
                                            Button { text: "Pick .exe…"; clicked => { root.pick-manual-path(true); } }
                                            Button { text: "Pick folder…"; clicked => { root.pick-manual-path(false); } }
                                        }
                                        HorizontalLayout {
                                            alignment: start;
                                            spacing: 6px;
                                            Button {
                                                text: root.manual-key == "" ? "Add" : "Save";
                                                clicked => { root.save-manual(); }
                                            }
                                            Button { text: "Cancel"; clicked => { root.manual-open = false; } }
                                        }
                                    }
                                }
                                VerticalLayout {
                                    HorizontalBox {
                                        Button { text: "All"; clicked => { root.select-programs(ProgramSelection.all); } }
                                        Button { text: "None"; clicked => { root.select-programs(ProgramSelection.none); } }
                                        Button { text: "With a repo"; clicked => { root.select-programs(ProgramSelection.with-repo); } }
                                        Button { text: "Untracked"; clicked => { root.select-programs(ProgramSelection.untracked); } }
                                        Text { text: root.programs-selected + " selected"; vertical-alignment: center; }
                                    }
                                    HorizontalBox {
                                        Button {
                                            text: "Find repo for selected";
                                            enabled: root.programs-selected > 0 && !root.finding;
                                            clicked => { root.act-on-programs(ProgramAction.find); }
                                        }
                                        Button {
                                            text: "Track official repo for selected";
                                            enabled: root.programs-selected > 0;
                                            clicked => { root.act-on-programs(ProgramAction.track); }
                                        }
                                    }
                                    BulkTags {
                                        selected: root.programs-selected > 0;
                                        action(action, tag) => { root.tag-selected(true, action, tag); }
                                    }
                                }
                                if programs.length == 0: Text { text: "No installed programs found."; color: #888; }
                                HorizontalLayout {
                                    padding: 8px;
                                    spacing: 12px;
                                    Rectangle { width: 26px; }
                                    Text { text: "Program"; width: root.program-width; font-weight: 600; }
                                    Text { text: "Version"; width: root.version-width; font-weight: 600; }
                                    Text { text: "Repos"; horizontal-stretch: 1; font-weight: 600; }
                                    Rectangle { width: root.actions-width; }
                                }
                                ListView {
                                    for p in programs: VerticalLayout {
                                        HorizontalLayout {
                                            padding: 8px;
                                            spacing: 12px;
                                            RowCheckBox {
                                                accessible-label: "Select " + p.name;
                                                selected: p.selected;
                                                cross-axis-self-alignment: start;
                                                toggled => { root.set-program-selected(p.key, self.checked); }
                                            }
                                            HorizontalLayout {
                                                width: root.program-width;
                                                spacing: 8px;
                                                ProgramIcon {
                                                    icon: p.icon;
                                                    has-icon: p.has-icon;
                                                    initial: p.initial;
                                                    cross-axis-self-alignment: start;
                                                }
                                                VerticalLayout {
                                                    alignment: start;
                                                    Text { text: p.name; font-weight: 600; wrap: word-wrap; }
                                                    if p.manual: HorizontalLayout {
                                                        alignment: start;
                                                        Rectangle {
                                                            background: #202a2b;
                                                            border-radius: 4px;
                                                            width: manual-badge.preferred-width + 10px;
                                                            height: manual-badge.preferred-height + 4px;
                                                            manual-badge := Text { text: "Manual"; color: #1fa19a; font-size: 11px; }
                                                        }
                                                    }
                                                    if p.publisher != "": Text { text: p.publisher; color: #888; font-size: 12px; wrap: word-wrap; }
                                                }
                                            }
                                            Text { text: p.version; width: root.version-width; wrap: char-wrap; }
                                            VerticalLayout {
                                                horizontal-stretch: 1;
                                                alignment: start;
                                                spacing: 6px;

                                                for t in p.tracked: HorizontalLayout {
                                                    spacing: 6px;
                                                    VerticalLayout {
                                                        Text { text: t.picked ? "Linked" : "Matched by name"; color: #1fa19a; font-size: 12px; }
                                                        Text { text: t.url; font-size: 12px; wrap: char-wrap; }
                                                    }
                                                    Button { text: "Remove"; clicked => { root.remove-repo(t.url); } }
                                                }
                                                if p.tracked.length == 0: VerticalLayout {
                                                    if p.best-url != "": Text { text: p.best-url; font-size: 12px; wrap: char-wrap; }
                                                    Text {
                                                        text: p.best-url != "" ? p.best-origin : (p.searched ? "No repo found online" : "No repo found");
                                                        color: #888;
                                                        font-size: 12px;
                                                        wrap: word-wrap;
                                                    }
                                                }
                                                if root.candidates-for == p.key: VerticalLayout {
                                                    spacing: 6px;
                                                    if p.candidates.length == 0: Text { text: "No candidates"; color: #888; font-size: 12px; }
                                                    for c in p.candidates: HorizontalLayout {
                                                        spacing: 6px;
                                                        VerticalLayout {
                                                            spacing: 2px;
                                                            Text { text: c.url; font-size: 12px; wrap: char-wrap; }
                                                            if c.likely-official: HorizontalLayout {
                                                                alignment: start;
                                                                Rectangle {
                                                                    background: #202a2b;
                                                                    border-radius: 4px;
                                                                    width: official.preferred-width + 10px;
                                                                    height: official.preferred-height + 4px;
                                                                    official := Text { text: "likely official"; color: #1fa19a; font-size: 11px; }
                                                                }
                                                            }
                                                            Text { text: c.metadata; color: #888; font-size: 12px; wrap: word-wrap; }
                                                            if c.description != "": Text { text: c.description; color: #888; font-size: 12px; wrap: word-wrap; }
                                                        }
                                                        if !c.tracked: Button { text: "Track"; clicked => { root.track-repo(p.key, c.url); } }
                                                    }
                                                }
                                                if root.other-repo-for == p.key: HorizontalLayout {
                                                    spacing: 6px;
                                                    LineEdit {
                                                        min-width: 80px;
                                                        placeholder-text: "https://github.com/owner/repo";
                                                        text <=> root.other-repo-url;
                                                        accepted => { root.track-repo(p.key, root.other-repo-url); }
                                                    }
                                                    Button {
                                                        text: "Link";
                                                        primary: true;
                                                        enabled: root.other-repo-url != "";
                                                        clicked => { root.track-repo(p.key, root.other-repo-url); }
                                                    }
                                                    Button { text: "Cancel"; clicked => { root.other-repo-for = ""; root.other-repo-url = ""; } }
                                                }
                                            }
                                            VerticalLayout {
                                                width: root.actions-width;
                                                alignment: start;
                                                spacing: 4px;
                                                if p.can-track-official: Button {
                                                    text: "Track official repo";
                                                    primary: true;
                                                    clicked => { root.track-repo(p.key, p.best-url); }
                                                }
                                                Button {
                                                    text: p.searched ? "Find again" : "Find repo";
                                                    clicked => { root.candidates-for = p.key; root.find-repo(p.key); }
                                                }
                                                if p.candidates.length > 0 || root.candidates-for == p.key: Button {
                                                    text: root.candidates-for == p.key ? "Hide" : "Candidates (" + p.candidates.length + ")";
                                                    clicked => { root.candidates-for = root.candidates-for == p.key ? "" : p.key; }
                                                }
                                                Button {
                                                    text: p.tracked.length > 0 ? "Add another repo" : "Use another repo";
                                                    clicked => { root.other-repo-url = ""; root.other-repo-for = p.key; }
                                                }
                                                if p.manual: Button { text: "Edit"; clicked => { root.open-manual(p.key); } }
                                                if p.manual: Button { text: "Remove program"; clicked => { root.remove-manual(p.key); } }
                                            }
                                        }
                                        RowTags {
                                            tags: p.tags;
                                            identity: p.key;
                                            action(action, tag) => { root.tag-program(p.key, action, tag); }
                                        }
                                        Rectangle { height: 1px; background: #8884; }
                                    }
                                }
                            }
                        }
                    }
                }
                if detail.visible: VerticalBox {
                    width: 340px;
                    HorizontalBox {
                        ProgramIcon { size: 64px; icon: detail.icon; has-icon: detail.has-icon; initial: detail.initial; }
                        Text { text: detail.name; font-size: 20px; font-weight: 700; wrap: word-wrap; vertical-alignment: center; }
                        Button { text: "✕"; clicked => { root.close-detail(); } }
                    }
                    Text { text: "by " + detail.author; color: #888; }
                    Text { text: detail.url; color: #1fa19a; }
                    Text { text: "Platform: " + detail.platform; }
                    Text { text: "Installed: " + (detail.installed == "" ? "not installed" : detail.installed); }
                    Text { text: "Latest: " + detail.latest; }
                    Text { text: "Released: " + detail.released; }
                    Text { text: "Download: " + detail.asset; wrap: word-wrap; }
                    HorizontalBox {
                        if detail.can-download: Button { text: "Download"; clicked => { root.download(-1); } }
                        Button { text: "Check"; clicked => { root.check(-1); } }
                        Button { text: "Remove"; clicked => { root.remove(-1); } }
                    }
                    Text { text: "Changelog"; font-weight: 600; }
                    ScrollView {
                        Text { text: detail.changelog; wrap: word-wrap; }
                    }
                }
            }
            HorizontalBox {
                height: 32px;
                if busy: Spinner { indeterminate: true; width: 20px; }
                Text { text: status; vertical-alignment: center; }
            }
        }
    }
}

const PLATFORMS: [Os; 4] = [Os::Windows, Os::Macos, Os::Linux, Os::Android];

fn os_label(os: Os) -> &'static str {
    match os {
        Os::Windows => "Windows",
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
    }
}

fn search_platform(ui: &MainWindow) -> Os {
    PLATFORMS[ui.get_platform_index().clamp(0, 3) as usize]
}

type AppId = (String, Os);
type IconCache = Rc<RefCell<HashMap<String, Image>>>;

fn app_id(app: &App) -> AppId {
    (app.url.clone(), app.platform)
}

fn set_selected<K: Eq + std::hash::Hash>(selection: &mut HashSet<K>, key: K, selected: bool) {
    if selected {
        selection.insert(key);
    } else {
        selection.remove(&key);
    }
}

fn update_rows<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

fn load_icon(backend: &Backend, cache: &IconCache, url: &str) -> Option<Image> {
    if let Some(image) = cache.borrow().get(url) {
        return Some(image.clone());
    }
    let icon = backend.icon(url)?;
    let image = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &icon.rgba, icon.width, icon.height,
    ));
    cache.borrow_mut().insert(url.to_owned(), image.clone());
    Some(image)
}

fn initial(name: &str) -> SharedString {
    name.trim_start().chars().next().into_iter().flat_map(char::to_uppercase).collect::<String>().into()
}

fn tag_chips(tags: &TagSet) -> ModelRc<TagChip> {
    ModelRc::new(VecModel::from(tags.tags.iter().map(|tag| TagChip {
        name: tag.as_str().into(),
        guessed: tags.is_auto(tag),
    }).collect::<Vec<_>>()))
}

fn filter_chips(mut counts: Vec<(String, usize)>, filter: &TagFilter) -> Vec<FilterChip> {
    for tag in &filter.tags {
        if !counts.iter().any(|(name, _)| name == tag) {
            counts.push((tag.clone(), 0));
        }
    }
    counts.into_iter().map(|(tag, count)| FilterChip {
        label: format!("{tag} ({count})").into(),
        selected: filter.tags.contains(&tag),
        tag: tag.into(),
    }).collect()
}

fn apply_tag_action(backend: &Backend, targets: &[TagTarget], action: TagAction, tag: &str) {
    if targets.is_empty() || (action != TagAction::Guess && normalize(tag).is_none()) {
        return;
    }
    match action {
        TagAction::Add => { backend.add_tag(targets, tag); }
        TagAction::Remove => { backend.remove_tag(targets, tag); }
        TagAction::Guess => backend.guess_tags(targets),
    }
}

fn app_target((url, os): AppId) -> TagTarget {
    TagTarget::App { url, os }
}

fn app_row(i: usize, a: &App, selected: bool, tags: ModelRc<TagChip>, icon: Option<Image>) -> AppRow {
    AppRow {
        key: i as i32,
        identity: format!("{}:{}", os_label(a.platform), a.url).into(),
        tags,
        selected,
        name: a.name.clone().into(),
        author: a.author.clone().into(),
        platform: os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        update: has_update(a),
        can_download: a.latest_asset.is_some(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        initial: initial(&a.name),
    }
}

fn detail_of(a: Option<&App>, icon: Option<Image>) -> Detail {
    let Some(a) = a else { return Detail::default() };
    Detail {
        visible: true,
        name: a.name.clone().into(),
        author: a.author.clone().into(),
        url: a.url.clone().into(),
        platform: os_label(a.platform).into(),
        installed: a.installed_version.clone().unwrap_or_default().into(),
        latest: a.latest_version.clone().into(),
        released: a.release_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default().into(),
        asset: match (&a.latest_asset, &a.latest_asset_info) {
            (Some(x), Some(i)) => format!("{} ({:?}, {:?})", x.name, i.kind, i.arch),
            _ => "no file for this platform".into(),
        }
        .into(),
        changelog: a.changelog.clone().unwrap_or_default().into(),
        can_download: a.latest_asset.is_some(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        initial: initial(&a.name),
    }
}

fn origin_label(origin: SuggestionOrigin) -> &'static str {
    match origin {
        SuggestionOrigin::Installer => "from the installer's links",
        SuggestionOrigin::Catalog => "from the catalog",
        SuggestionOrigin::Homepage => "linked from its homepage",
        SuggestionOrigin::Search => "GitHub search",
    }
}

fn program_row(row: InstalledRow, selected: bool, icon: Option<Image>) -> ProgramRow {
    let is_tracked = |url: &str| {
        let url = url.trim_end_matches('/');
        row.tracked.iter().any(|t| t.url.trim_end_matches('/').eq_ignore_ascii_case(url))
    };
    let candidates = row
        .suggestions
        .into_iter()
        .map(|s| {
            let origin = origin_label(s.origin);
            let metadata = s.stars.map_or_else(|| origin.to_owned(), |stars| format!("{origin} · ★ {stars}"));
            CandidateRepo {
                tracked: is_tracked(&s.url),
                url: s.url.into(),
                metadata: metadata.into(),
                description: s.description.unwrap_or_default().into(),
                likely_official: s.likely_official,
            }
        })
        .collect::<Vec<_>>();
    let can_track_official = row.suggestion.as_ref().is_some_and(|s| s.likely_official && !is_tracked(&s.url));
    let (best_url, best_origin) = row.suggestion.map_or_else(
        || (SharedString::default(), SharedString::default()),
        |s| (s.url.into(), origin_label(s.origin).into()),
    );
    let tracked = row
        .tracked
        .into_iter()
        .map(|t| LinkedRepo { url: t.url.into(), picked: t.picked })
        .collect::<Vec<_>>();
    ProgramRow {
        key: row.program.key.into(),
        tags: tag_chips(&row.tags),
        manual: row.manual,
        selected,
        initial: initial(&row.program.name),
        name: row.program.name.into(),
        publisher: row.program.publisher.unwrap_or_default().into(),
        version: row.program.version.unwrap_or_else(|| "—".into()).into(),
        searched: row.searched,
        tracked: ModelRc::new(VecModel::from(tracked)),
        candidates: ModelRc::new(VecModel::from(candidates)),
        best_url,
        best_origin,
        can_track_official,
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
    }
}

#[derive(Default)]
struct InstalledList {
    model: Rc<VecModel<ProgramRow>>,
    selected: HashSet<String>,
    source: Option<Snapshot>,
    query: SharedString,
    only_with_repo: bool,
    filter: TagFilter,
    missing_icons: Vec<(usize, String)>,
}

impl InstalledList {
    fn refresh(&mut self, ui: &MainWindow, backend: &Backend, icons: &IconCache, snap: &Snapshot, filter: &TagFilter) {
        let query = ui.get_installed_query();
        let only_with_repo = ui.get_only_with_repo();
        // Reuse repo matches across icon, progress, and status notifications.
        if self.query == query
            && self.only_with_repo == only_with_repo
            && self.filter == *filter
            && self.source.as_ref().is_some_and(|prev| {
                prev.installed == snap.installed && prev.found == snap.found && prev.apps == snap.apps
                    && prev.tags == snap.tags && prev.manual == snap.manual
            })
        {
            self.missing_icons.retain(|(i, url)| {
                let Some(icon) = load_icon(backend, icons, url) else { return true };
                if let Some(mut row) = self.model.row_data(*i) {
                    row.icon = icon;
                    row.has_icon = true;
                    self.model.set_row_data(*i, row);
                }
                false
            });
            return;
        }

        self.missing_icons.clear();
        let keys: HashSet<&str> = snap.installed.iter().map(|p| p.key.as_str()).collect();
        self.selected.retain(|key| keys.contains(key.as_str()));
        ui.set_programs_selected(self.selected.len() as i32);
        let rows = backend
            .installed_rows(&query)
            .into_iter()
            .filter(|p| !only_with_repo || !p.suggestions.is_empty() || !p.tracked.is_empty())
            .filter(|p| filter.matches(&p.tags.tags))
            .enumerate()
            .map(|(i, row)| {
                let repo = row.tracked_url.as_deref().or_else(|| row.suggestion.as_ref().map(|s| s.url.as_str()));
                let url = repo.and_then(|url| backend.repo_icon_url(url));
                let icon = url.as_deref().and_then(|url| load_icon(backend, icons, url));
                if let Some(url) = url.filter(|_| icon.is_none()) {
                    self.missing_icons.push((i, url));
                }
                let selected = self.selected.contains(&row.program.key);
                program_row(row, selected, icon)
            })
            .collect::<Vec<_>>();
        self.update_rows(rows);
        self.source = Some(snap.clone());
        self.query = query;
        self.only_with_repo = only_with_repo;
        self.filter = filter.clone();
    }

    fn update_selection(&self, ui: &MainWindow) {
        for (i, mut row) in self.model.iter().enumerate() {
            let selected = self.selected.contains(row.key.as_str());
            if row.selected != selected {
                row.selected = selected;
                self.model.set_row_data(i, row);
            }
        }
        ui.set_programs_selected(self.selected.len() as i32);
    }

    fn update_rows(&self, rows: Vec<ProgramRow>) {
        if self.model.row_count() != rows.len() || self.model.iter().zip(&rows).any(|(old, row)| old.key != row.key) {
            self.model.set_vec(rows);
            return;
        }

        // Keep the active row and its editor in place when discovery updates a repo.
        for (i, mut row) in rows.into_iter().enumerate() {
            let Some(old) = self.model.row_data(i) else { continue };
            if old.tracked.iter().eq(row.tracked.iter()) {
                row.tracked = old.tracked.clone();
            }
            if old.candidates.iter().eq(row.candidates.iter()) {
                row.candidates = old.candidates.clone();
            }
            if old.tags.iter().eq(row.tags.iter()) {
                row.tags = old.tags.clone();
            }
            if old != row {
                self.model.set_row_data(i, row);
            }
        }
    }
}

struct State {
    backend: Backend,
    selected: Option<AppId>,
    app_ids: Vec<AppId>,
    selected_apps: HashSet<AppId>,
    results: Vec<CatalogEntry>,
    selected_results: HashSet<String>,
    library_filter: TagFilter,
    search_filter: TagFilter,
    active_group: Option<String>,
}

fn main() -> Result<(), slint::PlatformError> {
    // One running copy per data folder; held until the app exits.
    let _instance = discoverium_platform::instance::single_instance_or_exit(&Store::default_path());
    let ui = MainWindow::new()?;
    let backend = Backend::new(Store::default_path());
    backend.set_installed_provider(discoverium_platform::installed::provider());
    backend.set_file_version_reader(files::file_version_reader());
    let platform = backend.target().os;
    ui.set_platform_index(PLATFORMS.iter().position(|p| *p == platform).unwrap_or(0) as i32);
    let state = Rc::new(RefCell::new(State {
        backend: backend.clone(),
        selected: None,
        app_ids: vec![],
        selected_apps: HashSet::new(),
        results: vec![],
        selected_results: HashSet::new(),
        library_filter: TagFilter::default(),
        search_filter: TagFilter::default(),
        active_group: None,
    }));

    let apps_model = Rc::new(VecModel::<AppRow>::default());
    let results_model = Rc::new(VecModel::<EntryRow>::default());
    let library_tags = Rc::new(VecModel::<FilterChip>::default());
    let search_tags = Rc::new(VecModel::<FilterChip>::default());
    let groups = Rc::new(VecModel::<GroupChip>::default());
    let installed = Rc::new(RefCell::new(InstalledList::default()));
    let icons = IconCache::default();
    ui.set_apps(ModelRc::from(apps_model.clone()));
    ui.set_results(ModelRc::from(results_model.clone()));
    ui.set_programs(ModelRc::from(installed.borrow().model.clone()));
    ui.set_library_tags(ModelRc::from(library_tags.clone()));
    ui.set_search_tags(ModelRc::from(search_tags.clone()));
    ui.set_groups(ModelRc::from(groups.clone()));

    // Rebuild models from the backend snapshot.
    let refresh = {
        let ui = ui.as_weak();
        let state = state.clone();
        let apps_model = apps_model.clone();
        let installed = installed.clone();
        let icons = icons.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let mut st = state.borrow_mut();
            let snap = st.backend.snapshot();
            st.app_ids = snap.apps.iter().map(app_id).collect();
            let ids: HashSet<_> = st.app_ids.iter().cloned().collect();
            st.selected_apps.retain(|id| ids.contains(id));
            let repo_icon = |url: &str| {
                st.backend.repo_icon_url(url).and_then(|url| load_icon(&st.backend, &icons, &url))
            };
            let filter = &st.library_filter;
            let rows = snap.apps.iter().enumerate().filter_map(|(i, a)| {
                let tags = snap.app_tags(a);
                filter.matches(&tags.tags).then_some((i, a, tags))
            }).enumerate().map(|(visible_index, (i, a, tags))| {
                let selected = st.selected_apps.contains(&st.app_ids[i]);
                let mut tags = tag_chips(&tags);
                if let Some(old) = apps_model.row_data(visible_index) {
                    if old.tags.iter().eq(tags.iter()) {
                        tags = old.tags;
                    }
                }
                app_row(i, a, selected, tags, repo_icon(&a.url))
            }).collect::<Vec<_>>();
            ui.set_apps_selected(st.selected_apps.len() as i32);
            ui.set_updates_selected(snap.apps.iter().zip(&st.app_ids)
                .filter(|(a, id)| st.selected_apps.contains(*id) && has_update(a)).count() as i32);
            update_rows(&apps_model, rows);
            update_rows(&library_tags, filter_chips(snap.tag_counts(), filter));
            ui.set_library_match_all(filter.match_all);
            ui.set_library_has_tags(!filter.tags.is_empty());
            update_rows(&groups, snap.groups.iter().map(|g| GroupChip {
                name: g.name.as_str().into(),
                active: st.active_group.as_deref() == Some(g.name.as_str()),
            }).collect());
            let sel = st
                .selected
                .as_ref()
                .and_then(|(u, o)| snap.apps.iter().find(|a| &a.url == u && a.platform == *o));
            ui.set_detail(detail_of(sel, sel.and_then(|a| repo_icon(&a.url))));
            ui.set_status(snap.status.as_str().into());
            ui.set_busy(snap.busy > 0);
            ui.set_finding(snap.finding.is_some());
            ui.set_find_all_label(snap.finding.map_or_else(
                || "Find repos for all".into(),
                |(done, total)| format!("Stop finding ({done}/{total})").into(),
            ));
            installed.borrow_mut().refresh(&ui, &st.backend, &icons, &snap, filter);
        }
    };
    let refresh = Rc::new(refresh);

    let refresh_results = {
        let ui = ui.as_weak();
        let state = state.clone();
        let results_model = results_model.clone();
        let icons = icons.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            let os = search_platform(&ui);
            let mut st = state.borrow_mut();
            let mut selected_results = HashSet::new();
            let mut counts = BTreeMap::new();
            let rows: Vec<EntryRow> = st
                .results
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    let tags = entry_tags(e);
                    for tag in &tags {
                        *counts.entry(tag.clone()).or_default() += 1;
                    }
                    let tracked = st.backend.is_tracked(e, os);
                    let selected = !tracked && st.selected_results.contains(&e.name);
                    if selected {
                        selected_results.insert(e.name.clone());
                    }
                    if !st.search_filter.matches(&tags) {
                        return None;
                    }
                    let icon = st.backend.entry_icon_url(e).and_then(|url| load_icon(&st.backend, &icons, &url));
                    Some(EntryRow {
                        key: i as i32,
                        selected,
                        name: e.name.clone().into(),
                        author: e.author.clone().unwrap_or_default().into(),
                        description: e.description.clone().into(),
                        categories: e.categories.join(", ").into(),
                        verified: e.verified,
                        tracked,
                        has_icon: icon.is_some(),
                        icon: icon.unwrap_or_default(),
                        initial: initial(&e.name),
                    })
                })
                .collect();
            st.selected_results = selected_results;
            ui.set_results_selected(st.selected_results.len() as i32);
            let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
            counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            update_rows(&search_tags, filter_chips(counts, &st.search_filter));
            ui.set_search_match_all(st.search_filter.match_all);
            ui.set_search_has_tags(!st.search_filter.tags.is_empty());
            update_rows(&results_model, rows);
        }
    };
    let refresh_results = Rc::new(refresh_results);
    let do_search = {
        let ui = ui.as_weak();
        let state = state.clone();
        let refresh_results = refresh_results.clone();
        move || {
            let Some(ui) = ui.upgrade() else { return };
            {
                let mut st = state.borrow_mut();
                st.selected_results.clear();
                st.results = st.backend.search(search_platform(&ui), &ui.get_query());
            }
            refresh_results();
        }
    };
    // Backend changes arrive on a worker thread; hop to the UI thread.
    {
        let weak = ui.as_weak();
        backend.set_on_change(move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_backend_changed());
        });
    }
    do_search();
    refresh();

    let key_of = {
        let state = state.clone();
        move |k: i32| -> Option<AppId> {
            let st = state.borrow();
            if k < 0 {
                return st.selected.clone();
            }
            st.app_ids.get(k as usize).cloned()
        }
    };
    let key_of = Rc::new(key_of);

    ui.on_search_changed(do_search);
    {
        let r = refresh.clone();
        let s = refresh_results.clone();
        ui.on_backend_changed(move || {
            r();
            s();
        });
    }
    {
        let weak = ui.as_weak();
        let st = state.clone();
        let installed = installed.clone();
        ui.on_installed_filter_changed(move || {
            if let Some(ui) = weak.upgrade() {
                let st = st.borrow();
                installed.borrow_mut().refresh(&ui, &st.backend, &icons, &st.backend.snapshot(), &st.library_filter);
            }
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        let s = refresh_results.clone();
        ui.on_filter_tags(move |search, action, tag| {
            let mut st = st.borrow_mut();
            let filter = if search {
                &mut st.search_filter
            } else {
                st.active_group = None;
                &mut st.library_filter
            };
            match action {
                FilterAction::ToggleTag => {
                    if !filter.tags.remove(tag.as_str()) {
                        filter.tags.insert(tag.to_string());
                    }
                }
                FilterAction::ToggleMode => filter.match_all = !filter.match_all,
                FilterAction::Clear => *filter = TagFilter::default(),
            }
            drop(st);
            if search { s(); } else { r(); }
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        ui.on_activate_group(move |name| {
            let mut st = st.borrow_mut();
            if st.active_group.as_deref() == Some(name.as_str()) {
                st.active_group = None;
                st.library_filter = TagFilter::default();
            } else if let Some(g) = st.backend.snapshot().groups.into_iter().find(|g| g.name == name.as_str()) {
                st.library_filter = TagFilter { tags: g.tags, match_all: g.match_all, untagged: g.untagged };
                st.active_group = Some(g.name);
            }
            drop(st);
            r();
        });
    }
    {
        let st = state.clone();
        ui.on_save_group(move |name| {
            let name = name.trim();
            let mut st = st.borrow_mut();
            if name.is_empty() || st.library_filter.tags.is_empty() {
                return false;
            }
            st.backend.save_group(Group {
                name: name.to_owned(),
                tags: st.library_filter.tags.clone(),
                match_all: st.library_filter.match_all,
                untagged: st.library_filter.untagged,
            });
            st.active_group = Some(name.to_owned());
            true
        });
    }
    {
        let st = state.clone();
        ui.on_rename_group(move |old, name| {
            let name = name.trim();
            if name.is_empty() {
                return false;
            }
            let mut st = st.borrow_mut();
            st.backend.rename_group(&old, name);
            let groups = st.backend.snapshot().groups;
            let renamed = groups.iter().any(|g| g.name == name)
                && (name == old.as_str() || !groups.iter().any(|g| g.name == old.as_str()));
            if renamed && st.active_group.as_deref() == Some(old.as_str()) {
                st.active_group = Some(name.to_owned());
            }
            renamed
        });
    }
    {
        let st = state.clone();
        ui.on_delete_group(move |name| {
            let mut st = st.borrow_mut();
            if st.active_group.as_deref() == Some(name.as_str()) {
                st.active_group = None;
            }
            st.backend.delete_group(&name);
        });
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_tag_app(move |i, action, tag| {
            if let Some(id) = k(i) {
                apply_tag_action(&b, &[app_target(id)], action, &tag);
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_tag_program(move |key, action, tag| {
            apply_tag_action(&b, &[TagTarget::Program { key: key.to_string() }], action, &tag);
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let list = installed.clone();
        ui.on_tag_selected(move |programs, action, tag| {
            let targets: Vec<_> = if programs {
                list.borrow().selected.iter().cloned().map(|key| TagTarget::Program { key }).collect()
            } else {
                st.borrow().selected_apps.iter().cloned().map(app_target).collect()
            };
            apply_tag_action(&b, &targets, action, &tag);
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_open_manual(move |key| {
            let Some(ui) = weak.upgrade() else { return };
            let program = if key.is_empty() {
                None
            } else {
                let Some(program) = b.snapshot().manual.into_iter().find(|m| m.key == key.as_str()) else { return };
                Some(program)
            };
            ui.set_manual_key(key);
            let (name, version, publisher, path) = program.map(|m| {
                (m.name, m.version.unwrap_or_default(), m.publisher.unwrap_or_default(), m.path.unwrap_or_default())
            }).unwrap_or_default();
            ui.set_manual_name(name.into());
            ui.set_manual_version(version.into());
            ui.set_manual_publisher(publisher.into());
            ui.set_manual_path(path.into());
            ui.set_manual_open(true);
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_pick_manual_path(move |exe| {
            let Some(ui) = weak.upgrade() else { return };
            let path = if exe { files::pick_exe() } else { files::pick_folder() };
            let Some(path) = path else { return };
            ui.set_manual_path(path.to_string_lossy().as_ref().into());
            if exe {
                let info = files::exe_info(&path);
                if ui.get_manual_name().trim().is_empty() {
                    ui.set_manual_name(info.name.unwrap_or_default().into());
                }
                if ui.get_manual_version().trim().is_empty() {
                    ui.set_manual_version(info.version.unwrap_or_default().into());
                }
                if ui.get_manual_publisher().trim().is_empty() {
                    ui.set_manual_publisher(info.publisher.unwrap_or_default().into());
                }
            }
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_save_manual(move || {
            let Some(ui) = weak.upgrade() else { return };
            let key = ui.get_manual_key();
            let name = ui.get_manual_name().trim().to_owned();
            let optional = |value: SharedString| {
                let value = value.trim();
                (!value.is_empty()).then(|| value.to_owned())
            };
            let version = optional(ui.get_manual_version());
            let publisher = optional(ui.get_manual_publisher());
            let path = optional(ui.get_manual_path());
            if key.is_empty() {
                if b.add_manual(&name, version, publisher, path).is_none() {
                    return;
                }
            } else {
                if name.is_empty() {
                    ui.set_status("Give the program a name".into());
                    return;
                }
                b.update_manual(ManualProgram { key: key.to_string(), name, version, publisher, path });
            }
            ui.set_manual_open(false);
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_remove_manual(move |key| {
            if let Some(ui) = weak.upgrade() {
                if ui.get_manual_key() == key {
                    ui.set_manual_open(false);
                }
            }
            b.remove_manual(&key);
        });
    }
    {
        let st = state.clone();
        let k = key_of.clone();
        let r = refresh.clone();
        ui.on_set_app_selected(move |i, selected| {
            if let Some(id) = k(i) {
                set_selected(&mut st.borrow_mut().selected_apps, id, selected);
                r();
            }
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        let model = apps_model.clone();
        ui.on_select_apps(move |preset| {
            let mut st = st.borrow_mut();
            st.selected_apps = match preset {
                AppSelection::None => HashSet::new(),
                AppSelection::All | AppSelection::WithUpdates => model.iter()
                    .filter(|row| preset == AppSelection::All || row.update)
                    .filter_map(|row| st.app_ids.get(row.key as usize).cloned())
                    .collect(),
            };
            drop(st);
            r();
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let r = refresh.clone();
        ui.on_act_on_apps(move |action| {
            let ids: Vec<AppId> = {
                let st = st.borrow();
                st.app_ids.iter().filter(|id| st.selected_apps.contains(*id)).cloned().collect()
            };
            if ids.is_empty() {
                return;
            }
            match action {
                AppAction::Check => b.check_many(Some(ids)),
                AppAction::Update => b.update_many(&ids),
                AppAction::Download => b.download_many(&ids),
                AppAction::Remove => {
                    b.remove_many(&ids);
                    let mut st = st.borrow_mut();
                    st.selected_apps.clear();
                    if st.selected.as_ref().is_some_and(|id| ids.contains(id)) {
                        st.selected = None;
                    }
                    drop(st);
                    r();
                }
            }
        });
    }
    {
        let st = state.clone();
        let r = refresh_results.clone();
        ui.on_set_result_selected(move |i, selected| {
            let mut st = st.borrow_mut();
            if let Some(name) = st.results.get(i as usize).map(|e| e.name.clone()) {
                set_selected(&mut st.selected_results, name, selected);
            }
            drop(st);
            r();
        });
    }
    {
        let st = state.clone();
        let r = refresh_results.clone();
        let model = results_model.clone();
        ui.on_select_results(move |all| {
            st.borrow_mut().selected_results = if all {
                model.iter().filter(|row| !row.tracked).map(|row| row.name.to_string()).collect()
            } else {
                HashSet::new()
            };
            r();
        });
    }
    {
        let b = backend.clone();
        let st = state.clone();
        let r = refresh_results.clone();
        let weak = ui.as_weak();
        ui.on_add_selected(move || {
            let Some(ui) = weak.upgrade() else { return };
            let entries: Vec<CatalogEntry> = {
                let mut st = st.borrow_mut();
                let entries = st.results.iter().filter(|e| st.selected_results.contains(&e.name)).cloned().collect();
                st.selected_results.clear();
                entries
            };
            if !entries.is_empty() {
                b.add_entries(&entries, search_platform(&ui));
            }
            r();
        });
    }
    {
        let list = installed.clone();
        let weak = ui.as_weak();
        ui.on_set_program_selected(move |key, selected| {
            let Some(ui) = weak.upgrade() else { return };
            let mut list = list.borrow_mut();
            set_selected(&mut list.selected, key.to_string(), selected);
            list.update_selection(&ui);
        });
    }
    {
        let list = installed.clone();
        let weak = ui.as_weak();
        ui.on_select_programs(move |preset| {
            let Some(ui) = weak.upgrade() else { return };
            let list = &mut *list.borrow_mut();
            // Apply the preset only to the currently visible rows.
            for row in list.model.iter() {
                let selected = match preset {
                    ProgramSelection::All => true,
                    ProgramSelection::None => false,
                    ProgramSelection::WithRepo => row.candidates.row_count() > 0 || row.tracked.row_count() > 0,
                    ProgramSelection::Untracked => row.tracked.row_count() == 0,
                };
                set_selected(&mut list.selected, row.key.to_string(), selected);
            }
            list.update_selection(&ui);
        });
    }
    {
        let b = backend.clone();
        ui.on_act_on_programs(move |action| {
            let keys: Vec<String> = installed.borrow().selected.iter().cloned().collect();
            if keys.is_empty() {
                return;
            }
            match action {
                ProgramAction::Find => b.find_repos_many(Some(keys)),
                ProgramAction::Track => {
                    b.track_official_many(&keys);
                }
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_rescan(move || b.refresh_installed());
    }
    {
        let b = backend.clone();
        ui.on_find_all(move || {
            if b.snapshot().finding.is_some() {
                b.stop_finding();
            } else {
                b.find_repos_all();
            }
        });
    }
    {
        let b = backend.clone();
        ui.on_find_repo(move |key| b.find_repos(&key));
    }
    {
        let b = backend.clone();
        ui.on_link_repo(move |key, url| {
            let url = url.trim();
            if url.is_empty() {
                return false;
            }
            b.link_installed(&key, url);
            true
        });
    }
    {
        let b = backend.clone();
        ui.on_remove_repo(move |url| b.remove(&url, Os::current()));
    }
    {
        let b = backend.clone();
        ui.on_check_all(move || b.check(None));
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_check(move |i| {
            if let Some(key) = k(i) {
                b.check(Some(key));
            }
        });
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        ui.on_download(move |i| {
            if let Some((u, o)) = k(i) {
                b.download(&u, o);
            }
        });
    }
    {
        let b = backend.clone();
        let k = key_of.clone();
        let st = state.clone();
        let r = refresh.clone();
        ui.on_remove(move |i| {
            if let Some((u, o)) = k(i) {
                b.remove(&u, o);
                st.borrow_mut().selected = None;
                r();
            }
        });
    }
    {
        let k = key_of.clone();
        let st = state.clone();
        let r = refresh.clone();
        ui.on_select(move |i| {
            st.borrow_mut().selected = k(i);
            r();
        });
    }
    {
        let st = state.clone();
        let r = refresh.clone();
        ui.on_close_detail(move || {
            st.borrow_mut().selected = None;
            r();
        });
    }
    {
        let st = state.clone();
        let weak = ui.as_weak();
        let s = refresh_results.clone();
        ui.on_add_entry(move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let os = search_platform(&ui);
            let entry = st.borrow().results.get(i as usize).cloned();
            if let Some(e) = entry {
                st.borrow().backend.add_entry(&e, os);
            }
            s();
        });
    }
    {
        let b = backend.clone();
        let weak = ui.as_weak();
        ui.on_add_url_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let url = ui.get_add_url().trim().to_string();
            if !url.is_empty() {
                let os = search_platform(&ui);
                b.add_url(&url, os);
                ui.set_add_url(SharedString::default());
            }
        });
    }

    // Tray (Windows/macOS): poll menu clicks on a UI timer.
    let tray = discoverium_tray::create("Discoverium");
    let _timer = slint::Timer::default();
    if let Some(tray) = tray {
        let b = backend.clone();
        let weak = ui.as_weak();
        _timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(300), move || {
            for action in tray.poll() {
                match action {
                    discoverium_tray::TrayAction::Open => {
                        if let Some(ui) = weak.upgrade() {
                            let _ = ui.show();
                        }
                    }
                    discoverium_tray::TrayAction::Check => b.check(None),
                    discoverium_tray::TrayAction::Quit => {
                        let _ = slint::quit_event_loop();
                    }
                }
            }
        });
    }

    ui.run()
}

