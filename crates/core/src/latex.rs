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
    spacing: String,
    non_tex_fonts: bool,
    preamble_text: Option<String>,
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
            spacing: doc
                .header
                .get("spacing")
                .unwrap_or_else(|| "single".to_string()),
            non_tex_fonts: doc.header.use_non_tex_fonts(),
            preamble_text: doc.header.preamble(),
        }
    }

    fn run(&mut self, doc: &Document) {
        // Collect title, author and date from the leading document metadata blocks.
        for b in &doc.blocks {
            match b.layout.as_str() {
                "Title" if self.title.is_none() => self.title = Some(self.inlines(&b.runs)),
                "Author" if self.author.is_none() => self.author = Some(self.inlines(&b.runs)),
                "Date" if self.date.is_none() => self.date = Some(self.inlines(&b.runs)),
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
                match n.variant() {
                    "Boxed" => format!("\\fbox{{{text}}}"),
                    "Framed" => {
                        self.uses.insert("framed");
                        format!("\\begin{{framed}}\n{text}\n\\end{{framed}}")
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
                        format!("\\begin{{shaded}}\n{text}\n\\end{{shaded}}")
                    }
                    "Doublebox" => {
                        self.uses.insert("fancybox");
                        format!("\\doublebox{{{text}}}")
                    }
                    _ => text,
                }
            }
            "Float" => {
                let env = if n.variant().starts_with("figure") {
                    "figure"
                } else {
                    "table"
                };
                let mut placement = String::new();
                for opt in &n.opts {
                    if let Some(p) = opt.trim().strip_prefix("placement ") {
                        placement = match p.trim() {
                            "document" | "default" => String::new(),
                            "top" => "t".to_string(),
                            "bottom" => "b".to_string(),
                            "here" => "h".to_string(),
                            "here_definitely" => "H".to_string(),
                            "page" => "p".to_string(),
                            other => other.to_string(),
                        };
                    }
                }
                let inner = self.nested_inline_text(&n.blocks);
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
            "Phantom" => {
                let text = self.nested_inline_text(&n.blocks);
                match n.variant() {
                    "HPhantom" => format!("\\hphantom{{{text}}}"),
                    "VPhantom" => format!("\\vphantom{{{text}}}"),
                    _ => format!("\\phantom{{{text}}}"),
                }
            }
            "VSpace" => vspace_tex(&n.variant()),
            "Index" => format!("\\index{{{}}}", self.nested_inline_text(&n.blocks)),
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
        let cols = table.cols();
        let mut spec = String::new();
        for i in 0..cols {
            let col = table.columns.get(i).map(String::as_str).unwrap_or("");
            let align = attr_value(col, "alignment").unwrap_or_else(|| "center".to_string());
            match align.as_str() {
                "left" => spec.push('l'),
                "right" => spec.push('r'),
                "decimal" => spec.push_str("r@{.}l"),
                "block" | "center" => spec.push('c'),
                _ => spec.push('l'),
            }
        }
        if spec.is_empty() {
            spec.push('c');
        }
        let mut out = format!("\\begin{{tabular}}{{{spec}}}\n");
        out.push_str("\\hline\n");
        let rows = table.rows.len();
        for (ri, row) in table.rows.iter().enumerate() {
            let mut first = true;
            for cell in row {
                if !first {
                    out.push_str(" & ");
                }
                first = false;
                let mut text = String::new();
                for (j, b) in cell.blocks.iter().enumerate() {
                    if j > 0 {
                        text.push_str(" \\par ");
                    }
                    text.push_str(self.inlines(&b.runs).trim());
                }
                out.push_str(&text);
            }
            let _ = (ri, rows);
            out.push_str(" \\\\\n");
        }
        out.push_str("\\hline\n\\end{tabular}\n");
        out
    }

    fn finish(self) -> String {
        let mut out = String::new();
        out.push_str(
            "% Created by LaTeXCraft (https://github.com/tizbac/latexcraft), LyX-compatible.\n",
        );
        out.push_str(&self.document_class_real());
        let has_geometry = self.use_geometry
            && (self.margin_left.is_some()
                || self.margin_right.is_some()
                || self.margin_top.is_some()
                || self.margin_bottom.is_some());
        if has_geometry {
            let mut geom_opts = Vec::new();
            if self.orientation == "landscape" {
                geom_opts.push("landscape".to_string());
            }
            match self.paper_size.as_str() {
                "a4" => geom_opts.push("a4paper".to_string()),
                "letter" => geom_opts.push("letterpaper".to_string()),
                "a5" => geom_opts.push("a5paper".to_string()),
                "b5" => geom_opts.push("b5paper".to_string()),
                _ => {}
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
            out.push_str(&format!("\\geometry{{{}}}\n", parts.join(",")));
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
            out.push_str("\\usepackage{fontspec}\n");
        } else {
            out.push_str("\\usepackage[T1]{fontenc}\n");
            out.push_str("\\usepackage[utf8]{inputenc}\n");
        }
        out.push_str("\\usepackage{amsmath,amssymb}\n");
        if self.uses.contains("graphics") || self.body.contains("\\includegraphics") {
            out.push_str("\\usepackage{graphicx}\n");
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
        if self.uses.contains("fancybox") {
            out.push_str("\\usepackage{fancybox}\n");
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
        if let Some(lang) = self.babel_language_real() {
            out.push_str(&format!("\\usepackage[{lang}]{{babel}}\n"));
        }
        out.push_str("\\providecommand{\\LyX}{LyX}\n");
        out.push_str("\\providecommand{\\lyxarrow}{\\ensuremath{\\triangleright}}\n");
        out.push_str("\\providecommand{\\tabularnewline}{\\\\}\n");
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
        let has_geometry = self.use_geometry
            && (self.margin_left.is_some()
                || self.margin_right.is_some()
                || self.margin_top.is_some()
                || self.margin_bottom.is_some());
        if !has_geometry {
            match self.paper_size.as_str() {
                "a4" => opts.push("a4paper".to_string()),
                "letter" => opts.push("letterpaper".to_string()),
                "a5" => opts.push("a5paper".to_string()),
                "b5" => opts.push("b5paper".to_string()),
                _ => {}
            }
            if self.orientation == "landscape" {
                opts.push("landscape".to_string());
            }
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
        "endofsentence" => ".".to_string(),
        "softhyphen" => "\\-".to_string(),
        "breakableslash" => "\\slash{}".to_string(),
        "allowbreak" => "\\allowbreak{}".to_string(),
        "ligaturebreak" => "\\|".to_string(),
        "nobreakdash" => "\\mbox{-}".to_string(),
        _ => {
            let _ = ex;
            String::new()
        }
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

fn attr_value(tag: &str, key: &str) -> Option<String> {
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
        "toc" => "\\tableofcontents".to_string(),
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
            let style = &ex.style;
            format!("\\bibliographystyle{{{style}}}\n\\bibliography{{{files}}}")
        }
        "nomenclature" => {
            let sym = cmd.unquoted("symbol").unwrap_or_default();
            let desc = cmd.unquoted("description").unwrap_or_default();
            format!("\\nomenclature{{{sym}}}{{{desc}}}")
        }
        "index_print" => "\\printindex".to_string(),
        "nomencl_print" => "\\printnomenclature".to_string(),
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
    let word = craft_latex::import(bytes);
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
