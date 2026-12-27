use serde::{Deserialize, Serialize};

/// Wire format shared by the injected preload shim (`rustron-ipc`) and the
/// Rust host. Equivalent of Electron `ipcMain` / `ipcRenderer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcMessage {
    /// e.g. "ping", "dialog:open", "app:quit"
    pub channel: String,
    pub payload: serde_json::Value,
    /// Present for invoke/handle (request-response), absent for send/on.
    pub id: Option<u64>,
}

impl IpcMessage {
    pub fn send(channel: impl Into<String>, payload: serde_json::Value) -> Self {
        Self { channel: channel.into(), payload, id: None }
    }
    pub fn invoke(id: u64, channel: impl Into<String>, payload: serde_json::Value) -> Self {
        Self { channel: channel.into(), payload, id: Some(id) }
    }
}

/// Trait implemented by the host (tao+wry crate) and by test doubles.
pub trait IpcHost: Send + Sync {
    fn send(&self, channel: &str, payload: serde_json::Value);
    fn invoke(&self, channel: &str, payload: serde_json::Value) -> crate::Result<serde_json::Value>;
}
