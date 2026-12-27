//! `rustron-core` — backend-agnostic types mirroring the public Electron API.
//!
//! The mapping Electron-module -> Rustron-module is generated from the
//! cloned Electron repo by `scripts/generate_from_electron.py`
//! (see `generated_modules.rs` and `MODULE_MAP.md` at the repo root).
//! Chromium-only modules (Session internals, WebContentsView rendering,
//! DevTools protocol, ASAR, ...) have no system-webview equivalent and are
//! modelled as traits returning `RustronError::UnsupportedInWebViewBackend`.

pub mod app;
pub mod clipboard;
pub mod dialog;
pub mod error;
pub mod generated_modules;
pub mod ipc;
pub mod menu;
pub mod native_image;
pub mod notification;
pub mod protocol;
pub mod screen;
pub mod session;
pub mod shell;
pub mod tray;
pub mod window;

pub use error::{Result, RustronError};
pub use window::{WindowOptions, WindowState};
