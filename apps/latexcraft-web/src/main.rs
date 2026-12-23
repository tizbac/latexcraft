//! LaTeXCraft in the browser (WebAssembly).
//!
//! The same shared editor runs, with browser file downloads and pickers. On the web,
//! LaTeXCraft saves `.lyx` documents and exports `.tex` or a `.zip` LaTeX project; PDF
//! compilation with the system LaTeX is a desktop-only feature.
//!
//! When hosted by linchange (`?host=parent`), the Craft host bridge opens and saves the
//! document in Files. Referenced files in the document's folder (graphics, bibliography,
//! includes) are fetched from linchange's WebDAV endpoint with a short-lived token the host
//! sends over the same-origin bridge; the bytes feed the `.zip` project export.

#[cfg(target_arch = "wasm32")]
mod web {
    use craft_web_host::web::{Host, Message};
    use eframe::egui;
    use latexcraft_core::{CompileResult, Document, Engine};
    use latexcraft_ui::{LatexApp, OpenedFile, Platform, SaveFormat};
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        Blob, BlobPropertyBag, Headers, HtmlAnchorElement, HtmlCanvasElement, HtmlInputElement,
        RequestInit, RequestMode, Response,
    };

    const MAX_OPEN_BYTES: usize = 64 << 20;

    #[derive(Clone)]
    struct WebDavAccess {
        url: String,
        token: String,
    }

    pub struct WebPlatform {
        opened: Rc<RefCell<VecDeque<OpenedFile>>>,
        images: Rc<RefCell<VecDeque<OpenedFile>>>,
        includes: Rc<RefCell<VecDeque<OpenedFile>>>,
        host: Option<Host>,
        save_requested: Rc<Cell<bool>>,
        unsaved_sent: bool,
        webdav: Rc<RefCell<Option<WebDavAccess>>>,
        assets: Rc<RefCell<HashMap<String, Vec<u8>>>>,
        requested_assets: Rc<RefCell<HashSet<String>>>,
        ctx: egui::Context,
    }

    impl WebPlatform {
        pub fn new(ctx: &egui::Context) -> Self {
            let opened: Rc<RefCell<VecDeque<OpenedFile>>> = Rc::new(RefCell::new(VecDeque::new()));
            let images: Rc<RefCell<VecDeque<OpenedFile>>> = Rc::new(RefCell::new(VecDeque::new()));
            let includes: Rc<RefCell<VecDeque<OpenedFile>>> =
                Rc::new(RefCell::new(VecDeque::new()));
            let save_requested = Rc::new(Cell::new(false));
            let webdav: Rc<RefCell<Option<WebDavAccess>>> = Rc::new(RefCell::new(None));
            let assets: Rc<RefCell<HashMap<String, Vec<u8>>>> =
                Rc::new(RefCell::new(HashMap::new()));
            let requested_assets: Rc<RefCell<HashSet<String>>> =
                Rc::new(RefCell::new(HashSet::new()));

            let window = web_sys::window();
            let canvas = window
                .as_ref()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("latexcraft_canvas"));
            let host = canvas.and_then(|canvas| Host::connect("latexcraft", &canvas));

            // linchange sends the WebDAV folder capability over the same-origin bridge,
            // never in the iframe URL.
            if let Some(window) = &window {
                let slot = webdav.clone();
                let cache = assets.clone();
                let requested = requested_assets.clone();
                let ctx_in = ctx.clone();
                let origin = window.location().origin().ok();
                let on_webdav = Closure::<dyn Fn(web_sys::MessageEvent)>::new(
                    move |event: web_sys::MessageEvent| {
                        if origin.as_deref() != Some(event.origin().as_str()) {
                            return;
                        }
                        let data = event.data();
                        let kind = js_sys::Reflect::get(&data, &JsValue::from_str("type"))
                            .ok()
                            .and_then(|v| v.as_string());
                        if kind.as_deref() != Some("latexcraft:webdav") {
                            return;
                        }
                        let url = js_sys::Reflect::get(&data, &JsValue::from_str("url"))
                            .ok()
                            .and_then(|v| v.as_string());
                        let token = js_sys::Reflect::get(&data, &JsValue::from_str("token"))
                            .ok()
                            .and_then(|v| v.as_string());
                        if let (Some(url), Some(token)) = (url, token) {
                            *slot.borrow_mut() = (!url.is_empty() && !token.is_empty())
                                .then_some(WebDavAccess { url, token });
                            cache.borrow_mut().clear();
                            requested.borrow_mut().clear();
                            ctx_in.request_repaint();
                        }
                    },
                );
                let _ = window.add_event_listener_with_callback(
                    "message",
                    on_webdav.as_ref().unchecked_ref(),
                );
                on_webdav.forget();
            }

            if let Some(host) = host.clone() {
                let queue = opened.clone();
                let ctx_in = ctx.clone();
                let host_in = host.clone();
                host.listen(move |message| match message {
                    Message::Open { name, data } => match data.bytes(MAX_OPEN_BYTES) {
                        Ok(bytes) => {
                            let mut name = name.unwrap_or_else(|| "document.lyx".to_string());
                            let lower = name.to_ascii_lowercase();
                            if !lower.ends_with(".lyx") && !lower.ends_with(".tex") {
                                name.push_str(".lyx");
                            }
                            let path = if name.to_ascii_lowercase().ends_with(".lyx") {
                                Some(PathBuf::from(&name))
                            } else {
                                None
                            };
                            queue
                                .borrow_mut()
                                .push_back(OpenedFile { name, bytes, path });
                            ctx_in.request_repaint();
                        }
                        Err(error) => {
                            let _ = host_in.post_failed(
                                &format!("could not open the document: {error:?}"),
                                None,
                            );
                        }
                    },
                    _ => {}
                });

                let save_flag = save_requested.clone();
                let ctx_ctl = ctx.clone();
                let api = js_sys::Object::new();
                let execute = Closure::<dyn FnMut(String, JsValue) -> js_sys::Promise>::new(
                    move |command: String, _params: JsValue| match command.as_str() {
                        "file.save" | "file.save_as" => {
                            save_flag.set(true);
                            ctx_ctl.request_repaint();
                            js_sys::Promise::resolve(&JsValue::UNDEFINED)
                        }
                        other => js_sys::Promise::reject(&JsValue::from_str(&format!(
                            "unsupported command: {other}"
                        ))),
                    },
                );
                let _ = js_sys::Reflect::set(&api, &JsValue::from_str("execute"), execute.as_ref());
                execute.forget();
                if let Some(window) = &window {
                    let _ = js_sys::Reflect::set(&window, &JsValue::from_str("latexcraft"), &api);
                }
                let _ = host.post_ready(env!("CARGO_PKG_VERSION"), false);
            }

            Self {
                opened,
                images,
                includes,
                host,
                save_requested,
                unsaved_sent: false,
                webdav,
                assets,
                requested_assets,
                ctx: ctx.clone(),
            }
        }
    }

    fn download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or_else(|| "no browser window".to_string())?;
        let document = window.document().ok_or_else(|| "no document".to_string())?;
        let parts = js_sys::Array::new();
        let data = js_sys::Uint8Array::from(bytes);
        let value: JsValue = data.into();
        parts.push(&value);
        let parts_value: JsValue = parts.into();
        let bag = BlobPropertyBag::new();
        bag.set_type(mime);
        let blob = Blob::new_with_u8_array_sequence_and_options(&parts_value, &bag)
            .map_err(|e| format!("{e:?}"))?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;
        let anchor: HtmlAnchorElement = document
            .create_element("a")
            .map_err(|e| format!("{e:?}"))?
            .dyn_into::<HtmlAnchorElement>()
            .map_err(|_| "cannot create download link".to_string())?;
        anchor.set_href(&url);
        anchor.set_download(name);
        if let Some(body) = document.body() {
            let _ = body.append_child(&anchor);
        }
        anchor.click();
        anchor.remove();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
    }

    fn mime_for(format: SaveFormat) -> &'static str {
        match format {
            SaveFormat::Lyx => "text/plain;charset=utf-8",
            SaveFormat::Tex => "application/x-tex;charset=utf-8",
            SaveFormat::Zip => "application/zip",
            SaveFormat::Pdf => "application/pdf",
            SaveFormat::Text => "text/plain;charset=utf-8",
            SaveFormat::Html => "text/html;charset=utf-8",
            SaveFormat::Docbook => "application/xml;charset=utf-8",
            SaveFormat::Dvi => "application/x-dvi",
        }
    }

    /// A relative path inside the document's folder, rejecting absolute paths and parent
    /// traversal before it reaches the WebDAV capability.
    fn safe_relative_asset(path: &str) -> Option<String> {
        let normalized = path.trim().replace('\\', "/");
        if normalized.is_empty() || normalized.starts_with('/') {
            return None;
        }
        let mut parts = Vec::new();
        for segment in normalized.split('/') {
            if segment.is_empty() || segment == "." {
                continue;
            }
            if segment == ".." {
                return None;
            }
            parts.push(segment);
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("/"))
        }
    }

    fn encoded_path(path: &str) -> String {
        path.split('/')
            .map(|segment| String::from(js_sys::encode_uri_component(segment)))
            .collect::<Vec<_>>()
            .join("/")
    }

    fn fetch_asset(
        ctx: egui::Context,
        access: WebDavAccess,
        relative: String,
        assets: Rc<RefCell<HashMap<String, Vec<u8>>>>,
    ) {
        wasm_bindgen_futures::spawn_local(async move {
            let Some(window) = web_sys::window() else {
                return;
            };
            let base = if access.url.ends_with('/') {
                access.url.clone()
            } else {
                format!("{}/", access.url)
            };
            let url = format!("{}{}", base, encoded_path(&relative));
            let init = RequestInit::new();
            init.set_method("GET");
            init.set_mode(RequestMode::SameOrigin);
            if let Ok(headers) = Headers::new() {
                let _ = headers.set("X-Linchange-WebDAV-Token", &access.token);
                init.set_headers(&headers);
            }
            let fetched = JsFuture::from(window.fetch_with_str_and_init(&url, &init)).await;
            if let Ok(value) = fetched
                && let Ok(response) = value.dyn_into::<Response>()
                && response.ok()
                && let Ok(buffer) = response.array_buffer()
                && let Ok(value) = JsFuture::from(buffer).await
            {
                assets
                    .borrow_mut()
                    .insert(relative, js_sys::Uint8Array::new(&value).to_vec());
            }
            ctx.request_repaint();
        });
    }

    impl Platform for WebPlatform {
        fn request_open(&mut self, ctx: &egui::Context) {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Ok(element) = document.create_element("input") else {
                return;
            };
            let Ok(input) = element.dyn_into::<HtmlInputElement>() else {
                return;
            };
            input.set_type("file");
            input.set_accept(".lyx,.tex");
            let _ = input.set_attribute("hidden", "");
            if let Some(body) = document.body() {
                let _ = body.append_child(&input);
            }
            let input_for_change = input.clone();
            let queue = self.opened.clone();
            let ctx = ctx.clone();
            let onchange = Closure::<dyn FnMut()>::new(move || {
                let Some(files) = input_for_change.files() else {
                    return;
                };
                if files.length() == 0 {
                    return;
                }
                let Some(file) = files.get(0) else { return };
                let name = file.name();
                let queue = queue.clone();
                let ctx = ctx.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(value) =
                        wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await
                    {
                        let bytes = js_sys::Uint8Array::new(&value).to_vec();
                        queue.borrow_mut().push_back(OpenedFile {
                            name,
                            bytes,
                            path: None,
                        });
                        ctx.request_repaint();
                    }
                });
            });
            let _ =
                input.add_event_listener_with_callback("change", onchange.as_ref().unchecked_ref());
            onchange.forget();
            input.click();
        }

        fn poll_open(&mut self) -> Option<OpenedFile> {
            self.opened.borrow_mut().pop_front()
        }

        fn request_image(&mut self, ctx: &egui::Context) {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Ok(element) = document.create_element("input") else {
                return;
            };
            let Ok(input) = element.dyn_into::<HtmlInputElement>() else {
                return;
            };
            input.set_type("file");
            input.set_accept(".png,.jpg,.jpeg,.gif,.bmp,.webp,.svg,.pdf,.eps,.ps,image/*");
            let _ = input.set_attribute("hidden", "");
            if let Some(body) = document.body() {
                let _ = body.append_child(&input);
            }
            let input_for_change = input.clone();
            let queue = self.images.clone();
            let ctx = ctx.clone();
            let onchange = Closure::<dyn FnMut()>::new(move || {
                let Some(files) = input_for_change.files() else {
                    return;
                };
                if files.length() == 0 {
                    return;
                }
                let Some(file) = files.get(0) else { return };
                let name = file.name();
                let queue = queue.clone();
                let ctx = ctx.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(value) =
                        wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await
                    {
                        let bytes = js_sys::Uint8Array::new(&value).to_vec();
                        queue.borrow_mut().push_back(OpenedFile {
                            name,
                            bytes,
                            path: None,
                        });
                        ctx.request_repaint();
                    }
                });
            });
            let _ =
                input.add_event_listener_with_callback("change", onchange.as_ref().unchecked_ref());
            onchange.forget();
            input.click();
        }

        fn poll_image(&mut self) -> Option<OpenedFile> {
            self.images.borrow_mut().pop_front()
        }

        fn request_include_file(&mut self, ctx: &egui::Context) {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Ok(element) = document.create_element("input") else {
                return;
            };
            let Ok(input) = element.dyn_into::<HtmlInputElement>() else {
                return;
            };
            input.set_type("file");
            input.set_accept(".tex,.lyx,.txt,.bib,.sty,.cls,text/*");
            let _ = input.set_attribute("hidden", "");
            if let Some(body) = document.body() {
                let _ = body.append_child(&input);
            }
            let input_for_change = input.clone();
            let queue = self.includes.clone();
            let ctx = ctx.clone();
            let onchange = Closure::<dyn FnMut()>::new(move || {
                let Some(files) = input_for_change.files() else {
                    return;
                };
                if files.length() == 0 {
                    return;
                }
                let Some(file) = files.get(0) else { return };
                let name = file.name();
                let queue = queue.clone();
                let ctx = ctx.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(value) =
                        wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await
                    {
                        let bytes = js_sys::Uint8Array::new(&value).to_vec();
                        queue.borrow_mut().push_back(OpenedFile {
                            name,
                            bytes,
                            path: None,
                        });
                        ctx.request_repaint();
                    }
                });
            });
            let _ =
                input.add_event_listener_with_callback("change", onchange.as_ref().unchecked_ref());
            onchange.forget();
            input.click();
        }

        fn poll_include_file(&mut self) -> Option<OpenedFile> {
            self.includes.borrow_mut().pop_front()
        }

        fn open_external_path(&mut self, _path: &str) {}

        fn save_as(
            &mut self,
            format: SaveFormat,
            suggested_name: &str,
            bytes: &[u8],
        ) -> Result<Option<std::path::PathBuf>, String> {
            if format == SaveFormat::Lyx
                && let Some(host) = &self.host
            {
                host.post_save(suggested_name, bytes, None, true)?;
                return Ok(Some(PathBuf::from(suggested_name)));
            }
            download(suggested_name, bytes, mime_for(format))?;
            Ok(None)
        }

        fn save_path(
            &mut self,
            format: SaveFormat,
            path: &Path,
            bytes: &[u8],
        ) -> Result<(), String> {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document.lyx");
            if format == SaveFormat::Lyx
                && let Some(host) = &self.host
            {
                host.post_save(name, bytes, None, false)?;
                return Ok(());
            }
            download(name, bytes, mime_for(format))
        }

        fn compile_pdf(
            &mut self,
            _doc: &Document,
            _source_dir: Option<&Path>,
            _engine: Engine,
        ) -> Result<CompileResult, String> {
            Err("PDF compilation uses the system's LaTeX installation and is available in the desktop app. On the web, save the .lyx document or export .tex / .zip.".to_string())
        }

        fn view_pdf(&mut self, pdf: &[u8], name: &str) {
            let _ = download(name, pdf, "application/pdf");
        }

        fn set_window_title(&mut self, title: &str) {
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                doc.set_title(title);
            }
        }

        fn is_web(&self) -> bool {
            true
        }

        fn take_save_request(&mut self) -> bool {
            self.save_requested.replace(false)
        }

        fn set_unsaved(&mut self, unsaved: bool) {
            if self.unsaved_sent == unsaved {
                return;
            }
            self.unsaved_sent = unsaved;
            if let Some(host) = &self.host {
                host.post_dirty(unsaved);
            }
        }

        fn prefetch_assets(&mut self, paths: &[String]) {
            let Some(access) = self.webdav.borrow().clone() else {
                return;
            };
            for raw in paths {
                let Some(relative) = safe_relative_asset(raw) else {
                    continue;
                };
                if self.assets.borrow().contains_key(&relative)
                    || self.requested_assets.borrow().contains(&relative)
                {
                    continue;
                }
                self.requested_assets.borrow_mut().insert(relative.clone());
                fetch_asset(
                    self.ctx.clone(),
                    access.clone(),
                    relative,
                    self.assets.clone(),
                );
            }
        }

        fn read_asset(&self, path: &str) -> Option<Vec<u8>> {
            let relative = safe_relative_asset(path)?;
            self.assets.borrow().get(&relative).cloned()
        }

        fn store_asset(&mut self, path: &str, bytes: &[u8]) {
            if let Some(relative) = safe_relative_asset(path) {
                self.assets
                    .borrow_mut()
                    .insert(relative.clone(), bytes.to_vec());
                self.requested_assets.borrow_mut().insert(relative);
            }
        }
    }

    pub fn start() {
        eframe::WebLogger::init(log::LevelFilter::Info).ok();
        wasm_bindgen_futures::spawn_local(async {
            let Some(document) = web_sys::window().and_then(|w| w.document()) else {
                return;
            };
            let Some(canvas) = document
                .get_element_by_id("latexcraft_canvas")
                .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
            else {
                return;
            };
            let options = eframe::WebOptions::default();
            let result = eframe::WebRunner::new()
                .start(
                    canvas,
                    options,
                    Box::new(|cc| {
                        Ok(Box::new(LatexApp::new(Box::new(WebPlatform::new(
                            &cc.egui_ctx,
                        )))))
                    }),
                )
                .await;
            if let Some(el) = document.get_element_by_id("latexcraft_loading") {
                match result {
                    Ok(()) => {
                        el.remove();
                    }
                    Err(e) => {
                        el.set_inner_html(&format!(
                            "<p>LaTeXCraft failed to start: {e:?}</p><p>A browser with WebGPU or WebGL2 is required.</p>"
                        ));
                    }
                }
            }
        });
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!(
        "latexcraft-web runs in the browser: build it for wasm32-unknown-unknown with web/build-wasm.sh"
    );
}
