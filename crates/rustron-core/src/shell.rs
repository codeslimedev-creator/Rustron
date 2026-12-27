use std::process::Command;
/// Electron `shell` — real implementation with only `std` (no FFI needed):
/// `xdg-open` (Linux), `open` (macOS), `start` (Windows).
pub fn open_external(url: &str) -> crate::Result<()> {
    #[cfg(target_os = "linux")]
    let mut cmd = { let mut c = Command::new("xdg-open"); c.arg(url); c };
    #[cfg(target_os = "macos")]
    let mut cmd = { let mut c = Command::new("open"); c.arg(url); c };
    #[cfg(target_os = "windows")]
    let mut cmd = { let mut c = Command::new("cmd"); c.args(["/C", "start", "", url]); c };
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let mut cmd = Command::new("true");
    cmd.spawn().map_err(crate::RustronError::Io)?;
    Ok(())
}
pub fn open_path(path: &str) -> crate::Result<()> { open_external(path) }
pub fn show_item_in_folder(path: &str) -> crate::Result<()> {
    #[cfg(target_os = "linux")]
    { let _ = Command::new("xdg-open").arg(path).spawn(); Ok(()) }
    #[cfg(target_os = "macos")]
    { let _ = Command::new("open").arg("-R").arg(path).spawn(); Ok(()) }
    #[cfg(target_os = "windows")]
    { let _ = Command::new("explorer").arg(format!("/select,{path}")).spawn(); Ok(()) }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    { let _ = path; Err(crate::RustronError::UnsupportedInWebViewBackend("showItemInFolder".into())) }
}
