use serde::{Deserialize, Serialize};
/// Electron `nativeImage` — pixel buffer modelled in pure Rust.
/// PNG/JPEG decoding in the host crate can use the `image` crate.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NativeImage { pub width: u32, pub height: u32, pub png_bytes: Vec<u8> }
impl NativeImage {
    pub fn from_path(_path: &str) -> crate::Result<Self> {
        // Host crate replaces this with a real decoder; core stays dependency-light.
        Err(crate::RustronError::NotImplemented("NativeImage::from_path requires host image backend".into()))
    }
    pub fn empty() -> Self { Self::default() }
    pub fn is_empty(&self) -> bool { self.width == 0 || self.height == 0 }
}
