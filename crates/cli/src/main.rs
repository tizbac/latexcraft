//! LaTeXCraft command-line interface.

use clap::{Parser, Subcommand, ValueEnum};
use latexcraft_core::{CompileOptions, Document, Engine};
use std::io::Write;
use std::path::PathBuf;

macro_rules! outln {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($arg)*); }};
}

#[derive(Parser)]
#[command(
    name = "latexcraft-cli",
    version,
    about = "Convert, inspect and compile LaTeXCraft documents with the system LaTeX"
)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Export a .lyx file as a standalone .tex file
    Export {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Write the LaTeX source to stdout instead of a file
        #[arg(long)]
        stdout: bool,
    },
    /// Import a .tex file and write a .lyx document
    Import {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Convert between .lyx and .tex by file extension
    Convert { input: PathBuf, output: PathBuf },
    /// Compile a .lyx or .tex document to PDF using the system LaTeX
    Compile {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "auto")]
        engine: EngineArg,
        /// Keep the generated .tex next to the PDF
        #[arg(long)]
        keep_tex: bool,
        #[arg(long)]
        tex_out: Option<PathBuf>,
    },
    /// Export a zip bundle containing .tex, .lyx and referenced assets
    ExportZip {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        name: Option<String>,
    },
    /// Print a summary of a .lyx or .tex document
    Inspect { input: PathBuf },
    /// Create a new LaTeXCraft document
    New {
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        author: Option<String>,
    },
    /// List supported commands and LaTeXCraft shortcuts
    Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum EngineArg {
    Auto,
    Pdflatex,
    Xelatex,
    Lualatex,
}

impl From<EngineArg> for Engine {
    fn from(value: EngineArg) -> Self {
        match value {
            EngineArg::Auto => Engine::Auto,
            EngineArg::Pdflatex => Engine::PdfLatex,
            EngineArg::Xelatex => Engine::XeLatex,
            EngineArg::Lualatex => Engine::LuaLatex,
        }
    }
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("latexcraft-cli: {msg}");
    std::process::exit(1);
}

fn main() {
    let args = Args::parse();
    match args.command {
        Command::Export {
            input,
            output,
            stdout,
        } => {
            let doc = latexcraft_core::load_file(&input).unwrap_or_else(|e| fail(e));
            let tex = latexcraft_core::export_latex(&doc);
            if stdout {
                print!("{tex}");
            } else {
                let out = output.unwrap_or_else(|| input.with_extension("tex"));
                if let Err(e) = std::fs::write(&out, tex) {
                    fail(format!("cannot write {}: {e}", out.display()));
                }
                outln!("{}", out.display());
            }
        }
        Command::Import { input, output } => {
            let bytes = std::fs::read(&input)
                .unwrap_or_else(|e| fail(format!("cannot read {}: {e}", input.display())));
            let doc = latexcraft_core::import_tex(&bytes).unwrap_or_else(|e| fail(e));
            let out = output.unwrap_or_else(|| input.with_extension("lyx"));
            if let Err(e) = std::fs::write(&out, latexcraft_core::write_lyx(&doc)) {
                fail(format!("cannot write {}: {e}", out.display()));
            }
            outln!("{}", out.display());
        }
        Command::Convert { input, output } => {
            let doc = latexcraft_core::load_file(&input).unwrap_or_else(|e| fail(e));
            let out_ext = output
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("lyx")
                .to_ascii_lowercase();
            let content = if out_ext == "tex" {
                latexcraft_core::export_latex(&doc)
            } else {
                latexcraft_core::write_lyx(&doc)
            };
            if let Err(e) = std::fs::write(&output, content) {
                fail(format!("cannot write {}: {e}", output.display()));
            }
            outln!("{}", output.display());
        }
        Command::Compile {
            input,
            output,
            engine,
            keep_tex,
            tex_out,
        } => {
            let doc = latexcraft_core::load_file(&input).unwrap_or_else(|e| fail(e));
            let options = CompileOptions {
                engine: engine.into(),
                source_dir: input.parent().map(|p| p.to_path_buf()),
                passes: None,
            };
            let result = match latexcraft_core::compile_document(&doc, &options) {
                Ok(r) => r,
                Err(e) => fail(e),
            };
            let keep_path = if keep_tex {
                Some(
                    output
                        .clone()
                        .unwrap_or_else(|| input.with_extension("pdf"))
                        .with_extension("tex"),
                )
            } else {
                None
            };
            if let Some(tex_path) = tex_out.as_ref().or(keep_path.as_ref()) {
                if let Err(e) = std::fs::write(tex_path, &result.tex) {
                    fail(format!("cannot write {}: {e}", tex_path.display()));
                }
            }
            if !result.success {
                eprintln!("{}", result.log);
                fail("LaTeX compilation failed");
            }
            let pdf = result.pdf.unwrap_or_default();
            let out = output.unwrap_or_else(|| input.with_extension("pdf"));
            if let Err(e) = std::fs::write(&out, pdf) {
                fail(format!("cannot write {}: {e}", out.display()));
            }
            outln!("{}", out.display());
        }
        Command::ExportZip {
            input,
            output,
            name,
        } => {
            let doc = latexcraft_core::load_file(&input).unwrap_or_else(|e| fail(e));
            let out = output.unwrap_or_else(|| input.with_extension("zip"));
            let name = name.unwrap_or_else(|| {
                input
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("document")
                    .to_string()
            });
            let bytes = latexcraft_core::export_zip(&doc, &name, input.parent())
                .unwrap_or_else(|e| fail(e));
            if let Err(e) = std::fs::write(&out, bytes) {
                fail(format!("cannot write {}: {e}", out.display()));
            }
            outln!("{}", out.display());
        }
        Command::Inspect { input } => {
            let doc = latexcraft_core::load_file(&input).unwrap_or_else(|e| fail(e));
            let blocks = count_blocks(&doc.blocks);
            outln!("file: {}", input.display());
            outln!("lyx_format: {}", doc.lyx_format);
            outln!("class: {}", doc.header.textclass());
            outln!("language: {}", doc.header.language());
            outln!("blocks: {blocks}");
            outln!("words: {}", doc.word_count());
            outln!("characters: {}", doc.char_count());
            let outline = doc.outline();
            if !outline.is_empty() {
                outln!("outline:");
                for entry in outline {
                    outln!(
                        "{}{}",
                        "  ".repeat(entry.depth.saturating_sub(1)),
                        entry.title
                    );
                }
            }
        }
        Command::New {
            output,
            title,
            author,
        } => {
            let mut doc = Document::new();
            if let Some(title) = title {
                let mut b = latexcraft_core::Block::new("Title");
                b.set_plain_text(&title);
                doc.blocks.insert(0, b);
            }
            if let Some(author) = author {
                let mut b = latexcraft_core::Block::new("Author");
                b.set_plain_text(&author);
                let pos = usize::from(doc.blocks.first().is_some_and(|b| b.layout == "Title"));
                doc.blocks.insert(pos, b);
            }
            let out = output.unwrap_or_else(|| PathBuf::from("untitled.lyx"));
            if let Err(e) = std::fs::write(&out, latexcraft_core::write_lyx(&doc)) {
                fail(format!("cannot write {}: {e}", out.display()));
            }
            outln!("{}", out.display());
        }
        Command::Commands => {
            print_commands();
        }
    }
}

fn count_blocks(blocks: &[latexcraft_core::Block]) -> usize {
    blocks.iter().map(|b| 1 + count_blocks(&b.deeper)).sum()
}

fn print_commands() {
    let items = [
        ("Ctrl+N", "buffer-new", "New document"),
        ("Ctrl+O", "file-open", "Open document"),
        ("Ctrl+S", "buffer-write", "Save document"),
        ("Ctrl+Shift+S", "buffer-write-as", "Save As"),
        ("Ctrl+R", "buffer-view", "Compile and view PDF"),
        ("Ctrl+Shift+R", "buffer-update", "Update/compile PDF"),
        ("Ctrl+Q", "lyx-quit", "Quit"),
        ("Ctrl+E", "font-emph", "Toggle emphasis"),
        ("Ctrl+Alt+B", "font-bold", "Toggle bold"),
        ("Ctrl+U", "font-underline", "Toggle underline"),
        ("Ctrl+Shift+P", "font-typewriter", "Toggle typewriter"),
        ("Ctrl+Shift+O", "font-strikeout", "Toggle strikeout"),
        ("Ctrl+M", "math-mode", "Insert inline formula"),
        ("Ctrl+Shift+M", "math-display", "Insert display formula"),
        ("Ctrl+F", "dialog-show findreplace", "Find and replace"),
        ("Ctrl+L", "ert-insert", "Insert TeX code"),
        ("Ctrl+I", "inset-toggle", "Toggle inset"),
        ("Ctrl+Z", "undo", "Undo"),
        ("Ctrl+Y / Ctrl+Shift+Z", "redo", "Redo"),
        ("F2", "buffer-write force", "Save document"),
        ("Alt+Shift+Right", "depth-increment", "Increase list depth"),
        ("Alt+Shift+Left", "depth-decrement", "Decrease list depth"),
        ("Alt+Up/Down", "paragraph-move-up/down", "Move paragraph"),
        (
            "Ctrl+PageDown/PageUp",
            "buffer-next/previous",
            "Next/previous document tab",
        ),
        ("Ctrl+equal/minus/0", "buffer-zoom-in/out/zoom", "Zoom"),
    ];
    for (shortcut, command, label) in items {
        outln!("{shortcut:<22} {command:<28} {label}");
    }
}
