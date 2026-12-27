//! Rustron app binary — the artifact published in GitHub Releases and the
//! base that `rustron make` turns into a single-file app.
//!
//! Two modes:
//! 1. **Embedded bundle** (what `bun run make` produces): the app files
//!    (`main.ts`, `index.html`, CSS/JS/assets, the Bun binary and any large
//!    directories such as `vscode-web/`) are appended to this executable as
//!    a `RUSTRON_APP_V1` block (see `bundle.rs`). The renderer is served
//!    from memory via `rustron://app/`; only Bun and whole directories are
//!    extracted to a temp dir. Result: one file to ship, like Electron's
//!    portable build — copy the `.exe` anywhere and it runs.
//! 2. **Loose files** (dev/template mode): looks for `main.ts` and
//!    `index.html` next to the executable (or in the current directory),
//!    exactly as before.

use rustron::{App, Bundle, WindowOptions, DEFAULT_BUN_MAIN};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn asset_next_to_exe(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let p = dir.join(name);
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn bun_next_to_exe() -> Option<String> {
    // Release bundles ship the Bun binary next to rustron-app ("bun" / "bun.exe").
    for name in ["bun.exe", "bun"] {
        if let Some(p) = asset_next_to_exe(name) {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    None
}

fn mime_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".woff") {
        "font/woff"
    } else if lower.ends_with(".ttf") {
        "font/ttf"
    } else if lower.ends_with(".wasm") {
        "application/wasm"
    } else if lower.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

fn main() {
    let exe_path = std::env::current_exe().ok();
    let bundle = exe_path.as_deref().and_then(Bundle::load_from_exe);

    if let Some(bundle) = bundle {
        run_embedded(bundle);
        return;
    }

    // ---- Loose-files mode (unchanged dev/template behaviour) ----
    let mut app = App::new("rustron-app", env!("CARGO_PKG_VERSION"));

    // Prefer the bundled Bun binary; fall back to `bun` on PATH.
    if let Some(bun) = bun_next_to_exe() {
        app.with_bun_path(bun);
    }

    // Main process: Bun running main.ts if present next to the exe, else embedded.
    if let Some(main_ts) = asset_next_to_exe("main.ts") {
        app.with_bun_script(main_ts.to_string_lossy().into_owned());
    } else if Path::new("main.ts").exists() {
        app.with_bun_script("main.ts");
    } else {
        app.with_bun_inline(DEFAULT_BUN_MAIN);
    }

    app.on_ready(|ctx| {
        let win = ctx.create_window(WindowOptions {
            title: "Rustron".into(),
            width: 1024,
            height: 720,
            ..Default::default()
        });

        if let Some(index) = asset_next_to_exe("index.html") {
            win.load_file(&index);
        } else if Path::new("index.html").exists() {
            win.load_file(Path::new("index.html"));
        } else {
            win.load_html(EMBEDDED_INDEX);
        }
    });

    app.run();
}

/// Single-file app mode: everything lives inside this executable.
fn run_embedded(bundle: Bundle) {
    let manifest = bundle.manifest.clone();
    let mut app = App::new(manifest.name.clone(), manifest.version.clone());

    // Extract what must be real files (main entry, Bun, large dirs) to temp.
    let root = bundle
        .extract_runtime()
        .expect("extract embedded runtime (main.ts + bun + asset dirs)");
    let main_path = root.join(&manifest.main);
    app.with_bun_script_in(main_path.to_string_lossy().into_owned(), root.clone());
    if let Some(bun_file) = &manifest.bun_file {
        app.with_bun_path(root.join(bun_file).to_string_lossy().into_owned());
    } else if let Some(bun) = bun_next_to_exe() {
        app.with_bun_path(bun);
    }

    // Serve the whole renderer from memory via rustron://app/<path>.
    // wry custom protocols must be registered on the builder, i.e. the
    // resolver is installed on the App BEFORE windows are created.
    let files: HashMap<String, Vec<u8>> = manifest
        .files
        .iter()
        .filter_map(|f| bundle.read(&f.path).map(|b| (f.path.clone(), b)))
        .collect();
    let files = Arc::new(files);
    app.with_embedded_resolver({
        let files = files.clone();
        move |path| {
            let key = path.trim_start_matches('/');
            let key = if key.is_empty() { "index.html" } else { key };
            files
                .get(key)
                .cloned()
                .map(|bytes| (bytes, mime_for(key).to_string()))
        }
    });

    let title = manifest.window_title.clone();
    let width = manifest.window_width;
    let height = manifest.window_height;

    app.on_ready(move |ctx| {
        let win = ctx.create_window(WindowOptions {
            title: title.clone(),
            width,
            height,
            ..Default::default()
        });
        win.load_url("rustron://app/index.html");
    });

    app.run();
}

const EMBEDDED_INDEX: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Rustron</title>
<style>body{font-family:system-ui;padding:2rem;max-width:760px}button{padding:.5rem 1rem;margin-right:.5rem}</style>
</head><body>
  <h1>Rustron</h1>
  <p>Motor Rust (tao + webview del sistema) · Proceso principal en <b>Bun</b> · Renderer HTML/JS — sin Chromium, sin Node.</p>
  <p><button id="ping">Ping a Bun</button><button id="info">App info</button></p>
  <pre id="out"></pre>
<script>
  const out = document.getElementById('out');
  document.getElementById('ping').onclick = async () => {
    const r = await window.rustron.ipcRenderer.invoke('ping', 'hola bun');
    out.textContent += 'invoke ping -> ' + JSON.stringify(r) + '\n';
  };
  document.getElementById('info').onclick = async () => {
    const r = await window.rustron.ipcRenderer.invoke('app:info');
    out.textContent += 'invoke app:info -> ' + JSON.stringify(r) + '\n';
  };
  window.rustron.ipcRenderer.on('saludo', (e, payload) => {
    out.textContent += 'evento saludo -> ' + JSON.stringify(payload) + '\n';
  });
  window.rustron.ipcRenderer.send('renderer:ready');
</script>
</body></html>"#;
