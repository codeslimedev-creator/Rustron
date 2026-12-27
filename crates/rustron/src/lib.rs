//! # Rustron
//! Electron's *API shape*, Rust's *implementation*, the OS's *webview*.
//!
//! ```rust,no_run
//! use rustron::{App, WindowOptions};
//! fn main() {
//!     let mut app = App::new("mi-app", "1.0.0");
//!     app.on_ipc(|channel, payload| {
//!         match channel {
//!             "ping" => Some(serde_json::json!({ "pong": payload })),
//!             _ => None,
//!         }
//!     });
//!     app.on_ready(|ctx| {
//!         let win = ctx.create_window(WindowOptions {
//!             title: "Hola Rustron".into(),
//!             ..Default::default()
//!         });
//!         win.load_html("<h1>Hola</h1><script>window.rustron.ipcRenderer.invoke('ping','hola').then(console.log)</script>");
//!     });
//!     app.run();
//! }
//! ```
//!
//! Backends: WebView2 (Windows), WKWebView (macOS), WebKitGTK (Linux) —
//! all through `wry`; windows through `tao`. No bundled Chromium.
//!
//! JavaScript main process: optionally **Bun** instead of Node
//! (`app.with_bun_script("main.ts")`). The Rust engine owns the window and
//! system webview; you write HTML/JS for the renderer and TS/JS for Bun.

pub mod app;
pub mod bun;
pub mod bundle;
pub mod window;

pub use app::{App, AppContext, IpcHandler};
pub use bun::{BunProcess, DEFAULT_BUN_MAIN};
pub use bundle::{Bundle, BundleManifest};
pub use rustron_core::window::WindowOptions;
pub use rustron_core::{Result, RustronError};
pub use rustron_ipc::IpcMessage;
