use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NotificationOptions { pub title: String, pub body: String, pub silent: bool }
/// Host implementations: `notify-rust` (Linux), UNUserNotificationCenter via
/// `objc2` (macOS), WinRT Toast via `windows` crate (Windows). Core is data-only.
pub trait Notifier: Send + Sync {
    fn notify(&self, options: &NotificationOptions) -> crate::Result<()>;
}
