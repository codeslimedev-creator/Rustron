use crate::app::State;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Handle to a created window + its system webview.
/// Mirrors Electron `BrowserWindow` / `webContents`.
pub struct BrowserWindowHandle {
    pub id: u64,
    pub(crate) state: Arc<Mutex<State>>,
}

impl BrowserWindowHandle {
    pub fn load_url(&self, url: &str) {
        let st = self.state.lock().unwrap();
        if let Some(wv) = st.webviews.get(&self.id) {
            let _ = wv.load_url(url);
        }
    }
    pub fn load_file(&self, path: &Path) {
        self.load_url(&format!("file://{}", path.display()));
    }
    /// Electron `webContents.loadHTML` — native wry implementation
    /// (not a data: URL hack; `with_html`/`load_html` in wry 0.54).
    pub fn load_html(&self, html: &str) {
        let st = self.state.lock().unwrap();
        if let Some(wv) = st.webviews.get(&self.id) {
            let _ = wv.load_html(html);
        }
    }
    pub fn reload(&self) {
        let st = self.state.lock().unwrap();
        if let Some(wv) = st.webviews.get(&self.id) {
            let _ = wv.reload();
        }
    }
    pub fn evaluate(&self, script: &str) {
        let st = self.state.lock().unwrap();
        if let Some(wv) = st.webviews.get(&self.id) {
            let _ = wv.evaluate_script(script);
        }
    }
    /// Electron `BrowserWindow.close()`.
    pub fn close(&self) {
        let mut st = self.state.lock().unwrap();
        st.webviews.remove(&self.id);
        st.windows.remove(&self.id);
    }
    /// Electron `BrowserWindow.minimize()`.
    pub fn minimize(&self) {
        let st = self.state.lock().unwrap();
        if let Some(w) = st.windows.get(&self.id) { w.set_minimized(true); }
    }
    /// Electron `BrowserWindow.maximize()`.
    pub fn maximize(&self) {
        let st = self.state.lock().unwrap();
        if let Some(w) = st.windows.get(&self.id) { w.set_maximized(true); }
    }
    /// Electron `BrowserWindow.unmaximize()`.
    pub fn unmaximize(&self) {
        let st = self.state.lock().unwrap();
        if let Some(w) = st.windows.get(&self.id) { w.set_maximized(false); }
    }
    /// Electron `BrowserWindow.focus()`.
    pub fn focus(&self) {
        let st = self.state.lock().unwrap();
        if let Some(w) = st.windows.get(&self.id) { w.set_focus(); }
        if let Some(wv) = st.webviews.get(&self.id) { let _ = wv.focus(); }
    }
    /// Electron `BrowserWindow.setTitle()`.
    pub fn set_title(&self, title: &str) {
        let st = self.state.lock().unwrap();
        if let Some(w) = st.windows.get(&self.id) { w.set_title(title); }
    }
    pub fn is_maximized(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.windows.get(&self.id).map(|w| w.is_maximized()).unwrap_or(false)
    }
    pub fn is_minimized(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.windows.get(&self.id).map(|w| w.is_minimized()).unwrap_or(false)
    }
    pub fn is_visible(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.windows.get(&self.id).map(|w| w.is_visible()).unwrap_or(false)
    }
}
