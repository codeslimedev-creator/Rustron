use crate::bun::BunProcess;
use crate::window::BrowserWindowHandle;
use rustron_core::window::WindowOptions;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder, WindowId};
use wry::WebViewBuilder;

pub type IpcHandler = Arc<dyn Fn(&str, Value) -> Option<Value> + Send + Sync>;
pub type MenuHandler = Arc<dyn Fn(&str) + Send + Sync>;

pub(crate) struct State {
    pub next_id: u64,
    pub windows: HashMap<u64, Window>,
    pub by_window_id: HashMap<WindowId, u64>,
    pub webviews: HashMap<u64, wry::WebView>,
    pub ipc_handler: Option<IpcHandler>,
    pub menu_handler: Option<MenuHandler>,
    pub menu: Option<muda::Menu>,
    pub ready_done: bool,
    pub bun: Option<Arc<BunProcess>>,
    /// Resolver for the `rustron://app/` custom protocol (embedded bundles).
    /// Read at webview-build time in `create_window`, because wry custom
    /// protocols can only be registered on the builder, not afterwards.
    pub embedded: Option<Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>>,
}

/// Context handed to callbacks that run on the event-loop thread
/// (`ready` in `Event::Resumed`, menu clicks in the event loop).
pub struct AppContext<'a> {
    pub(crate) target: &'a EventLoopWindowTarget<()>,
    pub(crate) state: Arc<Mutex<State>>,
}

impl<'a> AppContext<'a> {
    /// Electron: `new BrowserWindow(options)` + `webContents`.
    pub fn create_window(&self, options: WindowOptions) -> BrowserWindowHandle {
        let window = WindowBuilder::new()
            .with_title(&options.title)
            .with_inner_size(tao::dpi::LogicalSize::new(
                f64::from(options.width),
                f64::from(options.height),
            ))
            .with_resizable(options.resizable)
            .with_decorations(options.decorations)
            .with_always_on_top(options.always_on_top)
            .with_fullscreen(
                options
                    .fullscreen
                    .then_some(tao::window::Fullscreen::Borderless(None)),
            )
            .build(self.target)
            .expect("create tao window");

        // Reserve the id BEFORE building the webview so the IPC closure can
        // capture it — but do NOT hold the state lock across build(): wry may
        // synchronously deliver IPC on some platforms and deadlock.
        let id = {
            let mut st = self.state.lock().unwrap();
            st.next_id += 1;
            st.next_id
        };

        let state_for_ipc = self.state.clone();
        let ipc_id = id;
        let embedded_resolver = {
            let guard = self.state.lock().unwrap();
            guard.embedded.clone()
        };
        let mut builder = WebViewBuilder::new()
            .with_initialization_script(rustron_ipc::PRELOAD_JS)
            .with_html("<html><body style=\"font-family:sans-serif\">Rustron</body></html>")
            .with_devtools(options.webview.devtools)
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let msg = req.body().clone();
                let Ok(v) = serde_json::from_str::<Value>(&msg) else {
                    return;
                };
                let channel = v
                    .get("channel")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let payload = v.get("payload").cloned().unwrap_or(Value::Null);
                let call_id = v.get("id").and_then(Value::as_u64);
                let handler = {
                    let guard = state_for_ipc.lock().unwrap();
                    guard.ipc_handler.clone()
                };
                // Bun mode: forward to the Bun main process; its reply is
                // routed back by the reader thread in App::run.
                let bun = {
                    let guard = state_for_ipc.lock().unwrap();
                    guard.bun.clone()
                };
                if let Some(bun_proc) = bun {
                    let _ = bun_proc.send(&channel, payload, call_id, ipc_id);
                    return;
                }
                let reply = handler.as_ref().and_then(|h| h(&channel, payload));
                if let Some(cid) = call_id {
                    let guard = state_for_ipc.lock().unwrap();
                    if let Some(wv) = guard.webviews.get(&ipc_id) {
                        let js = rustron_ipc::reply_js(cid, reply.unwrap_or(Value::Null));
                        let _ = wv.evaluate_script(&js);
                    }
                }
            });

        // Embedded single-file mode: serve renderer assets from memory via
        // `rustron://app/<path>`. wry only allows custom protocols on the
        // builder, so the resolver must be installed before create_window.
        if let Some(resolver) = embedded_resolver {
            builder =
                builder.with_custom_protocol("rustron".into(), move |_webview_id, request| {
                    use wry::http::header::CONTENT_TYPE;
                    let raw_path = request.uri().path().to_string();
                    let path = percent_decode_path(&raw_path);
                    match resolver(&path) {
                        Some((bytes, mime)) => wry::http::Response::builder()
                            .header(CONTENT_TYPE, mime)
                            .status(200)
                            .body(bytes)
                            .unwrap_or_else(|_| {
                                wry::http::Response::builder()
                                    .status(500)
                                    .body(Vec::new())
                                    .expect("500 response")
                            })
                            .map(Into::into),
                        None => wry::http::Response::builder()
                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                            .status(404)
                            .body(format!("not found: {path}").into_bytes())
                            .expect("404 response")
                            .map(Into::into),
                    }
                });
        }

        #[cfg(target_os = "linux")]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            let vbox = window.default_vbox().expect("tao default vbox on Linux");
            builder.build_gtk(vbox).expect("create WebKitGTK webview")
        };
        #[cfg(not(target_os = "linux"))]
        let webview = builder.build(&window).expect("create system webview");

        let tao_id = window.id();
        {
            let mut st = self.state.lock().unwrap();
            st.windows.insert(id, window);
            st.by_window_id.insert(tao_id, id);
            st.webviews.insert(id, webview);
        }
        BrowserWindowHandle {
            id,
            state: self.state.clone(),
        }
    }

    /// Send an event to a renderer: Electron `webContents.send`.
    pub fn send_to(&self, handle: &BrowserWindowHandle, channel: &str, payload: Value) {
        let st = self.state.lock().unwrap();
        if let Some(wv) = st.webviews.get(&handle.id) {
            let _ = wv.evaluate_script(&rustron_ipc::event_js(channel, payload));
        }
    }

    /// Install the in-memory asset resolver for `rustron://app/` BEFORE
    /// creating windows (wry registers custom protocols on the builder).
    /// The closure maps a request path (e.g. `/index.html`) to
    /// `(bytes, mime_type)`, or `None` for 404.
    pub fn set_embedded_resolver<F>(&self, resolver: F)
    where
        F: Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync + 'static,
    {
        let mut st = self.state.lock().unwrap();
        st.embedded = Some(Arc::new(resolver));
    }

    /// Install a native menu (Electron `Menu.setApplicationMenu`).
    /// Uses `muda` — same crate Tauri uses — no hand-written FFI.
    pub fn set_application_menu(&self, menu: muda::Menu) {
        #[cfg(target_os = "macos")]
        menu.init_for_nsapp();
        let mut st = self.state.lock().unwrap();
        st.menu = Some(menu);
    }

    /// Electron `dialog.showOpenDialog` (synchronous, native).
    pub fn show_open_dialog(
        &self,
        options: &rustron_core::dialog::OpenDialogOptions,
    ) -> rustron_core::dialog::OpenDialogResult {
        let mut dlg = rfd::FileDialog::new().set_title(&options.title);
        if !options.default_path.is_empty() {
            dlg = dlg.set_directory(&options.default_path);
        }
        for (label, exts) in &options.filters {
            dlg = dlg.add_filter(label, exts);
        }
        let paths: Vec<String> = if options.open_directory {
            dlg.pick_folder()
                .map(|p| vec![p.to_string_lossy().into_owned()])
                .unwrap_or_default()
        } else if options.multi_selections {
            dlg.pick_files()
                .map(|ps| {
                    ps.iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            dlg.pick_file()
                .map(|p| vec![p.to_string_lossy().into_owned()])
                .unwrap_or_default()
        };
        rustron_core::dialog::OpenDialogResult {
            canceled: paths.is_empty(),
            file_paths: paths,
        }
    }

    /// Electron `dialog.showMessageBox` (synchronous, native).
    pub fn show_message_box(&self, options: &rustron_core::dialog::MessageBoxOptions) -> usize {
        let mut dlg = rfd::MessageDialog::new()
            .set_title(&options.title)
            .set_description(&options.message);
        dlg = match options.kind {
            rustron_core::dialog::MessageBoxType::Error => dlg.set_level(rfd::MessageLevel::Error),
            rustron_core::dialog::MessageBoxType::Warning => {
                dlg.set_level(rfd::MessageLevel::Warning)
            }
            rustron_core::dialog::MessageBoxType::Info => dlg.set_level(rfd::MessageLevel::Info),
            _ => dlg.set_level(rfd::MessageLevel::Info),
        };
        if let Some(first) = options.buttons.first() {
            dlg = dlg.set_buttons(rfd::MessageButtons::OkCustom(first.clone()));
        }
        let _ = dlg.show();
        options.default_id
    }

    /// Electron `Notification` — real desktop notification.
    pub fn show_notification(&self, options: &rustron_core::notification::NotificationOptions) {
        let _ = notify_rust::Notification::new()
            .summary(&options.title)
            .body(&options.body)
            .show();
    }

    /// Electron `clipboard.writeText/readText` (arboard).
    pub fn clipboard_write_text(&self, text: &str) -> rustron_core::Result<()> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| rustron_core::RustronError::Ipc(e.to_string()))?;
        cb.set_text(text.to_string())
            .map_err(|e| rustron_core::RustronError::Ipc(e.to_string()))
    }
    pub fn clipboard_read_text(&self) -> rustron_core::Result<String> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| rustron_core::RustronError::Ipc(e.to_string()))?;
        cb.get_text()
            .map_err(|e| rustron_core::RustronError::Ipc(e.to_string()))
    }
}

/// Electron-style application object.
pub struct App {
    name: String,
    version: String,
    ready: Option<Box<dyn FnOnce(&AppContext<'_>) + Send>>,
    ipc_handler: Option<IpcHandler>,
    menu_handler: Option<MenuHandler>,
    bun_script: Option<String>,
    bun_inline: Option<String>,
    bun_path: Option<String>,
    bun_cwd: Option<std::path::PathBuf>,
    embedded: Option<Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>>,
}

impl App {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            ready: None,
            ipc_handler: None,
            menu_handler: None,
            bun_script: None,
            bun_inline: None,
            bun_path: None,
            bun_cwd: None,
            embedded: None,
        }
    }
    /// Electron: `app.whenReady().then(cb)` — runs on `Event::Resumed`.
    pub fn on_ready<F>(&mut self, f: F) -> &mut Self
    where
        F: FnOnce(&AppContext<'_>) + Send + 'static,
    {
        self.ready = Some(Box::new(f));
        self
    }
    /// Serve renderer files from memory through `rustron://app/` — the
    /// embedded-bundle mode produced by `rustron make`. Must be set before
    /// `run()`; the resolver is registered on every window created later.
    pub fn with_embedded_resolver<F>(&mut self, resolver: F) -> &mut Self
    where
        F: Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync + 'static,
    {
        self.embedded = Some(Arc::new(resolver));
        self
    }
    /// Register the `ipcMain.on/handle` equivalent.
    pub fn on_ipc<F>(&mut self, f: F) -> &mut Self
    where
        F: Fn(&str, Value) -> Option<Value> + Send + Sync + 'static,
    {
        self.ipc_handler = Some(Arc::new(f));
        self
    }
    /// Handler for native menu clicks (muda MenuEvent id).
    pub fn on_menu<F>(&mut self, f: F) -> &mut Self
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        self.menu_handler = Some(Arc::new(f));
        self
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Use Bun as the JavaScript main process instead of a Rust closure.
    /// The renderer still calls `ipcRenderer.invoke(...)`; messages are
    /// forwarded to `bun run <script>` over NDJSON stdin/stdout.
    pub fn with_bun_script(&mut self, script: impl Into<String>) -> &mut Self {
        self.bun_script = Some(script.into());
        self
    }
    /// Like [`Self::with_bun_script`] but runs Bun with an explicit working
    /// directory — used by embedded-bundle apps whose `main.ts` (and assets
    /// such as `server.ts` / `vscode-web/`) were extracted to a temp dir.
    pub fn with_bun_script_in(
        &mut self,
        script: impl Into<String>,
        cwd: impl Into<std::path::PathBuf>,
    ) -> &mut Self {
        self.bun_script = Some(script.into());
        self.bun_cwd = Some(cwd.into());
        self
    }
    /// Same, but with inline TypeScript source (no external file needed).
    pub fn with_bun_inline(&mut self, source: impl Into<String>) -> &mut Self {
        self.bun_inline = Some(source.into());
        self
    }
    /// Explicit path to the bun binary (for bundled production builds).
    pub fn with_bun_path(&mut self, path: impl Into<String>) -> &mut Self {
        self.bun_path = Some(path.into());
        self
    }

    pub fn run(&mut self) {
        let event_loop: EventLoop<()> = EventLoop::new();
        let state = Arc::new(Mutex::new(State {
            next_id: 0,
            windows: HashMap::new(),
            by_window_id: HashMap::new(),
            webviews: HashMap::new(),
            ipc_handler: self.ipc_handler.clone(),
            menu_handler: self.menu_handler.clone(),
            menu: None,
            ready_done: false,
            bun: None,
            embedded: self.embedded.clone(),
        }));
        // Spawn Bun main process if configured, and route its replies/events
        // back into the matching webview.
        // NOTE: muda::Menu is not Send, so the Bun reader thread cannot
        // capture State. It forwards through an mpsc channel and the event
        // loop (UI thread) drains it — the correct place for webview calls.
        let (bun_tx, bun_rx) = std::sync::mpsc::channel::<(Option<u64>, Option<String>, Value)>();
        if self.bun_script.is_some() || self.bun_inline.is_some() {
            let mut proc = if let Some(src) = &self.bun_inline {
                BunProcess::spawn_inline(src, self.bun_path.as_deref())
            } else {
                BunProcess::spawn_in(
                    self.bun_script.as_deref().unwrap(),
                    self.bun_path.as_deref(),
                    self.bun_cwd.as_deref(),
                )
            }
            .expect(
                "spawn bun main process (install Bun: curl -fsSL https://bun.sh/install | bash)",
            );
            let tx_reply = bun_tx.clone();
            let tx_event = bun_tx.clone();
            proc.start_reader(
                Arc::new(move |id, payload| {
                    let _ = tx_reply.send((Some(id), None, payload));
                }),
                Arc::new(move |channel, payload| {
                    let _ = tx_event.send((None, Some(channel.to_string()), payload));
                }),
            );
            state.lock().unwrap().bun = Some(Arc::new(proc));
        }
        let mut ready = self.ready.take();
        let menu_receiver = muda::MenuEvent::receiver();

        event_loop.run(move |event, window_target, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::Resumed => {
                    let mut done = false;
                    {
                        let mut st = state.lock().unwrap();
                        if !st.ready_done {
                            st.ready_done = true;
                            done = true;
                        }
                    }
                    if done {
                        if let Some(cb) = ready.take() {
                            let ctx = AppContext {
                                target: window_target,
                                state: state.clone(),
                            };
                            cb(&ctx);
                        }
                    }
                }
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    window_id,
                    ..
                } => {
                    let mut st = state.lock().unwrap();
                    if let Some(our_id) = st.by_window_id.remove(&window_id) {
                        st.windows.remove(&our_id);
                        st.webviews.remove(&our_id);
                    }
                    if st.windows.is_empty() {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                _ => {}
            }
            // Native menu clicks (muda channel, drained each loop iteration).
            if let Ok(menu_event) = menu_receiver.try_recv() {
                let handler = {
                    let st = state.lock().unwrap();
                    st.menu_handler.clone()
                };
                if let Some(h) = handler {
                    h(menu_event.id().0.as_str());
                }
            }
            // Bun replies/events (reader thread -> UI thread via mpsc).
            while let Ok((reply_id, event_channel, payload)) = bun_rx.try_recv() {
                let guard = state.lock().unwrap();
                for wv in guard.webviews.values() {
                    if let Some(id) = reply_id {
                        let _ = wv.evaluate_script(&rustron_ipc::reply_js(id, payload.clone()));
                    } else if let Some(ch) = &event_channel {
                        let _ = wv.evaluate_script(&rustron_ipc::event_js(ch, payload.clone()));
                    }
                }
            }
        });
    }
}

/// Minimal percent-decoding for custom-protocol request paths
/// (`%20` -> space, `%2F` -> `/`, UTF-8 filenames). Invalid sequences are
/// passed through unchanged.
fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
