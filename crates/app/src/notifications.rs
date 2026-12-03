//! Best-effort desktop delivery: notification failures never change rename results.
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub message: String,
    pub timestamp: u64,
    pub status: &'static str,
}

fn status(message: &str) -> &'static str {
    let message = message.to_lowercase();
    if ["error", "failed", "could not", "cannot", "couldn't"]
        .iter()
        .any(|word| message.contains(word))
    {
        "Error"
    } else if ["warning", "required", "missing", "conflict", "unavailable"]
        .iter()
        .any(|word| message.contains(word))
    {
        "Warning"
    } else if [
        "success",
        "completed",
        "finished",
        "restored",
        "connected",
        "saved",
        "downloaded",
    ]
    .iter()
    .any(|word| message.contains(word))
    {
        "Success"
    } else {
        "Info"
    }
}

pub fn record(history: &mut Vec<Entry>, message: String) {
    if message.trim().is_empty() || history.last().is_some_and(|entry| entry.message == message) {
        return;
    }
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    history.push(Entry {
        status: status(&message),
        message,
        timestamp,
    });
    if history.len() > 100 {
        history.remove(0);
    }
}

use dioxus::prelude::*;

#[component]
pub fn History(history: Signal<Vec<Entry>>) -> Element {
    use_effect(move || {
        let _ = history();
        let _ = document::eval("document.querySelectorAll('[data-notification-time]').forEach(node => { const date = new Date(Number(node.dataset.notificationTime) * 1000); node.dateTime = date.toISOString(); node.textContent = date.toLocaleString(undefined, {month:'short', day:'numeric', hour:'numeric', minute:'2-digit'}); });");
    });
    rsx! {div {class:"notification-list",
        for (index, entry) in history.read().iter().enumerate().rev() {
            article {key:"{entry.timestamp}-{index}",class:"notification-item","data-status":entry.status,
                div {class:"notification-meta",
                    span {class:"notification-status","{entry.status}"}
                    time {"data-notification-time":entry.timestamp.to_string(),"Notification time"}
                }
                p {"{entry.message}"}
            }
        }
    }}
}

#[cfg(windows)]
const APP_ID: &str = "MediaManager.Desktop";

#[cfg(windows)]
fn register() -> anyhow::Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))?;
    key.set_value("DisplayName", &"Media Manager")?;
    key.set_value("ShowInSettings", &1u32)?;
    let id: Vec<u16> = APP_ID.encode_utf16().chain(Some(0)).collect();
    // The string remains valid for the duration of this native call.
    let result = unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr())
    };
    anyhow::ensure!(
        result >= 0,
        "Could not set notification app identity: {result}"
    );
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn show(title: &str, body: &str) -> anyhow::Result<()> {
    #[cfg(windows)]
    register()?;
    let mut notification = notify_rust::Notification::new();
    notification
        .appname("Media Manager")
        .summary(title)
        .body(body);
    #[cfg(windows)]
    notification.app_id(APP_ID);
    notification.show()?;
    Ok(())
}

pub fn completed(body: String) {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    std::thread::spawn(move || {
        if let Err(error) = show("Rename finished", &body) {
            eprintln!("System notification unavailable: {error:#}");
        }
    });
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let _ = body; // Native notification and background-job bridges are not installed yet.
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    #[test]
    fn history_deduplicates_and_limits_entries() {
        let mut entries = Vec::new();
        super::record(&mut entries, String::new());
        super::record(&mut entries, "Restored".into());
        super::record(&mut entries, "Restored".into());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].message, "Restored");
        assert_eq!(entries[0].status, "Success");
        for i in 0..100 {
            super::record(&mut entries, i.to_string());
        }
        assert_eq!(entries.len(), 100);
        assert_eq!(entries.first().unwrap().message, "0");
    }
    #[test]
    fn status_prioritizes_errors_over_success_words() {
        assert_eq!(super::status("Could not save restored settings"), "Error");
        assert_eq!(super::status("Connection required"), "Warning");
        assert_eq!(super::status("Library connected."), "Success");
        assert_eq!(super::status("Checking for updates"), "Info");
    }
    #[test]
    #[ignore = "sends a real system notification; run in an interactive desktop session"]
    fn desktop_notification_smoke() {
        super::show(
            "Media Manager",
            "Rename completion notifications are ready.",
        )
        .unwrap();
    }
}
