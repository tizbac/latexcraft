//! LaTeXCraft core: a LyX-compatible document model, `.lyx` reader/writer, LaTeX export and
//! import, system-LaTeX compilation and project zip export.

pub mod compile;
pub mod export;
pub mod latex;
pub mod lyx;
pub mod model;
pub mod texmacros;

pub use compile::{
    CompileError, CompileOptions, CompileResult, Engine, compile_document, compile_dvi, export_zip,
    export_zip_with_assets, referenced_files,
};
pub use export::{export_docbook, export_html, export_text};
pub use latex::{export as export_latex, import_tex};
pub use lyx::{LyxError, parse as parse_lyx, write as write_lyx};
pub use model::*;

/// Read a file and parse it by extension (`.lyx` or `.tex`).
pub fn load_file(path: &std::path::Path) -> Result<Document, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("tex") => latex::import_tex(&bytes),
        _ => {
            let text = String::from_utf8_lossy(&bytes);
            lyx::parse(&text).map_err(|e| e.to_string())
        }
    }
}

/// Save a document: `.lyx` writes the LyX format, `.tex` exports LaTeX.
pub fn save_file(doc: &Document, path: &std::path::Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let content = match ext.as_deref() {
        Some("tex") => latex::export(doc),
        _ => lyx::write(doc),
    };
    std::fs::write(path, content).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
