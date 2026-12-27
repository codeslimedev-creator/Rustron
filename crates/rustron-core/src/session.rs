/// Electron `session` / cookies / webRequest are Chromium-internal.
/// With a system webview there is no equivalent API: cookies are owned by
/// WebView2 / WKWebView / WebKitGTK. Modelled as an unsupported trait.
pub trait SessionBackend: Send + Sync {
    fn clear_cookies(&self) -> crate::Result<()>;
    fn clear_cache(&self) -> crate::Result<()>;
}
pub struct UnsupportedSession;
impl SessionBackend for UnsupportedSession {
    fn clear_cookies(&self) -> crate::Result<()> {
        Err(crate::RustronError::UnsupportedInWebViewBackend("session.cookies (owned by OS webview)".into()))
    }
    fn clear_cache(&self) -> crate::Result<()> {
        Err(crate::RustronError::UnsupportedInWebViewBackend("session.clearCache (owned by OS webview)".into()))
    }
}
