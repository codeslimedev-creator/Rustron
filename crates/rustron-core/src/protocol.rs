/// Electron `protocol` (custom schemes). System webviews expose narrower
/// equivalents (Wry `with_custom_protocol` on some platforms).
pub trait ProtocolBackend: Send + Sync {
    fn register_scheme(&self, scheme: &str) -> crate::Result<()>;
}
