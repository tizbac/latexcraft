//! LaTeX (`.tex`) export and import.
//!
//! Export produces a standalone document that compiles with pdfLaTeX, XeLaTeX or
//! LuaLaTeX and mirrors LyX's own LaTeX output for the constructs LaTeXCraft models.
//! Import uses StoryTold `craft-latex` to parse everyday LaTeX into the Craft flow
//! model and maps that into our LyX-compatible document.

use crate::model::*;
use craft_flow::{FBlock, Flow, Fmt, Inline as FInline, Kind};
use std::collections::BTreeSet;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut chunk = String::new();
    for c in s.chars() {
        if let Some(repl) = unicode_latex(c) {
            if !chunk.is_empty() {
                out.push_str(&craft_latex::escape_text(&chunk));
                chunk.clear();
            }
            out.push_str(repl);
        } else {
            chunk.push(c);
        }
    }
    if !chunk.is_empty() {
        out.push_str(&craft_latex::escape_text(&chunk));
    }
    out
}

/// Common Unicode characters mapped to LaTeX so pdfLaTeX accepts them without a Unicode font.
fn unicode_latex(c: char) -> Option<&'static str> {
    Some(match c {
        '▸' | '▹' | '►' | '▶' => "\\lyxarrow{}",
        '→' => "$\\rightarrow$",
        '←' => "$\\leftarrow$",
        '↔' => "$\\leftrightarrow$",
        '⇒' => "$\\Rightarrow$",
        '—' => "---",
        '–' => "--",
        '−' => "$-$",
        '…' => "\\ldots{}",
        '“' => "``",
        '”' => "''",
        '‘' => "`",
        '’' => "'",
        '•' => "\\textbullet{}",
        '·' => "\\textperiodcentered{}",
        '°' => "\\textdegree{}",
        '×' => "$\\times$",
        '÷' => "$\\div$",
        '±' => "$\\pm$",
        '≤' => "$\\le$",
        '≥' => "$\\ge$",
        '≠' => "$\\ne$",
        '≈' => "$\\approx$",
        '∞' => "$\\infty$",
        '∑' => "$\\sum$",
        '∫' => "$\\int$",
        '∂' => "$\\partial$",
        '∇' => "$\\nabla$",
        '√' => "$\\surd$",
        '©' => "\\copyright{}",
        '®' => "\\textregistered{}",
        '™' => "\\texttrademark{}",
        '§' => "\\S{}",
        '¶' => "\\P{}",
        'α' => "$\\alpha$",
        'β' => "$\\beta$",
        'γ' => "$\\gamma$",
        'δ' => "$\\delta$",
        'ε' => "$\\epsilon$",
        'ζ' => "$\\zeta$",
        'η' => "$\\eta$",
        'θ' => "$\\theta$",
        'ι' => "$\\iota$",
        'κ' => "$\\kappa$",
        'λ' => "$\\lambda$",
        'μ' => "$\\mu$",
        'ν' => "$\\nu$",
        'ξ' => "$\\xi$",
        'π' => "$\\pi$",
        'ρ' => "$\\rho$",
        'σ' => "$\\sigma$",
        'τ' => "$\\tau$",
        'υ' => "$\\upsilon$",
        'φ' => "$\\phi$",
        'χ' => "$\\chi$",
        'ψ' => "$\\psi$",
        'ω' => "$\\omega$",
        'Γ' => "$\\Gamma$",
        'Δ' => "$\\Delta$",
        'Θ' => "$\\Theta$",
        'Λ' => "$\\Lambda$",
        'Ξ' => "$\\Xi$",
        'Π' => "$\\Pi$",
        'Σ' => "$\\Sigma$",
        'Φ' => "$\\Phi$",
        'Ψ' => "$\\Psi$",
        'Ω' => "$\\Omega$",
        _ => return None,
    })
}

/// Export the document as a standalone LaTeX source file.
pub fn export(doc: &Document) -> String {
    let mut ex = Exporter::new(doc);
    ex.run(doc);
    ex.finish()
}

struct Exporter {
    body: String,
    uses: BTreeSet<&'static str>,
    title: Option<String>,
    author: Option<String>,
    date: Option<String>,
    first_title_emitted: bool,
    is_book: bool,
    style: String,
    lang: String,
    class: String,
    class_options: Vec<String>,
    paper_size: String,
    font_size: String,
    orientation: String,
    use_geometry: bool,
    margin_left: Option<String>,
    margin_right: Option<String>,
    margin_top: Option<String>,
    margin_bottom: Option<String>,
    headheight: Option<String>,
    headsep: Option<String>,
    footskip: Option<String>,
    columnsep: Option<String>,
    spacing: String,
    font_default_family: String,
    use_microtype: bool,
    paragraph_sep: String,
    paragraph_indent: String,
    defskip: String,
    paper_width: Option<String>,
    paper_height: Option<String>,
    sides: String,
    pagestyle: String,
    suppress_date: bool,
    justified: bool,
    secnumdepth: String,
    tocdepth: String,
    cite_engine: String,
    cite_engine_type: String,
    biblio_style: String,
    biblio_opts: String,
    use_bibtopic: bool,
    math_indent: bool,
    math_indent_value: String,
    math_numbering_side: String,
    output_sync: bool,
    branches: Vec<(String, bool)>,
    non_tex_fonts: bool,
    preamble_text: Option<String>,
    input_encoding: String,
    font_encoding: String,
    font_options: String,
    font_sf_scale: String,
    _font_tt_scale: String,
    language_package: String,
    package_modes: std::collections::BTreeMap<String, u8>,
    macro_defs: Vec<String>,
}

impl Exporter {
    fn new(doc: &Document) -> Self {
        let textclass = doc.header.textclass();
        let is_book = textclass.contains("book")
            || textclass.contains("report")
            || textclass.contains("memoir")
            || textclass.contains("scrreprt")
            || textclass.contains("scrbook");
        Self {
            body: String::new(),
            uses: BTreeSet::new(),
            title: None,
            author: None,
            date: None,
            first_title_emitted: false,
            is_book,
            style: doc
                .header
                .get("biblio_style")
                .unwrap_or_else(|| "plain".to_string()),
            lang: doc.header.language(),
            class: doc.header.textclass(),
            class_options: doc.header.textclass_options(),
            paper_size: doc.header.paper_size(),
            font_size: doc.header.font_size(),
            orientation: doc.header.get("paperorientation").unwrap_or_default(),
            use_geometry: doc.header.use_geometry(),
            margin_left: doc
                .header
                .get("leftmargin")
                .filter(|v| !v.trim().is_empty()),
            margin_right: doc
                .header
                .get("rightmargin")
                .filter(|v| !v.trim().is_empty()),
            margin_top: doc.header.get("topmargin").filter(|v| !v.trim().is_empty()),
            margin_bottom: doc
                .header
                .get("bottommargin")
                .filter(|v| !v.trim().is_empty()),
            headheight: doc
                .header
                .get("headheight")
                .filter(|v| !v.trim().is_empty()),
            headsep: doc.header.get("headsep").filter(|v| !v.trim().is_empty()),
            footskip: doc.header.get("footskip").filter(|v| !v.trim().is_empty()),
            columnsep: doc.header.get("columnsep").filter(|v| !v.trim().is_empty()),
            spacing: doc
                .header
                .get("spacing")
                .unwrap_or_else(|| "single".to_string()),
            font_default_family: doc
                .header
                .get("font_default_family")
                .unwrap_or_else(|| "default".to_string()),
            use_microtype: doc
                .header
                .get("use_microtype")
                .is_some_and(|v| v.trim() == "true"),
            paragraph_sep: doc
                .header
                .get("paragraph_separation")
                .unwrap_or_else(|| "indent".to_string()),
            paragraph_indent: doc
                .header
                .get("paragraph_indentation")
                .unwrap_or_else(|| "default".to_string()),
            defskip: doc
                .header
                .get("defskip")
                .unwrap_or_else(|| "medskip".to_string()),
            paper_width: doc
                .header
                .get("paperwidth")
                .filter(|v| !v.trim().is_empty()),
            paper_height: doc
                .header
                .get("paperheight")
                .filter(|v| !v.trim().is_empty()),
            sides: doc
                .header
                .get("papersides")
                .unwrap_or_else(|| "1".to_string()),
            pagestyle: doc
                .header
                .get("paperpagestyle")
                .unwrap_or_else(|| "default".to_string()),
            suppress_date: doc
                .header
                .get("suppress_date")
                .is_some_and(|v| v.trim() == "true"),
            justified: !doc
                .header
                .get("justification")
                .is_some_and(|v| v.trim() == "false"),
            secnumdepth: doc
                .header
                .get("secnumdepth")
                .unwrap_or_else(|| "3".to_string()),
            tocdepth: doc
                .header
                .get("tocdepth")
                .unwrap_or_else(|| "3".to_string()),
            cite_engine: doc
                .header
                .get("cite_engine")
                .unwrap_or_else(|| "basic".to_string()),
            cite_engine_type: doc
                .header
                .get("cite_engine_type")
                .unwrap_or_else(|| "default".to_string()),
            biblio_style: doc
                .header
                .get("biblio_style")
                .unwrap_or_else(|| "plain".to_string()),
            biblio_opts: doc.header.get("biblio_options").unwrap_or_default(),
            use_bibtopic: doc
                .header
                .get("use_bibtopic")
                .is_some_and(|v| v.trim() == "true"),
            math_indent: doc
                .header
                .get("is_math_indent")
                .is_some_and(|v| !matches!(v.trim(), "0" | "false")),
            math_indent_value: doc
                .header
                .get("math_indentation")
                .unwrap_or_else(|| "default".to_string()),
            math_numbering_side: doc
                .header
                .get("math_numbering_side")
                .unwrap_or_else(|| "default".to_string()),
            output_sync: doc
                .header
                .get("output_sync")
                .is_some_and(|v| !matches!(v.trim(), "0" | "false")),
            branches: {
                let mut branches = Vec::new();
                let mut current: Option<String> = None;
                let mut selected = false;
                for line in &doc.header.lines {
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("\\branch ") {
                        current = Some(rest.trim().to_string());
                        selected = false;
                    } else if current.is_some() && t.starts_with("\\selected ") {
                        selected = t.trim_start_matches("\\selected ").trim() == "true";
                    } else if t == "\\end_branch" {
                        if let Some(name) = current.take() {
                            branches.push((name, selected));
                        }
                    }
                }
                branches
            },
            non_tex_fonts: doc.header.use_non_tex_fonts(),
            preamble_text: doc.header.preamble(),
            input_encoding: doc
                .header
                .get("inputencoding")
                .map(|v| v.trim().trim_matches('"').to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "utf8".to_string()),
            font_encoding: doc
                .header
                .get("fontencoding")
                .map(|v| v.trim().trim_matches('"').to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "auto".to_string()),
            font_options: doc
                .header
                .get("font_options")
                .map(|v| v.trim().trim_matches('"').to_string())
                .unwrap_or_default(),
            font_sf_scale: doc
                .header
                .get("font_sf_scale")
                .unwrap_or_else(|| "100 100".to_string()),
            _font_tt_scale: doc
                .header
                .get("font_tt_scale")
                .unwrap_or_else(|| "100 100".to_string()),
            language_package: doc
                .header
                .get("language_package")
                .map(|v| v.trim().trim_matches('"').to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "default".to_string()),
            package_modes: doc
                .header
                .lines
                .iter()
                .filter_map(|line| {
                    let rest = line.trim().strip_prefix("\\use_package ")?;
                    let mut parts = rest.split_whitespace();
                    let name = parts.next()?.to_string();
                    let mode = parts.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(1);
                    Some((name, mode))
                })
                .collect(),
            macro_defs: Vec::new(),
        }
    }

    fn package_mode(&self, name: &str) -> u8 {
        self.package_modes.get(name).copied().unwrap_or(1)
    }

    fn run(&mut self, doc: &Document) {
        // Collect title, author and date from the leading document metadata blocks.
        for b in &doc.blocks {
            match b.layout.as_str() {
                "Title" if self.title.is_none() => self.title = Some(self.inlines(&b.runs)),
                "Author" if self.author.is_none() => self.author = Some(self.inlines(&b.runs)),
                "Date" if self.date.is_none() && !self.suppress_date => {
                    self.date = Some(self.inlines(&b.runs))
                }
                _ => {}
            }
        }
        let blocks: Vec<Block> = doc
            .blocks
            .iter()
            .filter(|b| {
                !(matches!(b.layout.as_str(), "Author" | "Date")
                    || (b.layout == "Title" && b.plain_text().trim().is_empty()))
            })
            .cloned()
            .collect();
        self.blocks(&blocks);
    }

    fn blocks(&mut self, blocks: &[Block]) {
        let mut i = 0usize;
        while i < blocks.len() {
            let b = &blocks[i];
            match b.layout.as_str() {
                "Itemize" | "Enumerate" | "Description" | "Labeling" => {
                    let env = list_env(&b.layout);
                    self.body.push_str(&format!("\\begin{{{env}}}\n"));
                    while i < blocks.len() && list_env(&blocks[i].layout) == env {
                        self.list_item(&blocks[i], env);
                        i += 1;
                    }
                    self.body.push_str(&format!("\\end{{{env}}}\n\n"));
                }
                "Quote" | "Quotation" => {
                    self.body.push_str("\\begin{quote}\n");
                    while i < blocks.len()
                        && matches!(blocks[i].layout.as_str(), "Quote" | "Quotation")
                    {
                        let text = self.inlines(&blocks[i].runs);
                        if !text.trim().is_empty() {
                            self.body.push_str(text.trim());
                            self.body.push_str("\n\n");
                        }
                        i += 1;
                    }
                    self.body.push_str("\\end{quote}\n\n");
                }
                "Verse" => {
                    self.body.push_str("\\begin{verse}\n");
                    while i < blocks.len() && blocks[i].layout == "Verse" {
                        let text = self.inlines(&blocks[i].runs);
                        self.body.push_str(text.trim());
                        self.body.push_str("\\\\\n");
                        i += 1;
                    }
                    self.body.push_str("\\end{verse}\n\n");
                }
                "Verbatim" | "LyX-Code" => {
                    self.uses.insert("verbatim");
                    self.body.push_str("\\begin{verbatim}\n");
                    while i < blocks.len()
                        && matches!(blocks[i].layout.as_str(), "Verbatim" | "LyX-Code")
                    {
                        self.body.push_str(&blocks[i].plain_text());
                        self.body.push('\n');
                        i += 1;
                    }
                    self.body.push_str("\\end{verbatim}\n\n");
                }
                "Abstract" => {
                    self.body.push_str("\\begin{abstract}\n");
                    while i < blocks.len() && blocks[i].layout == "Abstract" {
                        let text = self.inlines(&blocks[i].runs);
                        self.body.push_str(text.trim());
                        self.body.push_str("\n\n");
                        i += 1;
                    }
                    self.body.push_str("\\end{abstract}\n\n");
                }
                _ => {
                    self.block(b);
                    i += 1;
                }
            }
        }
    }

    fn list_item(&mut self, b: &Block, env: &str) {
        if env == "description" || env == "list" {
            let plain = b.plain_text();
            let split = plain.find(' ').unwrap_or(plain.len());
            let label = plain[..split].trim();
            let rest = plain[split..].trim_start();
            // Keep inline formatting in the description text when there is no label.
            if label.is_empty() {
                self.body.push_str("\\item ");
                let text = self.inlines(&b.runs);
                self.body.push_str(text.trim());
            } else if split == plain.len() {
                self.body.push_str(&format!("\\item[{{{}}}] ", esc(label)));
            } else {
                self.body.push_str(&format!("\\item[{{{}}}] ", esc(label)));
                // The remainder starts after the first plain space in the rendered text.
                let full = self.inlines(&b.runs);
                let rest_rendered = full.trim_start();
                if rest_rendered.starts_with(label) {
                    let after = rest_rendered[label.len()..].trim_start();
                    self.body.push_str(after);
                } else {
                    self.body.push_str(&esc(rest));
                }
            }
            self.body.push('\n');
        } else {
            self.body.push_str("\\item ");
            let text = self.inlines(&b.runs);
            self.body.push_str(text.trim());
            self.body.push('\n');
        }
        if !b.deeper.is_empty() {
            self.deeper(&b.deeper);
        }
    }

    fn deeper(&mut self, blocks: &[Block]) {
        for b in blocks {
            if matches!(
                b.layout.as_str(),
                "Itemize" | "Enumerate" | "Description" | "Labeling"
            ) {
                self.blocks(std::slice::from_ref(b));
            } else {
                let text = self.block_text(b);
                if !text.trim().is_empty() {
                    self.body.push('\n');
                    self.body.push_str(text.trim());
                    self.body.push_str("\n\n");
                }
                if !b.deeper.is_empty() {
                    self.deeper(&b.deeper);
                }
            }
        }
    }

    fn block_text(&mut self, b: &Block) -> String {
        match b.layout.as_str() {
            "Standard" | "Plain Layout" => format!("{}\n\n", self.inlines(&b.runs)),
            "Title" => {
                if !self.first_title_emitted {
                    self.first_title_emitted = true;
                    "\\maketitle\n\n".to_string()
                } else {
                    format!(
                        "\\begin{{center}}\\LARGE {} \\end{{center}}\n\n",
                        self.inlines(&b.runs)
                    )
                }
            }
            "Section" => format!("\\section{{{}}}\n\n", self.inlines(&b.runs)),
            "Section*" => format!("\\section*{{{}}}\n\n", self.inlines(&b.runs)),
            "Subsection" => format!("\\subsection{{{}}}\n\n", self.inlines(&b.runs)),
            "Subsection*" => format!("\\subsection*{{{}}}\n\n", self.inlines(&b.runs)),
            "Subsubsection" => format!("\\subsubsection{{{}}}\n\n", self.inlines(&b.runs)),
            "Subsubsection*" => format!("\\subsubsection*{{{}}}\n\n", self.inlines(&b.runs)),
            "Paragraph" => format!("\\paragraph{{{}}}\n\n", self.inlines(&b.runs)),
            "Paragraph*" => format!("\\paragraph*{{{}}}\n\n", self.inlines(&b.runs)),
            "Subparagraph" => format!("\\subparagraph{{{}}}\n\n", self.inlines(&b.runs)),
            "Subparagraph*" => format!("\\subparagraph*{{{}}}\n\n", self.inlines(&b.runs)),
            "Part" => format!("\\part{{{}}}\n\n", self.inlines(&b.runs)),
            "Chapter" => {
                let cmd = if self.is_book { "chapter" } else { "section" };
                format!("\\{cmd}{{{}}}\n\n", self.inlines(&b.runs))
            }
            "Chapter*" => {
                let cmd = if self.is_book { "chapter" } else { "section" };
                format!("\\{cmd}*{{{}}}\n\n", self.inlines(&b.runs))
            }
            "Bibliography" => format!("{}\n\n", self.inlines(&b.runs)),
            _ => format!("{}\n\n", self.inlines(&b.runs)),
        }
    }

    fn block(&mut self, b: &Block) {
        let mut text = self.block_text(b);
        if text.trim().is_empty() {
            return;
        }
        if b.props.iter().any(|p| p.trim() == "\\noindent")
            && matches!(b.layout.as_str(), "Standard" | "Plain Layout")
        {
            text = format!("\\noindent {}", text.trim_start());
        }
        let spacing = b
            .props
            .iter()
            .find_map(|p| p.trim().strip_prefix("\\paragraph_spacing ").map(str::trim))
            .unwrap_or("");
        if !matches!(spacing, "" | "single" | "default") {
            let factor = match spacing {
                "onehalf" => "1.25",
                "double" => "1.667",
                other => other,
            };
            text = format!("{{\\setstretch{{{factor}}}\n{}\n}}\n\n", text.trim_end());
        }
        let wrapped = match b.align {
            Align::Center => format!(
                "\\begin{{center}}\n{}\n\\end{{center}}\n\n",
                text.trim_end()
            ),
            Align::Right => format!(
                "\\begin{{flushright}}\n{}\n\\end{{flushright}}\n\n",
                text.trim_end()
            ),
            Align::Left => format!(
                "\\begin{{flushleft}}\n{}\n\\end{{flushleft}}\n\n",
                text.trim_end()
            ),
            Align::Default => text.clone(),
        };
        self.body.push_str(&wrapped);

        if !b.deeper.is_empty() {
            if b.is_list_item()
                || matches!(
                    b.layout.as_str(),
                    "Quote" | "Quotation" | "Verbatim" | "LyX-Code"
                )
            {
                self.deeper(&b.deeper);
            } else {
                self.blocks(&b.deeper);
            }
        }
    }

    fn inlines(&mut self, runs: &[Inline]) -> String {
        let mut out = String::new();
        for r in runs {
            out.push_str(&self.inline(r));
        }
        out
    }

    fn inline(&mut self, run: &Inline) -> String {
        match run {
            Inline::Text { text, fmt } => apply_fmt(fmt, &esc(text), self),
            Inline::SpecialChar { name, fmt } => {
                apply_fmt(fmt, &special_char_tex(name, self), self)
            }
            Inline::Formula { source } => formula_tex(source),
            Inline::Space { kind, length, .. } => space_tex(kind, length.as_deref()),
            Inline::Quotes { kind, .. } => quote_tex(kind).to_string(),
            Inline::Newline { kind } => match kind.as_str() {
                "linebreak" => "\\linebreak{}".to_string(),
                "newpage" => "\\newpage{}".to_string(),
                "pagebreak" => "\\pagebreak{}".to_string(),
                "nopagebreak" => "\\nopagebreak{}".to_string(),
                "clearpage" => "\\clearpage{}".to_string(),
                "cleardoublepage" => "\\cleardoublepage{}".to_string(),
                _ => "\\\\".to_string(),
            },
            Inline::Command(cmd) => command_tex(cmd, self),
            Inline::Graphics(g) => graphics_tex(g, self),
            Inline::Nested(n) => self.nested(n),
            Inline::Tabular { table } => self.table(table),
            Inline::Raw { lines, .. } => lines.join("\n"),
        }
    }

    fn nested(&mut self, n: &NestedInset) -> String {
        match n.name() {
            "Foot" => format!("\\footnote{{{}}}", self.nested_inline_text(&n.blocks)),
            "Marginal" => format!("\\marginpar{{{}}}", self.nested_inline_text(&n.blocks)),
            "Note" => {
                let text = self.nested_inline_text(&n.blocks);
                match n.variant() {
                    "Comment" => format!("\\begin{{comment}}\n{text}\n\\end{{comment}}"),
                    "Greyedout" => format!("\\textcolor{{gray}}{{{text}}}"),
                    _ => String::new(),
                }
            }
            "ERT" => ert_tex(&n.blocks),
            "Flex" => {
                let text = self.nested_inline_text(&n.blocks);
                match n.variant() {
                    "Emph" => format!("\\emph{{{text}}}"),
                    "Bold" => format!("\\textbf{{{text}}}"),
                    "Noun" => format!("\\textsc{{{text}}}"),
                    "Code" => format!("\\texttt{{{text}}}"),
                    "URL" => format!("\\url{{{}}}", text.trim()),
                    _ => text,
                }
            }
            "Box" => {
                let text = self.nested_inline_text(&n.blocks);
                let get = |key: &str| -> Option<String> {
                    n.opts.iter().find_map(|opt| {
                        let t = opt.trim();
                        t.strip_prefix(key)
                            .filter(|rest| rest.is_empty() || rest.starts_with(' '))
                            .map(|rest| rest.trim().trim_matches('"').to_string())
                    })
                };
                let width = get("width")
                    .filter(|v| !v.is_empty() && v != "0pt")
                    .map(|v| crate::model::lyx_length_to_tex(&v));
                let thickness = get("thickness").unwrap_or_default();
                let separation = get("separation").unwrap_or_default();
                let shadowsize = get("shadowsize").unwrap_or_default();
                let frame = get("framecolor").unwrap_or_else(|| "black".to_string());
                let background = get("backgroundcolor").unwrap_or_else(|| "none".to_string());
                let hor_pos = get("hor_pos").unwrap_or_else(|| "c".to_string());
                let colorbox = background != "none" || (frame != "black" && !frame.is_empty());
                let variant = n.variant();
                let raw = match variant {
                    "Boxed" => {
                        let mut body = if let Some(w) = &width {
                            if hor_pos == "c" || hor_pos.is_empty() {
                                format!("\\framebox[{w}]{{{text}}}")
                            } else {
                                format!("\\framebox[{w}][{hor_pos}]{{{text}}}")
                            }
                        } else {
                            format!("\\fbox{{{text}}}")
                        };
                        if colorbox {
                            let bg = if background == "none" {
                                "white"
                            } else {
                                &background
                            };
                            let inner = if let Some(w) = &width {
                                format!("\\parbox{{{w}}}{{{text}}}")
                            } else {
                                text.clone()
                            };
                            body = format!("\\fcolorbox{{{frame}}}{{{bg}}}{{{inner}}}");
                        }
                        body
                    }
                    "Framed" => {
                        self.uses.insert("framed");
                        let inner = if let Some(w) = &width {
                            format!("\\parbox{{{w}}}{{{text}}}")
                        } else {
                            text.clone()
                        };
                        format!("\\begin{{framed}}\n{inner}\n\\end{{framed}}")
                    }
                    "ovalbox" => {
                        self.uses.insert("fancybox");
                        format!("\\ovalbox{{{text}}}")
                    }
                    "Ovalbox" => {
                        self.uses.insert("fancybox");
                        format!("\\Ovalbox{{{text}}}")
                    }
                    "Shadowbox" => {
                        self.uses.insert("fancybox");
                        format!("\\shadowbox{{{text}}}")
                    }
                    "Shaded" => {
                        self.uses.insert("framed");
                        let inner = if background != "none" {
                            format!("\\colorbox{{{background}}}{{{text}}}")
                        } else if let Some(w) = &width {
                            format!("\\parbox{{{w}}}{{{text}}}")
                        } else {
                            text.clone()
                        };
                        format!("\\begin{{shaded}}\n{inner}\n\\end{{shaded}}")
                    }
                    "Doublebox" => {
                        self.uses.insert("fancybox");
                        format!("\\doublebox{{{text}}}")
                    }
                    _ => {
                        if colorbox {
                            let bg = if background == "none" {
                                "white"
                            } else {
                                &background
                            };
                            let inner = if let Some(w) = &width {
                                format!("\\parbox{{{w}}}{{{text}}}")
                            } else {
                                text.clone()
                            };
                            format!("\\fcolorbox{{{frame}}}{{{bg}}}{{{inner}}}")
                        } else if let Some(w) = &width {
                            format!("\\parbox{{{w}}}{{{text}}}")
                        } else {
                            text.clone()
                        }
                    }
                };
                let mut boxed_text = raw;
                if variant == "Framed"
                    && ((!thickness.is_empty() && thickness != "0.4pt")
                        || (!separation.is_empty() && separation != "3pt"))
                {
                    boxed_text = format!(
                        "{{\\FrameRule {}\n\\FrameSep {}\n{}}}",
                        if thickness.is_empty() {
                            "0.4pt"
                        } else {
                            &thickness
                        },
                        if separation.is_empty() {
                            "3pt"
                        } else {
                            &separation
                        },
                        boxed_text
                    );
                } else if variant != "Framed"
                    && !matches!(variant, "Shaded")
                    && ((!thickness.is_empty() && thickness != "0.4pt")
                        || (!separation.is_empty() && separation != "3pt"))
                {
                    boxed_text = format!(
                        "{{\\setlength{{\\fboxrule}}{{{}}}\\setlength{{\\fboxsep}}{{{}}}{}\n}}",
                        if thickness.is_empty() {
                            "0.4pt"
                        } else {
                            &thickness
                        },
                        if separation.is_empty() {
                            "3pt"
                        } else {
                            &separation
                        },
                        boxed_text
                    );
                }
                let _ = shadowsize;
                boxed_text
            }
            "Float" => {
                let mut placement = String::new();
                let mut alignment = String::new();
                let mut wide = false;
                let mut sideways = false;
                for opt in &n.opts {
                    let t = opt.trim();
                    if let Some(p) = t.strip_prefix("placement ") {
                        placement = match p.trim() {
                            "document" | "default" => String::new(),
                            "top" => "t".to_string(),
                            "bottom" => "b".to_string(),
                            "here" => "h".to_string(),
                            "here_definitely" => "H".to_string(),
                            "page" => "p".to_string(),
                            other => other.to_string(),
                        };
                    } else if let Some(v) = t.strip_prefix("alignment ") {
                        alignment = v.trim().to_string();
                    } else if let Some(v) = t.strip_prefix("wide ") {
                        wide = v.trim() == "true";
                    } else if let Some(v) = t.strip_prefix("sideways ") {
                        sideways = v.trim() == "true";
                    }
                }
                let base = if n.variant().starts_with("figure") {
                    "figure"
                } else {
                    "table"
                };
                let env = if sideways {
                    self.uses.insert("rotating");
                    format!("sideways{base}")
                } else if wide {
                    format!("{base}*")
                } else {
                    base.to_string()
                };
                let mut inner = self.nested_inline_text(&n.blocks);
                match alignment.as_str() {
                    "left" => inner = format!("\\begin{{flushleft}}\n{inner}\n\\end{{flushleft}}"),
                    "right" => {
                        inner = format!("\\begin{{flushright}}\n{inner}\n\\end{{flushright}}")
                    }
                    "center" => inner = format!("\\begin{{center}}\n{inner}\n\\end{{center}}"),
                    _ => {}
                }
                format!(
                    "\\begin{{{env}}}{}{}\n\\end{{{env}}}\n\n",
                    if placement.is_empty() {
                        String::new()
                    } else {
                        format!("[{placement}]")
                    },
                    inner
                )
            }
            "Caption" => format!("\\caption{{{}}}", self.nested_inline_text(&n.blocks)),
            "Info" => info_tex(n, &self.class),
            "Branch" => {
                let name = n.variant().trim();
                let selected = self
                    .branches
                    .iter()
                    .find(|(b, _)| b == name)
                    .map(|(_, s)| *s)
                    .unwrap_or(false);
                let inverted = n
                    .opts
                    .iter()
                    .any(|o| o.trim().starts_with("inverted ") && o.trim().ends_with('1'));
                if selected != inverted {
                    self.nested_inline_text(&n.blocks)
                } else {
                    String::new()
                }
            }
            "Wrap" => {
                self.uses.insert("wrapfig");
                let kind = if n.variant().starts_with("table") {
                    "table"
                } else {
                    "figure"
                };
                let mut lines = 0usize;
                let mut placement = "l".to_string();
                let mut overhang = String::new();
                let mut width = String::new();
                for opt in &n.opts {
                    let t = opt.trim();
                    if let Some(v) = t.strip_prefix("lines ") {
                        lines = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = t.strip_prefix("placement ") {
                        placement = v.trim().to_string();
                    } else if let Some(v) = t.strip_prefix("overhang ") {
                        overhang = v.trim().to_string();
                    } else if let Some(v) = t.strip_prefix("width ") {
                        width = v.trim().trim_matches('"').to_string();
                    }
                }
                let width = crate::model::lyx_length_to_tex(&width);
                let width = if width.is_empty() {
                    "\\linewidth".to_string()
                } else {
                    width
                };
                let over = crate::model::lyx_length_to_tex(&overhang);
                let mut args = String::new();
                if lines > 0 {
                    args.push_str(&format!("[{lines}]"));
                }
                args.push_str(&format!("{{{placement}}}"));
                if !matches!(overhang.trim(), "" | "0" | "0pt" | "0cm" | "0in") {
                    args.push_str(&format!("[{over}]"));
                }
                args.push_str(&format!("{{{width}}}"));
                let inner = self.nested_inline_text(&n.blocks);
                format!("\\begin{{wrap{kind}}}{args}%\n{inner}\n\\end{{wrap{kind}}}%\n")
            }
            "IPA" | "ipa" => {
                self.uses.insert("tipa");
                format!("\\textipa{{{}}}", self.nested_inline_text(&n.blocks))
            }
            "IPADeco" => {
                self.uses.insert("tipa");
                let text = self.nested_inline_text(&n.blocks);
                if n.variant().contains("toptiebar") {
                    format!("\\texttoptiebar{{{text}}}")
                } else {
                    format!("\\textbottomtiebar{{{text}}}")
                }
            }
            "script" | "Script" => {
                let text = self.nested_inline_text(&n.blocks);
                if n.variant() == "subscript" {
                    format!("\\textsubscript{{{text}}}")
                } else {
                    format!("\\textsuperscript{{{text}}}")
                }
            }
            "Preview" => self.nested_inline_text(&n.blocks),
            "listings" | "Listings" => {
                self.uses.insert("listings");
                let mut params = String::new();
                let mut inline = false;
                for opt in &n.opts {
                    let t = opt.trim();
                    if let Some(v) = t.strip_prefix("lstparams ") {
                        params = v.trim().trim_matches('"').to_string();
                    } else if let Some(v) = t.strip_prefix("inline ") {
                        inline = v.trim() == "true";
                    }
                }
                let code = n
                    .blocks
                    .iter()
                    .map(|b| self.inlines(&b.runs))
                    .collect::<Vec<_>>()
                    .join("\n");
                if inline {
                    if params.is_empty() {
                        format!("\\lstinline!{code}!")
                    } else {
                        format!("\\lstinline[{params}]!{code}!")
                    }
                } else if params.is_empty() {
                    format!("\\begin{{lstlisting}}\n{code}\n\\end{{lstlisting}}")
                } else {
                    format!("\\begin{{lstlisting}}[{params}]\n{code}\n\\end{{lstlisting}}")
                }
            }
            "External" | "external" => {
                let mut template = String::new();
                let mut filename = String::new();
                let mut extra = String::new();
                let mut rotate = String::new();
                let mut extra_options: Vec<String> = Vec::new();
                for line in n.opts.iter().chain(n.raw_body.iter()) {
                    let t = line.trim();
                    if let Some(v) = t.strip_prefix("template ") {
                        template = v.trim().to_string();
                    } else if let Some(v) = t.strip_prefix("filename ") {
                        filename = v.trim().trim_matches('"').to_string();
                    } else if let Some(v) = t.strip_prefix("extra ") {
                        let rest = v.trim();
                        if let Some(rest) = rest.strip_prefix("LaTeX ") {
                            extra = rest.trim().trim_matches('"').to_string();
                        } else {
                            extra = rest.trim_matches('"').to_string();
                        }
                    } else if let Some(v) = t.strip_prefix("option ") {
                        let opt = v.trim().trim_matches('"').to_string();
                        if !opt.is_empty() {
                            extra_options.push(opt);
                        }
                    } else if let Some(v) = t.strip_prefix("rotateAngle ") {
                        rotate = v.trim().to_string();
                    }
                }
                if template == "PDFPages" {
                    self.uses.insert("pdfpages");
                    let mut opts = Vec::new();
                    if !extra.trim().is_empty() {
                        opts.push(extra.trim().to_string());
                    }
                    if !rotate.is_empty() && rotate != "0" {
                        opts.push(format!("angle={rotate}"));
                    }
                    if opts.is_empty() {
                        format!("\\includepdf{{{filename}}}")
                    } else {
                        format!("\\includepdf[{}]{{{filename}}}", opts.join(","))
                    }
                } else {
                    self.uses.insert("graphics");
                    let mut opts = Vec::new();
                    if !extra.trim().is_empty() {
                        opts.push(extra.trim().to_string());
                    }
                    for opt in &extra_options {
                        if let Some((k, v)) = opt.split_once('=') {
                            match k.trim() {
                                "scale" => {
                                    if let Ok(s) = v.trim().parse::<f32>() {
                                        opts.push(format!("scale={s}"));
                                    }
                                }
                                "width" | "height" => {
                                    opts.push(format!("{}={}", k.trim(), v.trim()));
                                }
                                _ => opts.push(opt.clone()),
                            }
                        } else {
                            opts.push(opt.clone());
                        }
                    }
                    if !rotate.is_empty() && rotate != "0" {
                        opts.push(format!("angle={rotate}"));
                    }
                    if opts.is_empty() {
                        format!("\\includegraphics{{{filename}}}")
                    } else {
                        format!("\\includegraphics[{}]{{{filename}}}", opts.join(","))
                    }
                }
            }
            "FormulaMacro" => {
                let def = n
                    .raw_body
                    .iter()
                    .chain(n.opts.iter())
                    .map(|l| l.trim())
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                if !def.is_empty() {
                    self.macro_defs.push(def.clone());
                }
                String::new()
            }
            "Phantom" => {
                let text = self.nested_inline_text(&n.blocks);
                match n.variant() {
                    "HPhantom" => format!("\\hphantom{{{text}}}"),
                    "VPhantom" => format!("\\vphantom{{{text}}}"),
                    _ => format!("\\phantom{{{text}}}"),
                }
            }
            "VSpace" => vspace_tex(&n.variant()),
            "FloatList" => match n.variant().trim() {
                "figure" => "\\listoffigures".to_string(),
                "table" => "\\listoftables".to_string(),
                "listing" | "listings" => {
                    self.uses.insert("listings");
                    "\\lstlistoflistings".to_string()
                }
                other => format!("\\listof{{{other}}}{{List of {other}s}}"),
            },
            "Index" => {
                let mut index_name = "idx".to_string();
                let mut range = "none".to_string();
                let mut pagefmt = "default".to_string();
                for opt in &n.opts {
                    let t = opt.trim();
                    if let Some(v) = t.strip_prefix("range ") {
                        range = v.trim().to_string();
                    } else if let Some(v) = t.strip_prefix("pageformat ") {
                        pagefmt = v.trim().to_string();
                    }
                }
                let mut main = String::new();
                let mut sortkey: Option<String> = None;
                let mut subentries: Vec<String> = Vec::new();
                let mut see: Option<String> = None;
                let mut seealsos: Vec<String> = Vec::new();
                for b in &n.blocks {
                    for r in &b.runs {
                        match r {
                            Inline::Text { text, .. } => main.push_str(text),
                            Inline::Nested(macro_inset) if macro_inset.name() == "IndexMacro" => {
                                let value = macro_inset
                                    .blocks
                                    .iter()
                                    .map(|blk| self.inlines(&blk.runs))
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                match macro_inset.variant() {
                                    "sortkey" => sortkey = Some(value.trim().to_string()),
                                    "subentry" => subentries.push(value.trim().to_string()),
                                    "see" => see = Some(value.trim().to_string()),
                                    "seealso" => seealsos.push(value.trim().to_string()),
                                    _ => {}
                                }
                            }
                            other => main.push_str(&self.inline(other)),
                        }
                    }
                }
                let main = main.trim().to_string();
                let mut body = if let Some(key) = sortkey.filter(|k| !k.is_empty()) {
                    format!("{key}@{main}")
                } else {
                    main
                };
                for sub in subentries {
                    body.push('!');
                    body.push_str(&sub);
                }
                let mut cmd = String::new();
                if let Some(se) = see.filter(|s| !s.is_empty()) {
                    cmd.push_str(&format!("see{{{se}}}"));
                } else if !seealsos.is_empty() {
                    cmd.push_str(&format!("seealso{{{}}}", seealsos.join(",")));
                } else if pagefmt != "default" && !pagefmt.is_empty() {
                    cmd.push_str(&pagefmt);
                }
                if range != "none" && !range.is_empty() {
                    match range.as_str() {
                        "start" => cmd.push('('),
                        "end" => cmd.push(')'),
                        _ => {}
                    }
                }
                if !cmd.is_empty() {
                    body.push('|');
                    body.push_str(&cmd);
                }
                if let Some(idx) = n.kind.split_whitespace().nth(1) {
                    index_name = idx.to_string();
                }
                if index_name != "idx" {
                    self.uses.insert("splitidx");
                    format!("\\sindex[{index_name}]{{{body}}}")
                } else {
                    format!("\\index{{{body}}}")
                }
            }
            "Argument" => self.nested_inline_text(&n.blocks),
            _ => self.nested_inline_text(&n.blocks),
        }
    }

    fn nested_inline_text(&mut self, blocks: &[Block]) -> String {
        let mut parts = Vec::new();
        for b in blocks {
            parts.push(self.inlines(&b.runs));
        }
        parts.join("\n\n")
    }

    fn table(&mut self, table: &Table) -> String {
        self.uses.insert("multirow");
        self.uses.insert("array");
        let booktabs = table.is_booktabs();
        let longtable = table.is_longtable();
        let rotate: i32 = tag_value(&table.features, "rotate")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let cols = table.cols();
        let has_varwidth = (0..cols).any(|c| table.column_is_varwidth(c));
        let mut spec = String::new();
        for c in 0..cols {
            let col = table.columns.get(c).map(String::as_str).unwrap_or("");
            let align = tag_value(col, "alignment").unwrap_or_else(|| "center".to_string());
            let valign = tag_value(col, "valignment").unwrap_or_else(|| "top".to_string());
            let width = tag_value(col, "width").unwrap_or_default();
            let varwidth = table.column_is_varwidth(c);
            let left_border = table
                .rows
                .first()
                .and_then(|r| r.get(c))
                .and_then(|cell| tag_value(&cell.open_tag, "leftline"))
                .as_deref()
                == Some("true");
            if left_border && !booktabs {
                spec.push('|');
            }
            if varwidth {
                let prefix = match align.as_str() {
                    "left" | "block" => ">{\\raggedright\\arraybackslash}",
                    "right" | "decimal" => ">{\\raggedleft\\arraybackslash}",
                    "center" => ">{\\centering\\arraybackslash}",
                    _ => "",
                };
                spec.push_str(&format!("{prefix}X"));
            } else if !matches!(width.as_str(), "" | "0pt" | "0bp" | "0cm" | "0in") {
                let prefix = match align.as_str() {
                    "left" | "block" => ">{\\raggedright\\arraybackslash}",
                    "right" | "decimal" => ">{\\raggedleft\\arraybackslash}",
                    "center" => ">{\\centering\\arraybackslash}",
                    _ => "",
                };
                let column_type = match valign.as_str() {
                    "middle" => 'm',
                    "bottom" => 'b',
                    _ => 'p',
                };
                spec.push_str(&format!(
                    "{prefix}{column_type}{{{}}}",
                    crate::model::lyx_length_to_tex(&width)
                ));
            } else {
                match align.as_str() {
                    "left" => spec.push('l'),
                    "right" => spec.push('r'),
                    "decimal" => spec.push_str("r@{.}l"),
                    "block" | "center" => spec.push('c'),
                    _ => spec.push('l'),
                }
            }
        }
        if !booktabs {
            let right_border = table
                .rows
                .first()
                .and_then(|r| r.get(cols.saturating_sub(1)))
                .and_then(|cell| tag_value(&cell.open_tag, "rightline"))
                .as_deref()
                == Some("true");
            if right_border {
                spec.push('|');
            }
        }
        if spec.is_empty() {
            spec.push('c');
        }
        if booktabs {
            self.uses.insert("booktabs");
        }
        let table_width = tag_value(&table.features, "tabularwidth")
            .filter(|v| !v.trim().is_empty())
            .map(|v| crate::model::lyx_length_to_tex(&v))
            .unwrap_or_else(|| "\\linewidth".to_string());
        let env = if longtable && has_varwidth {
            self.uses.insert("xltabular");
            "xltabular"
        } else if longtable {
            self.uses.insert("longtable");
            "longtable"
        } else if has_varwidth {
            self.uses.insert("tabularx");
            "tabularx"
        } else {
            "tabular"
        };
        let mut out = if matches!(env, "tabularx" | "xltabular") {
            format!("\\begin{{{env}}}{{{table_width}}}{{{spec}}}\n")
        } else {
            format!("\\begin{{{env}}}{{{spec}}}\n")
        };
        let rows = table.rows.len();
        for (ri, row) in table.rows.iter().enumerate() {
            if booktabs {
                if ri == 0 {
                    out.push_str("\\toprule\n");
                } else {
                    out.push_str("\\midrule\n");
                }
            } else {
                let has_top = row
                    .iter()
                    .any(|cell| tag_value(&cell.open_tag, "topline").as_deref() == Some("true"));
                let prev_bottom = ri > 0
                    && table.rows.get(ri - 1).is_some_and(|prev| {
                        prev.iter().any(|cell| {
                            tag_value(&cell.open_tag, "bottomline").as_deref() == Some("true")
                        })
                    });
                if has_top || prev_bottom {
                    out.push_str("\\hline\n");
                }
            }
            let mut cells: Vec<String> = Vec::new();
            let mut c = 0usize;
            while c < cols {
                let Some(cell) = row.get(c) else {
                    c += 1;
                    continue;
                };
                let mcol = tag_value(&cell.open_tag, "multicolumn");
                if mcol.as_deref() == Some("2") {
                    c += 1;
                    continue;
                }
                let mut col_span = 1usize;
                if mcol.as_deref() == Some("1") {
                    while c + col_span < cols
                        && row
                            .get(c + col_span)
                            .and_then(|next| tag_value(&next.open_tag, "multicolumn"))
                            .as_deref()
                            == Some("2")
                    {
                        col_span += 1;
                    }
                }
                let mrow = tag_value(&cell.open_tag, "multirow");
                let mut text = String::new();
                if mrow.as_deref() != Some("4") {
                    for (j, b) in cell.blocks.iter().enumerate() {
                        if j > 0 {
                            text.push_str(" \\par ");
                        }
                        text.push_str(self.inlines(&b.runs).trim());
                    }
                    if mrow.as_deref() == Some("3") {
                        let mut span_rows = 1usize;
                        let mut rr = ri + 1;
                        while rr < rows
                            && table
                                .rows
                                .get(rr)
                                .and_then(|r| r.get(c))
                                .and_then(|next| tag_value(&next.open_tag, "multirow"))
                                .as_deref()
                                == Some("4")
                        {
                            span_rows += 1;
                            rr += 1;
                        }
                        text = format!("\\multirow{{{span_rows}}}{{*}}{{{text}}}");
                    }
                    if mcol.as_deref() == Some("1") {
                        let align = tag_value(&cell.open_tag, "alignment")
                            .unwrap_or_else(|| "c".to_string());
                        let align = match align.as_str() {
                            "left" | "block" => "l",
                            "right" | "decimal" => "r",
                            _ => "c",
                        };
                        text = format!("\\multicolumn{{{col_span}}}{{{align}}}{{{text}}}");
                    }
                }
                if let Some(rot) = tag_value(&cell.open_tag, "rotate") {
                    if let Ok(deg) = rot.trim().parse::<i32>() {
                        if deg != 0 {
                            self.uses.insert("graphics");
                            text = format!("\\rotatebox[origin=c]{{{deg}}}{{{text}}}");
                        }
                    }
                }
                cells.push(text);
                c += col_span;
            }
            out.push_str(&cells.join(" & "));
            out.push_str(" \\\\\n");
            for (attr, marker) in [
                ("endfirsthead", "\\endfirsthead\n"),
                ("endhead", "\\endhead\n"),
                ("endfoot", "\\endfoot\n"),
                ("endlastfoot", "\\endlastfoot\n"),
            ] {
                if table.row_has_attr(ri, attr) {
                    out.push_str(marker);
                }
            }
        }
        if booktabs {
            out.push_str("\\bottomrule\n");
        } else if rows > 0 {
            let has_bottom = table.rows.last().is_some_and(|row| {
                row.iter()
                    .any(|cell| tag_value(&cell.open_tag, "bottomline").as_deref() == Some("true"))
            });
            if has_bottom {
                out.push_str("\\hline\n");
            }
        }
        out.push_str(&format!("\\end{{{env}}}\n"));
        if rotate != 0 {
            self.uses.insert("graphics");
            out = format!("\\rotatebox{{{rotate}}}{{\n{out}}}");
        }
        out
    }

    fn finish(self) -> String {
        let mut out = String::new();
        out.push_str(
            "% Created by LaTeXCraft (https://github.com/tizbac/latexcraft), LyX-compatible.\n",
        );
        out.push_str(&self.document_class_real());
        if self.output_sync {
            out.push_str("\\synctex=1\n");
        }
        if self.use_microtype {
            out.push_str("\\usepackage{microtype}\n");
        }
        match self.font_default_family.trim() {
            "sans" => out.push_str("\\renewcommand{\\familydefault}{\\sfdefault}\n"),
            "typewriter" => out.push_str("\\renewcommand{\\familydefault}{\\ttdefault}\n"),
            "roman" => out.push_str("\\renewcommand{\\familydefault}{\\rmdefault}\n"),
            _ => {}
        }
        let has_geometry = (self.use_geometry
            && (self.margin_left.is_some()
                || self.margin_right.is_some()
                || self.margin_top.is_some()
                || self.margin_bottom.is_some()
                || self.headheight.is_some()
                || self.headsep.is_some()
                || self.footskip.is_some()
                || self.columnsep.is_some()))
            || self.paper_width.is_some()
            || self.paper_height.is_some();
        if has_geometry {
            let mut geom_opts = Vec::new();
            if self.orientation == "landscape" {
                geom_opts.push("landscape".to_string());
            }
            if let Some(opt) = paper_option_name(&self.paper_size) {
                geom_opts.push(opt.to_string());
            }
            if let Some(w) = &self.paper_width {
                geom_opts.push(format!("paperwidth={}", w.trim()));
            }
            if let Some(h) = &self.paper_height {
                geom_opts.push(format!("paperheight={}", h.trim()));
            }
            if geom_opts.is_empty() {
                out.push_str("\\usepackage{geometry}\n");
            } else {
                out.push_str(&format!(
                    "\\usepackage[{}]{{geometry}}\n",
                    geom_opts.join(",")
                ));
            }
            let mut parts = Vec::new();
            if let Some(v) = &self.margin_top {
                parts.push(format!("tmargin={}", v.trim()));
            }
            if let Some(v) = &self.margin_bottom {
                parts.push(format!("bmargin={}", v.trim()));
            }
            if let Some(v) = &self.margin_left {
                parts.push(format!("lmargin={}", v.trim()));
            }
            if let Some(v) = &self.margin_right {
                parts.push(format!("rmargin={}", v.trim()));
            }
            if let Some(v) = &self.headheight {
                parts.push(format!("headheight={}", v.trim()));
            }
            if let Some(v) = &self.headsep {
                parts.push(format!("headsep={}", v.trim()));
            }
            if let Some(v) = &self.footskip {
                parts.push(format!("footskip={}", v.trim()));
            }
            if let Some(v) = &self.columnsep {
                parts.push(format!("columnsep={}", v.trim()));
            }
            if !parts.is_empty() {
                out.push_str(&format!("\\geometry{{{}}}\n", parts.join(",")));
            }
        }
        match self.spacing.trim() {
            "onehalf" | "onehalfspacing" => {
                out.push_str("\\usepackage{setspace}\n\\onehalfspacing\n");
            }
            "double" | "doublespacing" => {
                out.push_str("\\usepackage{setspace}\n\\doublespacing\n");
            }
            "other" => {
                out.push_str("\\usepackage{setspace}\n");
            }
            _ => {}
        }
        if self.body.contains("\\setstretch") && !out.contains("\\usepackage{setspace}") {
            out.push_str("\\usepackage{setspace}\n");
        }
        if self.non_tex_fonts {
            if self.font_options.trim().is_empty() {
                out.push_str("\\usepackage{fontspec}\n");
            } else {
                out.push_str(&format!(
                    "\\usepackage[{}]{{fontspec}}\n",
                    self.font_options.trim()
                ));
            }
            if let Ok(scale) = self
                .font_sf_scale
                .split_whitespace()
                .next()
                .unwrap_or("100")
                .parse::<f32>()
                && (scale - 100.0).abs() > 0.01
            {
                out.push_str(&format!(
                    "\\defaultfontfeatures{{Scale={}}}\n",
                    scale / 100.0
                ));
            }
        } else {
            let fenc = if matches!(self.font_encoding.trim(), "" | "auto") {
                "T1"
            } else {
                self.font_encoding.trim()
            };
            out.push_str(&format!("\\usepackage[{fenc}]{{fontenc}}\n"));
            let ienc = if self.input_encoding.trim().is_empty() {
                "utf8"
            } else {
                self.input_encoding.trim()
            };
            if ienc != "utf8" || fenc != "T1" {
                out.push_str(&format!("\\usepackage[{ienc}]{{inputenc}}\n"));
            }
        }
        let math_mode = self.package_mode("amsmath");
        if math_mode != 0 {
            let sym_mode = self.package_mode("amssymb");
            if sym_mode == 0 {
                out.push_str("\\usepackage{amsmath}\n");
            } else {
                out.push_str("\\usepackage{amsmath,amssymb}\n");
            }
        } else if self.package_mode("amssymb") != 0 {
            out.push_str("\\usepackage{amssymb}\n");
        }
        for (pkg, _) in [
            ("cancel", "cancel"),
            ("esint", "esint"),
            ("mathdots", "mathdots"),
            ("mathtools", "mathtools"),
            ("mhchem", "mhchem"),
            ("stackrel", "stackrel"),
            ("stmaryrd", "stmaryrd"),
            ("undertilde", "undertilde"),
        ] {
            if self.package_mode(pkg) == 2 {
                out.push_str(&format!("\\usepackage{{{pkg}}}\n"));
            }
        }
        if self.uses.contains("graphics") || self.body.contains("\\includegraphics") {
            out.push_str("\\usepackage{graphicx}\n");
        }
        if self.uses.contains("pdfpages") || self.body.contains("\\includepdf") {
            out.push_str("\\usepackage{pdfpages}\n");
        }
        if self.body.contains("\\textcolor") || self.body.contains("\\color") {
            out.push_str("\\usepackage{xcolor}\n");
        }
        if self.body.contains("\\sout")
            || self.body.contains("\\uline")
            || self.body.contains("\\uuline")
            || self.body.contains("\\uwave")
            || self.body.contains("\\xout")
        {
            out.push_str("\\usepackage[normalem]{ulem}\n");
        }
        if self.uses.contains("multirow") {
            out.push_str("\\usepackage{multirow}\n");
            out.push_str("\\usepackage{array}\n");
        }
        if self.uses.contains("splitidx") {
            out.push_str("\\usepackage{splitidx}\n");
        }
        if self.uses.contains("nomencl") {
            out.push_str("\\usepackage{nomencl}\n");
            out.push_str("\\makenomenclature\n");
        }
        if self.uses.contains("tipa") {
            out.push_str("\\usepackage{tipa}\n");
        }
        if self.uses.contains("rotating") {
            out.push_str("\\usepackage{rotating}\n");
        }
        if self.uses.contains("booktabs") {
            out.push_str("\\usepackage{booktabs}\n");
        }
        if self.uses.contains("longtable") {
            out.push_str("\\usepackage{longtable}\n");
        }
        if self.uses.contains("tabularx") {
            out.push_str("\\usepackage{tabularx}\n");
        }
        if self.uses.contains("xltabular") {
            out.push_str("\\usepackage{xltabular}\n");
        }
        if self.uses.contains("fancybox") {
            out.push_str("\\usepackage{fancybox}\n");
        }
        if self.uses.contains("wrapfig") || self.body.contains("\\begin{wrapfigure}") {
            out.push_str("\\usepackage{wrapfig}\n");
        }
        if self.uses.contains("framed") {
            out.push_str("\\usepackage{color}\n");
            out.push_str("\\usepackage{framed}\n");
        }
        if !self.uses.contains("framed") && self.body.contains("\\begin{shaded}") {
            out.push_str("\\usepackage{color}\n");
            out.push_str("\\usepackage{framed}\n");
        }
        if self.uses.contains("listings") || self.body.contains("\\lstinputlisting") {
            out.push_str("\\usepackage{listings}\n");
        }
        if self.body.contains("\\begin{comment}") {
            out.push_str("\\usepackage{comment}\n");
        }
        if self.uses.contains("prettyref") || self.body.contains("\\prettyref{") {
            out.push_str("\\usepackage{prettyref}\n");
        }
        if self.body.contains("\\vref{") || self.body.contains("\\vpageref{") {
            out.push_str("\\usepackage{varioref}\n");
        }
        out.push_str("\\usepackage{hyperref}\n");
        match self.language_package.trim() {
            "none" | "off" => {}
            "polyglossia" => {
                let lang = self.lang.trim();
                out.push_str("\\usepackage{polyglossia}\n");
                if !lang.is_empty() && lang != "english" {
                    out.push_str(&format!("\\setdefaultlanguage{{{lang}}}\n"));
                } else {
                    out.push_str("\\setdefaultlanguage{english}\n");
                }
            }
            _ => {
                if let Some(lang) = self.babel_language_real() {
                    out.push_str(&format!("\\usepackage[{lang}]{{babel}}\n"));
                }
            }
        }
        out.push_str("\\providecommand{\\LyX}{LyX}\n");
        out.push_str("\\providecommand{\\lyxarrow}{\\ensuremath{\\triangleright}}\n");
        out.push_str("\\providecommand{\\LyXZeroWidthSpace}{\\hspace{0pt}}\n");
        for def in &self.macro_defs {
            out.push_str(def);
            if !def.ends_with('\n') {
                out.push('\n');
            }
        }
        out.push_str("\\providecommand{\\tabularnewline}{\\\\}\n");
        match self.cite_engine.trim() {
            "natbib" => {
                let mut opts = Vec::new();
                if !self.biblio_opts.trim().is_empty() {
                    opts.push(self.biblio_opts.trim().to_string());
                }
                match self.cite_engine_type.trim() {
                    "numerical" | "authornumber" => opts.push("numbers".to_string()),
                    "authoryear" => opts.push("authoryear".to_string()),
                    _ => {}
                }
                if opts.is_empty() {
                    out.push_str("\\usepackage{natbib}\n");
                } else {
                    out.push_str(&format!("\\usepackage[{}]{{natbib}}\n", opts.join(",")));
                }
            }
            "biblatex" | "biblatex-natbib" => {
                let mut opts = Vec::new();
                let style = self.biblio_style.trim();
                if !style.is_empty() && style != "plain" && style != "default" {
                    opts.push(format!("style={style}"));
                }
                if !self.biblio_opts.trim().is_empty() {
                    opts.push(self.biblio_opts.trim().to_string());
                }
                if opts.is_empty() {
                    out.push_str("\\usepackage{biblatex}\n");
                } else {
                    out.push_str(&format!("\\usepackage[{}]{{biblatex}}\n", opts.join(",")));
                }
            }
            "jurabib" => out.push_str("\\usepackage{jurabib}\n"),
            _ => {}
        }
        if self.use_bibtopic || self.body.contains("\\begin{btSect}") {
            out.push_str("\\usepackage{bibtopic}\n");
        }
        let psep = if self.paragraph_sep.trim() == "skip" {
            "skip"
        } else {
            "indent"
        };
        if psep == "skip" {
            out.push_str("\\setlength{\\parindent}{0pt}\n");
            let skip = match self.defskip.trim() {
                "smallskip" => "0.5\\baselineskip",
                "bigskip" => "1.5\\baselineskip",
                "halfline" => "0.5\\baselineskip",
                "fullline" => "\\baselineskip",
                "medskip" | "" => "\\medskipamount",
                other => other,
            };
            out.push_str(&format!("\\setlength{{\\parskip}}{{{skip}}}\n"));
        } else if !matches!(self.paragraph_indent.trim(), "" | "default") {
            out.push_str(&format!(
                "\\setlength{{\\parindent}}{{{}}}\n",
                self.paragraph_indent.trim()
            ));
        }
        if self.math_indent {
            let indent = match self.math_indent_value.trim() {
                "" | "default" => "2em",
                other => other,
            };
            out.push_str(&format!("\\setlength{{\\mathindent}}{{{indent}}}\n"));
        }
        if !matches!(self.pagestyle.trim(), "" | "default") {
            out.push_str(&format!("\\pagestyle{{{}}}\n", self.pagestyle.trim()));
        }
        if let Some(pre) = &self.preamble_text {
            if !pre.trim().is_empty() {
                out.push_str(pre);
                if !pre.ends_with('\n') {
                    out.push('\n');
                }
            }
        }
        if let Some(t) = &self.title {
            out.push_str(&format!("\\title{{{}}}\n", t.trim()));
        }
        if let Some(a) = &self.author {
            out.push_str(&format!("\\author{{{}}}\n", a.trim()));
        }
        if let Some(d) = &self.date {
            out.push_str(&format!("\\date{{{}}}\n", d.trim()));
        } else if self.title.is_some() {
            out.push_str("\\date{}\n");
        }
        out.push_str("\n\\begin{document}\n\n");
        if !self.secnumdepth.trim().is_empty() && self.secnumdepth.trim() != "3" {
            out.push_str(&format!(
                "\\setcounter{{secnumdepth}}{{{}}}\n",
                self.secnumdepth.trim()
            ));
        }
        if !self.tocdepth.trim().is_empty() && self.tocdepth.trim() != "3" {
            out.push_str(&format!(
                "\\setcounter{{tocdepth}}{{{}}}\n",
                self.tocdepth.trim()
            ));
        }
        if !self.justified {
            out.push_str("\\raggedright\n");
        }
        if self.title.is_some() && !self.first_title_emitted {
            out.push_str("\\maketitle\n\n");
        }
        out.push_str(self.body.trim_end());
        out.push_str("\n\n\\end{document}\n");
        out
    }

    fn document_class_real(&self) -> String {
        let mut opts = self.class_options.clone();
        if self.font_size != "default" && !opts.iter().any(|o| o.ends_with("pt")) {
            if matches!(self.font_size.as_str(), "10" | "11" | "12") {
                opts.push(format!("{}pt", self.font_size));
            }
        }
        let has_geometry = (self.use_geometry
            && (self.margin_left.is_some()
                || self.margin_right.is_some()
                || self.margin_top.is_some()
                || self.margin_bottom.is_some()
                || self.headheight.is_some()
                || self.headsep.is_some()
                || self.footskip.is_some()
                || self.columnsep.is_some()))
            || self.paper_width.is_some()
            || self.paper_height.is_some();
        if !has_geometry {
            if let Some(opt) = paper_option_name(&self.paper_size) {
                opts.push(opt.to_string());
            }
            if self.orientation == "landscape" {
                opts.push("landscape".to_string());
            }
        }
        if self.sides.trim() == "2" && !opts.iter().any(|o| o == "twoside") {
            opts.push("twoside".to_string());
        }
        if self.math_numbering_side.trim() == "left" && !opts.iter().any(|o| o == "leqno") {
            opts.push("leqno".to_string());
        }
        if opts.is_empty() {
            format!("\\documentclass{{{}}}\n", self.class)
        } else {
            format!("\\documentclass[{}]{{{}}}\n", opts.join(","), self.class)
        }
    }

    fn babel_language_real(&self) -> Option<String> {
        let lang = self.lang.trim();
        if lang.is_empty() || lang == "english" || lang == "english (USA)" {
            return None;
        }
        const KNOWN: &[&str] = &[
            "italian",
            "french",
            "german",
            "spanish",
            "portuguese",
            "russian",
            "dutch",
            "polish",
            "swedish",
            "norwegian",
            "danish",
            "finnish",
            "czech",
            "slovak",
            "greek",
            "turkish",
            "catalan",
            "romanian",
            "hungarian",
            "croatian",
            "serbian",
            "ukrainian",
            "arabic",
            "hebrew",
            "japanese",
        ];
        KNOWN.contains(&lang).then(|| lang.to_string())
    }
}

fn paper_option_name(size: &str) -> Option<&'static str> {
    Some(match size.trim() {
        "a0" => "a0paper",
        "a1" => "a1paper",
        "a2" => "a2paper",
        "a3" => "a3paper",
        "a4" => "a4paper",
        "a5" => "a5paper",
        "a6" => "a6paper",
        "b0" => "b0paper",
        "b1" => "b1paper",
        "b2" => "b2paper",
        "b3" => "b3paper",
        "b4" => "b4paper",
        "b5" => "b5paper",
        "b6" => "b6paper",
        "c0" => "c0paper",
        "c1" => "c1paper",
        "c2" => "c2paper",
        "c3" => "c3paper",
        "c4" => "c4paper",
        "c5" => "c5paper",
        "c6" => "c6paper",
        "b0j" | "jisb0" => "b0j",
        "b1j" | "jisb1" => "b1j",
        "b2j" | "jisb2" => "b2j",
        "b3j" | "jisb3" => "b3j",
        "b4j" | "jisb4" => "b4j",
        "b5j" | "jisb5" => "b5j",
        "b6j" | "jisb6" => "b6j",
        "letter" => "letterpaper",
        "legal" => "legalpaper",
        "executive" => "executivepaper",
        "custom" | "default" => return None,
        _ => return None,
    })
}

fn list_env(layout: &str) -> &'static str {
    match layout {
        "Itemize" => "itemize",
        "Enumerate" => "enumerate",
        "Description" => "description",
        "Labeling" => "list",
        _ => "",
    }
}

fn apply_fmt(fmt: &CharFmt, content: &str, ex: &mut Exporter) -> String {
    if content.is_empty() {
        return String::new();
    }
    let mut out = content.to_string();
    if fmt.strikeout || fmt.xout {
        ex.uses.insert("ulem");
        out = format!("\\sout{{{out}}}");
    }
    if fmt.uuline {
        ex.uses.insert("ulem");
        out = format!("\\uuline{{{out}}}");
    }
    if fmt.uwave {
        ex.uses.insert("ulem");
        out = format!("\\uwave{{{out}}}");
    }
    if fmt.underline() {
        out = format!("\\underline{{{out}}}");
    }
    if fmt.smallcaps() {
        out = format!("\\textsc{{{out}}}");
    }
    if fmt.italic() {
        out = format!("\\emph{{{out}}}");
    }
    if fmt.bold() {
        out = format!("\\textbf{{{out}}}");
    }
    if fmt.typewriter() {
        out = format!("\\texttt{{{out}}}");
    } else if fmt.sans() {
        out = format!("\\textsf{{{out}}}");
    }
    if !fmt.color.is_empty() {
        let c = fmt.color.trim();
        if c.starts_with('#') {
            let hex = c.trim_start_matches('#');
            if hex.len() >= 6 {
                out = format!("\\textcolor[HTML]{{{}}}{{{out}}}", &hex[..6]);
            } else {
                out = format!("\\textcolor{{black}}{{{out}}}");
            }
        } else if matches!(
            c,
            "red" | "blue" | "green" | "black" | "white" | "yellow" | "cyan" | "magenta"
        ) {
            out = format!("\\textcolor{{{c}}}{{{out}}}");
        } else {
            out = format!("\\textcolor{{black}}{{{out}}}");
        }
    }
    let lang = fmt.lang.trim();
    if !lang.is_empty() && !matches!(lang, "default" | "english" | "english (USA)") {
        out = format!("\\foreignlanguage{{{lang}}}{{{out}}}");
    }
    out
}

fn formula_tex(source: &str) -> String {
    let s = source.trim();
    if s.starts_with('$')
        || s.starts_with("\\(")
        || s.starts_with("\\[")
        || s.starts_with("\\begin")
        || s.starts_with("$$")
    {
        s.to_string()
    } else {
        format!("${s}$")
    }
}

fn special_char_tex(name: &str, ex: &mut Exporter) -> String {
    match name {
        "LyX" => "\\LyX{}".to_string(),
        "LaTeX" => "\\LaTeX{}".to_string(),
        "TeX" => "\\TeX{}".to_string(),
        "LaTeX2e" => "\\LaTeX2e{}".to_string(),
        "menuseparator" => "\\lyxarrow{}".to_string(),
        "ldots" => "\\ldots{}".to_string(),
        "endofsentence" => "\\@.".to_string(),
        "softhyphen" | "hyphenation" => "\\-".to_string(),
        "breakableslash" => "\\slash{}".to_string(),
        "allowbreak" => "\\LyXZeroWidthSpace{}".to_string(),
        "ligaturebreak" => "\\textcompwordmark{}".to_string(),
        "nobreakdash" => "\\mbox{-}".to_string(),
        _ => {
            let _ = ex;
            String::new()
        }
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn current_datetime() -> ((i64, u32, u32), (u32, u32, u32)) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400) as u32;
    (
        civil_from_days(days),
        (rem / 3600, (rem % 3600) / 60, rem % 60),
    )
}

fn format_date(parts: (i64, u32, u32), style: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (y, m, d) = parts;
    match style {
        "short" => format!("{:02}/{:02}/{:02}", m, d, y % 100),
        "long" | "loclong" => {
            format!(
                "{} {}, {}",
                MONTHS[(m as usize).saturating_sub(1).min(11)],
                d,
                y
            )
        }
        "locmedium" => format!(
            "{} {}, {}",
            &MONTHS[(m as usize).saturating_sub(1).min(11)]
                [..4.min(MONTHS[(m as usize).saturating_sub(1).min(11)].len())],
            d,
            y
        ),
        _ => format!("{y:04}-{m:02}-{d:02}"),
    }
}

fn format_time(parts: (u32, u32, u32), style: &str) -> String {
    let (h, m, s) = parts;
    if style == "short" {
        format!("{h:02}:{m:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

fn info_tex(n: &crate::model::NestedInset, class: &str) -> String {
    let mut ty = String::new();
    let mut arg = String::new();
    for line in &n.raw_body {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("type") {
            ty = rest.trim().trim_matches('"').to_string();
        } else if let Some(rest) = t.strip_prefix("arg") {
            arg = rest.trim().trim_matches('"').to_string();
        }
    }
    let ((y, mo, d), (h, mi, se)) = current_datetime();
    match ty.as_str() {
        "date" | "moddate" => {
            let style = if arg.is_empty() {
                "locshort"
            } else {
                arg.as_str()
            };
            format_date((y, mo, d), style)
        }
        "fixdate" => {
            let first = arg
                .split(|c: char| c.is_whitespace() || c == '|')
                .next()
                .unwrap_or("");
            if first.is_empty() {
                format_date((y, mo, d), "ISO")
            } else {
                first.to_string()
            }
        }
        "time" | "modtime" => {
            let style = if arg.is_empty() { "long" } else { arg.as_str() };
            format_time((h, mi, se), style)
        }
        "fixtime" => {
            let first = arg
                .split(|c: char| c.is_whitespace() || c == '|')
                .next()
                .unwrap_or("");
            if first.is_empty() {
                format_time((h, mi, se), "long")
            } else {
                first.to_string()
            }
        }
        "buffer" => match arg.as_str() {
            "class" => class.to_string(),
            "path" => ".".to_string(),
            _ => "document".to_string(),
        },
        "lyxinfo" => format!("LaTeXCraft {}", env!("CARGO_PKG_VERSION")),
        "package" => {
            let known = [
                "graphics",
                "amsmath",
                "amssymb",
                "hyperref",
                "geometry",
                "listings",
                "biblatex",
                "natbib",
                "fancybox",
                "framed",
                "wrapfig",
                "tipa",
                "booktabs",
                "longtable",
                "xcolor",
                "color",
                "microtype",
            ];
            if known.contains(&arg.trim()) {
                "yes"
            } else {
                "no"
            }
            .to_string()
        }
        "textclass" => {
            let known = ["article", "report", "book", "letter", "beamer", "scrartcl"];
            if known.contains(&arg.trim()) {
                arg
            } else {
                String::new()
            }
        }
        "shortcut" | "shortcuts" => match arg.trim() {
            "buffer-write" => "Ctrl+S".to_string(),
            "buffer-write-as" => "Ctrl+Shift+S".to_string(),
            "undo" => "Ctrl+Z".to_string(),
            "redo" => "Ctrl+Y".to_string(),
            "math-mode" => "Ctrl+M".to_string(),
            "ert-insert" => "Ctrl+L".to_string(),
            "dialog-show findreplace" => "Ctrl+F".to_string(),
            _ => String::new(),
        },
        "menu" => format!("Insert > {}", arg),
        "l7n" => arg,
        "icon" | "lyrc" | "vcs" => String::new(),
        _ => arg,
    }
}

fn vspace_tex(variant: &str) -> String {
    let mut tokens = variant.split_whitespace();
    let kind = tokens.next().unwrap_or("");
    let keep = tokens.any(|t| t == "keep");
    let wrap = |body: &str| {
        if keep {
            format!("\\vspace*{{{body}}}")
        } else if body.ends_with("skipamount") {
            format!("\\vspace{{\\{body}}}")
        } else {
            // For the skip macros, ordinary (non-protected) forms are the standard macros.
            match body {
                "\\smallskipamount" => "\\smallskip{}".to_string(),
                "\\medskipamount" => "\\medskip{}".to_string(),
                "\\bigskipamount" => "\\bigskip{}".to_string(),
                _ => format!("\\vspace{{{body}}}"),
            }
        }
    };
    match kind {
        "smallskip" => {
            if keep {
                "\\vspace*{\\smallskipamount}".to_string()
            } else {
                "\\smallskip{}".to_string()
            }
        }
        "medskip" => {
            if keep {
                "\\vspace*{\\medskipamount}".to_string()
            } else {
                "\\medskip{}".to_string()
            }
        }
        "bigskip" => {
            if keep {
                "\\vspace*{\\bigskipamount}".to_string()
            } else {
                "\\bigskip{}".to_string()
            }
        }
        "defskip" => wrap("\\parskip"),
        "halfline" => wrap(".5\\baselineskip"),
        "fullline" => wrap("\\baselineskip"),
        "vfill" => {
            if keep {
                "\\vspace*{\\fill}".to_string()
            } else {
                "\\vfill{}".to_string()
            }
        }
        "" => String::new(),
        other => wrap(other),
    }
}

fn space_tex(kind: &str, length: Option<&str>) -> String {
    let k = kind.trim();
    match k {
        "~" => "~".to_string(),
        "\\space{}" | "space" => "\\ ".to_string(),
        "\\textvisiblespace{}" | "textvisiblespace" => "\\textvisiblespace{}".to_string(),
        "\\thinspace{}" | "thinspace" => "\\,".to_string(),
        "\\medspace{}" | "medspace" => "\\:".to_string(),
        "\\thickspace{}" | "thickspace" => "\\;".to_string(),
        "\\negthinspace{}" | "negthinspace" => "\\negthinspace{}".to_string(),
        "\\negmedspace{}" | "negmedspace" => "\\negmedspace{}".to_string(),
        "\\negthickspace{}" | "negthickspace" => "\\negthickspace{}".to_string(),
        "\\quad{}" | "quad" => "\\quad{}".to_string(),
        "\\qquad{}" | "qquad" => "\\qquad{}".to_string(),
        "\\enspace{}" | "enspace" => "\\enspace{}".to_string(),
        "\\enskip{}" | "enskip" => "\\enskip{}".to_string(),
        "\\hfill{}" | "hfill" => "\\hfill{}".to_string(),
        "\\hspace*{\\fill}" => "\\hspace*{\\fill}".to_string(),
        "\\dotfill{}" | "dotfill" => "\\dotfill{}".to_string(),
        "\\hrulefill{}" | "hrulefill" => "\\hrulefill{}".to_string(),
        "\\leftarrowfill{}" => "\\leftarrowfill{}".to_string(),
        "\\rightarrowfill{}" => "\\rightarrowfill{}".to_string(),
        "\\upbracefill{}" => "\\upbracefill{}".to_string(),
        "\\downbracefill{}" => "\\downbracefill{}".to_string(),
        "\\hspace{}" | "\\hspace*{}" => {
            let starred = k.contains('*');
            let len = length.unwrap_or("1em").trim();
            if starred {
                format!("\\hspace*{{{len}}}")
            } else {
                format!("\\hspace{{{len}}}")
            }
        }
        k if k.contains("hspace") => match length {
            Some(l) => format!("\\hspace*{{{l}}}"),
            None => "\\hspace*{1em}".to_string(),
        },
        k if k.contains("space") => "\\ ".to_string(),
        _ => " ".to_string(),
    }
}

fn quote_tex(kind: &str) -> &'static str {
    if kind.ends_with("ld") {
        "``"
    } else if kind.ends_with("rd") {
        "''"
    } else if kind.ends_with("ls") {
        "`"
    } else if kind.ends_with("rs") {
        "'"
    } else {
        "\""
    }
}

fn tag_value(tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

fn command_tex(cmd: &CommandInset, ex: &mut Exporter) -> String {
    let latex_cmd = cmd.unquoted("LatexCommand").unwrap_or_default();
    match cmd.kind.as_str() {
        "label" => format!("\\label{{{}}}", cmd.unquoted("name").unwrap_or_default()),
        "ref" => {
            let target = cmd.unquoted("reference").unwrap_or_default();
            let c = match latex_cmd.as_str() {
                "pageref" | "eqref" | "nameref" | "vref" | "vpageref" | "prettyref"
                | "formatted" | "labelonly" => latex_cmd.as_str(),
                _ => "ref",
            };
            let nolink = cmd.unquoted("nolink").is_some_and(|v| v == "true");
            if c == "labelonly" {
                let noprefix = cmd.unquoted("noprefix").is_some_and(|v| v == "true");
                if noprefix {
                    target
                        .split_once(':')
                        .map(|(_, suffix)| suffix.to_string())
                        .unwrap_or(target)
                } else {
                    target
                }
            } else if c == "formatted" {
                if target.contains(':') && !target.starts_with(':') {
                    ex.uses.insert("prettyref");
                    format!("\\prettyref{{{target}}}")
                } else {
                    format!("\\ref{{{target}}}")
                }
            } else {
                let star = if nolink && matches!(c, "ref" | "pageref" | "eqref" | "nameref") {
                    "*"
                } else {
                    ""
                };
                format!("\\{c}{star}{{{target}}}")
            }
        }
        "href" => {
            let target = cmd.unquoted("target").unwrap_or_default();
            let is_mail = cmd.unquoted("type").is_some_and(|t| t.contains("mailto"));
            let full = if is_mail && !target.starts_with("mailto:") {
                format!("mailto:{target}")
            } else {
                target.clone()
            };
            let literal = cmd.unquoted("literal").is_some_and(|v| v == "true");
            if literal {
                format!("\\url{{{full}}}")
            } else {
                let name = cmd.unquoted("name").unwrap_or_else(|| target.clone());
                format!("\\href{{{full}}}{{{}}}", esc(&name))
            }
        }
        "url" => {
            let target = cmd.unquoted("target").unwrap_or_default();
            format!("\\url{{{target}}}")
        }
        "toc" => match latex_cmd.as_str() {
            "lstlistoflistings" => {
                ex.uses.insert("listings");
                "\\lstlistoflistings".to_string()
            }
            "listoffigures" => "\\listoffigures".to_string(),
            "listoftables" => "\\listoftables".to_string(),
            _ => "\\tableofcontents".to_string(),
        },
        "include" => {
            let file = cmd.unquoted("filename").unwrap_or_default();
            match latex_cmd.as_str() {
                "input" => format!("\\input{{{file}}}"),
                "verbatiminput" | "verbatiminput*" => {
                    format!("\\{latex_cmd}{{{file}}}")
                }
                "lstinputlisting" => {
                    ex.uses.insert("listings");
                    let params = cmd.unquoted("lstparams").unwrap_or_default();
                    if params.trim().is_empty() {
                        format!("\\lstinputlisting{{{file}}}")
                    } else {
                        format!("\\lstinputlisting[{}]{{{file}}}", params.trim())
                    }
                }
                _ => format!("\\include{{{file}}}"),
            }
        }
        "citation" => {
            let key = cmd.unquoted("key").unwrap_or_default();
            let before = cmd.unquoted("before").unwrap_or_default();
            let after = cmd.unquoted("after").unwrap_or_default();
            let raw = latex_cmd.trim();
            let valid = !raw.is_empty()
                && raw
                    .trim_end_matches('*')
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric());
            let c = if valid {
                raw.to_string()
            } else {
                "cite".to_string()
            };
            let mut out = format!("\\{c}");
            if !before.is_empty() {
                out.push('[');
                out.push_str(before.trim());
                out.push_str("][");
                out.push_str(after.trim());
                out.push(']');
            } else if !after.is_empty() {
                out.push('[');
                out.push_str(after.trim());
                out.push(']');
            }
            out.push('{');
            out.push_str(&key);
            out.push('}');
            out
        }
        "bibitem" => {
            let key = cmd
                .unquoted("key")
                .or_else(|| cmd.unquoted("label"))
                .unwrap_or_default();
            format!("\\bibitem{{{key}}}")
        }
        "bibtex" => {
            let files = cmd.unquoted("bibfiles").unwrap_or_default();
            let style = cmd
                .unquoted("options")
                .filter(|v| !v.trim().is_empty() && v.trim() != "default")
                .unwrap_or_else(|| ex.style.clone());
            let btprint = cmd
                .unquoted("btprint")
                .unwrap_or_else(|| "btPrintCited".to_string());
            if matches!(ex.cite_engine.trim(), "biblatex" | "biblatex-natbib") {
                let mut out = String::new();
                if btprint == "btPrintAll" {
                    out.push_str("\\nocite{*}\n");
                }
                let opts = cmd.unquoted("biblatexopts").unwrap_or_default();
                if opts.trim().is_empty() {
                    out.push_str("\\printbibliography");
                } else {
                    out.push_str(&format!("\\printbibliography[{}]", opts.trim()));
                }
                out
            } else if ex.use_bibtopic {
                let print_cmd = match btprint.as_str() {
                    "btPrintAll" => "btPrintAll",
                    "btPrintNotCited" => "btPrintNotCited",
                    _ => "btPrintCited",
                };
                format!(
                    "\\bibliographystyle{{{style}}}\n\\begin{{btSect}}{{{files}}}\n\\{print_cmd}\n\\end{{btSect}}"
                )
            } else {
                format!("\\bibliographystyle{{{style}}}\n\\bibliography{{{files}}}")
            }
        }
        "nomenclature" => {
            ex.uses.insert("nomencl");
            let sym = cmd.unquoted("symbol").unwrap_or_default();
            let desc = cmd.unquoted("description").unwrap_or_default();
            let prefix = cmd.unquoted("prefix").unwrap_or_default();
            if prefix.trim().is_empty() {
                format!("\\nomenclature{{{sym}}}{{{desc}}}")
            } else {
                format!("\\nomenclature[{}]{{{sym}}}{{{desc}}}", prefix.trim())
            }
        }
        "index_print" => {
            let name = cmd.unquoted("name").unwrap_or_default();
            let ty = cmd.unquoted("type").unwrap_or_default();
            if !ty.is_empty() && ty != "idx" {
                ex.uses.insert("splitidx");
                format!("\\printindex[{ty}]")
            } else if !name.is_empty() && name != "Index" {
                format!("\\printindex[{ty}]")
            } else {
                "\\printindex".to_string()
            }
        }
        "nomencl_print" => {
            ex.uses.insert("nomencl");
            let width = cmd.unquoted("set_width").unwrap_or_default();
            if width == "custom" {
                let w = cmd.unquoted("width").unwrap_or_default();
                if w.trim().is_empty() {
                    "\\printnomenclature".to_string()
                } else {
                    format!("\\printnomenclature[{}]", w.trim())
                }
            } else if width == "auto" {
                // approximate auto widest label width with a sensible default
                "\\printnomenclature".to_string()
            } else {
                "\\printnomenclature".to_string()
            }
        }
        "counter" => {
            let action = match latex_cmd.as_str() {
                "addto" | "addtocounter" => "addto",
                "reset" => "reset",
                "save" => "save",
                "restore" => "restore",
                _ => "set",
            };
            let counter = cmd.unquoted("counter").unwrap_or_default();
            let value = cmd.unquoted("value").unwrap_or_default();
            let lyxonly = cmd.unquoted("lyxonly").is_some_and(|v| v == "true");
            if lyxonly || counter.is_empty() {
                String::new()
            } else {
                match action {
                    "addto" => format!("\\addtocounter{{{counter}}}{{{value}}}"),
                    "reset" => format!("\\setcounter{{{counter}}}{{0}}"),
                    "save" => format!("\\setcounter{{lyxsaved}}{{\\value{{{counter}}}}}"),
                    "restore" => format!("\\setcounter{{{counter}}}{{\\value{{lyxsaved}}}}"),
                    _ => format!("\\setcounter{{{counter}}}{{{value}}}"),
                }
            }
        }
        "line" => {
            let offset = cmd.unquoted("offset").unwrap_or_default();
            let width = crate::model::lyx_length_to_tex(&cmd.unquoted("width").unwrap_or_default());
            let height =
                crate::model::lyx_length_to_tex(&cmd.unquoted("height").unwrap_or_default());
            let width = if width.is_empty() {
                "\\linewidth".to_string()
            } else {
                width
            };
            let height = if height.is_empty() {
                "1pt".to_string()
            } else {
                height
            };
            let off = offset.trim();
            if off.is_empty() || off == "0pt" || off == "0bp" || off == "0ex" {
                format!("\\rule{{{width}}}{{{height}}}")
            } else {
                let off = crate::model::lyx_length_to_tex(off);
                format!("\\rule[{off}]{{{width}}}{{{height}}}")
            }
        }
        _ => String::new(),
    }
}

fn graphics_tex(g: &GraphicsInset, ex: &mut Exporter) -> String {
    ex.uses.insert("graphics");
    let file = g.filename().unwrap_or_default();
    let opts = g.latex_options();
    if opts.is_empty() {
        format!("\\includegraphics{{{file}}}")
    } else {
        format!("\\includegraphics[{opts}]{{{file}}}")
    }
}

fn ert_tex(blocks: &[Block]) -> String {
    let mut out = String::new();
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        for r in &b.runs {
            match r {
                Inline::Text { text, .. } => out.push_str(text),
                Inline::SpecialChar { name, .. } => match name.as_str() {
                    "LyX" => out.push_str("LyX"),
                    "LaTeX" => out.push_str("\\LaTeX{}"),
                    "TeX" => out.push_str("\\TeX{}"),
                    _ => {}
                },
                Inline::Newline { .. } => out.push('\n'),
                _ => out.push_str(&r.display_text()),
            }
        }
    }
    out
}

// =============================================================================================
// Import

/// Import a `.tex` file into the LyX-compatible document model.
pub fn import_tex(bytes: &[u8]) -> Result<Document, String> {
    let source = String::from_utf8_lossy(bytes);
    let expanded = crate::texmacros::expand_tex_macros(&source);
    let word = craft_latex::import(expanded.as_bytes());

    let flow = craft_flow::from_doc_with(
        &word,
        craft_flow::FlowOpts {
            notes: true,
            ..Default::default()
        },
    );
    Ok(flow_to_document(flow))
}

fn flow_to_document(flow: Flow) -> Document {
    let mut doc = Document::new();
    doc.blocks.clear();
    for block in flow.blocks {
        doc.blocks.push(flow_block(block));
    }
    if doc.blocks.is_empty() {
        doc.blocks.push(Block::new("Standard"));
    }
    if !flow.meta.title.trim().is_empty() {
        let mut title = Block::new("Title");
        title.runs.push(Inline::Text {
            text: flow.meta.title.clone(),
            fmt: CharFmt::default(),
        });
        doc.blocks.insert(0, title);
    }
    if !flow.meta.author.trim().is_empty() {
        let mut author = Block::new("Author");
        author.runs.push(Inline::Text {
            text: flow.meta.author.clone(),
            fmt: CharFmt::default(),
        });
        let pos = if doc.blocks.first().is_some_and(|b| b.layout == "Title") {
            1
        } else {
            0
        };
        doc.blocks.insert(pos, author);
    }
    doc.normalize();
    doc
}

fn flow_block(block: FBlock) -> Block {
    match block {
        FBlock::Para(p) => {
            let mut b = Block::new(match p.kind {
                Kind::Title => "Title",
                Kind::Heading(1) => "Section",
                Kind::Heading(2) => "Subsection",
                Kind::Heading(3) => "Subsubsection",
                Kind::Heading(4) => "Paragraph",
                Kind::Heading(5) | Kind::Heading(_) => "Subparagraph",
                Kind::Quote => "Quote",
                Kind::Code => "LyX-Code",
                Kind::Rule => "Standard",
                Kind::Normal => "Standard",
            });
            if let Some(list) = p.list {
                b.layout = if list.ordered {
                    "Enumerate".into()
                } else {
                    "Itemize".into()
                };
                // Nested list levels become deeper paragraphs in LyX's model.
                let level = list.level.min(8) as usize;
                if level > 0 {
                    b.layout = if list.ordered {
                        "Enumerate".into()
                    } else {
                        "Itemize".into()
                    };
                }
            }
            b.align = match p.align {
                Some(craft_wordmodel::Align::Center) => Align::Center,
                Some(craft_wordmodel::Align::Right) => Align::Right,
                Some(craft_wordmodel::Align::Left) => Align::Left,
                _ => Align::Default,
            };
            for inl in p.inlines {
                if let Some(x) = flow_inline(inl) {
                    b.runs.push(x);
                }
            }
            normalize_runs(&mut b.runs);
            b
        }
        FBlock::Table(t) => {
            let mut b = Block::new("Standard");
            let rows = t.rows.len();
            let cols = t.cols();
            let mut table = Table::new(rows, cols);
            for (r, row) in t.rows.iter().enumerate() {
                for (c, cell) in row.iter().enumerate() {
                    let text = cell.text();
                    table.set_cell_text(r, c, &text);
                }
            }
            b.runs.push(Inline::Tabular { table });
            b
        }
    }
}

fn flow_inline(inline: FInline) -> Option<Inline> {
    match inline {
        FInline::Text(text, fmt) => Some(Inline::Text {
            text,
            fmt: flow_fmt(&fmt),
        }),
        FInline::Equation { linear, display } => {
            let latex = craft_latex::linear_to_latex(&linear);
            let source = if display {
                format!("\\[\n{latex}\n\\]")
            } else {
                format!("${latex}$")
            };
            Some(Inline::Formula { source })
        }
        FInline::Note { blocks, .. } => {
            let nested: Vec<Block> = blocks.into_iter().map(flow_block).collect();
            Some(Inline::Nested(NestedInset {
                kind: "Foot".to_string(),
                opts: vec!["status collapsed".to_string()],
                blocks: nested,
                raw_body: Vec::new(),
            }))
        }
        FInline::Anchor(name) => Some(Inline::Command(CommandInset {
            kind: "label".to_string(),
            props: vec![
                ("LatexCommand".to_string(), "label".to_string()),
                ("name".to_string(), quote_prop(&name)),
            ],
        })),
        FInline::Ruby { base, fmt, .. } => Some(Inline::Text {
            text: base,
            fmt: flow_fmt(&fmt),
        }),
        FInline::Field { result, fmt, .. } => Some(Inline::Text {
            text: result,
            fmt: flow_fmt(&fmt),
        }),
        FInline::Control { text, fmt, .. } => Some(Inline::Text {
            text,
            fmt: flow_fmt(&fmt),
        }),
        FInline::Figure(alt) => Some(Inline::Nested(NestedInset {
            kind: "Note Note".to_string(),
            opts: vec!["status collapsed".to_string()],
            blocks: vec![Block::new("Plain Layout")],
            raw_body: vec![alt],
        })),
        FInline::Image(img) => Some(Inline::Graphics(GraphicsInset {
            options: vec![format!(
                "filename {}",
                quote_if_needed(&format!("image.{}", img.ext))
            )],
        })),
        _ => None,
    }
}

fn flow_fmt(fmt: &Fmt) -> CharFmt {
    let mut c = CharFmt::default();
    if fmt.bold {
        c.series = "bold".into();
    }
    if fmt.italic {
        c.emph = true;
    }
    if fmt.underline {
        c.bar = "under".into();
    }
    if fmt.strike {
        c.strikeout = true;
    }
    if fmt.code {
        c.family = "typewriter".into();
    }
    if let Some(rgb) = fmt.color {
        let craft_wordmodel::Rgb(r, g, b) = rgb;
        c.color = format!("#{r:02x}{g:02x}{b:02x}");
    }
    c
}
