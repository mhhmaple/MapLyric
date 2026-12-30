//! Notifications of the operating system. Clicking one opens the window.

#[cfg(windows)]
pub fn show(title: &str, text: &str) {
    let _ = toast(title, text);
}

#[cfg(windows)]
fn toast(title: &str, text: &str) -> windows::core::Result<()> {
    use crate::{api, data_dir};
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    const ID: &str = "Maple.MapLyric";

    // Windows takes the name and the icon of the sender from the registry
    let icon = data_dir().join("icon.png");
    let _ = std::fs::write(&icon, include_bytes!("../assets/icon.png"));
    if let Ok(key) = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{ID}")) {
        let _ = key.set_string("DisplayName", "MapLyric");
        let _ = key.set_string("IconUri", icon.to_string_lossy());
    }
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(text)
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    toast.Activated(&TypedEventHandler::new(|_, _| {
        api::open_window();
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))?.Show(&toast)?;
    std::mem::forget(toast); // it must live for the click to arrive
    Ok(())
}

#[cfg(not(windows))]
pub fn show(title: &str, text: &str) {
    // passed as arguments, so nothing in them can be read as AppleScript
    let script = "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv)\nend run";
    let _ = std::process::Command::new("osascript").args(["-e", script, title, text]).spawn();
}
