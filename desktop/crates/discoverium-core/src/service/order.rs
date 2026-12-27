//! The Apps list's order (upstream's sort column and order, pinned apps
//! first, "pin updates", "bury non-installed") and its tag groups.

use std::cmp::Ordering;

use super::{has_update, Snapshot};
use crate::model::App;

pub const SORT_KEY: &str = "sortColumn";
pub const ORDER_KEY: &str = "sortOrder";
pub const PIN_UPDATES_KEY: &str = "pinUpdates";
pub const BURY_KEY: &str = "buryNonInstalled";
pub const GROUP_KEY: &str = "groupByCategory";

/// (saved value, label). Upstream's values; "nameAuthor" is the default.
pub const SORTS: [(&str, &str); 4] = [
    ("nameAuthor", "Name"),
    ("authorName", "Author"),
    ("releaseDate", "Release date"),
    ("added", "Date added"),
];
pub const UNTAGGED_GROUP: &str = "Untagged";

fn ui_str<'a>(snap: &'a Snapshot, key: &str) -> Option<&'a str> {
    snap.ui.get(key).and_then(|v| v.as_str())
}
fn ui_bool(snap: &Snapshot, key: &str) -> bool {
    snap.ui.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The sort in use: (column, descending).
pub fn sort_choice(snap: &Snapshot) -> (&'static str, bool) {
    let col = ui_str(snap, SORT_KEY).and_then(|c| SORTS.iter().find(|(k, _)| *k == c)).map_or("nameAuthor", |(k, _)| k);
    (col, ui_str(snap, ORDER_KEY) == Some("descending"))
}

/// An app's group under "Group by tag": its first tag, else Untagged.
pub fn group_of(snap: &Snapshot, app: &App) -> String {
    snap.app_tags(app).tags.into_iter().next().unwrap_or_else(|| UNTAGGED_GROUP.to_string())
}

impl Snapshot {
    /// Puts `apps` in the Apps list's order and returns each app's group
    /// ("" for all when grouping is off). A list shows a heading wherever the
    /// group changes between the rows it shows, so filters keep headings.
    pub fn order_apps(&mut self) -> Vec<String> {
        let (col, desc) = sort_choice(self);
        let pin_updates = ui_bool(self, PIN_UPDATES_KEY);
        let bury = ui_bool(self, BURY_KEY);
        let grouped = ui_bool(self, GROUP_KEY);
        let mut rows: Vec<(usize, App, String)> =
            std::mem::take(&mut self.apps).into_iter().enumerate().map(|(i, a)| { let g = if grouped { group_of(self, &a) } else { String::new() }; (i, a, g) }).collect();
        let lower = |s: &str| s.to_lowercase();
        // A custom name or author (appName / appAuthor) sorts as shown.
        let shown = |a: &App, key: &str, own: &str| a.setting_str(key).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(own).to_lowercase();
        rows.sort_by(|(ia, a, ga), (ib, b, gb)| {
            let group = match (ga == UNTAGGED_GROUP, gb == UNTAGGED_GROUP) {
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                _ => lower(ga).cmp(&lower(gb)),
            };
            let by_col = match col {
                "authorName" => shown(a, "appAuthor", &a.author).cmp(&shown(b, "appAuthor", &b.author)).then(shown(a, "appName", &a.name).cmp(&shown(b, "appName", &b.name))),
                "releaseDate" => a.release_date.cmp(&b.release_date),
                "added" => ia.cmp(ib),
                _ => shown(a, "appName", &a.name).cmp(&shown(b, "appName", &b.name)).then(shown(a, "appAuthor", &a.author).cmp(&shown(b, "appAuthor", &b.author))),
            };
            let by_col = if desc { by_col.reverse() } else { by_col };
            group
                .then(b.pinned.cmp(&a.pinned))
                .then(if pin_updates { has_update(b).cmp(&has_update(a)) } else { Ordering::Equal })
                .then(if bury { a.installed_version.is_none().cmp(&b.installed_version.is_none()) } else { Ordering::Equal })
                .then(by_col)
                .then(ia.cmp(ib))
        });
        let mut groups = Vec::with_capacity(rows.len());
        for (_, a, g) in rows {
            groups.push(g);
            self.apps.push(a);
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::Os;

    fn app(name: &str, author: &str) -> App {
        let mut a = super::super::app_from_url(&format!("https://github.com/{author}/{name}"), Os::Windows).unwrap();
        a.name = name.into();
        a.author = author.into();
        a
    }
    fn names(s: &Snapshot) -> Vec<&str> {
        s.apps.iter().map(|a| a.name.as_str()).collect()
    }

    #[test]
    fn name_order_with_pinned_first_and_options() {
        let mut s = Snapshot::default();
        let mut c = app("carrot", "zed");
        c.installed_version = Some("1".into());
        let mut b = app("Banana", "amy");
        b.pinned = true;
        let mut a = app("apple", "bob");
        a.latest_version = "2".into();
        a.installed_version = Some("1".into());
        s.apps = vec![c, b, a];
        s.order_apps();
        assert_eq!(names(&s), ["Banana", "apple", "carrot"], "pinned first, then by name, case ignored");
        s.ui.insert(ORDER_KEY.into(), "descending".into());
        s.order_apps();
        assert_eq!(names(&s), ["Banana", "carrot", "apple"]);
        s.ui.insert(SORT_KEY.into(), "authorName".into());
        s.ui.insert(ORDER_KEY.into(), "ascending".into());
        s.ui.insert(BURY_KEY.into(), true.into());
        s.order_apps();
        assert_eq!(names(&s), ["Banana", "apple", "carrot"], "Banana is pinned; amy < bob < zed");
        s.ui.insert(SORT_KEY.into(), "nameAuthor".into());
        s.ui.insert(PIN_UPDATES_KEY.into(), true.into());
        s.apps.iter_mut().for_each(|a| a.pinned = false);
        s.order_apps();
        assert_eq!(names(&s)[0], "apple", "the app with an update comes first");
        assert_eq!(names(&s)[2], "Banana", "not installed goes last");
    }

    #[test]
    fn groups_by_first_tag_with_untagged_last() {
        let mut s = Snapshot::default();
        s.apps = vec![app("b", "x"), app("a", "x"), app("c", "x")];
        let key = |a: &App| super::super::library::tag_key_app(&a.url, a.platform);
        let mut t = crate::tags::TagSet::default();
        t.tags.insert("Media".into());
        s.tags.insert(key(&s.apps[0]), t.clone());
        s.tags.insert(key(&s.apps[2]), t);
        s.ui.insert(GROUP_KEY.into(), true.into());
        let heads = s.order_apps();
        assert_eq!(names(&s), ["b", "c", "a"]);
        assert_eq!(heads, ["Media", "Media", "Untagged"]);
    }
}
