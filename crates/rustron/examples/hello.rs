use rustron::{App, WindowOptions};
use serde_json::json;

fn main() {
    let mut app = App::new("hola-rustron", "1.0.0");

    app.on_ipc(|channel, payload| match channel {
        "ping" => {
            let msg = payload.get(0).cloned().unwrap_or(serde_json::Value::Null);
            Some(json!({ "pong": msg }))
        }
        "app:info" => Some(json!({ "name": "hola-rustron", "backend": "system-webview" })),
        _ => None,
    });

    app.on_menu(|id| println!("[menu] {id}"));

    app.on_ready(|ctx| {
        let menu = muda::Menu::new();
        let file = muda::Submenu::new("Archivo", true);
        let open = muda::MenuItem::with_id("open", "Abrir...", true, None);
        let quit = muda::MenuItem::with_id("quit", "Salir", true, None);
        file.append(&open).ok();
        file.append(&quit).ok();
        menu.append(&file).ok();
        ctx.set_application_menu(menu);

        let win = ctx.create_window(WindowOptions {
            title: "Hola Rustron".into(),
            width: 960,
            height: 680,
            ..Default::default()
        });

        match ctx.clipboard_write_text("Hola desde Rustron") {
            Ok(()) => println!("[clipboard] texto escrito"),
            Err(e) => println!("[clipboard] sin portapapeles: {e}"),
        }

        win.load_html(r#"<!doctype html>
<html><body style="font-family:system-ui;padding:2rem;max-width:720px">
  <h1>Hola desde el webview del sistema</h1>
  <p>WebView2 (Windows) · WKWebView (macOS) · WebKitGTK (Linux) — sin Chromium embebido.</p>
  <p><button id="ping">Ping IPC</button> <button id="info">App info</button></p>
  <pre id="out"></pre>
  <script>
    const out = document.getElementById('out');
    document.getElementById('ping').onclick = async () => {
      const r = await window.rustron.ipcRenderer.invoke('ping', 'hola');
      out.textContent += 'invoke ping -> ' + JSON.stringify(r) + '\n';
    };
    document.getElementById('info').onclick = async () => {
      const r = await window.rustron.ipcRenderer.invoke('app:info');
      out.textContent += 'invoke app:info -> ' + JSON.stringify(r) + '\n';
    };
    window.rustron.ipcRenderer.on('saludo', (e, payload) => {
      out.textContent += 'evento saludo -> ' + JSON.stringify(payload) + '\n';
    });
  </script>
</body></html>"#);

        ctx.send_to(&win, "saludo", json!({ "desde": "main process" }));
    });

    app.run();
}
