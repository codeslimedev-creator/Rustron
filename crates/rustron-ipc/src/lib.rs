//! The preload shim injected as a Wry initialization script.
//! Recreates the stable part of Electron's renderer API that real apps use:
//! `ipcRenderer.send/on/once/invoke/removeAllListeners` and
//! `contextBridge.exposeInMainWorld`, on top of `window.ipc.postMessage`
//! (WebView2 / WKWebView / WebKitGTK — all abstracted by `wry`).
//!
//! Wire format: `{ channel, payload, id }` JSON. `payload` carries the full
//! args array so multi-arg Electron calls (`send('ch', a, b)`) round-trip.

pub use rustron_core::ipc::{IpcHost, IpcMessage};

/// JavaScript injected before any page script runs.
pub const PRELOAD_JS: &str = r#"
(() => {
  const listeners = new Map();
  let nextId = 1;
  const pending = new Map();
  function emit(channel, payload) {
    const set = listeners.get(channel);
    if (set) for (const fn of set) { try { fn({ sender: 'rustron' }, ...(Array.isArray(payload) ? payload : [payload])); } catch(e){} }
  }
  window.__rustron_receive = (json) => {
    let msg; try { msg = JSON.parse(json); } catch(e){ return; }
    if (msg.id != null && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id); pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error)); else resolve(msg.payload);
      return;
    }
    emit(msg.channel, msg.payload);
  };
  function post(channel, args, id) {
    window.ipc.postMessage(JSON.stringify({ channel, payload: args, id }));
  }
  const ipcRenderer = {
    send(channel, ...args) { post(channel, args, null); },
    sendSync(channel, ...args) { post(channel, args, null); return null; },
    invoke(channel, ...args) {
      const id = nextId++;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        post(channel, args, id);
        setTimeout(() => { if (pending.has(id)) { pending.delete(id); reject(new Error('invoke timeout: ' + channel)); } }, 30000);
      });
    },
    on(channel, fn) {
      if (!listeners.has(channel)) listeners.set(channel, new Set());
      listeners.get(channel).add(fn);
      return () => listeners.get(channel)?.delete(fn);
    },
    once(channel, fn) { const off = ipcRenderer.on(channel, (e, ...a) => { off(); fn(e, ...a); }); },
    removeListener(channel, fn) { listeners.get(channel)?.delete(fn); },
    removeAllListeners(channel) { if (channel) listeners.delete(channel); else listeners.clear(); },
  };
  const contextBridge = {
    exposeInMainWorld(key, api) { window[key] = api; },
  };
  window.rustron = { ipcRenderer, contextBridge, versions: { rustron: '0.2.0', electron: 'compat-shim' } };
  window.electron = window.rustron;
})();
"#;

/// Build the JSON reply evaluated in the webview for an invoke() call.
pub fn reply_js(id: u64, payload: serde_json::Value) -> String {
    let json = serde_json::json!({ "id": id, "channel": "", "payload": payload }).to_string();
    format!("window.__rustron_receive && window.__rustron_receive({})",
            serde_json::to_string(&json).unwrap_or_else(|_| "\"null\"".into()))
}
pub fn event_js(channel: &str, payload: serde_json::Value) -> String {
    let json = serde_json::json!({ "channel": channel, "payload": payload }).to_string();
    format!("window.__rustron_receive && window.__rustron_receive({})",
            serde_json::to_string(&json).unwrap_or_else(|_| "\"null\"".into()))
}
