//! Bun-mode Rustron app: Rust engine (tao + system webview), HTML/JS in the
//! renderer, TypeScript main process running on **Bun** instead of Node.
//!
//! Run:  cargo run -p rustron --example bun_app
//! Requires Bun on PATH: curl -fsSL https://bun.sh/install | bash
use rustron::{App, WindowOptions, DEFAULT_BUN_MAIN};

fn main() {
    let mut app = App::new("bun-rustron", "1.0.0");

    // Main-process logic lives in Bun (TypeScript). Replace DEFAULT_BUN_MAIN
    // with your own file via with_bun_script("main.ts") for a real app.
    app.with_bun_inline(DEFAULT_BUN_MAIN);

    app.on_ready(|ctx| {
        let win = ctx.create_window(WindowOptions {
            title: "Rustron + Bun".into(),
            width: 960,
            height: 680,
            ..Default::default()
        });
        win.load_html(r#"<!doctype html>
<html><body style="font-family:system-ui;padding:2rem;max-width:720px">
  <h1>Rustron + Bun</h1>
  <p>Motor: Rust (tao + webview del sistema) · Proceso principal: <b>Bun</b> · Renderer: HTML/JS</p>
  <p><button id="ping">Ping a Bun</button> <button id="info">App info (Bun)</button></p>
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
      out.textContent += 'evento saludo (desde Bun) -> ' + JSON.stringify(payload) + '\n';
    });
    window.rustron.ipcRenderer.send('renderer:ready');
  </script>
</body></html>"#);
    });

    app.run();
}
