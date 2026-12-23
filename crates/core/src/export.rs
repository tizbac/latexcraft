//! Additional export formats: plain text, HTML/XHTML and DocBook.

use crate::model::{Block, CommandInset, Document, Inline, NestedInset};

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn xml_escape(text: &str) -> String {
    html_escape(text)
}

fn doc_title(doc: &Document) -> String {
    doc.blocks
        .iter()
        .find(|b| b.layout == "Title")
        .map(|b| b.plain_text())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "LaTeXCraft document".to_string())
}

// ---------------------------------------------------------------------------------------------
// Plain text

fn text_inline(run: &Inline) -> String {
    match run {
        Inline::Text { text, .. } => text.clone(),
        Inline::SpecialChar { name, .. } => crate::model::special_char_display(name).to_string(),
        Inline::Formula { source } => {
            let inner = source
                .trim()
                .trim_start_matches("\\[")
                .trim_end_matches("\\]")
                .trim_start_matches('$')
                .trim_end_matches('$')
                .trim();
            format!("{inner}")
        }
        Inline::Space { kind, .. } => match kind.as_str() {
            "quad" => "    ".to_string(),
            "qquad" => "        ".to_string(),
            "thinspace" => " ".to_string(),
            "negthinspace" | "hspace" => String::new(),
            _ => " ".to_string(),
        },
        Inline::Quotes { kind, .. } => match kind.as_str() {
            "eld" | "gld" | "fld" => "“".to_string(),
            "erd" | "grd" | "frd" => "”".to_string(),
            "els" => "‘".to_string(),
            "ers" => "’".to_string(),
            _ => "\"".to_string(),
        },
        Inline::Newline { kind } => {
            if matches!(kind.as_str(), "newpage" | "clearpage" | "cleardoublepage") {
                "\n\n".to_string()
            } else {
                "\n".to_string()
            }
        }
        Inline::Command(cmd) => command_plain(cmd),
        Inline::Graphics(g) => format!("[Image: {}]", g.filename().unwrap_or_default()),
        Inline::Nested(n) => nested_plain(n),
        Inline::Tabular { table } => {
            let mut rows = Vec::new();
            for row in &table.rows {
                let cells: Vec<String> = row
                    .iter()
                    .map(|cell| {
                        cell.blocks
                            .iter()
                            .map(|b| block_plain(b))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .collect();
                rows.push(cells.join("\t"));
            }
            format!("\n{}\n", rows.join("\n"))
        }
        Inline::Raw { lines, .. } => lines.join("\n"),
    }
}

fn command_plain(cmd: &CommandInset) -> String {
    match cmd.kind.as_str() {
        "label" => String::new(),
        "ref" => format!("[{}]", cmd.unquoted("reference").unwrap_or_default()),
        "citation" => format!("[{}]", cmd.unquoted("key").unwrap_or_default()),
        "url" | "href" => cmd.unquoted("target").unwrap_or_default(),
        "include" | "input" => format!(
            "[Include: {}]",
            cmd.unquoted("filename").unwrap_or_default()
        ),
        "toc" => "[Table of Contents]\n".to_string(),
        "index_print" | "nomencl_print" => String::new(),
        "index" => String::new(),
        "nomenclature" => String::new(),
        "info" => cmd.unquoted("arg").unwrap_or_default(),
        _ => String::new(),
    }
}

fn nested_plain(n: &NestedInset) -> String {
    let inner = n
        .blocks
        .iter()
        .map(block_plain)
        .collect::<Vec<_>>()
        .join("\n");
    match n.name() {
        "Foot" => format!("[{}]", inner.trim()),
        "Marginal" => format!("[margin: {}]", inner.trim()),
        "Note" => String::new(),
        "Box" | "Flex" | "Phantom" | "Preview" | "listings" | "Listings" => inner,
        "IPA" | "IPADeco" => format!("[{}]", inner),
        "FormulaMacro" | "VSpace" | "Info" => String::new(),
        _ => inner,
    }
}

fn inline_plain(runs: &[Inline]) -> String {
    runs.iter().map(text_inline).collect::<Vec<_>>().join("")
}

fn block_plain(b: &Block) -> String {
    let text = inline_plain(&b.runs);
    let mut out = match b.layout.as_str() {
        "Title" => format!("\n{}\n{}\n", text, "=".repeat(text.chars().count().max(3))),
        "Author" | "Date" => format!("{}\n", text),
        "Part" => format!("\n# {}\n", text),
        "Chapter" => format!("\n# {}\n", text),
        "Section" | "Section*" => format!("\n## {}\n", text),
        "Subsection" | "Subsection*" => format!("\n### {}\n", text),
        "Subsubsection" | "Subsubsection*" => format!("\n#### {}\n", text),
        "Paragraph" | "Paragraph*" | "Subparagraph" | "Subparagraph*" => {
            format!("\n{}\n", text)
        }
        "Itemize" => format!("  - {}\n", text),
        "Enumerate" => format!("  1. {}\n", text),
        "Description" | "Labeling" => format!(
            "  {}: {}\n",
            text.split_whitespace().next().unwrap_or(""),
            text.split_once(' ').map(|x| x.1).unwrap_or("")
        ),
        "Quote" | "Quotation" | "Verse" => format!("    {}\n", text),
        "Verbatim" | "LyX-Code" => format!("    {}\n", text.replace('\n', "\n    ")),
        "Abstract" => format!("\nAbstract\n{}\n\n", text),
        "Bibliography" => format!("{}\n", text),
        "Plain Layout" => format!("{}\n", text),
        _ => format!("{}\n", text),
    };
    if !b.deeper.is_empty() {
        for d in &b.deeper {
            out.push_str(&block_plain(d));
        }
    }
    out
}

/// Export the document to readable plain text.
pub fn export_text(doc: &Document) -> String {
    let mut out = String::new();
    for b in &doc.blocks {
        if matches!(b.layout.as_str(), "Author" | "Date") {
            let t = inline_plain(&b.runs);
            if !t.trim().is_empty() {
                out.push_str(&t);
                out.push('\n');
            }
            continue;
        }
        out.push_str(&block_plain(b));
        if matches!(
            b.layout.as_str(),
            "Title" | "Section" | "Section*" | "Chapter"
        ) {
            // keep a blank line after headings
        }
        let mut prev = b;
        let _ = &mut prev;
    }
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out.trim().to_string() + "\n"
}

// ---------------------------------------------------------------------------------------------
// HTML / XHTML

fn inline_html(run: &Inline) -> String {
    match run {
        Inline::Text { text, fmt } => {
            let mut s = html_escape(text);
            if fmt.bold() {
                s = format!("<strong>{s}</strong>");
            }
            if fmt.italic() {
                s = format!("<em>{s}</em>");
            }
            if fmt.underline() {
                s = format!("<u>{s}</u>");
            }
            if fmt.strikeout {
                s = format!("<s>{s}</s>");
            }
            if fmt.smallcaps() {
                s = format!("<span style=\"font-variant:small-caps\">{s}</span>");
            }
            if fmt.typewriter() {
                s = format!("<code>{s}</code>");
            }
            if fmt.sans() {
                s = format!("<span style=\"font-family:sans-serif\">{s}</span>");
            }
            if !fmt.color.is_empty() {
                s = format!(
                    "<span style=\"color:{}\">{s}</span>",
                    html_escape(&fmt.color)
                );
            }
            if !fmt.size.is_empty() && fmt.size != "default" {
                let size = match fmt.size.as_str() {
                    "tiny" => "xx-small",
                    "scriptsize" => "x-small",
                    "footnotesize" => "small",
                    "small" => "small",
                    "large" => "large",
                    "Large" => "x-large",
                    "LARGE" => "xx-large",
                    "huge" => "xx-large",
                    "Huge" => "xx-large",
                    other => other,
                };
                s = format!("<span style=\"font-size:{size}\">{s}</span>");
            }
            s
        }
        Inline::SpecialChar { name, .. } => match name.as_str() {
            "LyX" => "LaTeXCraft".to_string(),
            "TeX" => "TeX".to_string(),
            "LaTeX" => "LaTeX".to_string(),
            "LaTeX2e" => "LaTeX2e".to_string(),
            "ldots" => "…".to_string(),
            "menuseparator" => "▸".to_string(),
            "endofsentence" | "softhyphen" | "hyphenation" => String::new(),
            "allowbreak" | "ligaturebreak" => "&#8203;".to_string(),
            "breakableslash" => "/".to_string(),
            "nobreakdash" => "-".to_string(),
            _ => String::new(),
        },
        Inline::Formula { source } => {
            // Use MathJax-compatible TeX delimiters so the HTML is immediately usable.
            let trimmed = source.trim_start();
            let display = trimmed.starts_with("\\[") || trimmed.starts_with("\\begin{");
            if display {
                format!(
                    "<div class=\"math display\">\\[{}\\]</div>",
                    html_escape(
                        source
                            .trim()
                            .trim_start_matches("\\[")
                            .trim_end_matches("\\]")
                            .trim()
                    )
                )
            } else {
                let inner = source
                    .trim()
                    .trim_start_matches('$')
                    .trim_end_matches('$')
                    .trim();
                format!("<span class=\"math\">\\({}\\)</span>", html_escape(inner))
            }
        }
        Inline::Space { kind, .. } => match kind.as_str() {
            "quad" | "qquad" | "hspace" => "&#8195;".to_string(),
            "thinspace" | "negthinspace" => "&#8201;".to_string(),
            _ => "&nbsp;".to_string(),
        },
        Inline::Quotes { kind, .. } => match kind.as_str() {
            "eld" | "gld" | "fld" => "“".to_string(),
            "erd" | "grd" | "frd" => "”".to_string(),
            "els" => "‘".to_string(),
            "ers" => "’".to_string(),
            _ => "&quot;".to_string(),
        },
        Inline::Newline { kind } => {
            if matches!(kind.as_str(), "newpage" | "clearpage" | "cleardoublepage") {
                "<hr>".to_string()
            } else {
                "<br>".to_string()
            }
        }
        Inline::Command(cmd) => command_html(cmd),
        Inline::Graphics(g) => format!(
            "<img src=\"{}\" alt=\"\">",
            html_escape(&g.filename().unwrap_or_default())
        ),
        Inline::Nested(n) => nested_html(n),
        Inline::Tabular { table } => {
            let mut out = String::from("<table class=\"tabular\">");
            for (ri, row) in table.rows.iter().enumerate() {
                out.push_str("<tr>");
                let tag = if ri == 0 && table.is_booktabs() {
                    "th"
                } else {
                    "td"
                };
                for cell in row {
                    out.push_str(&format!("<{tag}>"));
                    out.push_str(&blocks_html(&cell.blocks));
                    out.push_str(&format!("</{tag}>"));
                }
                out.push_str("</tr>");
            }
            out.push_str("</table>");
            out
        }
        Inline::Raw { lines, .. } => html_escape(&lines.join("\n")),
    }
}

fn command_html(cmd: &CommandInset) -> String {
    match cmd.kind.as_str() {
        "label" => format!(
            "<a id=\"{}\"></a>",
            html_escape(&cmd.unquoted("name").unwrap_or_default())
        ),
        "ref" => format!(
            "<a href=\"#{}\">{}</a>",
            html_escape(&cmd.unquoted("reference").unwrap_or_default()),
            html_escape(&cmd.unquoted("reference").unwrap_or_default())
        ),
        "citation" => format!(
            "<span class=\"citation\">[{}]</span>",
            html_escape(&cmd.unquoted("key").unwrap_or_default())
        ),
        "url" => format!(
            "<a href=\"{0}\">{0}</a>",
            html_escape(&cmd.unquoted("target").unwrap_or_default())
        ),
        "href" | "hyperlink" => format!(
            "<a href=\"{}\">{}</a>",
            html_escape(&cmd.unquoted("target").unwrap_or_default()),
            html_escape(&cmd.unquoted("name").unwrap_or_default())
        ),
        "include" | "input" => format!(
            "<!-- include: {} -->",
            html_escape(&cmd.unquoted("filename").unwrap_or_default())
        ),
        "toc" => "<nav class=\"toc\"><h2>Table of Contents</h2></nav>".to_string(),
        "info" => html_escape(&cmd.unquoted("arg").unwrap_or_default()),
        _ => String::new(),
    }
}

fn inline_runs_html(runs: &[Inline]) -> String {
    runs.iter().map(inline_html).collect::<Vec<_>>().join("")
}

fn nested_html(n: &NestedInset) -> String {
    let inner = blocks_html(&n.blocks);
    match n.name() {
        "Foot" => format!("<sup class=\"footnote\">{}</sup>", inner),
        "Marginal" => format!("<span class=\"marginal\">{}</span>", inner),
        "Note" => String::new(),
        "Flex" => match n.variant() {
            "Emph" => format!("<em>{}</em>", inner),
            "Bold" => format!("<strong>{}</strong>", inner),
            "Noun" => format!("<span style=\"font-variant:small-caps\">{}</span>", inner),
            "Code" => format!("<code>{}</code>", inner),
            "URL" => format!("<a href=\"{0}\">{0}</a>", inner),
            _ => inner,
        },
        "Box" | "Preview" | "Phantom" | "script" | "Script" => inner,
        "listings" | "Listings" => format!("<pre><code>{}</code></pre>", html_escape(&inner)),
        "External" | "external" => format!("<!-- external material -->"),
        "Float" => format!("<figure>{}</figure>", inner),
        "Wrap" => format!("<aside class=\"wrap\">{}</aside>", inner),
        "Caption" => format!("<figcaption>{}</figcaption>", inner),
        _ => inner,
    }
}

fn blocks_html(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < blocks.len() {
        let b = &blocks[i];
        if matches!(b.layout.as_str(), "Itemize" | "Enumerate") {
            let tag = if b.layout == "Itemize" { "ul" } else { "ol" };
            out.push_str(&format!("<{tag}>"));
            while i < blocks.len() && blocks[i].layout == b.layout {
                out.push_str("<li>");
                out.push_str(&inline_runs_html(&blocks[i].runs));
                if !blocks[i].deeper.is_empty() {
                    out.push_str(&blocks_html(&blocks[i].deeper));
                }
                out.push_str("</li>");
                i += 1;
            }
            out.push_str(&format!("</{tag}>"));
            continue;
        }
        let text = inline_runs_html(&b.runs);
        match b.layout.as_str() {
            "Title" => out.push_str(&format!("<h1 class=\"title\">{text}</h1>")),
            "Author" => out.push_str(&format!("<p class=\"author\">{text}</p>")),
            "Date" => out.push_str(&format!("<p class=\"date\">{text}</p>")),
            "Part" | "Chapter" => out.push_str(&format!("<h1>{text}</h1>")),
            "Chapter*" => out.push_str(&format!("<h1>{text}</h1>")),
            "Section" | "Section*" => out.push_str(&format!("<h2>{text}</h2>")),
            "Subsection" | "Subsection*" => out.push_str(&format!("<h3>{text}</h3>")),
            "Subsubsection" | "Subsubsection*" => out.push_str(&format!("<h4>{text}</h4>")),
            "Paragraph" | "Paragraph*" => out.push_str(&format!("<h5>{text}</h5>")),
            "Subparagraph" | "Subparagraph*" => out.push_str(&format!("<h6>{text}</h6>")),
            "Quote" | "Quotation" | "Verse" => {
                out.push_str(&format!("<blockquote>{text}</blockquote>"))
            }
            "Verbatim" | "LyX-Code" => out.push_str(&format!(
                "<pre><code>{}</code></pre>",
                html_escape(&b.plain_text())
            )),
            "Abstract" => out.push_str(&format!("<div class=\"abstract\">{text}</div>")),
            "Description" | "Labeling" => {
                out.push_str(&format!("<dl><dt>{}</dt><dd>{}</dd></dl>", "", text))
            }
            "Plain Layout" => out.push_str(&text),
            _ => {
                let style = match b.align {
                    crate::Align::Center => " style=\"text-align:center\"",
                    crate::Align::Right => " style=\"text-align:right\"",
                    _ => "",
                };
                out.push_str(&format!("<p{style}>{text}</p>"));
            }
        }
        if !b.deeper.is_empty() && !b.is_list_item() {
            out.push_str(&blocks_html(&b.deeper));
        }
        i += 1;
    }
    out
}

/// Export the document as a standalone HTML5 document.
pub fn export_html(doc: &Document) -> String {
    let title = html_escape(&doc_title(doc));
    let strict = doc
        .header
        .get("html_be_strict")
        .is_some_and(|v| v.trim() == "true");
    let css_url = doc
        .header
        .get("html_css")
        .unwrap_or_default()
        .trim()
        .trim_matches('"')
        .to_string();
    let body = blocks_html(&doc.blocks);
    let doctype = if strict {
        "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd\">"
    } else {
        "<!DOCTYPE html>"
    };
    let lang = doc.header.language();
    let math_script = if doc.header.get("html_math_output").as_deref() == Some("0") {
        "<script>window.MathJax={tex:{inlineMath:[['\\\\(','\\\\)']],displayMath:[['\\\\[','\\\\]']]}};</script>\n<script async src=\"https://cdn.jsdelivr.net/npm/mathjax@3/es5/tex-mml-chtml.js\"></script>"
    } else {
        ""
    };
    let css = if css_url.is_empty() {
        "<style>body{max-width:46em;margin:2em auto;font-family:serif;line-height:1.45;padding:0 1em}pre{background:#f4f4f4;padding:.8em;overflow:auto}table{border-collapse:collapse}td,th{border:1px solid #bbb;padding:.25em .5em}.math{font-family:serif}.footnote{font-size:.8em}</style>".to_string()
    } else {
        format!(
            "<link rel=\"stylesheet\" href=\"{}\">",
            html_escape(&css_url)
        )
    };
    format!(
        "{doctype}\n<html xmlns=\"http://www.w3.org/1999/xhtml\" lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n{css}\n{math_script}\n</head>\n<body>\n{body}\n</body>\n</html>\n",
        html_escape(&lang)
    )
}

// ---------------------------------------------------------------------------------------------
// DocBook 5

fn inline_docbook(run: &Inline) -> String {
    match run {
        Inline::Text { text, fmt } => {
            let mut s = xml_escape(text);
            if fmt.bold() {
                s = format!("<emphasis role=\"bold\">{s}</emphasis>");
            }
            if fmt.italic() {
                s = format!("<emphasis>{s}</emphasis>");
            }
            if fmt.typewriter() {
                s = format!("<literal>{s}</literal>");
            }
            s
        }
        Inline::SpecialChar { name, .. } => match name.as_str() {
            "LyX" => "LaTeXCraft".to_string(),
            "TeX" | "LaTeX" | "LaTeX2e" => name.clone(),
            "ldots" => "…".to_string(),
            "menuseparator" => "▸".to_string(),
            "allowbreak" | "ligaturebreak" => "&#8203;".to_string(),
            "breakableslash" => "/".to_string(),
            "nobreakdash" => "-".to_string(),
            _ => String::new(),
        },
        Inline::Formula { source } => format!(
            "<inlineequation><mathphrase>{}</mathphrase></inlineequation>",
            xml_escape(source)
        ),
        Inline::Space { .. } => " ".to_string(),
        Inline::Quotes { kind, .. } => match kind.as_str() {
            "eld" | "gld" | "fld" => "“".to_string(),
            "erd" | "grd" | "frd" => "”".to_string(),
            "els" => "‘".to_string(),
            "ers" => "’".to_string(),
            _ => "&quot;".to_string(),
        },
        Inline::Newline { .. } => String::new(),
        Inline::Command(cmd) => match cmd.kind.as_str() {
            "label" => format!(
                "<anchor xml:id=\"{}\"/>",
                xml_escape(&cmd.unquoted("name").unwrap_or_default())
            ),
            "ref" => format!(
                "<xref linkend=\"{}\"/>",
                xml_escape(&cmd.unquoted("reference").unwrap_or_default())
            ),
            "url" => format!(
                "<link xl:href=\"{0}\">{0}</link>",
                xml_escape(&cmd.unquoted("target").unwrap_or_default())
            ),
            "info" => xml_escape(&cmd.unquoted("arg").unwrap_or_default()),
            _ => String::new(),
        },
        Inline::Graphics(g) => format!(
            "<inlinemediaobject><imageobject><imagedata fileref=\"{}\"/></imageobject></inlinemediaobject>",
            xml_escape(&g.filename().unwrap_or_default())
        ),
        Inline::Nested(n) => nested_docbook(n),
        Inline::Tabular { table } => {
            let mut out = String::from("<informaltable><tgroup>");
            if let Some(first) = table.rows.first() {
                out.push_str(&format!("<tbody>"));
                let _ = first;
            }
            for row in &table.rows {
                out.push_str("<row>");
                for cell in row {
                    out.push_str("<entry>");
                    out.push_str(&blocks_docbook(&cell.blocks));
                    out.push_str("</entry>");
                }
                out.push_str("</row>");
            }
            out.push_str("</tbody></tgroup></informaltable>");
            out
        }
        Inline::Raw { lines, .. } => xml_escape(&lines.join("\n")),
    }
}

fn inline_runs_docbook(runs: &[Inline]) -> String {
    runs.iter().map(inline_docbook).collect::<Vec<_>>().join("")
}

fn nested_docbook(n: &NestedInset) -> String {
    let inner = blocks_docbook(&n.blocks);
    match n.name() {
        "Foot" => format!("<footnote>{}</footnote>", inner),
        "Marginal" => format!("<note><para>{}</para></note>", inner),
        "Note" => String::new(),
        "Flex" => match n.variant() {
            "Emph" => format!("<emphasis>{}</emphasis>", inner),
            "Bold" => format!("<emphasis role=\"bold\">{}</emphasis>", inner),
            "Code" => format!("<literal>{}</literal>", inner),
            "URL" => format!("<link xl:href=\"{0}\">{0}</link>", inner),
            _ => inner,
        },
        "listings" | "Listings" => format!("<programlisting>{}</programlisting>", inner),
        _ => inner,
    }
}

fn blocks_docbook(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < blocks.len() {
        let b = &blocks[i];
        if matches!(b.layout.as_str(), "Itemize" | "Enumerate") {
            let tag = if b.layout == "Itemize" {
                "itemizedlist"
            } else {
                "orderedlist"
            };
            out.push_str(&format!("<{tag}>"));
            while i < blocks.len() && blocks[i].layout == b.layout {
                out.push_str("<listitem>");
                out.push_str(&format!(
                    "<para>{}</para>",
                    inline_runs_docbook(&blocks[i].runs)
                ));
                if !blocks[i].deeper.is_empty() {
                    out.push_str(&blocks_docbook(&blocks[i].deeper));
                }
                out.push_str("</listitem>");
                i += 1;
            }
            out.push_str(&format!("</{tag}>"));
            continue;
        }
        let text = inline_runs_docbook(&b.runs);
        match b.layout.as_str() {
            "Title" => {}
            "Author" => out.push_str(&format!("<author><personname>{text}</personname></author>")),
            "Date" => out.push_str(&format!("<date>{text}</date>")),
            "Section" | "Section*" | "Chapter" | "Chapter*" | "Part" => {
                out.push_str(&format!("<section><title>{text}</title>"))
            }
            "Subsection" | "Subsection*" => {
                out.push_str(&format!("<section><title>{text}</title>"))
            }
            "Subsubsection" | "Subsubsection*" => {
                out.push_str(&format!("<section><title>{text}</title>"))
            }
            "Verbatim" | "LyX-Code" => out.push_str(&format!(
                "<programlisting>{}</programlisting>",
                xml_escape(&b.plain_text())
            )),
            "Quote" | "Quotation" | "Verse" => {
                out.push_str(&format!("<blockquote><para>{text}</para></blockquote>"))
            }
            "Abstract" => out.push_str(&format!("<abstract><para>{text}</para></abstract>")),
            _ => out.push_str(&format!("<para>{text}</para>")),
        }
        // Close implicit section before another heading or at end via a simple counter.
        if matches!(
            b.layout.as_str(),
            "Section"
                | "Section*"
                | "Chapter"
                | "Chapter*"
                | "Part"
                | "Subsection"
                | "Subsection*"
                | "Subsubsection"
                | "Subsubsection*"
        ) {
            out.push_str("</section>");
        }
        if !b.deeper.is_empty() && !b.is_list_item() {
            out.push_str(&blocks_docbook(&b.deeper));
        }
        i += 1;
    }
    out
}

/// Export the document as DocBook 5 XML.
pub fn export_docbook(doc: &Document) -> String {
    let title = xml_escape(&doc_title(doc));
    let mut body = blocks_docbook(&doc.blocks);
    let table_output = doc
        .header
        .get("docbook_table_output")
        .unwrap_or_else(|| "0".to_string());
    if table_output.trim() != "1" {
        // LyX's default (0) is the HTML table vocabulary; 1 selects CALS tables.
        body = body
            .replace("<informaltable><tgroup><tbody>", "<informaltable><tbody>")
            .replace(
                "</tbody></tgroup></informaltable>",
                "</tbody></informaltable>",
            )
            .replace("<row>", "<tr>")
            .replace("</row>", "</tr>")
            .replace("<entry>", "<td>")
            .replace("</entry>", "</td>");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<article xmlns=\"http://docbook.org/ns/docbook\" xmlns:xl=\"http://www.w3.org/1999/xlink\" version=\"5.0\">\n<info><title>{title}</title></info>\n{body}\n</article>\n"
    )
}
