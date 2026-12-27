use thiserror::Error;

#[derive(Debug, Error)]
pub enum RustronError {
    #[error("unsupported in system-webview backend: {0}")]
    UnsupportedInWebViewBackend(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ipc error: {0}")]
    Ipc(String),
    #[error("window error: {0}")]
    Window(String),
    #[error("not implemented: {0}")]
    NotImplemented(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("serde json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, RustronError>;
