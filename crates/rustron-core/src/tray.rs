use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrayOptions { pub title: String, pub tooltip: String }
/// System tray is delegated to the `tray-icon` crate in the host crate.
pub trait TrayBackend: Send + Sync {
    fn set_tooltip(&self, tooltip: &str) -> crate::Result<()>;
    fn set_title(&self, title: &str) -> crate::Result<()>;
}
