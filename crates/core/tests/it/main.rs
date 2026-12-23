use latexcraft_core::*;

fn sample() -> Document {
    let mut doc = Document::new();
    doc.blocks.clear();
    let mut title = Block::new("Title");
    title.set_plain_text("Sample Document");
    doc.blocks.push(title);
    let mut author = Block::new("Author");
    author.set_plain_text("LaTeXCraft");
    doc.blocks.push(author);
    let mut s = Block::new("Section");
    s.set_plain_text("Introduction");
    doc.blocks.push(s);
    let mut p = Block::new("Standard");
    p.runs.push(Inline::Text {
        text: "Hello ".into(),
        fmt: CharFmt::default(),
    });
    let mut bold = CharFmt::default();
    bold.series = "bold".into();
    p.runs.push(Inline::Text {
        text: "world".into(),
        fmt: bold,
    });
    p.runs.push(Inline::Text {
        text: " with formula ".into(),
        fmt: CharFmt::default(),
    });
    p.runs.push(Inline::Formula {
        source: "$x^2 + y^2 = z^2$".into(),
    });
    p.runs.push(Inline::Text {
        text: " and a footnote".into(),
        fmt: CharFmt::default(),
    });
    let mut note = Block::new("Plain Layout");
    note.set_plain_text("Footnote text");
    p.runs.push(Inline::Nested(NestedInset {
        kind: "Foot".into(),
        opts: vec!["status collapsed".into()],
        blocks: vec![note],
        raw_body: Vec::new(),
    }));
    p.runs.push(Inline::Command(CommandInset {
        kind: "href".into(),
        props: vec![
            ("LatexCommand".into(), "href".into()),
            ("name".into(), "\"example\"".into()),
            ("target".into(), "\"https://example.org\"".into()),
            ("literal".into(), "\"false\"".into()),
        ],
    }));
    doc.blocks.push(p);
    let mut item = Block::new("Itemize");
    item.set_plain_text("First item");
    let mut deeper = Block::new("Standard");
    deeper.set_plain_text("Nested note");
    item.deeper.push(deeper);
    doc.blocks.push(item);
    let mut item2 = Block::new("Itemize");
    item2.set_plain_text("Second item");
    doc.blocks.push(item2);
    let mut table_block = Block::new("Standard");
    let mut table = Table::new(2, 2);
    table.set_cell_text(0, 0, "A");
    table.set_cell_text(0, 1, "B");
    table.set_cell_text(1, 0, "1");
    table.set_cell_text(1, 1, "2");
    table_block.runs.push(Inline::Tabular { table });
    doc.blocks.push(table_block);
    doc
}

#[test]
fn lyx_round_trip_preserves_constructs() {
    let doc = sample();
    let text = write_lyx(&doc);
    assert!(text.contains("\\begin_layout Title"));
    assert!(text.contains("\\begin_inset Formula $x^2 + y^2 = z^2$"));
    assert!(text.contains("\\begin_inset Tabular"));
    let back = parse_lyx(&text).expect("parse written lyx");
    assert_eq!(back.blocks.len(), doc.blocks.len());
    assert_eq!(back.plain_text(), doc.plain_text());
    assert_eq!(back.outline().len(), 1);
    assert_eq!(back.outline()[0].title, "Introduction");
}

#[test]
fn latex_export_contains_expected_commands() {
    let tex = export_latex(&sample());
    assert!(tex.contains("\\title{Sample Document}"));
    assert!(tex.contains("\\author{LaTeXCraft}"));
    assert!(tex.contains("\\section{Introduction}"));
    assert!(tex.contains("\\textbf{world}"));
    assert!(tex.contains("$x^2 + y^2 = z^2$"));
    assert!(tex.contains("\\footnote{Footnote text}"));
    assert!(tex.contains("\\href{https://example.org}{example}"));
    assert!(tex.contains("\\begin{itemize}"));
    assert!(tex.contains("\\begin{tabular}"));
    assert!(tex.contains("\\end{document}"));
}

#[test]
fn tex_import_maps_headings_and_lists() {
    let tex = br"\documentclass{article}
\begin{document}
\section{Imported}
Some \emph{text}.
\begin{itemize}
\item One
\item Two
\end{itemize}
\end{document}
";
    let doc = import_tex(tex).expect("import");
    let text = doc.plain_text();
    assert!(text.contains("Imported"));
    assert!(text.contains("Some text."));
    assert!(doc.blocks.iter().any(|b| b.layout == "Itemize"));
}

#[test]
fn zip_export_contains_tex_and_lyx() {
    let bytes = export_zip(&sample(), "sample", None).expect("zip");
    assert!(bytes.starts_with(b"PK"));
    let cursor = std::io::Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(cursor).expect("archive");
    let names: Vec<String> = (0..zip.len())
        .filter_map(|i| {
            zip.by_index(i)
                .ok()
                .and_then(|f| f.name().ok().map(|n| n.to_string()))
        })
        .collect();
    assert!(names.iter().any(|n| n == "sample.tex"));
    assert!(names.iter().any(|n| n == "sample.lyx"));
}

#[test]
fn system_latex_compiles_simple_document() {
    let mut doc = Document::new();
    doc.blocks[0].set_plain_text("Hello from LaTeXCraft");
    if std::process::Command::new("pdflatex")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let result = compile_document(&doc, &CompileOptions::default()).expect("run pdflatex");
    assert!(result.success, "log:\n{}", result.log);
    let pdf = result.pdf.expect("pdf bytes");
    assert!(pdf.starts_with(b"%PDF"));
}
