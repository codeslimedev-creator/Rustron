//! Bun main-process bridge.
//!
//! Architecture (what the user asked for):
//! - Rust = engine: `tao` windows + `wry` system webview (WebView2/WKWebView/WebKitGTK).
//! - You write HTML/CSS/JS for the renderer, TypeScript/JS for the main process.
//! - Bun = JavaScript runtime of the main process (instead of Node.js),
//!   launched as a child process and bridged over NDJSON on stdin/stdout.
//!
//! Bun cannot be embedded as a Rust library (it's a Zig/JavaScriptCore binary),
//! so the honest integration is a supervised child process — same pattern
//! Electron uses for utility processes, minus Chromium.
//!
//! Wire format (one JSON object per line, both directions):
//!   Rust -> Bun : {"channel":"ping","payload":["hola"],"id":7,"windowId":1}
//!   Bun -> Rust : {"id":7,"payload":{...}}                 (invoke reply)
//!                 {"channel":"saludo","payload":{...}}     (event to renderer)
//!                 {"log":"..."}                            (forwarded to stderr)

use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

pub struct BunProcess {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
}

pub type BunReplyHandler = Arc<dyn Fn(u64, Value) + Send + Sync>;
pub type BunEventHandler = Arc<dyn Fn(&str, Value) + Send + Sync>;

impl BunProcess {
    /// Spawn `bun run <script>` (or `bun <script>`). `bun_path` defaults to
    /// looking up `bun` on PATH; pass an explicit path to bundle Bun next to
    /// the executable in production.
    pub fn spawn(script: &str, bun_path: Option<&str>) -> std::io::Result<Self> {
        Self::spawn_in(script, bun_path, None)
    }

    /// Same as [`Self::spawn`] but with an explicit working directory.
    /// Embedded-bundle apps extract `main.ts` (and e.g. `server.ts` +
    /// `vscode-web/`) to a temp dir and must run Bun there so relative
    /// imports and `import.meta.dir`-independent lookups resolve.
    pub fn spawn_in(
        script: &str,
        bun_path: Option<&str>,
        cwd: Option<&std::path::Path>,
    ) -> std::io::Result<Self> {
        let bin = bun_path.unwrap_or("bun");
        let mut cmd = Command::new(bin);
        cmd.arg("run").arg(script);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let stdin = child.stdin.take().expect("bun stdin piped");
        Ok(Self {
            child,
            stdin: Arc::new(Mutex::new(stdin)),
        })
    }

    /// Spawn from an in-memory script written to a temp file — used by the
    /// bundled example so no external .ts file is required at runtime.
    pub fn spawn_inline(source: &str, bun_path: Option<&str>) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("rustron-bun-{}.ts", std::process::id()));
        std::fs::write(&path, source)?;
        Self::spawn(path.to_str().unwrap_or("main.ts"), bun_path)
    }

    /// Start the reader thread: forwards Bun replies/events to callbacks.
    pub fn start_reader(&mut self, on_reply: BunReplyHandler, on_event: BunEventHandler) {
        let stdout: ChildStdout = self.child.stdout.take().expect("bun stdout piped");
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    let payload = v.get("payload").cloned().unwrap_or(Value::Null);
                    on_reply(id, payload);
                } else if let Some(channel) = v.get("channel").and_then(Value::as_str) {
                    let payload = v.get("payload").cloned().unwrap_or(Value::Null);
                    on_event(channel, payload);
                } else if let Some(log) = v.get("log").and_then(Value::as_str) {
                    eprintln!("[bun] {log}");
                }
            }
        });
    }

    /// Send an invoke-style message to Bun; reply arrives via on_reply.
    pub fn send(
        &self,
        channel: &str,
        payload: Value,
        id: Option<u64>,
        window_id: u64,
    ) -> std::io::Result<()> {
        let msg = serde_json::json!({
            "channel": channel,
            "payload": payload,
            "id": id,
            "windowId": window_id,
        });
        let mut line = msg.to_string();
        line.push('\n');
        let mut stdin = self.stdin.lock().unwrap();
        stdin.write_all(line.as_bytes())?;
        stdin.flush()
    }

    pub fn shutdown(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for BunProcess {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Default Bun main-process source: `ipcMain.handle/on` equivalents in TS.
/// The user replaces the handler bodies; the NDJSON framing stays.
pub const DEFAULT_BUN_MAIN: &str = r#"
import { createInterface } from "node:readline";

type Handler = (args: any[]) => any;
const handlers = new Map<string, Handler>();
const listeners = new Map<string, ((...a: any[]) => void)[]>();

function handle(channel: string, fn: Handler) { handlers.set(channel, fn); }
function on(channel: string, fn: (...a: any[]) => void) {
  if (!listeners.has(channel)) listeners.set(channel, []);
  listeners.get(channel)!.push(fn);
}
function send(channel: string, payload: any) {
  console.log(JSON.stringify({ channel, payload }));
}

// --- your main-process logic goes here (Bun instead of Node) ---
handle("ping", (args) => ({ pong: args[0] ?? null, runtime: "bun " + process.versions.bun }));
handle("app:info", () => ({ name: "rustron-app", backend: "system-webview", runtime: "bun" }));
on("renderer:ready", () => send("saludo", { desde: "bun main process" }));
// ---------------------------------------------------------------

const rl = createInterface({ input: process.stdin });
rl.on("line", async (line) => {
  let msg: any;
  try { msg = JSON.parse(line); } catch { return; }
  const { channel, payload, id } = msg;
  const args = Array.isArray(payload) ? payload : [payload];
  const fn = handlers.get(channel);
  if (fn && id != null) {
    try {
      const result = await fn(args);
      console.log(JSON.stringify({ id, payload: result ?? null }));
    } catch (e: any) {
      console.log(JSON.stringify({ id, error: String(e?.message ?? e) }));
    }
    return;
  }
  for (const l of listeners.get(channel) ?? []) l(...args);
});
"#;
