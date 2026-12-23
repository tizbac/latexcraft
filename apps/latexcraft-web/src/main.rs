//! LaTeXCraft in the browser (WebAssembly).
//!
//! The same shared editor runs, with browser file downloads and pickers. On the web,
//! LaTeXCraft saves `.lyx` documents and exports `.tex` or a `.zip` LaTeX project; PDF
//! compilation with the system LaTeX is a desktop-only feature.

#[cfg(target_arch = "wasm32")]
mod web {
    use eframe::egui;
    use latexcraft_core::{CompileResult, Document, Engine};
    use latexcraft_ui::{LatexApp, OpenedFile, Platform, SaveFormat};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::path::Path;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, HtmlCanvasElement, HtmlInputElement};

    pub struct WebPlatform {
        opened: Rc<RefCell<VecDeque<OpenedFile>>>,
    }

    impl WebPlatform {
        pub fn new() -> Self {
            Self {
                opened: Rc::new(RefCell::new(VecDeque::new())),
            }
        }
    }

    fn download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or_else(|| "no browser window".to_string())?;
        let document = window.document().ok_or_else(|| "no document".to_string())?;
        let parts = js_sys::Array::new();
        let data = js_sys::Uint8Array::from(bytes);
        let value: wasm_bindgen::JsValue = data.into();
        parts.push(&value);
        let parts_value: wasm_bindgen::JsValue = parts.into();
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

        fn save_as(
            &mut self,
            format: SaveFormat,
            suggested_name: &str,
            bytes: &[u8],
        ) -> Result<Option<std::path::PathBuf>, String> {
            let (name, mime) = match format {
                SaveFormat::Lyx => (suggested_name.to_string(), "text/plain;charset=utf-8"),
                SaveFormat::Tex => (
                    suggested_name.to_string(),
                    "application/x-tex;charset=utf-8",
                ),
                SaveFormat::Zip => (suggested_name.to_string(), "application/zip"),
                SaveFormat::Pdf => (suggested_name.to_string(), "application/pdf"),
            };
            download(&name, bytes, mime)?;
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
                .unwrap_or("document");
            let _ = format;
            let mime = match format {
                SaveFormat::Lyx => "text/plain;charset=utf-8",
                SaveFormat::Tex => "application/x-tex;charset=utf-8",
                SaveFormat::Zip => "application/zip",
                SaveFormat::Pdf => "application/pdf",
            };
            download(name, bytes, mime)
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
                    Box::new(|_cc| Ok(Box::new(LatexApp::new(Box::new(WebPlatform::new()))))),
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
