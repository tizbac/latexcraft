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

#[test]
fn graphics_options_match_lyx_latex_export() {
    let mut g = GraphicsInset::new("plot.png");
    g.set_option("scale", Some("50"));
    g.set_option("width", Some("50col%"));
    g.set_option("height", Some("2cm"));
    g.set_flag("keepAspectRatio", true);
    g.set_option("rotateAngle", Some("30"));
    g.set_option("rotateOrigin", Some("center"));
    g.set_flag("clip", true);
    g.set_option("BoundingBox", Some("0bp 0bp 100bp 50bp"));
    g.set_flag("draft", true);
    g.set_option("special", Some("height=2.5in"));
    g.normalize();
    // LyX 2.4.3: lyx -e latex on the same inset produces this option list.
    assert_eq!(
        g.latex_options(),
        "bb=0bp 0bp 100bp 50bp,draft,clip,width=0.5\\columnwidth,keepaspectratio,angle=30,origin=c,height=2cm,height=2.5in"
    );
    let mut scale_only = GraphicsInset::new("plot.png");
    scale_only.set_scale_percent(70.0);
    assert_eq!(scale_only.latex_options(), "scale=0.7");
    scale_only.set_option("width", Some("4cm"));
    assert_eq!(scale_only.latex_options(), "width=4cm");
    scale_only.remove_option("width");
    scale_only.set_scale_percent(100.0);
    assert_eq!(scale_only.latex_options(), "");
    // Updating an existing option must keep exactly one line.
    scale_only.set_filename("other.png");
    scale_only.set_filename("final.png");
    assert_eq!(scale_only.filename().as_deref(), Some("final.png"));
    assert_eq!(
        scale_only
            .options
            .iter()
            .filter(|l| l.trim_start().starts_with("filename"))
            .count(),
        1
    );
}

#[test]
fn table_cell_math_round_trips_through_lyx_and_latex() {
    let mut doc = Document::new();
    doc.blocks.clear();
    let mut b = Block::new("Standard");
    let mut table = Table::new(1, 2);
    let mut cell = Block::new("Plain Layout");
    cell.runs.push(Inline::Text {
        text: "Value ".into(),
        fmt: CharFmt::default(),
    });
    cell.runs.push(Inline::Formula {
        source: "$x^2+2=\\frac{6}{3}$".into(),
    });
    table.rows[0][0].blocks = vec![cell];
    table.set_cell_text(0, 1, "Result");
    b.runs.push(Inline::Tabular { table });
    doc.blocks.push(b);
    let lyx = write_lyx(&doc);
    assert!(lyx.contains("\\begin_inset Formula $x^2+2=\\frac{6}{3}$"));
    let back = parse_lyx(&lyx).expect("parse");
    let parsed = back
        .blocks
        .iter()
        .find_map(|b| {
            b.runs.iter().find_map(|r| match r {
                Inline::Tabular { table } => Some(table.clone()),
                _ => None,
            })
        })
        .expect("table");
    assert!(parsed.rows[0][0].blocks.iter().any(|b| {
        b.runs
            .iter()
            .any(|r| matches!(r, Inline::Formula { source } if source.contains("\\frac{6}{3}")))
    }));
    let tex = export_latex(&back);
    assert!(tex.contains("Value $x^2+2=\\frac{6}{3}$ & Result"));
}

#[test]
fn graphics_inset_round_trips_with_unknown_options() {
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Graphics(GraphicsInset {
        options: vec![
            "filename images/plot.png".into(),
            "width 45col%".into(),
            "keepAspectRatio".into(),
            "rotateAngle 15".into(),
            "rotateOrigin leftBottom".into(),
            "groupId \"my group\"".into(),
            "customFutureOption 42".into(),
        ],
    }));
    let lyx = write_lyx(&doc);
    let back = parse_lyx(&lyx).expect("parse");
    let g = back.blocks[0]
        .runs
        .iter()
        .find_map(|r| match r {
            Inline::Graphics(g) => Some(g.clone()),
            _ => None,
        })
        .expect("graphics");
    assert_eq!(g.filename().as_deref(), Some("images/plot.png"));
    assert_eq!(g.width().as_deref(), Some("45col%"));
    assert_eq!(g.rotate_angle(), 15.0);
    assert_eq!(g.rotate_origin(), "leftBottom");
    assert_eq!(g.group_id().as_deref(), Some("my group"));
    assert_eq!(g.option("customFutureOption").as_deref(), Some("42"));
    let tex = export_latex(&back);
    assert!(tex.contains("\\includegraphics[width=0.45\\columnwidth,keepaspectratio,angle=15,origin=bl]{images/plot.png}"));
}

#[test]
fn table_row_column_operations_keep_tags_in_sync() {
    let mut table = Table::new(2, 2);
    table.set_column_alignment(0, "left");
    table.insert_row(1);
    table.insert_col(1);
    assert_eq!(table.rows(), 3);
    assert_eq!(table.cols(), 3);
    assert!(table.columns[0].contains("alignment=\"left\""));
    assert!(table.rows[0][0].open_tag.contains("alignment=\"left\""));
    assert!(table.remove_row(0));
    assert!(table.remove_col(0));
    assert_eq!(table.rows(), 2);
    assert_eq!(table.cols(), 2);
    assert!(table.remove_col(0));
    assert_eq!(table.cols(), 1);
    assert!(!table.remove_col(0));
    let mut one = Table::new(1, 1);
    assert!(!one.remove_row(0));
    assert!(!one.remove_col(0));
    // Round-trip through .lyx after edits.
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Tabular { table });
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    let g = back.blocks[0]
        .runs
        .iter()
        .find_map(|r| match r {
            Inline::Tabular { table } => Some(table),
            _ => None,
        })
        .expect("table");
    assert_eq!((g.rows(), g.cols()), (2, 1));
}

#[test]
fn geometry_spacing_and_float_export_match_lyx_conventions() {
    let mut doc = Document::new();
    doc.header.set("use_geometry", "true");
    doc.header.set("leftmargin", "2.5cm");
    doc.header.set("topmargin", "2cm");
    doc.header.set("rightmargin", "3cm");
    doc.header.set("bottommargin", "2.5cm");
    doc.header.set("papersize", "a4");
    doc.header.set("paperorientation", "landscape");
    doc.header.set("spacing", "onehalf");
    doc.blocks.clear();
    let mut p = Block::new("Standard");
    p.runs.push(Inline::Text {
        text: "Hello".into(),
        fmt: CharFmt::default(),
    });
    doc.blocks.push(p);
    let tex = export_latex(&doc);
    assert!(tex.contains("\\usepackage[landscape,a4paper]{geometry}"));
    assert!(tex.contains("\\geometry{tmargin=2cm,bmargin=2.5cm,lmargin=2.5cm,rmargin=3cm}"));
    assert!(tex.contains("\\usepackage{setspace}"));
    assert!(tex.contains("\\onehalfspacing"));
    assert!(!tex.contains("\\documentclass[landscape"));
    // Float with LyX's default placement "document" must not emit [document].
    let mut doc2 = Document::new();
    doc2.blocks.clear();
    let mut cap = Block::new("Plain Layout");
    cap.set_plain_text("My caption");
    let caption = NestedInset {
        kind: "Caption Standard".into(),
        opts: vec![],
        blocks: vec![cap],
        raw_body: vec![],
    };
    let mut float_blocks = vec![Block::new("Plain Layout")];
    let mut cap_wrap = Block::new("Plain Layout");
    cap_wrap.runs.push(Inline::Nested(caption));
    float_blocks.push(cap_wrap);
    let mut b = Block::new("Standard");
    b.runs.push(Inline::Nested(NestedInset {
        kind: "Float figure".into(),
        opts: vec!["placement document".into(), "wide false".into()],
        blocks: float_blocks,
        raw_body: vec![],
    }));
    doc2.blocks.push(b);
    let tex2 = export_latex(&doc2);
    assert!(tex2.contains("\\begin{figure}"));
    assert!(!tex2.contains("\\begin{figure}[document]"));
    assert!(tex2.contains("\\caption{My caption}"));
}

#[test]
fn citation_command_spaces_and_nomenclature_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "citation".into(),
        props: vec![
            ("LatexCommand".into(), "citep".into()),
            ("key".into(), "\"knuth1984,lamport1994\"".into()),
            ("after".into(), "\"p. 42\"".into()),
        ],
    }));
    doc.blocks[0].runs.push(Inline::Space {
        kind: "\\quad{}".into(),
        length: None,
        fmt: CharFmt::default(),
    });
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "nomenclature".into(),
        props: vec![
            ("LatexCommand".into(), "nomenclature".into()),
            ("symbol".into(), "\"$\\\\alpha$\"".into()),
            ("description".into(), "\"angle\"".into()),
        ],
    }));
    let tex = export_latex(&doc);
    assert!(
        tex.contains("\\citep[p. 42]{knuth1984,lamport1994}"),
        "{tex}"
    );
    assert!(tex.contains("\\quad{}"));
    assert!(tex.contains("\\nomenclature{$\\alpha$}{angle}"));
}

#[test]
fn newpage_space_vspace_phantom_line_and_box_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    for kind in [
        "newpage",
        "pagebreak",
        "nopagebreak",
        "clearpage",
        "cleardoublepage",
    ] {
        doc.blocks[0]
            .runs
            .push(Inline::Newline { kind: kind.into() });
    }
    for (kind, length) in [
        ("\\textvisiblespace{}", None),
        ("\\thinspace{}", None),
        ("\\quad{}", None),
        ("\\enspace{}", None),
        ("\\negthickspace{}", None),
        ("\\hspace*{\\fill}", None),
        ("\\dotfill{}", None),
        ("\\hspace{}", Some("1.5em")),
        ("\\hspace*{}", Some("2pt")),
    ] {
        doc.blocks[0].runs.push(Inline::Space {
            kind: kind.into(),
            length: length.map(str::to_string),
            fmt: CharFmt::default(),
        });
    }
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Phantom HPhantom".into(),
        opts: vec!["status open".into()],
        blocks: vec![{
            let mut b = Block::new("Plain Layout");
            b.set_plain_text("x");
            b
        }],
        raw_body: vec![],
    }));
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Phantom VPhantom".into(),
        opts: vec!["status open".into()],
        blocks: vec![{
            let mut b = Block::new("Plain Layout");
            b.set_plain_text("y");
            b
        }],
        raw_body: vec![],
    }));
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "VSpace bigskip keep".into(),
        opts: vec![],
        blocks: vec![],
        raw_body: vec![],
    }));
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "VSpace 1.5cm".into(),
        opts: vec![],
        blocks: vec![],
        raw_body: vec![],
    }));
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "line".into(),
        props: vec![
            ("LatexCommand".into(), "rule".into()),
            ("offset".into(), "\"0.5ex\"".into()),
            ("width".into(), "\"100line%\"".into()),
            ("height".into(), "\"1pt\"".into()),
        ],
    }));
    for variant in [
        "Boxed",
        "Framed",
        "ovalbox",
        "Ovalbox",
        "Shadowbox",
        "Shaded",
        "Doublebox",
    ] {
        let mut b = Block::new("Plain Layout");
        b.set_plain_text("boxed");
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: format!("Box {variant}"),
            opts: vec!["status collapsed".into()],
            blocks: vec![b],
            raw_body: vec![],
        }));
    }
    // .lyx round-trip must preserve Newpage as a Newpage inset.
    let lyx = write_lyx(&doc);
    assert!(lyx.contains("\\begin_inset Newpage newpage"));
    assert!(lyx.contains("\\begin_inset Newpage cleardoublepage"));
    let back = parse_lyx(&lyx).expect("parse");
    assert!(
        back.blocks[0]
            .runs
            .iter()
            .any(|r| matches!(r, Inline::Newline { kind } if kind == "pagebreak"))
    );
    let tex = export_latex(&doc);
    for expected in [
        "\\newpage{}",
        "\\pagebreak{}",
        "\\nopagebreak{}",
        "\\clearpage{}",
        "\\cleardoublepage{}",
        "\\textvisiblespace{}",
        "\\,",
        "\\quad{}",
        "\\enspace{}",
        "\\negthickspace{}",
        "\\hspace*{\\fill}",
        "\\dotfill{}",
        "\\hspace{1.5em}",
        "\\hspace*{2pt}",
        "\\hphantom{x}",
        "\\vphantom{y}",
        "\\vspace*{\\bigskipamount}",
        "\\vspace{1.5cm}",
        "\\rule[0.5ex]{\\linewidth}{1pt}",
        "\\fbox{boxed}",
        "\\begin{framed}\nboxed\n\\end{framed}",
        "\\ovalbox{boxed}",
        "\\Ovalbox{boxed}",
        "\\shadowbox{boxed}",
        "\\begin{shaded}\nboxed\n\\end{shaded}",
        "\\doublebox{boxed}",
        "\\usepackage{fancybox}",
        "\\usepackage{framed}",
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
}

#[test]
fn reference_citation_include_and_note_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "ref".into(),
        props: vec![
            ("LatexCommand".into(), "formatted".into()),
            ("reference".into(), "\"fig:star\"".into()),
            ("nolink".into(), "\"false\"".into()),
        ],
    }));
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "ref".into(),
        props: vec![
            ("LatexCommand".into(), "labelonly".into()),
            ("reference".into(), "\"fig:star\"".into()),
            ("noprefix".into(), "\"true\"".into()),
        ],
    }));
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "ref".into(),
        props: vec![
            ("LatexCommand".into(), "ref".into()),
            ("reference".into(), "\"sec:intro\"".into()),
            ("nolink".into(), "\"true\"".into()),
            ("plural".into(), "\"true\"".into()),
            ("caps".into(), "\"true\"".into()),
        ],
    }));
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "citation".into(),
        props: vec![
            ("LatexCommand".into(), "Citet*".into()),
            ("key".into(), "\"knuth,lamport\"".into()),
            ("before".into(), "\"see\"".into()),
            ("after".into(), "\"p. 3\"".into()),
            ("literal".into(), "\"true\"".into()),
        ],
    }));
    for (cmd, file, params) in [
        ("verbatiminput", "code.txt", None),
        (
            "lstinputlisting",
            "main.rs",
            Some("language=Rust, caption={Main}"),
        ),
    ] {
        let mut props = vec![
            ("LatexCommand".into(), cmd.into()),
            ("filename".into(), format!("\"{file}\"")),
            ("literal".into(), "\"true\"".into()),
        ];
        if let Some(p) = params {
            props.push(("lstparams".into(), format!("\"{p}\"")));
        }
        doc.blocks[0].runs.push(Inline::Command(CommandInset {
            kind: "include".into(),
            props,
        }));
    }
    for variant in ["Comment", "Greyedout"] {
        let mut b = Block::new("Plain Layout");
        b.set_plain_text("note text");
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: format!("Note {variant}"),
            opts: vec!["status collapsed".into()],
            blocks: vec![b],
            raw_body: vec![],
        }));
    }
    let tex = export_latex(&doc);
    for expected in [
        "\\prettyref{fig:star}",
        "star",
        "\\ref*{sec:intro}",
        "\\Citet*[see][p. 3]{knuth,lamport}",
        "\\verbatiminput{code.txt}",
        "\\lstinputlisting[language=Rust, caption={Main}]{main.rs}",
        "\\begin{comment}\nnote text\n\\end{comment}",
        "\\textcolor{gray}{note text}",
        "\\usepackage{prettyref}",
        "\\usepackage{listings}",
        "\\usepackage{comment}",
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
    // Round-trip citation/ref props through .lyx.
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    assert!(back.blocks[0].runs.iter().any(|r| matches!(
        r,
        Inline::Command(c)
            if c.kind == "citation"
                && c.unquoted("LatexCommand").as_deref() == Some("Citet*")
                && c.unquoted("before").as_deref() == Some("see")
    )));
}

#[test]
fn table_copy_move_and_column_alignment() {
    let mut table = Table::new(2, 2);
    table.set_cell_text(0, 0, "A");
    table.set_cell_text(0, 1, "B");
    table.set_cell_text(1, 0, "C");
    table.set_cell_text(1, 1, "D");
    assert!(table.copy_row(0));
    assert_eq!(table.rows(), 3);
    assert_eq!(table.cell_text(1, 0), "A");
    assert_eq!(table.cell_text(1, 1), "B");
    assert!(table.copy_col(1));
    assert_eq!(table.cols(), 3);
    assert_eq!(table.cell_text(0, 2), "B");
    assert!(table.move_row_up(2));
    assert_eq!(table.cell_text(1, 0), "C");
    assert!(table.move_row_down(1));
    assert_eq!(table.cell_text(2, 0), "C");
    assert!(table.move_col_left(2));
    assert_eq!(table.cols(), 3);
    assert!(table.move_col_right(0));
    table.set_column_alignment(0, "decimal");
    assert!(table.columns[0].contains("alignment=\"decimal\""));
    assert!(table.rows[0][0].open_tag.contains("alignment=\"decimal\""));
    table.set_column_alignment(1, "justify");
    assert!(table.columns[1].contains("alignment=\"block\""));
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Tabular { table });
    let tex = export_latex(&doc);
    assert!(tex.contains("r@{.}l"), "{tex}");
}

#[test]
fn paragraph_settings_and_language_exports() {
    let mut doc = Document::new();
    doc.blocks.clear();
    let mut p = Block::new("Standard");
    let mut fmt = CharFmt::default();
    fmt.lang = "italian".into();
    p.runs.push(Inline::Text {
        text: "Ciao".into(),
        fmt,
    });
    p.props.push("\\noindent".into());
    p.props.push("\\paragraph_spacing onehalf".into());
    p.props.push("\\labelwidthstring \"2cm\"".into());
    doc.blocks.push(p);
    let tex = export_latex(&doc);
    assert!(
        tex.contains("\\noindent \\foreignlanguage{italian}{Ciao}"),
        "{tex}"
    );
    assert!(tex.contains("\\setstretch{1.25}"), "{tex}");
    assert!(tex.contains("\\usepackage{setspace}"), "{tex}");
    // .lyx round-trip of paragraph directives.
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    assert!(
        back.blocks[0]
            .props
            .iter()
            .any(|p| p.contains("paragraph_spacing onehalf"))
    );
    assert!(
        back.blocks[0]
            .props
            .iter()
            .any(|p| p.trim() == "\\noindent")
    );
    assert_eq!(back.blocks[0].labelwidth.as_deref(), Some("2cm"));
}

#[test]
fn extended_document_settings_export() {
    let mut doc = Document::new();
    doc.header.set("font_default_family", "sans");
    doc.header.set("use_microtype", "true");
    doc.header.set("paragraph_separation", "skip");
    doc.header.set("defskip", "medskip");
    doc.header.set("use_geometry", "true");
    doc.header.set("paperwidth", "21cm");
    doc.header.set("paperheight", "29.7cm");
    doc.header.set("papersides", "2");
    doc.header.set("paperpagestyle", "fancy");
    doc.header.set("suppress_date", "true");
    doc.header.set("justification", "false");
    doc.header.set("secnumdepth", "2");
    doc.header.set("tocdepth", "1");
    doc.header.set("cite_engine", "natbib");
    doc.header.set("cite_engine_type", "numerical");
    doc.header.set("biblio_options", "round");
    doc.header.set("use_bibtopic", "true");
    doc.header.set("is_math_indent", "1");
    doc.header.set("math_indentation", "2em");
    doc.header.set("math_numbering_side", "left");
    doc.header.set("output_sync", "1");
    doc.blocks.clear();
    let mut date = Block::new("Date");
    date.set_plain_text("2026-01-01");
    doc.blocks.push(date);
    let mut p = Block::new("Standard");
    p.set_plain_text("Hello");
    doc.blocks.push(p);
    let tex = export_latex(&doc);
    for expected in [
        "twoside",
        "leqno",
        "\\synctex=1",
        "\\usepackage{microtype}",
        "\\renewcommand{\\familydefault}{\\sfdefault}",
        "paperwidth=21cm",
        "paperheight=29.7cm",
        "\\usepackage[round,numbers]{natbib}",
        "\\usepackage{bibtopic}",
        "\\setlength{\\parindent}{0pt}",
        "\\setlength{\\parskip}{\\medskipamount}",
        "\\setlength{\\mathindent}{2em}",
        "\\pagestyle{fancy}",
        "\\setcounter{secnumdepth}{2}",
        "\\setcounter{tocdepth}{1}",
        "\\raggedright",
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
    assert!(!tex.contains("2026-01-01"));
}

#[test]
fn info_counter_branch_and_wrap_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    // Info: buffer class and fixed date
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Info".into(),
        opts: vec![],
        blocks: vec![],
        raw_body: vec!["type  \"buffer\"".into(), "arg   \"class\"".into()],
    }));
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Info".into(),
        opts: vec![],
        blocks: vec![],
        raw_body: vec!["type  \"fixdate\"".into(), "arg   \"2024-05-06\"".into()],
    }));
    // Counter
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "counter".into(),
        props: vec![
            ("LatexCommand".into(), "set".into()),
            ("counter".into(), "\"section\"".into()),
            ("value".into(), "\"3\"".into()),
            ("lyxonly".into(), "\"false\"".into()),
        ],
    }));
    // Branch selected and inverted
    doc.header.ensure_branch("Answer", true);
    doc.header.ensure_branch("OutDated", false);
    for (name, inv) in [("Answer", false), ("OutDated", false), ("OutDated", true)] {
        let mut b = Block::new("Plain Layout");
        b.set_plain_text(&format!("{name}-{inv}"));
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: format!("Branch {name}"),
            opts: vec![
                format!("inverted {}", if inv { 1 } else { 0 }),
                "status open".into(),
            ],
            blocks: vec![b],
            raw_body: vec![],
        }));
    }
    // Wrap figure
    let mut wb = Block::new("Plain Layout");
    wb.set_plain_text("wrapped content");
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Wrap figure".into(),
        opts: vec![
            "lines 0".into(),
            "placement l".into(),
            "overhang 0cm".into(),
            "width \"40col%\"".into(),
            "status open".into(),
        ],
        blocks: vec![wb],
        raw_body: vec![],
    }));
    let tex = export_latex(&doc);
    assert!(tex.contains("article"), "{tex}");
    assert!(tex.contains("2024-05-06"), "{tex}");
    assert!(tex.contains("\\setcounter{section}{3}"), "{tex}");
    assert!(tex.contains("Answer-false"), "{tex}");
    assert!(!tex.contains("OutDated-false"), "{tex}");
    assert!(tex.contains("OutDated-true"), "{tex}");
    assert!(
        tex.contains("\\begin{wrapfigure}{l}{0.4\\columnwidth}%"),
        "{tex}"
    );
    assert!(tex.contains("wrapped content"), "{tex}");
    assert!(tex.contains("\\usepackage{wrapfig}"), "{tex}");
    // .lyx round-trip of Info raw body and Branch header
    let lyx = write_lyx(&doc);
    assert!(lyx.contains("\\begin_inset Info"));
    assert!(lyx.contains("\\branch Answer"));
    let back = parse_lyx(&lyx).expect("parse");
    assert_eq!(back.header.branch_selected("Answer"), Some(true));
    assert_eq!(back.header.branch_selected("OutDated"), Some(false));
}

#[test]
fn script_preview_listings_and_external_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    for (kind, text) in [("script superscript", "2"), ("script subscript", "i")] {
        let mut b = Block::new("Plain Layout");
        b.set_plain_text(text);
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: kind.into(),
            opts: vec![],
            blocks: vec![b],
            raw_body: vec![],
        }));
    }
    let mut pb = Block::new("Plain Layout");
    pb.set_plain_text("preview body");
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Preview".into(),
        opts: vec![],
        blocks: vec![pb],
        raw_body: vec![],
    }));
    let mut lb = Block::new("Plain Layout");
    lb.set_plain_text("print('hi')");
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "listings".into(),
        opts: vec![
            "lstparams \"language=Python, caption={Example}\"".into(),
            "inline false".into(),
        ],
        blocks: vec![lb],
        raw_body: vec![],
    }));
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "External".into(),
        opts: vec![],
        blocks: vec![],
        raw_body: vec![
            "template PDFPages".into(),
            "filename \"paper.pdf\"".into(),
            "extra LaTeX \"pages=-, noautoscale\"".into(),
        ],
    }));
    let tex = export_latex(&doc);
    for expected in [
        "\\textsuperscript{2}",
        "\\textsubscript{i}",
        "preview body",
        "\\begin{lstlisting}[language=Python, caption={Example}]",
        "print('hi')",
        "\\includepdf[pages=-, noautoscale]{paper.pdf}",
        "\\usepackage{listings}",
        "\\usepackage{pdfpages}",
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
    let assets = referenced_files(&doc);
    assert!(assets.contains(&"paper.pdf".to_string()));
    // .lyx roundtrip of script/listings/external kinds.
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    assert!(
        back.blocks[0]
            .runs
            .iter()
            .any(|r| matches!(r, Inline::Nested(n) if n.kind == "script superscript"))
    );
    assert!(
        back.blocks[0]
            .runs
            .iter()
            .any(|r| matches!(r, Inline::Nested(n) if n.kind == "listings"))
    );
}

#[test]
fn box_size_color_and_alignment_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    let mut b = Block::new("Plain Layout");
    b.set_plain_text("hi");
    doc.blocks[0].runs.push(Inline::Nested(NestedInset {
        kind: "Box Boxed".into(),
        opts: vec![
            "hor_pos \"l\"".into(),
            "width \"5cm\"".into(),
            "thickness \"1pt\"".into(),
            "separation \"4pt\"".into(),
            "framecolor \"red\"".into(),
            "backgroundcolor \"yellow\"".into(),
            "status collapsed".into(),
        ],
        blocks: vec![b],
        raw_body: vec![],
    }));
    let tex = export_latex(&doc);
    assert!(tex.contains("\\setlength{\\fboxrule}{1pt}"), "{tex}");
    assert!(
        tex.contains("\\fcolorbox{red}{yellow}{\\parbox{5cm}{hi}}"),
        "{tex}"
    );
}

#[test]
fn bibliography_inset_exports_bibtex_and_biblatex() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "bibtex".into(),
        props: vec![
            ("LatexCommand".into(), "bibtex".into()),
            ("btprint".into(), "\"btPrintCited\"".into()),
            ("bibfiles".into(), "\"refs,more\"".into()),
            ("options".into(), "\"alpha\"".into()),
            ("encoding".into(), "\"default\"".into()),
        ],
    }));
    let tex = export_latex(&doc);
    assert!(tex.contains("\\bibliographystyle{alpha}"), "{tex}");
    assert!(tex.contains("\\bibliography{refs,more}"), "{tex}");
    doc.header.set("cite_engine", "biblatex");
    doc.blocks[0].runs.clear();
    doc.blocks[0].runs.push(Inline::Command(CommandInset {
        kind: "bibtex".into(),
        props: vec![
            ("LatexCommand".into(), "bibtex".into()),
            ("btprint".into(), "\"btPrintAll\"".into()),
            ("bibfiles".into(), "\"refs\"".into()),
            ("biblatexopts".into(), "\"heading=bibintoc\"".into()),
        ],
    }));
    let tex = export_latex(&doc);
    assert!(tex.contains("\\usepackage{biblatex}"), "{tex}");
    assert!(tex.contains("\\nocite{*}"), "{tex}");
    assert!(
        tex.contains("\\printbibliography[heading=bibintoc]"),
        "{tex}"
    );
}

#[test]
fn advanced_table_features_roundtrip_and_export() {
    let mut table = Table::new(3, 3);
    table.set_cell_text(0, 0, "span");
    table.set_cell_text(1, 0, "multi");
    table.set_cell_text(2, 2, "end");
    assert!(table.merge_right(0, 0));
    // Merge right again from the first cell extends across the third column.
    assert!(table.merge_right(0, 0));
    assert!(table.merge_down(1, 0));
    table.set_column_width(1, "2cm");
    table.set_column_valignment(1, "middle");
    table.set_cell_valignment(0, 1, "bottom");
    table.set_table_valignment("top");
    assert!(table.toggle_cell_line(2, 2, "bottomline"));
    table.set_outer_borders(true);
    table.set_booktabs(true);
    table.set_table_rotation(90);
    table.set_cell_rotation(2, 2, 90);
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Tabular {
        table: table.clone(),
    });
    let tex = export_latex(&doc);
    for expected in [
        "\\usepackage{booktabs}",
        "\\toprule",
        "\\bottomrule",
        "\\multicolumn{3}{c}{span}",
        "\\multirow{2}{*}{multi}",
        ">{\\centering\\arraybackslash}m{2cm}",
        "\\rotatebox{90}{",
        "\\rotatebox[origin=c]{90}{end}",
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
    // .lyx roundtrip retains features and merged cell tags.
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    let t = back.blocks[0]
        .runs
        .iter()
        .find_map(|r| match r {
            Inline::Tabular { table } => Some(table),
            _ => None,
        })
        .expect("table");
    assert!(t.is_booktabs());
    assert!(t.features.contains("rotate=\"90\""));
    assert!(t.rows[0][0].open_tag.contains("multicolumn=\"1\""));
    assert!(t.rows[1][0].open_tag.contains("multirow=\"3\""));
}

#[test]
fn ipa_and_extended_info_exports() {
    let mut doc = Document::new();
    doc.blocks[0].runs.clear();
    for (kind, text) in [("IPA", "h@l'oU"), ("IPADeco toptiebar", "ai")] {
        let mut b = Block::new("Plain Layout");
        b.set_plain_text(text);
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: kind.into(),
            opts: vec!["status open".into()],
            blocks: vec![b],
            raw_body: vec![],
        }));
    }
    for (ty, arg) in [
        ("package", "graphics"),
        ("textclass", "article"),
        ("shortcut", "buffer-write"),
        ("lyxinfo", ""),
    ] {
        doc.blocks[0].runs.push(Inline::Nested(NestedInset {
            kind: "Info".into(),
            opts: vec![],
            blocks: vec![],
            raw_body: vec![format!("type  \"{ty}\""), format!("arg   \"{arg}\"")],
        }));
    }
    let tex = export_latex(&doc);
    for expected in [
        "\\textipa{h@l'oU}",
        "\\texttoptiebar{ai}",
        "\\usepackage{tipa}",
        "yes",
        "article",
        "Ctrl+S",
        concat!("LaTeXCraft ", env!("CARGO_PKG_VERSION")),
    ] {
        assert!(tex.contains(expected), "missing {expected:?} in:\n{tex}");
    }
    let back = parse_lyx(&write_lyx(&doc)).expect("parse");
    assert!(
        back.blocks[0]
            .runs
            .iter()
            .any(|r| matches!(r, Inline::Nested(n) if n.kind == "IPA"))
    );
}

#[test]
fn tex_macro_expansion_imports_expanded_text() {
    let src = r#"\documentclass{article}
\newcommand{\hello}[2]{Hello #1 and #2}
\newcommand{\boldword}[1]{\textbf{#1}}
\def\pair#1#2{(#1,#2)}
\DeclareMathOperator{\rank}{rank}
\begin{document}
\hello{Ada}{Grace} \boldword{world} \pair{a}{b} $\rank A$
\end{document}
"#;
    let expanded = latexcraft_core::texmacros::expand_tex_macros(src);
    assert!(expanded.contains("Hello Ada and Grace"), "{expanded}");
    assert!(expanded.contains("\\textbf{world}"), "{expanded}");
    assert!(expanded.contains("(a,b)"), "{expanded}");
    assert!(expanded.contains("\\operatorname{rank}"), "{expanded}");
    assert!(!expanded.contains("\\newcommand"));
    let doc = import_tex(src.as_bytes()).expect("import");
    let text = doc.plain_text();
    assert!(text.contains("Ada") && text.contains("Grace"), "{text}");
}

#[test]
fn additional_exports_and_formula_macro() {
    let mut doc = sample();
    doc.blocks.push(Block::new("Standard"));
    let last = doc.blocks.last_mut().unwrap();
    last.runs.push(Inline::Nested(NestedInset {
        kind: "FormulaMacro".into(),
        opts: Vec::new(),
        blocks: Vec::new(),
        raw_body: vec!["\\newcommand{\\foo}[1][x]{#1^2}".to_string()],
    }));
    last.runs.push(Inline::SpecialChar {
        name: "hyphenation".into(),
        fmt: CharFmt::default(),
    });
    last.runs.push(Inline::SpecialChar {
        name: "endofsentence".into(),
        fmt: CharFmt::default(),
    });
    let tex = export_latex(&doc);
    assert!(tex.contains("\\newcommand{\\foo}[1][x]{#1^2}"), "{tex}");
    assert!(tex.contains("\\-"), "{tex}");
    assert!(tex.contains("\\@."), "{tex}");
    let text = export_text(&doc);
    assert!(
        text.contains("Sample Document") && text.contains("Footnote text")
            || text.contains("[Footnote text]"),
        "{text}"
    );
    let html = export_html(&doc);
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(
        html.contains("<h1 class=\"title\">Sample Document</h1>"),
        "{html}"
    );
    assert!(html.contains("<strong>world</strong>"), "{html}");
    assert!(html.contains("MathJax"), "{html}");
    let docbook = export_docbook(&doc);
    assert!(docbook.contains("xmlns=\"http://docbook.org/ns/docbook\""));
    assert!(docbook.contains("<article"));
    assert!(
        docbook.contains("<emphasis role=\"bold\">world</emphasis>"),
        "{docbook}"
    );
}

#[test]
fn table_varwidth_and_longtable_roundtrip_export() {
    let mut table = Table::new(2, 2);
    table.set_cell_text(0, 0, "Head");
    table.set_cell_text(1, 0, "Body");
    table.set_column_varwidth(0, true);
    table.set_column_varwidth(1, true);
    table.set_longtable(true);
    table.set_booktabs(true);
    table.set_row_attr(0, "endfirsthead", true);
    table.set_row_attr(0, "endhead", true);
    table.set_row_attr(1, "endfoot", true);
    table.set_row_attr(1, "endlastfoot", true);
    let mut doc = Document::new();
    doc.blocks[0].runs.push(Inline::Tabular { table });
    let lyx = write_lyx(&doc);
    assert!(lyx.contains("varwidth=\"true\""), "{lyx}");
    assert!(lyx.contains("endfirsthead=\"true\""), "{lyx}");
    let back = parse_lyx(&lyx).expect("parse");
    let t = back.blocks[0]
        .runs
        .iter()
        .find_map(|r| match r {
            Inline::Tabular { table } => Some(table),
            _ => None,
        })
        .unwrap();
    assert!(t.column_is_varwidth(0));
    assert!(t.row_has_attr(0, "endhead"));
    let tex = export_latex(&doc);
    assert!(tex.contains("\\begin{xltabular}{\\linewidth}"), "{tex}");
    assert!(tex.matches("}X").count() >= 2, "{tex}");
    assert!(tex.contains("\\usepackage{xltabular}"), "{tex}");
    assert!(tex.contains("\\endfirsthead"), "{tex}");
    assert!(tex.contains("\\endlastfoot"), "{tex}");
}

#[test]
fn settings_encoding_language_package_and_math_package_modes() {
    let mut doc = Document::new();
    doc.header.set("inputencoding", "latin1");
    doc.header.set("fontencoding", "LY1");
    doc.header.set("language_package", "polyglossia");
    doc.header.set("language", "italian");
    doc.header.set("use_package esint", "2");
    doc.header.set("use_package mathdots", "0");
    let tex = export_latex(&doc);
    assert!(tex.contains("\\usepackage[LY1]{fontenc}"), "{tex}");
    assert!(tex.contains("\\usepackage[latin1]{inputenc}"), "{tex}");
    assert!(tex.contains("\\usepackage{polyglossia}"), "{tex}");
    assert!(tex.contains("\\setdefaultlanguage{italian}"), "{tex}");
    assert!(tex.contains("\\usepackage{esint}"), "{tex}");
    assert!(!tex.contains("\\usepackage{mathdots}"), "{tex}");
}
