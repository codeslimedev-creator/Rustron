//! Embedded app bundle — the Electron `app.asar` equivalent.
//!
//! `rustron make` appends one block to the engine executable:
//!
//! ```text
//! [engine PE/ELF/Mach-O bytes][payloads...][manifest JSON][footer]
//! footer = 8B magic "RSTAPv1\0" + u64 manifest_len (LE) + u64 manifest_off (LE, from file start)
//! ```
//!
//! The manifest lists every file with its offset/length inside the payload
//! region. At runtime the engine reads its own executable, serves the
//! renderer from memory through the `rustron://app/` protocol, and extracts
//! to a temp dir only what must be a real file: the Bun binary and whole
//! directories (e.g. `vscode-web/`). The result is a single self-contained
//! executable per app — no loose `main.ts`/`index.html` next to the `.exe`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 8] = b"RSTAPv1\0";
const FOOTER_LEN: u64 = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleFile {
    pub path: String,
    pub offset: u64, // from file start
    pub len: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleManifest {
    pub name: String,
    pub version: String,
    pub main: String,
    pub window_title: String,
    pub window_width: u32,
    pub window_height: u32,
    pub files: Vec<BundleFile>,
    /// Files that must exist on disk (extracted to temp at startup):
    /// the Bun binary plus whole directories such as `vscode-web/`.
    pub extract: Vec<String>,
    /// Name of the embedded Bun binary inside the bundle, if any.
    pub bun_file: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Bundle {
    pub manifest: BundleManifest,
    pub exe_path: PathBuf,
    index: HashMap<String, BundleFile>,
    /// Payload region bytes (everything after the host executable), kept in
    /// memory so serving/extracting thousands of assets never re-reads the
    /// whole executable per file. Offsets in the manifest are absolute from
    /// file start; `payload_base` is where the first payload byte lives.
    payload: std::sync::Arc<Vec<u8>>,
    payload_base: u64,
}

impl Bundle {
    /// Read the appended bundle from `exe_path`, if present.
    pub fn load_from_exe(exe_path: &Path) -> Option<Bundle> {
        let data = fs::read(exe_path).ok()?;
        let (manifest, files) = parse(&data)?;
        // Validate every entry path: bundle-relative, no traversal, no
        // absolute paths, no Windows drive/ADS tricks. A crafted bundle
        // must never be able to write outside the extraction root.
        if !manifest.files.iter().all(|f| is_safe_bundle_path(&f.path)) {
            return None;
        }
        let payload_base = manifest
            .files
            .iter()
            .map(|f| f.offset)
            .min()
            .unwrap_or(data.len() as u64);
        let payload = data.get(payload_base as usize..).map(|s| s.to_vec())?;
        let index = files.iter().map(|f| (f.path.clone(), f.clone())).collect();
        Some(Bundle {
            manifest,
            exe_path: exe_path.to_path_buf(),
            index,
            payload: std::sync::Arc::new(payload),
            payload_base,
        })
    }

    pub fn has(&self, path: &str) -> bool {
        self.index.contains_key(path)
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let f = self.index.get(path)?;
        if !is_safe_bundle_path(path) {
            return None;
        }
        let start = (f.offset - self.payload_base) as usize;
        let end = start.checked_add(f.len as usize)?;
        self.payload.get(start..end).map(|s| s.to_vec())
    }

    pub fn read_text(&self, path: &str) -> Option<String> {
        self.read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// Extract one file (or a whole directory prefix) to `dest`, preserving
    /// relative paths. Returns the extracted root path.
    pub fn extract(&self, what: &str, dest: &Path) -> std::io::Result<PathBuf> {
        fs::create_dir_all(dest)?;
        if let Some(bytes) = self.read(what) {
            let out = dest.join(what);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out, bytes)?;
            return Ok(out);
        }
        // Directory: extract every file under the prefix.
        let prefix = format!("{}/", what.trim_end_matches('/'));
        let mut count = 0usize;
        for f in &self.manifest.files {
            if f.path.starts_with(&prefix) {
                if let Some(bytes) = self.read(&f.path) {
                    let out = dest.join(&f.path);
                    if let Some(parent) = out.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::write(&out, bytes)?;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("bundle entry not found: {what}"),
            ));
        }
        Ok(dest.join(what))
    }

    /// Extract everything the app needs on disk into a stable temp dir keyed
    /// by exe path + size + mtime, so repeat launches are fast. Returns the
    /// extraction root (contains `main.ts`, `bun(.exe)`, `vscode-web/`, ...).
    pub fn extract_runtime(&self) -> std::io::Result<PathBuf> {
        let meta = fs::metadata(&self.exe_path)?;
        let stamp = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let safe: String = self
            .exe_path
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let root = std::env::temp_dir().join(format!(
            "rustron-{}-{}-{}",
            &safe[..safe.len().min(48)],
            meta.len(),
            stamp
        ));
        let marker = root.join(".rustron-extracted");
        if marker.exists() {
            return Ok(root);
        }
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root)?;
        // The main-process entry must always be a real file for Bun.
        self.extract(&self.manifest.main.clone(), &root)?;
        for item in &self.manifest.extract {
            self.extract(item, &root)?;
        }
        if let Some(bun) = &self.manifest.bun_file {
            self.extract(bun, &root)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let p = root.join(bun);
                if let Ok(m) = fs::metadata(&p) {
                    let mut perms = m.permissions();
                    perms.set_mode(perms.mode() | 0o755);
                    let _ = fs::set_permissions(&p, perms);
                }
            }
        }
        let mut f = fs::File::create(&marker)?;
        f.write_all(b"ok")?;
        Ok(root)
    }
}

fn parse(data: &[u8]) -> Option<(BundleManifest, Vec<BundleFile>)> {
    if (data.len() as u64) < FOOTER_LEN {
        return None;
    }
    let footer = &data[data.len() - FOOTER_LEN as usize..];
    if &footer[0..8] != MAGIC {
        return None;
    }
    let manifest_len = u64::from_le_bytes(footer[8..16].try_into().ok()?) as usize;
    let manifest_off = u64::from_le_bytes(footer[16..24].try_into().ok()?) as usize;
    let end = manifest_off.checked_add(manifest_len)?;
    let slice = data.get(manifest_off..end)?;
    let manifest: BundleManifest = serde_json::from_slice(slice).ok()?;
    let files = manifest.files.clone();
    Some((manifest, files))
}

/// A bundle path is safe iff it is relative, uses `/` separators, has no
/// `..`/`.`/empty segments, and contains no Windows drive, ADS (`:`) or
/// reserved device names. This guards both extraction and serving.
fn is_safe_bundle_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    if path.contains('\\') || path.contains(':') || path.contains('\0') {
        return false;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return false; // drive-relative, already covered by ':' check
    }
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return false;
        }
        let upper = seg.to_ascii_uppercase();
        let stem = upper.split('.').next().unwrap_or("");
        if matches!(
            stem,
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ) {
            return false;
        }
    }
    true
}

/// Append a bundle to `exe_bytes`. Used by the CLI (via a small helper in
/// tests) and documented here as the format contract. `files` are
/// (bundle-relative path, bytes) in the order they should be laid out;
/// the manifest is built by the caller.
pub fn append_bundle(exe_bytes: &[u8], manifest: &BundleManifest, payloads: &[Vec<u8>]) -> Vec<u8> {
    let mut out = exe_bytes.to_vec();
    let mut manifest = manifest.clone();
    for (entry, payload) in manifest.files.iter_mut().zip(payloads.iter()) {
        entry.offset = out.len() as u64;
        entry.len = payload.len() as u64;
        out.extend_from_slice(payload);
    }
    let manifest_off = out.len() as u64;
    let manifest_json = serde_json::to_vec(&manifest).expect("manifest serializes");
    out.extend_from_slice(&manifest_json);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(manifest_json.len() as u64).to_le_bytes());
    out.extend_from_slice(&manifest_off.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_append_and_parse() {
        let manifest = BundleManifest {
            name: "demo".into(),
            version: "1.0.0".into(),
            main: "main.ts".into(),
            window_title: "Demo".into(),
            window_width: 800,
            window_height: 600,
            files: vec![
                BundleFile {
                    path: "main.ts".into(),
                    offset: 0,
                    len: 0,
                },
                BundleFile {
                    path: "index.html".into(),
                    offset: 0,
                    len: 0,
                },
            ],
            extract: vec![],
            bun_file: None,
        };
        let payloads = vec![b"console.log(1)".to_vec(), b"<h1>hi</h1>".to_vec()];
        let bytes = append_bundle(b"FAKEEXE", &manifest, &payloads);
        let path = std::env::temp_dir().join("rustron-bundle-test.exe");
        fs::write(&path, &bytes).unwrap();
        let bundle = Bundle::load_from_exe(&path).expect("bundle parses");
        assert_eq!(bundle.manifest.name, "demo");
        assert_eq!(bundle.read_text("main.ts").unwrap(), "console.log(1)");
        assert_eq!(bundle.read_text("index.html").unwrap(), "<h1>hi</h1>");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn plain_exe_has_no_bundle() {
        let path = std::env::temp_dir().join("rustron-nobundle-test.exe");
        fs::write(&path, b"just an exe").unwrap();
        assert!(Bundle::load_from_exe(&path).is_none());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for p in [
            "../evil.js",
            "/abs/path.js",
            "a/../../evil.js",
            "a\\b.js",
            "C:/evil.js",
            "CON",
            "dir/NUL.txt",
            "",
            "a//b.js",
            "./index.html",
        ] {
            assert!(!is_safe_bundle_path(p), "should reject: {p}");
        }
        for p in ["index.html", "vscode-web/out/main.js", "a/b/c.txt"] {
            assert!(is_safe_bundle_path(p), "should accept: {p}");
        }
    }

    #[test]
    fn crafted_bundle_with_traversal_is_rejected() {
        let manifest = BundleManifest {
            name: "evil".into(),
            version: "1.0.0".into(),
            main: "../evil.ts".into(),
            window_title: "Evil".into(),
            window_width: 800,
            window_height: 600,
            files: vec![BundleFile {
                path: "../evil.ts".into(),
                offset: 0,
                len: 0,
            }],
            extract: vec![],
            bun_file: None,
        };
        let bytes = append_bundle(b"FAKEEXE", &manifest, &[b"x".to_vec()]);
        let path = std::env::temp_dir().join("rustron-evil-test.exe");
        fs::write(&path, &bytes).unwrap();
        assert!(Bundle::load_from_exe(&path).is_none());
        let _ = fs::remove_file(&path);
    }
}
