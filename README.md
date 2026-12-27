# Rustron

> Electron-style desktop apps in **Rust**, on the **OS system webview** — no bundled Chromium.

Electron = Chromium + Node + C++ glue (~150 MB+ per app). Rustron keeps the
*API shape* developers already know (`app.whenReady`, `BrowserWindow`,
`ipcMain/ipcRenderer`, `contextBridge`) but implements it in Rust on top of
the webview the OS already ships:

| Platform | System webview | Rust bindings (the "dirty work") |
|---|---|---|
| Windows | WebView2 (Edge) | `wry` -> WebView2 COM (`windows` crate) |
| macOS | WKWebView (Safari) | `wry` -> `objc2` / `objc2-web-kit` |
| Linux | WebKitGTK 4.1 | `wry` -> `webkit2gtk` (GTK3) |

Windows come from `tao`. There is **no Chromium fork to compile**: the
~10M-line C++/ObjC translation problem is solved by consuming the official
generated FFI bindings instead of hand-translating Chromium internals.

## Quick start

```rust
use rustron::{App, WindowOptions};

fn main() {
    let mut app = App::new("mi-app", "1.0.0");
    app.on_ipc(|channel, payload| match channel {
        "ping" => Some(serde_json::json!({ "pong": payload })),
        _ => None,
    });
    app.on_ready(|ctx| {
        let win = ctx.create_window(WindowOptions {
            title: "Hola Rustron".into(),
            ..Default::default()
        });
        win.load_html("<h1>Hola</h1>");
    });
    app.run();
}
```

In the page (preload shim injected by `rustron-ipc`):

```js
window.rustron.ipcRenderer.invoke("ping", "hola").then(console.log);
window.rustron.ipcRenderer.on("saludo", (e, payload) => console.log(payload));
window.rustron.contextBridge.exposeInMainWorld("api", { ping: () => window.rustron.ipcRenderer.invoke("ping") });
```

## Workspace

- `crates/rustron-core` — backend-agnostic types mirroring Electron's public API.
- `crates/rustron-ipc` — preload/`ipcRenderer`/`contextBridge` shim injected into the webview.
- `crates/rustron` — `tao` windows + `wry` system webviews, `ipcMain` dispatch.

## Electron -> Rustron module mapping

Generated from a cloned Electron repo by `scripts/generate_from_electron.py`
(see `MODULE_MAP.md`). Modules that are Chromium-internal (`session`
cookies/webRequest, `webContentsView` rendering, DevTools protocol, ASAR…)
have no system-webview equivalent and return
`RustronError::UnsupportedInWebViewBackend` instead of pretending to work.

## Build

```bash
# Linux deps: libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev
cargo build -p rustron --example hello
cargo test --workspace
cargo build --release
```

CI (`.github/workflows/ci.yml`) builds and tests on Ubuntu, Windows and macOS.

## Status (honest)

Verified locally on Linux (aarch64): `cargo build -p rustron --example hello`
produces a working binary, `cargo test --workspace` passes, and the example
starts headless under Xvfb without crashing.

Implemented with real native backends (not stubs):

- Windows via `tao`; system webview via `wry` (WebView2 / WKWebView / WebKitGTK)
- `ipcRenderer.send/on/once/invoke` + `contextBridge.exposeInMainWorld` (preload shim)
- `BrowserWindow`: `loadURL/loadFile/loadHTML/reload`, minimize/maximize/focus/title
- Native menu (`muda`), open/save dialogs + message box (`rfd`)
- Clipboard text (`arboard`), desktop notification (`notify-rust`), `shell.openExternal`

Not yet production-complete — do not ship as an Electron replacement yet:

- Windows/macOS builds are CI-verified only in CI config, not run locally here
- No packaging/signing/auto-update, no tray, no global shortcuts, no `session`/cookies API
- Chromium-only modules (`webContentsView`, DevTools protocol, extensions, ASAR)
  are modelled as `UnsupportedInWebViewBackend` (see `MODULE_MAP.md`)
