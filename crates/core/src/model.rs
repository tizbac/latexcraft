//! The document model used by LaTeXCraft.
//!
//! This is a structured model close to LyX's own document format: paragraphs carry a
//! layout name (Standard, Section, Itemize, ...), a list of inline items and optional
//! deeper paragraphs, and inline items cover text with character formatting, formulas,
//! citations/references, graphics, footnotes, tables and the other insets LyX stores.

use serde::{Deserialize, Serialize};

/// A complete LyX document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// The `\lyxformat` number (for example 620 for LyX 2.4).
    pub lyx_format: u32,
    /// First comment line of the `.lyx` file.
    pub version_line: String,
    /// Header lines, kept verbatim so unknown LyX options survive a round trip.
    pub header: Header,
    /// Body paragraphs in document order.
    pub blocks: Vec<Block>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// A new empty article with one Standard paragraph.
    pub fn new() -> Self {
        Self {
            lyx_format: 620,
            version_line: "#LyX 2.4 created this file. For more info see https://www.lyx.org/"
                .to_string(),
            header: Header::default_article(),
            blocks: vec![Block::new("Standard")],
        }
    }

    /// Plain text of the whole document, for word counts, find and previews.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        fn walk(blocks: &[Block], out: &mut String) {
            for b in blocks {
                let line = b.plain_text();
                out.push_str(&line);
                out.push('\n');
                if !b.deeper.is_empty() {
                    walk(&b.deeper, out);
                }
            }
        }
        walk(&self.blocks, &mut out);
        out
    }

    /// Number of words in the document's text (Unicode whitespace separated).
    pub fn word_count(&self) -> usize {
        split_words(&self.plain_text())
    }

    /// Number of characters in the document's text.
    pub fn char_count(&self) -> usize {
        self.plain_text().chars().filter(|c| *c != '\n').count()
    }

    /// Headings for the Outline pane: (depth, title, block path).
    pub fn outline(&self) -> Vec<OutlineEntry> {
        fn walk(blocks: &[Block], prefix: &mut Vec<usize>, out: &mut Vec<OutlineEntry>) {
            for (i, b) in blocks.iter().enumerate() {
                prefix.push(i);
                if let Some(depth) = heading_depth(&b.layout) {
                    let title = b.plain_text().trim().to_string();
                    if !title.is_empty() {
                        out.push(OutlineEntry {
                            depth,
                            title,
                            path: prefix.clone(),
                        });
                    }
                }
                walk(&b.deeper, prefix, out);
                prefix.pop();
            }
        }
        let mut out = Vec::new();
        walk(&self.blocks, &mut Vec::new(), &mut out);
        out
    }

    /// Find occurrences of `needle` in paragraphs; returns (path, byte_start, byte_end).
    pub fn find_all(&self, needle: &str) -> Vec<FindHit> {
        if needle.is_empty() {
            return Vec::new();
        }
        fn walk(blocks: &[Block], prefix: &mut Vec<usize>, needle: &str, out: &mut Vec<FindHit>) {
            for (i, b) in blocks.iter().enumerate() {
                prefix.push(i);
                let text = b.plain_text();
                let lower = text.to_lowercase();
                let nlower = needle.to_lowercase();
                let mut from = 0;
                while let Some(pos) = lower[from..].find(&nlower) {
                    let start = from + pos;
                    let end = start + nlower.len();
                    out.push(FindHit {
                        path: prefix.clone(),
                        start,
                        end,
                    });
                    from = end;
                }
                walk(&b.deeper, prefix, needle, out);
                prefix.pop();
            }
        }
        let mut out = Vec::new();
        walk(&self.blocks, &mut Vec::new(), needle, &mut out);
        out
    }

    /// Normalize adjacent text runs and remove empty ones.
    pub fn normalize(&mut self) {
        normalize_blocks(&mut self.blocks);
    }
}

fn normalize_blocks(bs: &mut [Block]) {
    for b in bs {
        normalize_runs(&mut b.runs);
        for run in &mut b.runs {
            normalize_inline(run);
        }
        normalize_blocks(&mut b.deeper);
    }
}

fn normalize_inline(run: &mut Inline) {
    if let Inline::Tabular { table } = run {
        for row in &mut table.rows {
            for cell in row {
                normalize_blocks(&mut cell.blocks);
            }
        }
    } else if let Inline::Nested(n) = run {
        normalize_blocks(&mut n.blocks);
    }
}

pub fn normalize_runs(runs: &mut Vec<Inline>) {
    let mut out: Vec<Inline> = Vec::with_capacity(runs.len());
    for run in runs.drain(..) {
        match run {
            Inline::Text { text, fmt: _ } if text.is_empty() => {}
            Inline::Text { text, fmt } => {
                if let Some(Inline::Text {
                    text: prev,
                    fmt: pfmt,
                }) = out.last_mut()
                    && *pfmt == fmt
                {
                    prev.push_str(&text);
                } else {
                    out.push(Inline::Text { text, fmt });
                }
            }
            other => out.push(other),
        }
    }
    *runs = out;
}

fn split_words(text: &str) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for c in text.chars() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            count += 1;
        }
    }
    count
}

fn heading_depth(layout: &str) -> Option<usize> {
    let l = layout.trim_end_matches('*');
    match l {
        "Part" => Some(1),
        "Chapter" => Some(1),
        "Section" => Some(2),
        "Subsection" => Some(3),
        "Subsubsection" => Some(4),
        "Paragraph" => Some(5),
        "Subparagraph" => Some(6),
        _ => None,
    }
}

/// One entry in the Outline pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntry {
    pub depth: usize,
    pub title: String,
    pub path: Vec<usize>,
}

/// One Find & Replace match, in plain paragraph text coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindHit {
    pub path: Vec<usize>,
    pub start: usize,
    pub end: usize,
}

/// The document header, preserving every line from the `.lyx` header verbatim.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub lines: Vec<String>,
}

impl Header {
    /// A complete default header for a new article.
    pub fn default_article() -> Self {
        let lines = [
            "\\save_transient_properties true",
            "\\origin unavailable",
            "\\textclass article",
            "\\use_default_options true",
            "\\maintain_unincluded_children no",
            "\\language english",
            "\\language_package default",
            "\\inputencoding utf8",
            "\\fontencoding auto",
            "\\font_roman \"default\" \"default\"",
            "\\font_sans \"default\" \"default\"",
            "\\font_typewriter \"default\" \"default\"",
            "\\font_math \"auto\" \"auto\"",
            "\\font_default_family default",
            "\\use_non_tex_fonts false",
            "\\font_sc false",
            "\\font_roman_osf false",
            "\\font_sans_osf false",
            "\\font_typewriter_osf false",
            "\\font_sf_scale 100 100",
            "\\font_tt_scale 100 100",
            "\\use_microtype false",
            "\\use_dash_ligatures true",
            "\\graphics default",
            "\\default_output_format default",
            "\\output_sync 0",
            "\\bibtex_command default",
            "\\index_command default",
            "\\paperfontsize default",
            "\\spacing single",
            "\\use_hyperref false",
            "\\papersize default",
            "\\use_geometry false",
            "\\use_package amsmath 1",
            "\\use_package amssymb 1",
            "\\use_package cancel 1",
            "\\use_package esint 1",
            "\\use_package mathdots 1",
            "\\use_package mathtools 1",
            "\\use_package mhchem 1",
            "\\use_package stackrel 1",
            "\\use_package stmaryrd 1",
            "\\use_package undertilde 1",
            "\\cite_engine basic",
            "\\cite_engine_type default",
            "\\biblio_style plain",
            "\\use_bibtopic false",
            "\\use_indices false",
            "\\paperorientation portrait",
            "\\suppress_date false",
            "\\justification true",
            "\\use_refstyle 0",
            "\\use_minted 0",
            "\\use_lineno 0",
            "\\index Index",
            "\\shortcut idx",
            "\\color #008000",
            "\\end_index",
            "\\secnumdepth 3",
            "\\tocdepth 3",
            "\\paragraph_separation indent",
            "\\paragraph_indentation default",
            "\\is_math_indent 0",
            "\\math_numbering_side default",
            "\\quotes_style english",
            "\\dynamic_quotes 0",
            "\\papercolumns 1",
            "\\papersides 1",
            "\\paperpagestyle default",
            "\\tablestyle default",
            "\\tracking_changes false",
            "\\output_changes false",
            "\\html_math_output 0",
            "\\html_css_as_file 0",
            "\\html_be_strict false",
            "\\docbook_table_output 0",
            "\\docbook_mathml_prefix 1",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        Self { lines }
    }

    /// Value of a top-level header field such as `textclass` or `language`.
    pub fn get(&self, key: &str) -> Option<String> {
        let mut in_preamble = false;
        for line in &self.lines {
            let t = line.trim_end();
            if t == "\\begin_preamble" {
                in_preamble = true;
                continue;
            }
            if t == "\\end_preamble" {
                in_preamble = false;
                continue;
            }
            if in_preamble {
                continue;
            }
            if let Some(rest) = t.strip_prefix(&format!("\\{key}")) {
                if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
                    return Some(rest.trim().to_string());
                }
            }
        }
        None
    }

    /// Set or add a top-level header field.
    pub fn set(&mut self, key: &str, value: &str) {
        let needle = format!("\\{key}");
        let mut in_preamble = false;
        for line in &mut self.lines {
            let t = line.trim_end();
            if t == "\\begin_preamble" {
                in_preamble = true;
                continue;
            }
            if t == "\\end_preamble" {
                in_preamble = false;
                continue;
            }
            if in_preamble {
                continue;
            }
            if let Some(rest) = t.strip_prefix(&needle)
                && (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t'))
            {
                *line = if value.is_empty() {
                    needle.clone()
                } else {
                    format!("{needle} {value}")
                };
                return;
            }
        }
        let pos = self
            .lines
            .iter()
            .position(|l| l.trim() == "\\end_header")
            .unwrap_or(self.lines.len());
        self.lines.insert(
            pos,
            if value.is_empty() {
                needle
            } else {
                format!("{needle} {value}")
            },
        );
    }

    /// The preamble block between `\begin_preamble` and `\end_preamble`, if any.
    pub fn preamble(&self) -> Option<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for line in &self.lines {
            let t = line.trim_end();
            if t == "\\begin_preamble" {
                inside = true;
                continue;
            }
            if t == "\\end_preamble" {
                break;
            }
            if inside {
                out.push(line.as_str());
            }
        }
        if inside || !out.is_empty() {
            let mut s = out.join("\n");
            if !s.is_empty() {
                s.push('\n');
            }
            Some(s)
        } else {
            None
        }
    }

    /// Replace (or add) the preamble block.
    pub fn set_preamble(&mut self, preamble: &str) {
        let mut in_preamble = false;
        let mut start = None;
        let mut end = None;
        for (i, line) in self.lines.iter().enumerate() {
            let t = line.trim_end();
            if t == "\\begin_preamble" {
                in_preamble = true;
                start = Some(i);
            } else if t == "\\end_preamble" && in_preamble {
                end = Some(i);
                break;
            }
        }
        if let (Some(s), Some(e)) = (start, end) {
            let mut new_lines = vec!["\\begin_preamble".to_string()];
            for l in preamble.lines() {
                new_lines.push(l.to_string());
            }
            new_lines.push("\\end_preamble".to_string());
            self.lines.splice(s..=e, new_lines);
        } else if !preamble.trim().is_empty() {
            let pos = self
                .lines
                .iter()
                .position(|l| l.trim() == "\\textclass")
                .unwrap_or(0);
            let mut new_lines = vec!["\\begin_preamble".to_string()];
            for l in preamble.lines() {
                new_lines.push(l.to_string());
            }
            new_lines.push("\\end_preamble".to_string());
            self.lines.splice(pos + 1..pos + 1, new_lines);
        }
    }

    pub fn textclass(&self) -> String {
        let raw = self
            .get("textclass")
            .unwrap_or_else(|| "article".to_string());
        // Handle "article", "[12pt]{article}" or "opts class".
        if let Some(start) = raw.find('{')
            && let Some(end) = raw.rfind('}')
            && end > start
        {
            return raw[start + 1..end].trim().to_string();
        }
        raw.split_whitespace()
            .last()
            .unwrap_or("article")
            .to_string()
    }

    pub fn textclass_options(&self) -> Vec<String> {
        let raw = self.get("textclass").unwrap_or_default();
        if let Some(start) = raw.find('[')
            && let Some(end) = raw.find(']')
            && end > start
        {
            return raw[start + 1..end]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        Vec::new()
    }

    pub fn language(&self) -> String {
        self.get("language")
            .unwrap_or_else(|| "english".to_string())
    }

    pub fn paper_size(&self) -> String {
        self.get("papersize")
            .unwrap_or_else(|| "default".to_string())
    }

    pub fn font_size(&self) -> String {
        self.get("paperfontsize")
            .unwrap_or_else(|| "default".to_string())
    }

    pub fn use_non_tex_fonts(&self) -> bool {
        self.get("use_non_tex_fonts")
            .is_some_and(|v| v.trim() == "true")
    }

    pub fn use_geometry(&self) -> bool {
        self.get("use_geometry").is_some_and(|v| v.trim() == "true")
    }
}

/// A paragraph. LyX calls its kind its layout (Standard, Section, Itemize, ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub layout: String,
    /// Paragraph directives such as `\align center` or `\noindent`.
    pub props: Vec<String>,
    pub align: Align,
    pub labelwidth: Option<String>,
    pub runs: Vec<Inline>,
    /// Paragraphs nested with `\begin_deeper` after this one.
    pub deeper: Vec<Block>,
}

impl Default for Block {
    fn default() -> Self {
        Self::new("Standard")
    }
}

impl Block {
    pub fn new(layout: impl Into<String>) -> Self {
        Self {
            layout: layout.into(),
            props: Vec::new(),
            align: Align::Default,
            labelwidth: None,
            runs: Vec::new(),
            deeper: Vec::new(),
        }
    }

    /// Plain text shown by the editor, including readable representations of insets.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for run in &self.runs {
            out.push_str(&run.display_text());
        }
        out
    }

    /// Set the paragraph to one plain text run, keeping a single character format if it had one.
    pub fn set_plain_text(&mut self, text: &str) {
        self.runs.clear();
        if !text.is_empty() {
            self.runs.push(Inline::Text {
                text: text.to_string(),
                fmt: CharFmt::default(),
            });
        }
    }

    /// Append text in the given format.
    pub fn push_text(&mut self, text: &str, fmt: CharFmt) {
        if text.is_empty() {
            return;
        }
        if let Some(Inline::Text {
            text: prev,
            fmt: pfmt,
        }) = self.runs.last_mut()
            && *pfmt == fmt
        {
            prev.push_str(text);
        } else {
            self.runs.push(Inline::Text {
                text: text.to_string(),
                fmt,
            });
        }
    }

    /// Concatenate all text runs of this block (ignores non-text insets).
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for run in &self.runs {
            if let Some(t) = run.text() {
                out.push_str(t);
            } else {
                out.push_str(&run.display_text());
            }
        }
        out
    }

    /// Whether this is one of the simple list layouts.
    pub fn is_list_item(&self) -> bool {
        matches!(
            self.layout.as_str(),
            "Itemize" | "Enumerate" | "Description" | "Labeling"
        )
    }

    /// Human-readable name used in menus and the layout combo box.
    pub fn layout_label(&self) -> String {
        layout_display_name(&self.layout).to_string()
    }
}

/// Paragraph alignment stored in LyX's `\align` directive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Default,
    Left,
    Center,
    Right,
}

impl Align {
    pub fn as_lyx(self) -> Option<&'static str> {
        match self {
            Align::Default => None,
            Align::Left => Some("left"),
            Align::Center => Some("center"),
            Align::Right => Some("right"),
        }
    }
    pub fn from_lyx(s: &str) -> Self {
        match s.trim() {
            "left" | "block" => Align::Left,
            "center" => Align::Center,
            "right" => Align::Right,
            _ => Align::Default,
        }
    }
}

/// Character formatting state, matching LyX's inline character directives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharFmt {
    pub family: String,
    pub series: String,
    pub shape: String,
    pub emph: bool,
    pub noun: bool,
    pub bar: String,
    pub color: String,
    pub size: String,
    pub lang: String,
    pub nospellcheck: bool,
    pub strikeout: bool,
    pub uuline: bool,
    pub uwave: bool,
    pub xout: bool,
}

impl Default for CharFmt {
    fn default() -> Self {
        Self {
            family: "default".to_string(),
            series: "default".to_string(),
            shape: "default".to_string(),
            emph: false,
            noun: false,
            bar: "no".to_string(),
            color: String::new(),
            size: "default".to_string(),
            lang: String::new(),
            nospellcheck: false,
            strikeout: false,
            uuline: false,
            uwave: false,
            xout: false,
        }
    }
}

impl CharFmt {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
    pub fn bold(&self) -> bool {
        self.series == "bold"
    }
    pub fn typewriter(&self) -> bool {
        self.family == "typewriter"
    }
    pub fn sans(&self) -> bool {
        self.family == "sans"
    }
    pub fn underline(&self) -> bool {
        self.bar == "under"
    }
    pub fn smallcaps(&self) -> bool {
        self.shape == "smallcaps" || self.noun
    }
    pub fn italic(&self) -> bool {
        self.emph || self.shape == "italics" || self.shape == "slanted"
    }
}

/// An item inside a paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Inline {
    Text {
        text: String,
        fmt: CharFmt,
    },
    SpecialChar {
        name: String,
        fmt: CharFmt,
    },
    Formula {
        source: String,
    },
    Space {
        kind: String,
        length: Option<String>,
        fmt: CharFmt,
    },
    Quotes {
        kind: String,
        fmt: CharFmt,
    },
    Newline {
        kind: String,
    },
    Command(CommandInset),
    Graphics(GraphicsInset),
    Nested(NestedInset),
    Tabular {
        table: Table,
    },
    Raw {
        lines: Vec<String>,
        fmt: CharFmt,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandInset {
    pub kind: String,
    pub props: Vec<(String, String)>,
}

impl CommandInset {
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub fn unquoted(&self, key: &str) -> Option<String> {
        self.prop(key).map(|v| unquote(v))
    }
    pub fn get_prop(&self, key: &str) -> Option<String> {
        self.unquoted(key)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphicsInset {
    /// Raw option lines, e.g. `filename foo.png` and `scale 70`.
    pub options: Vec<String>,
}

impl GraphicsInset {
    pub fn filename(&self) -> Option<String> {
        for l in &self.options {
            let t = l.trim();
            if let Some(rest) = t.strip_prefix("filename") {
                let v = rest.trim();
                return Some(unquote(v));
            }
        }
        None
    }
    pub fn option(&self, key: &str) -> Option<String> {
        for l in &self.options {
            let t = l.trim();
            if let Some(rest) = t.strip_prefix(key)
                && (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t'))
            {
                return Some(unquote(rest.trim()));
            }
        }
        None
    }
    pub fn set_filename(&mut self, name: &str) {
        for l in &mut self.options {
            if l.trim().starts_with("filename") {
                *l = format!("\tfilename {}", quote_if_needed(name));
                return;
            }
        }
        self.options
            .insert(0, format!("\tfilename {}", quote_if_needed(name)));
    }
}

/// A nested inset such as a footnote, ERT block, float, box, flex or unknown inset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NestedInset {
    /// Full LyX inset name after `\begin_inset`, e.g. `Foot`, `CommandInset` is not here.
    pub kind: String,
    /// Option/property lines before the nested paragraphs (status collapsed, width "...", ...).
    pub opts: Vec<String>,
    /// Nested paragraphs when the inset has them (empty for property-only insets).
    pub blocks: Vec<Block>,
    /// Raw non-paragraph body lines for insets we preserve verbatim (Info, VSpace, ...).
    pub raw_body: Vec<String>,
}

impl NestedInset {
    pub fn name(&self) -> &str {
        self.kind.split_whitespace().next().unwrap_or(&self.kind)
    }
    pub fn variant(&self) -> &str {
        self.kind.split_once(' ').map(|(_, r)| r).unwrap_or("")
    }
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }
}

/// A LyX table (`\begin_inset Tabular`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub open_tag: String,
    pub features: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<TableCell>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    pub open_tag: String,
    pub blocks: Vec<Block>,
}

impl Table {
    pub fn new(rows: usize, cols: usize) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        let columns = (0..cols)
            .map(|_| "<column alignment=\"center\" valignment=\"top\" width=\"0pt\">".to_string())
            .collect();
        let cells = (0..rows)
            .map(|_| {
                (0..cols)
                    .map(|c| TableCell {
                        open_tag: format!(
                            "<cell alignment=\"center\" valignment=\"top\" topline=\"true\" bottomline=\"true\" leftline=\"true\"{} usebox=\"none\">",
                            if c + 1 == cols { " rightline=\"true\"" } else { "" }
                        ),
                        blocks: vec![Block::new("Plain Layout")],
                    })
                    .collect()
            })
            .collect();
        Self {
            open_tag: "<lyxtabular version=\"3\" rows=\"0\" columns=\"0\">".to_string(),
            features: "<features tabularvalignment=\"middle\">".to_string(),
            columns,
            rows: cells,
        }
    }
    pub fn rows(&self) -> usize {
        self.rows.len()
    }
    pub fn cols(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }
    pub fn cell_text(&self, r: usize, c: usize) -> String {
        self.rows
            .get(r)
            .and_then(|row| row.get(c))
            .map(|cell| {
                cell.blocks
                    .iter()
                    .map(|b| b.plain_text())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    }
    pub fn set_cell_text(&mut self, r: usize, c: usize, text: &str) -> bool {
        let Some(cell) = self.rows.get_mut(r).and_then(|row| row.get_mut(c)) else {
            return false;
        };
        cell.blocks.clear();
        let mut b = Block::new("Plain Layout");
        b.set_plain_text(text);
        cell.blocks.push(b);
        true
    }
}

impl Inline {
    /// Text content of a plain-text inline item.
    pub fn text(&self) -> Option<&str> {
        match self {
            Inline::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Plain text used for display in the editor and CLI inspection.
    pub fn display_text(&self) -> String {
        match self {
            Inline::Text { text, .. } => text.clone(),
            Inline::SpecialChar { name, .. } => special_char_display(name).to_string(),
            Inline::Formula { source } => formula_display(source),
            Inline::Space { kind, .. } => space_display(kind),
            Inline::Quotes { kind, .. } => quote_display(kind).to_string(),
            Inline::Newline { kind } => match kind.as_str() {
                "linebreak" => "\\linebreak".to_string(),
                _ => "\n".to_string(),
            },
            Inline::Command(c) => match c.kind.as_str() {
                "href" => c
                    .unquoted("name")
                    .or_else(|| c.unquoted("target"))
                    .unwrap_or_default(),
                "url" => c.unquoted("target").unwrap_or_default(),
                "ref" => format!("[ref:{}]", c.unquoted("reference").unwrap_or_default()),
                "label" => format!("[label:{}]", c.unquoted("name").unwrap_or_default()),
                "citation" => format!("[cite:{}]", c.unquoted("key").unwrap_or_default()),
                "toc" => "[Table of Contents]".to_string(),
                "include" | "input" => format!(
                    "[{}:{}]",
                    c.kind,
                    c.unquoted("filename").unwrap_or_default()
                ),
                "bibtex" => format!(
                    "[bibliography:{}]",
                    c.unquoted("bibfiles").unwrap_or_default()
                ),
                other => format!("[{other}]"),
            },
            Inline::Graphics(g) => format!("[graphic: {}]", g.filename().unwrap_or_default()),
            Inline::Nested(n) => match n.name() {
                "Foot" => format!("[footnote: {}]", nested_plain(n).trim()),
                "Marginal" => format!("[margin note: {}]", nested_plain(n).trim()),
                "Note" => format!("[note: {}]", nested_plain(n).trim()),
                "ERT" => format!("[TeX: {}]", nested_plain(n).trim()),
                "Flex" if n.variant() == "URL" => nested_plain(n),
                "Index" => format!("[index: {}]", nested_plain(n).trim()),
                "VSpace" => String::new(),
                "Caption" => format!("[caption: {}]", nested_plain(n).trim()),
                _ => nested_plain(n),
            },
            Inline::Tabular { table } => {
                let mut s = String::from("[table:");
                for row in &table.rows {
                    for cell in row {
                        s.push(' ');
                        s.push_str(
                            &cell
                                .blocks
                                .iter()
                                .map(|b| b.plain_text())
                                .collect::<Vec<_>>()
                                .join(" "),
                        );
                    }
                    s.push(';');
                }
                s.push(']');
                s
            }
            Inline::Raw { lines, .. } => lines.join(" "),
        }
    }

    pub fn fmt(&self) -> Option<&CharFmt> {
        match self {
            Inline::Text { fmt, .. }
            | Inline::SpecialChar { fmt, .. }
            | Inline::Space { fmt, .. }
            | Inline::Quotes { fmt, .. }
            | Inline::Raw { fmt, .. } => Some(fmt),
            _ => None,
        }
    }

    pub fn fmt_mut(&mut self) -> Option<&mut CharFmt> {
        match self {
            Inline::Text { fmt, .. }
            | Inline::SpecialChar { fmt, .. }
            | Inline::Space { fmt, .. }
            | Inline::Quotes { fmt, .. }
            | Inline::Raw { fmt, .. } => Some(fmt),
            _ => None,
        }
    }

    pub fn nested_blocks(&self) -> Option<&[Block]> {
        match self {
            Inline::Nested(n) => Some(&n.blocks),
            _ => None,
        }
    }

    pub fn nested_blocks_mut(&mut self) -> Option<&mut Vec<Block>> {
        match self {
            Inline::Nested(n) => Some(&mut n.blocks),
            _ => None,
        }
    }
}

fn nested_plain(n: &NestedInset) -> String {
    n.blocks
        .iter()
        .map(|b| b.plain_text())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn special_char_display(name: &str) -> &'static str {
    match name {
        "LyX" => "LyX",
        "LaTeX" => "LaTeX",
        "TeX" => "TeX",
        "LaTeX2e" => "LaTeX2e",
        "menuseparator" => "»",
        "ldots" => "…",
        "endofsentence" => ".",
        "softhyphen" => "",
        "breakableslash" => "/",
        "allowbreak" => "",
        "ligaturebreak" => "",
        "nobreakdash" => "-",
        _ => "",
    }
}

pub fn quote_display(kind: &str) -> &'static str {
    if kind.ends_with("ld") || kind.ends_with("ls") {
        if kind.ends_with("ld") {
            return "“";
        }
        return "‘";
    }
    if kind.ends_with("rd") || kind.ends_with("rs") {
        if kind.ends_with("rd") {
            return "”";
        }
        return "’";
    }
    match kind {
        "eld" => "“",
        "erd" => "”",
        "eed" => "„",
        "peld" => "“",
        _ => "\"",
    }
}

pub fn space_display(kind: &str) -> String {
    match kind {
        "~" => "\u{00A0}".to_string(),
        k if k.contains("thinspace") => "\u{2009}".to_string(),
        k if k.contains("hspace") => "\u{2003}".to_string(),
        k if k.contains("space") => " ".to_string(),
        k if k.contains("textvisiblespace") => "␣".to_string(),
        _ => " ".to_string(),
    }
}

pub fn formula_display(source: &str) -> String {
    let s = source.trim();
    if s.starts_with('$')
        || s.starts_with("\\(")
        || s.starts_with("\\[")
        || s.starts_with("\\begin")
    {
        s.to_string()
    } else {
        format!("${s}$")
    }
}

pub fn layout_display_name(layout: &str) -> &str {
    match layout {
        "Standard" => "Standard",
        "Plain Layout" => "Plain Layout",
        "Title" => "Title",
        "Author" => "Author",
        "Date" => "Date",
        "Part" => "Part",
        "Chapter" => "Chapter",
        "Section" => "Section",
        "Subsection" => "Subsection",
        "Subsubsection" => "Subsubsection",
        "Paragraph" => "Paragraph",
        "Subparagraph" => "Subparagraph",
        "Itemize" => "Itemize",
        "Enumerate" => "Enumerate",
        "Description" => "Description",
        "Labeling" => "Labeling",
        "Quote" => "Quote",
        "Quotation" => "Quotation",
        "Verse" => "Verse",
        "Verbatim" => "Verbatim",
        "LyX-Code" => "LyX-Code",
        "Abstract" => "Abstract",
        "Bibliography" => "Bibliography",
        "Section*" => "Section*",
        "Subsection*" => "Subsection*",
        "Subsubsection*" => "Subsubsection*",
        "Chapter*" => "Chapter*",
        "Paragraph*" => "Paragraph*",
        "Subparagraph*" => "Subparagraph*",
        _ => layout,
    }
}

/// All layouts the Insert / Layout menus offer.
pub const LAYOUTS: &[&str] = &[
    "Standard",
    "Title",
    "Author",
    "Date",
    "Part",
    "Chapter",
    "Chapter*",
    "Section",
    "Section*",
    "Subsection",
    "Subsection*",
    "Subsubsection",
    "Subsubsection*",
    "Paragraph",
    "Paragraph*",
    "Subparagraph",
    "Subparagraph*",
    "Itemize",
    "Enumerate",
    "Description",
    "Labeling",
    "Quote",
    "Quotation",
    "Verse",
    "Verbatim",
    "LyX-Code",
    "Abstract",
    "Bibliography",
];

/// Label shown in layout menus/combo boxes, making numbered and unnumbered headings clear.
pub fn layout_menu_label(layout: &str) -> String {
    match layout {
        "Chapter" => "Chapter (numbered)".to_string(),
        "Chapter*" => "Chapter* (unnumbered)".to_string(),
        "Section" => "Section (numbered)".to_string(),
        "Section*" => "Section* (unnumbered)".to_string(),
        "Subsection" => "Subsection (numbered)".to_string(),
        "Subsection*" => "Subsection* (unnumbered)".to_string(),
        "Subsubsection" => "Subsubsection (numbered)".to_string(),
        "Subsubsection*" => "Subsubsection* (unnumbered)".to_string(),
        "Paragraph" => "Paragraph (numbered)".to_string(),
        "Paragraph*" => "Paragraph* (unnumbered)".to_string(),
        "Subparagraph" => "Subparagraph (numbered)".to_string(),
        "Subparagraph*" => "Subparagraph* (unnumbered)".to_string(),
        other => other.to_string(),
    }
}

pub fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let inner = &t[1..t.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else {
        t.to_string()
    }
}

pub fn quote_if_needed(s: &str) -> String {
    let needs = s.is_empty()
        || s.chars().any(|c| {
            c.is_whitespace() || matches!(c, '"' | '\\' | '#' | '%' | '&' | '_' | '{' | '}')
        });
    if needs {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                _ => out.push(c),
            }
        }
        out.push('"');
        out
    } else {
        s.to_string()
    }
}

/// Quote a property value the way LyX writes it.
pub fn quote_prop(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
