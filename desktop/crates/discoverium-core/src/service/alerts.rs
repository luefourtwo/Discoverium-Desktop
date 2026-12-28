//! Windows notifications for updates, failed checks, Misc items and
//! finished downloads. Each kind has its own switch in Settings › Updates,
//! all off until turned on. The front end supplies how to show one
//! (`discoverium-platform`); Windows holds them back during Focus Assist.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Backend;

pub const NOTIFY_UPDATES: &str = "notifyUpdates";
pub const NOTIFY_ERRORS: &str = "notifyErrors";
pub const NOTIFY_MISC: &str = "notifyMisc";
pub const NOTIFY_DOWNLOADS: &str = "notifyDownloads";

/// (key, label) of the switches, in Settings order.
pub const SWITCHES: &[(&str, &str)] = &[
    (NOTIFY_UPDATES, "Notify me when updates are found"),
    (NOTIFY_ERRORS, "Notify me when checks fail"),
    (NOTIFY_MISC, "Notify me when a Misc item changes"),
    (NOTIFY_DOWNLOADS, "Notify me when a download finishes"),
];

/// Shows one notification: (title, text).
pub type Alerter = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// "Discoverium: 3 updates" / "Tool, Other and 1 more".
pub fn list_text(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

pub fn updates_alert(names: &[String]) -> Option<(String, String)> {
    (!names.is_empty()).then(|| {
        let n = names.len();
        (format!("{n} update{} available", if n == 1 { "" } else { "s" }), list_text(names))
    })
}

pub fn errors_alert(names: &[String]) -> Option<(String, String)> {
    (!names.is_empty()).then(|| {
        let n = names.len();
        (format!("{n} check{} failed", if n == 1 { "" } else { "s" }), format!("{}. See Settings › About › Activity log.", list_text(names)))
    })
}

pub fn wants(ui: &BTreeMap<String, serde_json::Value>, key: &str) -> bool {
    ui.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

impl Backend {
    /// How notifications are shown (from `discoverium-platform`).
    pub fn set_alerter(&self, a: Alerter) {
        *self.alerter.lock().unwrap() = Some(a);
    }

    /// What to undo when every notification is turned off again (the
    /// platform's app ID registration).
    pub fn set_alert_forget(&self, f: Arc<dyn Fn() + Send + Sync>) {
        *self.alert_forget.lock().unwrap() = Some(f);
    }

    pub(crate) fn alerts_changed(&self) {
        let any = {
            let s = self.state.lock().unwrap();
            SWITCHES.iter().any(|(k, _)| wants(&s.ui, k))
        };
        if !any {
            let f = self.alert_forget.lock().unwrap().clone();
            if let Some(f) = f {
                f();
            }
        }
    }

    /// Shows a notification if its switch (`key`) is on.
    pub(crate) fn alert(&self, key: &str, msg: Option<(String, String)>) {
        let Some((title, text)) = msg else { return };
        if !wants(&self.state.lock().unwrap().ui, key) {
            return;
        }
        let a = self.alerter.lock().unwrap().clone();
        if let Some(a) = a {
            a(&title, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn texts_and_switches() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(updates_alert(&n(&["A"])).unwrap(), ("1 update available".into(), "A".into()));
        assert_eq!(updates_alert(&n(&["A", "B", "C", "D"])).unwrap().1, "A, B and 2 more");
        assert_eq!(errors_alert(&n(&["A", "B"])).unwrap().0, "2 checks failed");
        assert!(updates_alert(&[]).is_none());

        let dir = std::env::temp_dir().join(format!("disc-alerts-{}", std::process::id()));
        let b = Backend::new(dir.join("apps.json"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        b.set_alerter(Arc::new(move |t, x| s.lock().unwrap().push(format!("{t}|{x}"))));
        b.alert(NOTIFY_UPDATES, updates_alert(&n(&["A"])));
        assert!(seen.lock().unwrap().is_empty(), "off until turned on");
        b.set_ui([(NOTIFY_UPDATES.to_string(), true.into())].into());
        b.alert(NOTIFY_UPDATES, updates_alert(&n(&["A"])));
        b.alert(NOTIFY_ERRORS, errors_alert(&n(&["A"])));
        assert_eq!(*seen.lock().unwrap(), ["1 update available|A"]);
        let forgot = Arc::new(Mutex::new(0));
        let f = forgot.clone();
        b.set_alert_forget(Arc::new(move || *f.lock().unwrap() += 1));
        b.set_ui([(NOTIFY_ERRORS.to_string(), true.into())].into());
        assert_eq!(*forgot.lock().unwrap(), 0, "still on");
        b.set_ui([(NOTIFY_UPDATES.to_string(), serde_json::Value::Null), (NOTIFY_ERRORS.to_string(), serde_json::Value::Null)].into());
        assert_eq!(*forgot.lock().unwrap(), 1, "all off: registration removed");
        let _ = std::fs::remove_dir_all(dir);
    }
}
