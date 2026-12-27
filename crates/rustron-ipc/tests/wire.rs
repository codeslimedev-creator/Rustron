use rustron_ipc::{event_js, reply_js};
use serde_json::json;

fn extract_json(js: &str) -> serde_json::Value {
    // JS is: window.__rustron_receive && window.__rustron_receive("<json-escaped>")
    let start = js.find('(').unwrap() + 1;
    let end = js.rfind(')').unwrap();
    let quoted = &js[start..end];
    let inner: String = serde_json::from_str(quoted).expect("outer string");
    serde_json::from_str(&inner).expect("inner json")
}

#[test]
fn reply_roundtrips_id_and_payload() {
    let js = reply_js(42, json!({ "pong": "hola" }));
    let v = extract_json(&js);
    assert_eq!(v["id"], 42);
    assert_eq!(v["payload"]["pong"], "hola");
}

#[test]
fn event_roundtrips_channel_and_payload() {
    let js = event_js("saludo", json!({ "desde": "main" }));
    let v = extract_json(&js);
    assert_eq!(v["channel"], "saludo");
    assert_eq!(v["payload"]["desde"], "main");
}

#[test]
fn preload_defines_electron_surface() {
    for needle in ["ipcRenderer", "contextBridge", "exposeInMainWorld", "invoke", "__rustron_receive"] {
        assert!(rustron_ipc::PRELOAD_JS.contains(needle), "preload missing {needle}");
    }
}
