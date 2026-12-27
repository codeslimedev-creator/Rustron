// Rustron main process — runs on Bun (instead of Node.js).
// Rust forwards ipcRenderer.invoke/send here over NDJSON stdin/stdout.
// Edit the handlers below; keep the framing at the bottom intact.
import { createInterface } from "node:readline";

type Handler = (args: any[]) => any;
const handlers = new Map<string, Handler>();
const listeners = new Map<string, ((...a: any[]) => void)[]>();

function handle(channel: string, fn: Handler) {
  handlers.set(channel, fn);
}
function on(channel: string, fn: (...a: any[]) => void) {
  if (!listeners.has(channel)) listeners.set(channel, []);
  listeners.get(channel)!.push(fn);
}
function send(channel: string, payload: any) {
  console.log(JSON.stringify({ channel, payload }));
}

// ---- your main-process logic (Bun APIs available: Bun.*, node:*) ----
handle("ping", (args) => ({
  pong: args[0] ?? null,
  runtime: "bun " + process.versions.bun,
}));
handle("app:info", () => ({
  name: "rustron-app",
  backend: "system-webview",
  runtime: "bun " + process.versions.bun,
}));
on("renderer:ready", () => send("saludo", { desde: "bun main process" }));
// ---------------------------------------------------------------------

// ---- NDJSON bridge (do not edit unless you change crates/rustron/src/bun.rs) ----
const rl = createInterface({ input: process.stdin });
rl.on("line", async (line) => {
  let msg: any;
  try {
    msg = JSON.parse(line);
  } catch {
    return;
  }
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
