//! Rustron starter app binary — the artifact published in GitHub Releases.
//!
//! Rust engine (tao + system webview) + Bun main process + HTML renderer.
//! Looks for `main.ts` and `index.html` next to the executable (or in the
//! current directory); falls back to embedded defaults so the binary works
//! standalone in a release zip.

use rustron::{App, WindowOptions, DEFAULT_BUN_MAIN};
use std::path::{Path, PathBuf};

fn asset_next_to_exe(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let p = dir.join(name);
    if p.exists() { Some(p) } else { None }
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

fn main() {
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
