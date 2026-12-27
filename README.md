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

## Architecture: Rust engine + Bun main process + HTML renderer

This is the explicit design (Electron translated in spirit, not in engine):

- **Rust (motor por detrás)** — `tao` windows + `wry` system webview
  (WebView2 / WKWebView / WebKitGTK). No Chromium, no Node.
- **HTML/CSS/JS** — you write the UI as web files, like Electron.
- **Bun** — JavaScript runtime of the *main process* instead of Node.js.
  Bun runs as a supervised child process (`bun run main.ts`) bridged to Rust
  over NDJSON on stdin/stdout. Your TS/JS handlers are the `ipcMain` side.

```rust
let mut app = App::new("mi-app", "1.0.0");
app.with_bun_script("main.ts");            // or with_bun_inline(DEFAULT_BUN_MAIN)
app.on_ready(|ctx| {
    ctx.create_window(WindowOptions::default()).load_file(Path::new("index.html"));
});
app.run();
```

In `main.ts` (Bun): `handle("ping", (args) => ({ pong: args[0] }))` —
in the page: `await window.rustron.ipcRenderer.invoke("ping", "hola")`.
See `crates/rustron/src/bun.rs` and `crates/rustron/examples/bun_app.rs`.
Requires Bun on PATH: `curl -fsSL https://bun.sh/install | bash`
(CI and the Codespaces devcontainer install it automatically).

## Packaging: one single-file executable (like Electron's portable build)

`rustron make` (see `cli/rustron.ts` in consumer apps such as `vs-tauri`)
appends an embedded bundle to the engine binary — format `RSTAPv1`
(`crates/rustron/src/bundle.rs`):

```text
[engine PE/ELF/Mach-O][payloads: main.ts, index.html, css/js, bun, vscode-web/…][manifest JSON][footer]
```

The result is **one file to ship** (`MiApp.exe` / `MiApp`): HTML/CSS/JS are
served from memory through the `rustron://app/` custom protocol (wry), and
only what Bun must `open()` from disk — the Bun binary, `main.ts`, and whole
directories such as `vscode-web/` — is extracted to a temp dir at startup.
Copy that single file anywhere and it runs; no loose files next to the `.exe`.
Verified locally on Linux (aarch64) with a demo app: the copied-alone
executable boots Bun from the embedded payload and serves the renderer.
(`bun run package --folder` keeps the legacy loose-files layout for compat.)

This is packaging parity with Electron, **not** full API parity: tray,
global shortcuts, `session`/cookies, auto-update, code signing and
Chromium-only modules are still missing (see Status below).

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
- Single-file packaging: embedded `RSTAPv1` bundle served via `rustron://app/`
  (`crates/rustron/src/bundle.rs`, `App::with_embedded_resolver`)

Not yet production-complete — do not ship as an Electron replacement yet:

- Windows/macOS builds are CI-verified only in CI config, not run locally here
- No signing/auto-update, no tray, no global shortcuts, no `session`/cookies API
- Chromium-only modules (`webContentsView`, DevTools protocol, extensions, ASAR)
  are modelled as `UnsupportedInWebViewBackend` (see `MODULE_MAP.md`)
