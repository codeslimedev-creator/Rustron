use serde::{Deserialize, Serialize};
/// Electron `app` module equivalents.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub path: String,
    pub user_data_dir: String,
    pub locale: String,
}
impl AppInfo {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self { name: name.into(), version: version.into(), ..Default::default() }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppEvent { Ready, WindowAllClosed, BeforeQuit, Activate }
