//! LaTeXCraft desktop application (Linux, and any platform eframe supports).
//!
//! On Linux, PDF compilation uses the system's LaTeX installation (`pdflatex`, `xelatex`,
//! `lualatex`). On the web, see `apps/latexcraft-web`.

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use latexcraft_core::{CompileOptions, CompileResult, Document, Engine};
use latexcraft_ui::{LatexApp, OpenedFile, Platform, SaveFormat};

struct NativePlatform {
    opened: VecDeque<OpenedFile>,
    images: VecDeque<OpenedFile>,
    includes: VecDeque<OpenedFile>,
}

impl NativePlatform {
    fn new() -> Self {
        Self {
            opened: VecDeque::new(),
            images: VecDeque::new(),
            includes: VecDeque::new(),
        }
    }
}

impl Platform for NativePlatform {
    fn request_open(&mut self, _ctx: &eframe::egui::Context) {
        let picked = rfd::FileDialog::new()
            .add_filter("LaTeXCraft document", &["lyx"])
            .add_filter("LaTeX source", &["tex"])
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document.lyx")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => self.opened.push_back(OpenedFile {
                    name,
                    bytes,
                    path: Some(path),
                }),
                Err(e) => log::error!("open {}: {e}", path.display()),
            }
        }
    }

    fn poll_open(&mut self) -> Option<OpenedFile> {
        self.opened.pop_front()
    }

    fn request_image(&mut self, _ctx: &eframe::egui::Context) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Images",
                &[
                    "png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "pdf", "eps", "ps",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("image")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => self.images.push_back(OpenedFile {
                    name,
                    bytes,
                    path: Some(path),
                }),
                Err(e) => log::error!("image {}: {e}", path.display()),
            }
        }
    }

    fn poll_image(&mut self) -> Option<OpenedFile> {
        self.images.pop_front()
    }

    fn request_include_file(&mut self, _ctx: &eframe::egui::Context) {
        let picked = rfd::FileDialog::new()
            .add_filter("LaTeX / LaTeXCraft / text", &["tex", "lyx", "txt", "bib", "sty", "cls"])
            .add_filter("All files", &["*"])
            .pick_file();
        if let Some(path) = picked {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("include.tex")
                .to_string();
            match std::fs::read(&path) {
                Ok(bytes) => self.includes.push_back(OpenedFile {
                    name,
                    bytes,
                    path: Some(path),
                }),
                Err(e) => log::error!("include {}: {e}", path.display()),
            }
        }
    }

    fn poll_include_file(&mut self) -> Option<OpenedFile> {
        self.includes.pop_front()
    }

    fn open_external_path(&mut self, path: &str) {
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(path).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", path])
            .spawn();
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let _ = path;
    }

    fn save_as(
        &mut self,
        format: SaveFormat,
        suggested_name: &str,
        bytes: &[u8],
    ) -> Result<Option<PathBuf>, String> {
        let (name, exts): (&str, &[&str]) = match format {
            SaveFormat::Lyx => ("LaTeXCraft document", &["lyx"]),
            SaveFormat::Tex => ("LaTeX source", &["tex"]),
            SaveFormat::Zip => ("LaTeX project archive", &["zip"]),
            SaveFormat::Pdf => ("PDF document", &["pdf"]),
        };
        let picked = rfd::FileDialog::new()
            .add_filter(name, exts)
            .set_file_name(suggested_name)
            .save_file();
        if let Some(path) = picked {
            std::fs::write(&path, bytes)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            Ok(Some(path))
        } else {
            Ok(None)
        }
    }

    fn save_path(&mut self, _format: SaveFormat, path: &Path, bytes: &[u8]) -> Result<(), String> {
        std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }

    fn compile_pdf(
        &mut self,
        doc: &Document,
        source_dir: Option<&Path>,
        engine: Engine,
    ) -> Result<CompileResult, String> {
        let options = CompileOptions {
            engine,
            source_dir: source_dir.map(Path::to_path_buf),
            passes: None,
        };
        latexcraft_core::compile_document(doc, &options).map_err(|e| e.to_string())
    }

    fn view_pdf(&mut self, pdf: &[u8], name: &str) {
        let dir = std::env::temp_dir().join("latexcraft-view");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        if std::fs::write(&path, pdf).is_err() {
            return;
        }
        #[cfg(target_os = "linux")]
        let mut cmd = {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(&path);
            c
        };
        #[cfg(target_os = "macos")]
        let mut cmd = {
            let mut c = std::process::Command::new("open");
            c.arg(&path);
            c
        };
        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut c = std::process::Command::new("cmd");
            c.arg("/C").arg("start").arg("").arg(&path);
            c
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let mut cmd = {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(&path);
            c
        };
        let _ = cmd.spawn();
    }

    fn set_window_title(&mut self, _title: &str) {}

    fn is_web(&self) -> bool {
        false
    }
}

fn main() -> eframe::Result {
    let mut initial: Option<PathBuf> = None;
    let mut engine = Engine::Auto;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--engine" => {
                if let Some(v) = args.next() {
                    engine = match v.as_str() {
                        "pdflatex" => Engine::PdfLatex,
                        "xelatex" => Engine::XeLatex,
                        "lualatex" => Engine::LuaLatex,
                        _ => Engine::Auto,
                    };
                }
            }
            "--help" | "-h" => {
                println!(
                    "LaTeXCraft — document processor\nUsage: latexcraft [--engine auto|pdflatex|xelatex|lualatex] [file.lyx|file.tex]"
                );
                return Ok(());
            }
            "--version" | "-V" => {
                println!("LaTeXCraft {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            s if s.starts_with('-') => {}
            other => initial = Some(PathBuf::from(other)),
        }
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 850.0])
            .with_min_inner_size([800.0, 500.0])
            .with_title("LaTeXCraft"),
        ..Default::default()
    };
    eframe::run_native(
        "LaTeXCraft",
        options,
        Box::new(move |_cc| {
            let mut app = LatexApp::new(Box::new(NativePlatform::new()));
            app.engine = engine;
            if let Some(path) = initial {
                app.open_file_at_start(path);
            }
            Ok(Box::new(app))
        }),
    )
}
