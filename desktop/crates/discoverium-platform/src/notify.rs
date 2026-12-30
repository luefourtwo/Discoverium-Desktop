//! Windows notifications (toasts) for the core's alerts.
//!
//! An unpackaged program needs an app ID that Windows knows to show
//! toasts under its own name: it is registered for the signed-in user
//! (HKCU\Software\Classes\AppUserModelId\Discoverium.Desktop, a display
//! name only) the first time a notification is shown, which only happens
//! after the user turns one on, and removed when all are off again.
//! Windows itself holds toasts back during Focus Assist.

use std::sync::Arc;

use discoverium_core::service::alerts::Alerter;

pub const APP_ID: &str = "Discoverium.Desktop";
const KEY: &str = r"Software\Classes\AppUserModelId\Discoverium.Desktop";

/// Text safe inside the toast's XML.
pub fn xml_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// The toast's XML: a title and one line of text.
pub fn toast_xml(title: &str, text: &str) -> String {
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        xml_text(title),
        xml_text(text)
    )
}

#[cfg(windows)]
fn register() -> anyhow::Result<()> {
    let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(KEY)?;
    key.set_value("DisplayName", &"Discoverium")?;
    Ok(())
}

/// Removes the app ID registration (when every notification is off).
pub fn forget() {
    #[cfg(windows)]
    {
        let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).delete_subkey_all(KEY);
    }
}

#[cfg(windows)]
fn show(title: &str, text: &str) -> anyhow::Result<()> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    register()?;
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(title, text)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)?;
    Ok(())
}

/// How the core shows its alerts. A failure is only printed; it never
/// stops a check.
pub fn alerter() -> Alerter {
    Arc::new(|title: &str, text: &str| {
        #[cfg(windows)]
        if let Err(e) = show(title, text) {
            eprintln!("notification failed: {e:#}");
        }
        #[cfg(not(windows))]
        let _ = (title, text);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_text_is_escaped() {
        assert_eq!(
            toast_xml("2 updates available", "Tool <beta> & \"Other\""),
            r#"<toast><visual><binding template="ToastGeneric"><text>2 updates available</text><text>Tool &lt;beta&gt; &amp; &quot;Other&quot;</text></binding></visual></toast>"#
        );
    }
}
