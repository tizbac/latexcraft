//! Compiling with the system's LaTeX installation and exporting `.tex` / `.zip` bundles.

use crate::model::{Block, Document, Inline};
use std::io::{Cursor, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Auto,
    PdfLatex,
    XeLatex,
    LuaLatex,
}

impl Engine {
    pub fn program(self) -> &'static str {
        match self {
            Engine::Auto | Engine::PdfLatex => "pdflatex",
            Engine::XeLatex => "xelatex",
            Engine::LuaLatex => "lualatex",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Engine::Auto => "Auto",
            Engine::PdfLatex => "pdfLaTeX",
            Engine::XeLatex => "XeLaTeX",
            Engine::LuaLatex => "LuaLaTeX",
        }
    }
    pub fn choose(self, doc: &Document) -> Engine {
        match self {
            Engine::Auto => {
                if doc.header.use_non_tex_fonts() {
                    Engine::XeLatex
                } else {
                    Engine::PdfLatex
                }
            }
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CompileOptions {
    pub engine: Engine,
    /// Directory relative asset names resolve against (the opened `.lyx` file's folder).
    pub source_dir: Option<std::path::PathBuf>,
    /// Number of TeX passes; None means automatically two when references exist.
    pub passes: Option<u8>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            engine: Engine::Auto,
            source_dir: None,
            passes: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CompileResult {
    pub success: bool,
    pub engine: Engine,
    pub pdf: Option<Vec<u8>>,
    pub log: String,
    pub tex: String,
    pub passes: u8,
}

#[derive(Debug)]
pub enum CompileError {
    UnsupportedPlatform,
    Io(String),
    Spawn { program: String, message: String },
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::UnsupportedPlatform => write!(
                f,
                "PDF compilation uses the system's LaTeX installation and is only available in the desktop app. On the web you can save the .lyx document or export .tex / .zip."
            ),
            CompileError::Io(m) => write!(f, "I/O error: {m}"),
            CompileError::Spawn { program, message } => {
                write!(
                    f,
                    "Could not run {program}: {message}. Install a TeX distribution (TeX Live, MiKTeX) or set the engine."
                )
            }
        }
    }
}

impl std::error::Error for CompileError {}

/// Compile the document to PDF with the system TeX engine.
#[cfg(not(target_arch = "wasm32"))]
pub fn compile_document(
    doc: &Document,
    options: &CompileOptions,
) -> Result<CompileResult, CompileError> {
    use std::process::Command;
    let engine = options.engine.choose(doc);
    let mut tex = crate::latex::export(doc);
    if matches!(engine, Engine::XeLatex | Engine::LuaLatex) {
        let mut lines: Vec<&str> = tex
            .lines()
            .filter(|l| {
                let t = l.trim();
                t != "\\usepackage[T1]{fontenc}" && t != "\\usepackage[utf8]{inputenc}"
            })
            .collect();
        if !lines.iter().any(|l| l.trim() == "\\usepackage{fontspec}") {
            if let Some(pos) = lines.iter().position(|l| l.starts_with("\\documentclass")) {
                lines.insert(pos + 1, "\\usepackage{fontspec}");
            } else {
                lines.insert(0, "\\usepackage{fontspec}");
            }
        }
        let mut out = lines.join("\n");
        out.push('\n');
        tex = out;
    }
    let work =
        std::env::temp_dir().join(format!("latexcraft-{}-{}", std::process::id(), now_nanos()));
    std::fs::create_dir_all(&work).map_err(|e| CompileError::Io(e.to_string()))?;
    let tex_path = work.join("latexcraft-main.tex");
    std::fs::write(&tex_path, &tex).map_err(|e| CompileError::Io(e.to_string()))?;
    let cwd = options
        .source_dir
        .clone()
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| work.clone());
    let passes = options.passes.unwrap_or_else(|| {
        if tex.contains("\\ref{")
            || tex.contains("\\pageref{")
            || tex.contains("\\cite{")
            || tex.contains("\\tableofcontents")
            || tex.contains("\\eqref{")
        {
            2
        } else {
            1
        }
    });
    let mut log = String::new();
    let mut success = true;
    let mut ran = 0u8;
    for pass in 0..passes.max(1) {
        ran += 1;
        let output = Command::new(engine.program())
            .arg("-interaction=nonstopmode")
            .arg("-file-line-error")
            .arg("-halt-on-error")
            .arg(format!("-output-directory={}", work.display()))
            .arg(&tex_path)
            .current_dir(&cwd)
            .output();
        match output {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                log.push_str(&format!("=== pass {} ({}) ===\n", pass + 1, engine.label()));
                log.push_str(&stdout);
                if !stderr.trim().is_empty() {
                    log.push_str(&stderr);
                    if !stderr.ends_with('\n') {
                        log.push('\n');
                    }
                }
                if !out.status.success() {
                    success = false;
                    break;
                }
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&work);
                return Err(CompileError::Spawn {
                    program: engine.program().to_string(),
                    message: e.to_string(),
                });
            }
        }
    }
    let tex_log = std::fs::read_to_string(work.join("latexcraft-main.log")).unwrap_or_default();
    let pdf = std::fs::read(work.join("latexcraft-main.pdf")).ok();
    if pdf.is_none() {
        success = false;
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(CompileResult {
        success,
        engine,
        pdf,
        log: if tex_log.is_empty() {
            log
        } else {
            format!("{log}\n--- TeX log ---\n{tex_log}")
        },
        tex,
        passes: ran,
    })
}

#[cfg(target_arch = "wasm32")]
pub fn compile_document(
    _doc: &Document,
    _options: &CompileOptions,
) -> Result<CompileResult, CompileError> {
    Err(CompileError::UnsupportedPlatform)
}

/// Compile the document to DVI with the system `latex` engine (desktop only).
#[cfg(not(target_arch = "wasm32"))]
pub fn compile_dvi(doc: &Document, options: &CompileOptions) -> Result<Vec<u8>, CompileError> {
    use std::process::Command;
    let mut tex = crate::latex::export(doc);
    if doc.header.use_non_tex_fonts() {
        tex = tex.replace("\\usepackage{fontspec}\n", "");
    }
    let work = std::env::temp_dir().join(format!(
        "latexcraft-dvi-{}-{}",
        std::process::id(),
        now_nanos()
    ));
    std::fs::create_dir_all(&work).map_err(|e| CompileError::Io(e.to_string()))?;
    let tex_path = work.join("latexcraft-main.tex");
    std::fs::write(&tex_path, &tex).map_err(|e| CompileError::Io(e.to_string()))?;
    let cwd = options
        .source_dir
        .clone()
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| work.clone());
    let passes =
        if tex.contains("\\ref{") || tex.contains("\\cite{") || tex.contains("\\tableofcontents") {
            2
        } else {
            1
        };
    let mut result = Ok(Vec::new());
    for _ in 0..passes {
        let output = Command::new("latex")
            .arg("-interaction=nonstopmode")
            .arg(format!("-output-directory={}", work.display()))
            .arg(&tex_path)
            .current_dir(&cwd)
            .output();
        match output {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let stdout = String::from_utf8_lossy(&out.stdout);
                result = Err(CompileError::Io(format!("latex failed: {stderr}{stdout}")));
                break;
            }
            Err(e) => {
                result = Err(CompileError::Spawn {
                    program: "latex".to_string(),
                    message: e.to_string(),
                });
                break;
            }
        }
    }
    if result.is_ok() {
        match std::fs::read(work.join("latexcraft-main.dvi")) {
            Ok(bytes) => result = Ok(bytes),
            Err(e) => result = Err(CompileError::Io(format!("DVI output missing: {e}"))),
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(target_arch = "wasm32")]
pub fn compile_dvi(_doc: &Document, _options: &CompileOptions) -> Result<Vec<u8>, CompileError> {
    Err(CompileError::UnsupportedPlatform)
}

#[cfg(not(target_arch = "wasm32"))]
fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Files referenced by the document (graphics, bibliography, includes/inputs) in first-use
/// order. Hosts that do not share the desktop filesystem use this list to prefetch them.
pub fn referenced_files(doc: &Document) -> Vec<String> {
    let mut assets = Vec::new();
    collect_assets(doc, &mut assets);
    assets
}

/// Export a `.zip` bundle, resolving referenced files through a host callback. Web builds use
/// this with their loaded asset callback instead of a filesystem directory.
pub fn export_zip_with_assets(
    doc: &Document,
    name: &str,
    read_asset: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let assets = referenced_files(doc);
    let tex = crate::latex::export(doc);
    let lyx = crate::lyx::write(doc);
    // Keep project entries inside the archive (no `..` components) and rewrite references.
    let mut tex = tex;
    let mut cleaned: Vec<(String, String, Option<Vec<u8>>)> = Vec::new();
    for asset in &assets {
        let clean = sanitize_zip_path(asset);
        if clean.is_empty() || cleaned.iter().any(|(_, c, _)| c == &clean) {
            continue;
        }
        let bytes = read_asset(asset);
        tex = tex.replace(asset, &clean);
        cleaned.push((asset.clone(), clean, bytes));
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let stem = name
            .trim()
            .trim_end_matches(".lyx")
            .trim_end_matches(".tex");
        let stem = if stem.is_empty() { "document" } else { stem };
        zip.start_file(format!("{stem}.tex"), opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(tex.as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file(format!("{stem}.lyx"), opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(lyx.as_bytes()).map_err(|e| e.to_string())?;
        for (_, clean, bytes) in cleaned {
            if let Some(bytes) = bytes {
                zip.start_file(clean, opts).map_err(|e| e.to_string())?;
                zip.write_all(&bytes).map_err(|e| e.to_string())?;
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

/// Export a `.zip` bundle with the exported `.tex`, the `.lyx` source document, and any
/// graphics or bibliography files the document references, read from `source_dir` (desktop).
pub fn export_zip(
    doc: &Document,
    name: &str,
    source_dir: Option<&std::path::Path>,
) -> Result<Vec<u8>, String> {
    export_zip_with_assets(doc, name, &|asset| {
        source_dir.and_then(|dir| std::fs::read(dir.join(asset)).ok())
    })
}

fn sanitize_zip_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let parts: Vec<&str> = normalized
        .split('/')
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    parts.join("/")
}

fn collect_assets(doc: &Document, out: &mut Vec<String>) {
    fn walk_blocks(blocks: &[Block], out: &mut Vec<String>) {
        for b in blocks {
            for r in &b.runs {
                walk_inline(r, out);
            }
            walk_blocks(&b.deeper, out);
        }
    }
    fn walk_inline(r: &Inline, out: &mut Vec<String>) {
        match r {
            Inline::Graphics(g) => {
                if let Some(f) = g.filename()
                    && !f.is_empty()
                    && !out.contains(&f)
                {
                    out.push(f);
                }
            }
            Inline::Nested(n) => {
                if matches!(n.name(), "External" | "external") {
                    for line in n.opts.iter().chain(n.raw_body.iter()) {
                        if let Some(v) = line.trim().strip_prefix("filename ") {
                            let f = v.trim().trim_matches('"').to_string();
                            if !f.is_empty() && !out.contains(&f) {
                                out.push(f);
                            }
                        }
                    }
                }
                walk_blocks(&n.blocks, out);
            }
            Inline::Tabular { table } => {
                for row in &table.rows {
                    for cell in row {
                        walk_blocks(&cell.blocks, out);
                    }
                }
            }
            Inline::Command(c) if matches!(c.kind.as_str(), "bibtex" | "include" | "input") => {
                if let Some(files) = c.unquoted("bibfiles") {
                    for f in files.split(',') {
                        let f = f.trim();
                        if !f.is_empty() {
                            let with_ext = if f.ends_with(".bib") {
                                f.to_string()
                            } else {
                                format!("{f}.bib")
                            };
                            if !out.contains(&with_ext) {
                                out.push(with_ext);
                            }
                        }
                    }
                }
                if let Some(f) = c.unquoted("filename")
                    && !f.is_empty()
                    && !out.contains(&f)
                {
                    out.push(f);
                }
            }
            _ => {}
        }
    }
    walk_blocks(&doc.blocks, out);
}
