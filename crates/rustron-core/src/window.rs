use serde::{Deserialize, Serialize};

/// Mirrors Electron `BrowserWindow` constructor options (subset that maps
/// to a native OS window + system webview).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowOptions {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub resizable: bool,
    pub minimizable: bool,
    pub maximizable: bool,
    pub fullscreen: bool,
    pub always_on_top: bool,
    pub decorations: bool,
    pub transparent: bool,
    pub background_color: String,
    /// Electron `webPreferences` equivalents that the system webview can honour.
    pub webview: WebViewPreferences,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebViewPreferences {
    pub node_integration: bool,
    pub context_isolation: bool,
    pub devtools: bool,
    pub java_script_enabled: bool,
    pub allow_http: bool,
}

impl Default for WebViewPreferences {
    fn default() -> Self {
        Self { node_integration: false, context_isolation: true, devtools: true,
               java_script_enabled: true, allow_http: true }
    }
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self { title: "Rustron".into(), width: 800, height: 600, x: None, y: None,
               resizable: true, minimizable: true, maximizable: true,
               fullscreen: false, always_on_top: false, decorations: true,
               transparent: false, background_color: "#ffffff".into(),
               webview: WebViewPreferences::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowState { Normal, Minimized, Maximized, Fullscreen, Closed }
