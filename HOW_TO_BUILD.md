# Cómo compilar TU aplicación con Rustron

Rustron = motor en **Rust** (`tao` + webview del sistema: WebView2 / WKWebView /
WebKitGTK) + proceso principal en **Bun** (TypeScript/JS, en vez de Node) +
**HTML/CSS/JS** en el renderer. No lleva Chromium embebido.

## Workflow estilo Electron (recomendado — sin comandos de Rust)

Igual que una app de Electron: tu proyecto es `package.json` + `index.html`
+ `main.ts`, y compilas con Bun. El motor Rustron se descarga solo.

```bash
# 1. Crea tu carpeta con la plantilla (o copia app-template/)
mkdir mi-app && cd mi-app
cp ../Rustron/app-template/package.json ../Rustron/app-template/index.html ../Rustron/app-template/main.ts .

# 2. Edita index.html (tu UI) y main.ts (tu proceso principal en Bun)

# 3. Ejecuta, empaqueta o distribuye — como en Electron Forge:
bun run start      # arranca tu app
bun run package    # genera ./out/<tu-app>-<os>-<arch>/ listo para entregar
bun run make       # package + .zip/.tar.gz instalable en ./out/
```

Por dentro, `bun run start/package/make` ejecuta `cli/rustron.ts`: descarga
el binario `rustron-app` de GitHub Releases para tu sistema (o usa el build
local si estás en el workspace), copia el binario de Bun, y ensambla
`motor + bun + tu index.html/main.ts`. **No necesitas Rust ni cargo** para
desarrollar tu app; Rust solo hace falta si quieres recompilar el motor.

La carpeta resultante en `out/` ES tu aplicación: comprímela y distribúyela.

---

### Manual (lo que hace el CLI por ti)

---

## Forma rápida: tu app son 2 archivos junto al binario

El binario `rustron-app` busca, **en la misma carpeta que el ejecutable**:

| Archivo | Qué es |
|---|---|
| `index.html` | Tu interfaz (HTML/CSS/JS del renderer) |
| `main.ts` | Tu proceso principal en Bun (equivalente al `main` de Electron) |
| `bun` / `bun.exe` | Bun empaquetado (lo incluye la release; si no, usa el `bun` del PATH) |

Si no encuentra `index.html`/`main.ts`, usa unos por defecto embebidos, así
que el binario de la release funciona tal cual al descargarlo.

### 1. Crea tu carpeta de app

```
mi-app/
├── rustron-app        (o rustron-app.exe en Windows — de la release o compilado)
├── bun                (opcional si ya tienes Bun en PATH)
├── index.html         ← tu UI
└── main.ts            ← tu lógica principal en Bun
```

`main.ts` mínimo (usa `handle`/`on`/`send` del puente NDJSON):

```ts
import { createInterface } from "node:readline";

const handlers = new Map();
const listeners = new Map();
const handle = (ch, fn) => handlers.set(ch, fn);
const on = (ch, fn) => { (listeners.get(ch) ?? listeners.set(ch, []).get(ch)).push(fn); };
const send = (ch, payload) => console.log(JSON.stringify({ channel: ch, payload }));

handle("ping", (args) => ({ pong: args[0] ?? null, runtime: "bun " + process.versions.bun }));
on("renderer:ready", () => send("saludo", { desde: "bun" }));

const rl = createInterface({ input: process.stdin });
rl.on("line", async (line) => {
  const msg = JSON.parse(line);
  const args = Array.isArray(msg.payload) ? msg.payload : [msg.payload];
  const fn = handlers.get(msg.channel);
  if (fn && msg.id != null) {
    try { console.log(JSON.stringify({ id: msg.id, payload: await fn(args) ?? null })); }
    catch (e) { console.log(JSON.stringify({ id: msg.id, error: String(e) })); }
    return;
  }
  for (const l of listeners.get(msg.channel) ?? []) l(...args);
});
```

`index.html` mínimo:

```html
<button id="b">Ping a Bun</button><pre id="out"></pre>
<script>
  document.getElementById('b').onclick = async () => {
    const r = await window.rustron.ipcRenderer.invoke('ping', 'hola');
    document.getElementById('out').textContent = JSON.stringify(r);
  };
  window.rustron.ipcRenderer.on('saludo', (_e, p) =>
    document.getElementById('out').textContent += '\nsaludo: ' + JSON.stringify(p));
  window.rustron.ipcRenderer.send('renderer:ready');
</script>
```

Tienes plantillas listas para copiar en `app-template/index.html` y
`app-template/main.ts`.

### 2. Compila / empaqueta tu app

**Opción A — con el binario de la release (sin compilar Rust):**

```bash
# Descarga rustron-app + bun de GitHub Releases para tu sistema,
# cópialos junto a tu index.html y main.ts, y ya está.
./rustron-app
```

**Opción B — compila el binario tú mismo:**

```bash
# Prerrequisitos: Rust (https://rustup.rs) y Bun (https://bun.sh)
# Linux además: libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev
cargo build --release -p rustron --bin rustron-app

mkdir -p mi-app
cp target/release/rustron-app mi-app/
cp "$(which bun)" mi-app/bun        # Bun empaquetado (en Windows: bun.exe)
cp app-template/index.html app-template/main.ts mi-app/   # ← edita estos dos
cd mi-app && ./rustron-app
```

En Windows el ejecutable se llama `rustron-app.exe` y Bun va como `bun.exe`.
En macOS igual que Linux (`rustron-app` + `bun`). Para distribuir, comprime
la carpeta `mi-app/` entera en un `.zip`/`.tar.gz`: eso **es** tu aplicación.

### 3. API disponible en el renderer

```js
window.rustron.ipcRenderer.invoke('ping', 'hola')   // -> Promise (va a Bun)
window.rustron.ipcRenderer.send('renderer:ready')   // -> fire-and-forget a Bun
window.rustron.ipcRenderer.on('saludo', (e, p) => {}) // eventos desde Bun/Rust
window.rustron.contextBridge.exposeInMainWorld('api', { ... })
```

---

## Forma completa: tu propio binario Rust

Si quieres cambiar título/tamaño de ventana, menú nativo, diálogos, etc.,
copia `crates/rustron/examples/bun_app.rs` como tu `main.rs` y ajusta:

```rust
use rustron::{App, WindowOptions};

fn main() {
    let mut app = App::new("mi-app", "1.0.0");
    app.with_bun_script("main.ts");        // tu proceso principal en Bun
    // app.with_bun_inline(TU_CODIGO_TS);  // o TS embebido en el binario
    app.on_ready(|ctx| {
        let win = ctx.create_window(WindowOptions {
            title: "Mi App".into(), width: 1024, height: 720,
            ..Default::default()
        });
        win.load_file(std::path::Path::new("index.html"));
        // ctx.set_application_menu(...), ctx.show_open_dialog(...), etc.
    });
    app.run();
}
```

Y compilas igual: `cargo build --release` + copias `bun`, `index.html` y
`main.ts` junto al ejecutable.

## Publicar una release tuya en GitHub

1. Sube tu código al repo.
2. Crea y empuja un tag de versión: `git tag v1.0.0 && git push origin v1.0.0`
3. El workflow `.github/workflows/release.yml` compila en Ubuntu, Windows y
   macOS y publica los artefactos en GitHub Releases automáticamente.
   También puedes lanzarlo a mano desde la pestaña **Actions**.
