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
            .add_filter(
                "LaTeX / LaTeXCraft / text",
                &["tex", "lyx", "txt", "bib", "sty", "cls"],
            )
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
            SaveFormat::Text => ("Plain text", &["txt"]),
            SaveFormat::Html => ("HTML document", &["html", "xhtml"]),
            SaveFormat::Docbook => ("DocBook XML", &["xml"]),
            SaveFormat::Dvi => ("DVI document", &["dvi"]),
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

    fn discover_files(&self, dir: Option<&Path>, extension: &str) -> Vec<String> {
        let base = dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut files: Vec<String> = std::fs::read_dir(&base)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let p = e.path();
                if p.extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case(extension.trim_start_matches('.')))
                {
                    p.file_name().map(|n| n.to_string_lossy().to_string())
                } else {
                    None
                }
            })
            .collect();
        files.sort();
        files
    }

    fn reconfigure(&mut self) -> Result<String, String> {
        use std::process::Command;
        for program in ["mktexlsr", "texhash"] {
            if let Ok(output) = Command::new(program).output() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                if output.status.success() {
                    return Ok(format!("{program}:\n{stdout}{stderr}"));
                }
                return Err(format!("{program} failed: {stderr}{stdout}"));
            }
        }
        Err("Neither mktexlsr nor texhash is installed. Install a TeX distribution to refresh its file database.".to_string())
    }

    fn run_converter(&mut self, template: &str, filename: &str) -> Result<String, String> {
        use std::process::Command;
        let path = Path::new(filename);
        let parent = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let output = parent.join(format!("{stem}.pdf"));
        let (program, args): (&str, Vec<String>) = match template {
            "Inkscape" => (
                "inkscape",
                vec![
                    filename.to_string(),
                    "--export-type=pdf".to_string(),
                    format!("--export-filename={}", output.display()),
                ],
            ),
            "LilyPond" => (
                "lilypond",
                vec![
                    "--pdf".to_string(),
                    format!("-o={}", parent.join(stem).display()),
                    filename.to_string(),
                ],
            ),
            "Dia" => (
                "dia",
                vec![
                    "--export".to_string(),
                    output.to_string_lossy().to_string(),
                    "--filter=pdf".to_string(),
                    filename.to_string(),
                ],
            ),
            "XFig" => (
                "fig2dev",
                vec![
                    "-L".to_string(),
                    "pdf".to_string(),
                    filename.to_string(),
                    output.to_string_lossy().to_string(),
                ],
            ),
            "Graphviz" => (
                "dot",
                vec![
                    "-Tpdf".to_string(),
                    filename.to_string(),
                    "-o".to_string(),
                    output.to_string_lossy().to_string(),
                ],
            ),
            "Spreadsheet" => (
                "ssconvert",
                vec![filename.to_string(), output.to_string_lossy().to_string()],
            ),
            "RasterImage" | "VectorGraphics" | "PDFPages" | "SVG" => {
                return Ok(format!(
                    "{filename} is used directly by LaTeX; no conversion needed."
                ));
            }
            other => {
                return Err(format!(
                    "No built-in converter is configured for template {other}. Convert {filename} to PDF manually and insert the result."
                ));
            }
        };
        match Command::new(program)
            .args(&args)
            .current_dir(&parent)
            .output()
        {
            Ok(out) if out.status.success() => Ok(format!(
                "Converted {filename} to {} using {program}.",
                output.display()
            )),
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let stdout = String::from_utf8_lossy(&out.stdout);
                Err(format!("{program} failed: {stderr}{stdout}"))
            }
            Err(e) => Err(format!(
                "Could not run {program}: {e}. Install the converter or set the file to an already converted format."
            )),
        }
    }

    fn compile_dvi(
        &mut self,
        doc: &Document,
        source_dir: Option<&Path>,
    ) -> Result<Vec<u8>, String> {
        let options = CompileOptions {
            engine: Engine::Auto,
            source_dir: source_dir.map(Path::to_path_buf),
            passes: None,
        };
        latexcraft_core::compile_dvi(doc, &options).map_err(|e| e.to_string())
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

    fn read_binary_file(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    fn spellcheck(&mut self, text: &str) -> Result<Vec<String>, String> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("aspell")
            .args(["list", "--lang=en"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not run aspell: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let output = child
            .wait_with_output()
            .map_err(|e| format!("aspell failed: {e}"))?;
        let mut words: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        words.sort();
        words.dedup();
        Ok(words)
    }

    fn spell_suggestions(&mut self, word: &str) -> Vec<String> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let Ok(mut child) = Command::new("aspell")
            .args(["-a", "--lang=en"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return Vec::new();
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{word}");
        }
        let Ok(output) = child.wait_with_output() else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if let Some((_, rest)) = line.split_once(':') {
                return rest
                    .split(',')
                    .map(|w| w.trim().to_string())
                    .filter(|w| !w.is_empty())
                    .collect();
            }
        }
        Vec::new()
    }

    fn thesaurus_lookup(&mut self, word: &str) -> Option<Vec<String>> {
        use std::process::Command;
        for (program, args) in [
            ("thesaurus", vec!["-synonyms", word]),
            ("wn", vec![word, "-synsn"]),
        ] {
            if let Ok(output) = Command::new(program).args(&args).output()
                && output.status.success()
            {
                let text = String::from_utf8_lossy(&output.stdout);
                let needle = word.to_lowercase();
                let words: Vec<String> = text
                    .split(|c: char| !c.is_alphabetic() && c != '-' && c != ' ')
                    .map(|w| w.trim().to_lowercase())
                    .filter(|w| !w.is_empty() && w != &needle)
                    .collect();
                if !words.is_empty() {
                    let mut unique = Vec::new();
                    for w in words {
                        if !unique.contains(&w) {
                            unique.push(w);
                        }
                    }
                    return Some(unique);
                }
            }
        }
        None
    }

    fn check_tex(&mut self, doc: &Document, _source_dir: Option<&Path>) -> Result<String, String> {
        use std::process::Command;
        let tex = latexcraft_core::export_latex(doc);
        let dir = std::env::temp_dir().join("latexcraft-check");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("document.tex");
        std::fs::write(&file, tex).map_err(|e| format!("cannot write temp file: {e}"))?;
        let output = Command::new("chktex")
            .args(["-q", "-n1", "-n2", "-n3"])
            .arg(&file)
            .output()
            .map_err(|e| format!("Could not run chktex: {e}"))?;
        let _ = std::fs::remove_file(&file);
        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Ok(text)
    }

    fn tex_info(&mut self) -> String {
        use std::process::Command;
        let mut out = String::new();
        for tool in [
            "pdflatex", "xelatex", "lualatex", "bibtex", "biber", "chktex", "aspell",
        ] {
            let version = Command::new(tool)
                .arg("--version")
                .output()
                .ok()
                .map(|o| {
                    let s = String::from_utf8_lossy(&o.stdout);
                    s.lines().next().unwrap_or("").trim().to_string()
                })
                .filter(|s| !s.is_empty());
            match version {
                Some(v) => out.push_str(&format!("{tool}: {v}\n")),
                None => out.push_str(&format!("{tool}: not found\n")),
            }
        }
        out
    }

    fn read_text_file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn new_window(&mut self) -> bool {
        if let Ok(exe) = std::env::current_exe() {
            return std::process::Command::new(exe).spawn().is_ok();
        }
        false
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
