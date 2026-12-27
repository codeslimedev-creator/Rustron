/// Electron `clipboard` — implemented in the host crate with `arboard`.
pub trait Clipboard: Send + Sync {
    fn read_text(&self) -> crate::Result<String>;
    fn write_text(&self, text: &str) -> crate::Result<()>;
    fn clear(&self) -> crate::Result<()>;
}
