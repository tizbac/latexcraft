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

    /// Find occurrences with case and whole-word options.
    pub fn find_all_options(
        &self,
        needle: &str,
        case_sensitive: bool,
        whole_word: bool,
    ) -> Vec<FindHit> {
        if needle.is_empty() {
            return Vec::new();
        }
        fn walk(
            blocks: &[Block],
            prefix: &mut Vec<usize>,
            needle: &str,
            case_sensitive: bool,
            whole_word: bool,
            out: &mut Vec<FindHit>,
        ) {
            for (i, b) in blocks.iter().enumerate() {
                prefix.push(i);
                let text = b.plain_text();
                let hay = if case_sensitive {
                    text.clone()
                } else {
                    text.to_lowercase()
                };
                let n = if case_sensitive {
                    needle.to_string()
                } else {
                    needle.to_lowercase()
                };
                let mut from = 0usize;
                while let Some(pos) = hay[from..].find(&n) {
                    let start = from + pos;
                    let end = start + n.len();
                    let boundary_ok = if whole_word {
                        let before = text[..start.min(text.len())]
                            .chars()
                            .next_back()
                            .map(|c| !c.is_alphanumeric() && c != '_')
                            .unwrap_or(true);
                        let after = text[end.min(text.len())..]
                            .chars()
                            .next()
                            .map(|c| !c.is_alphanumeric() && c != '_')
                            .unwrap_or(true);
                        before && after
                    } else {
                        true
                    };
                    if boundary_ok && text.is_char_boundary(start) && text.is_char_boundary(end) {
                        out.push(FindHit {
                            path: prefix.clone(),
                            start,
                            end,
                        });
                    }
                    from = end.max(start + 1);
                    if from > hay.len() {
                        break;
                    }
                    while from < hay.len() && !hay.is_char_boundary(from) {
                        from += 1;
                    }
                }
                walk(&b.deeper, prefix, needle, case_sensitive, whole_word, out);
                prefix.pop();
            }
        }
        let mut out = Vec::new();
        walk(
            &self.blocks,
            &mut Vec::new(),
            needle,
            case_sensitive,
            whole_word,
            &mut out,
        );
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

    /// Remove a top-level header field if present.
    pub fn remove(&mut self, key: &str) {
        let needle = format!("\\{key}");
        let mut in_preamble = false;
        self.lines.retain(|line| {
            let t = line.trim_end();
            if t == "\\begin_preamble" {
                in_preamble = true;
                return true;
            }
            if t == "\\end_preamble" {
                in_preamble = false;
                return true;
            }
            if in_preamble {
                return true;
            }
            if let Some(rest) = t.strip_prefix(&needle) {
                if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
                    return false;
                }
            }
            true
        });
    }

    /// Lines inside a `\begin_X` / `\end_X` header block (without the markers).
    pub fn section_lines(&self, start: &str, end: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for line in &self.lines {
            let t = line.trim_end();
            if t == start {
                inside = true;
                continue;
            }
            if t == end && inside {
                break;
            }
            if inside {
                out.push(line.clone());
            }
        }
        out
    }

    /// Replace or insert a `\begin_X` / `\end_X` block in the header.
    pub fn set_section_lines(&mut self, start: &str, end: &str, lines: &[String]) {
        let mut begin = None;
        let mut finish = None;
        let mut inside = false;
        for (i, line) in self.lines.iter().enumerate() {
            let t = line.trim_end();
            if t == start {
                begin = Some(i);
                inside = true;
            } else if t == end && inside {
                finish = Some(i);
                break;
            }
        }
        let cleaned: Vec<String> = lines
            .iter()
            .map(|l| l.to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        if let (Some(b), Some(e)) = (begin, finish) {
            if cleaned.is_empty() {
                self.lines.drain(b..=e);
            } else {
                let mut new_lines = vec![start.to_string()];
                new_lines.extend(cleaned);
                new_lines.push(end.to_string());
                self.lines.splice(b..=e, new_lines);
            }
        } else if !cleaned.is_empty() {
            let pos = self
                .lines
                .iter()
                .position(|l| l.trim() == "\\end_header")
                .unwrap_or(self.lines.len());
            let mut new_lines = vec![start.to_string()];
            new_lines.extend(cleaned);
            new_lines.push(end.to_string());
            for (off, line) in new_lines.into_iter().enumerate() {
                self.lines.insert(pos + off, line);
            }
        }
    }

    /// Replace all header lines starting with one of the given prefixes.
    pub fn set_prefixed_lines(&mut self, prefixes: &[&str], new_lines: &[String]) {
        let mut in_preamble = false;
        self.lines.retain(|line| {
            let t = line.trim();
            if t == "\\begin_preamble" {
                in_preamble = true;
                return true;
            }
            if t == "\\end_preamble" {
                in_preamble = false;
                return true;
            }
            if in_preamble {
                return true;
            }
            !prefixes.iter().any(|p| t.starts_with(p))
        });
        if !new_lines.is_empty() {
            let pos = self
                .lines
                .iter()
                .position(|l| l.trim() == "\\end_header")
                .unwrap_or(self.lines.len());
            for (off, line) in new_lines.iter().enumerate() {
                self.lines.insert(pos + off, line.clone());
            }
        }
    }

    /// Branch definitions as (name, selected) pairs.
    pub fn branches(&self) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        let mut current: Option<String> = None;
        let mut selected = false;
        for line in &self.lines {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("\\branch ") {
                current = Some(rest.trim().to_string());
                selected = false;
            } else if current.is_some() && t.starts_with("\\selected ") {
                selected = matches!(t.trim_start_matches("\\selected ").trim(), "true" | "1");
            } else if t == "\\end_branch" {
                if let Some(name) = current.take() {
                    out.push((name, selected));
                }
            }
        }
        out
    }

    /// Replace all branch definitions in the header.
    pub fn set_branches(&mut self, branches: &[(String, bool)]) {
        let mut in_preamble = false;
        let mut out = Vec::with_capacity(self.lines.len());
        let mut in_branch = false;
        for line in &self.lines {
            let t = line.trim();
            if t == "\\begin_preamble" {
                in_preamble = true;
            } else if t == "\\end_preamble" {
                in_preamble = false;
            }
            if !in_preamble {
                if t.starts_with("\\branch ") {
                    in_branch = true;
                    continue;
                }
                if in_branch {
                    if t == "\\end_branch" {
                        in_branch = false;
                    }
                    continue;
                }
            }
            out.push(line.clone());
        }
        let pos = out
            .iter()
            .position(|l| l.trim() == "\\end_header")
            .unwrap_or(out.len());
        let mut insert_at = pos;
        for (name, selected) in branches {
            let block = [
                format!("\\branch {name}"),
                format!("\\selected {}", if *selected { "true" } else { "false" }),
                "\\filename_suffix 0".to_string(),
                "\\color #008000 #008000".to_string(),
                "\\end_branch".to_string(),
            ];
            let len = block.len();
            for (off, line) in block.into_iter().enumerate() {
                out.insert(insert_at + off, line);
            }
            insert_at += len;
        }
        self.lines = out;
    }

    /// Whether a branch is selected in the header (None if undefined).
    pub fn branch_selected(&self, name: &str) -> Option<bool> {
        let mut in_branch = false;
        let mut current = String::new();
        let mut selected = false;
        for line in &self.lines {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("\\branch ") {
                in_branch = true;
                current = rest.trim().to_string();
                selected = false;
            } else if in_branch && t.starts_with("\\selected ") {
                selected = t.trim_start_matches("\\selected ").trim() == "true";
            } else if in_branch && t == "\\end_branch" {
                if current == name {
                    return Some(selected);
                }
                in_branch = false;
            }
        }
        None
    }

    /// Add a branch definition if missing, or update its selected state.
    pub fn ensure_branch(&mut self, name: &str, selected: bool) {
        let mut i = 0usize;
        while i < self.lines.len() {
            let t = self.lines[i].trim();
            if let Some(rest) = t.strip_prefix("\\branch ") {
                if rest.trim() == name {
                    let mut j = i + 1;
                    while j < self.lines.len() && self.lines[j].trim() != "\\end_branch" {
                        if self.lines[j].trim_start().starts_with("\\selected ") {
                            self.lines[j] =
                                format!("\\selected {}", if selected { "true" } else { "false" });
                            break;
                        }
                        j += 1;
                    }
                    return;
                }
            }
            i += 1;
        }
        let pos = self
            .lines
            .iter()
            .position(|l| l.trim() == "\\end_header")
            .unwrap_or(self.lines.len());
        let block = [
            format!("\\branch {name}"),
            format!("\\selected {}", if selected { "true" } else { "false" }),
            "\\filename_suffix 0".to_string(),
            "\\color #008000 #008000".to_string(),
            "\\end_branch".to_string(),
        ];
        for (offset, line) in block.into_iter().enumerate() {
            self.lines.insert(pos + offset, line);
        }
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
        self.emph || self.shape == "italic" || self.shape == "italics" || self.shape == "slanted"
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
    /// A graphics inset for `filename`, with no other options (LyX defaults).
    pub fn new(filename: &str) -> Self {
        Self {
            options: vec![format!("filename {}", quote_if_needed(filename))],
        }
    }

    fn line_key(line: &str) -> &str {
        line.trim().split_whitespace().next().unwrap_or("")
    }

    pub fn filename(&self) -> Option<String> {
        self.option("filename")
    }

    /// Value of an option line, with surrounding quotes removed. Flag options return `""`.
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

    /// Whether a flag option (such as `draft` or `clip`) is present.
    pub fn has_flag(&self, key: &str) -> bool {
        self.options.iter().any(|l| Self::line_key(l) == key)
    }

    /// Replace (and deduplicate) an option line, or add it when missing.
    pub fn set_option(&mut self, key: &str, value: Option<&str>) {
        let Some(value) = value else {
            self.remove_option(key);
            return;
        };
        let line = if value.is_empty() {
            format!("\t{key}")
        } else {
            format!("\t{key} {value}")
        };
        let mut found = false;
        self.options.retain_mut(|l| {
            if Self::line_key(l) == key {
                if found {
                    return false;
                }
                found = true;
                *l = line.clone();
                true
            } else {
                true
            }
        });
        if !found {
            self.options.push(line);
        }
    }

    pub fn remove_option(&mut self, key: &str) {
        self.options.retain(|l| Self::line_key(l) != key);
    }

    pub fn set_flag(&mut self, key: &str, enabled: bool) {
        if enabled {
            self.set_option(key, Some(""));
        } else {
            self.remove_option(key);
        }
    }

    /// Set or remove a flag option while keeping its position if it already exists.
    pub fn set_filename(&mut self, name: &str) {
        self.set_option("filename", Some(&quote_if_needed(name)));
    }

    /// Put options in the same order LyX writes them, keeping unknown options at the end.
    pub fn normalize(&mut self) {
        const ORDER: &[&str] = &[
            "filename",
            "scale",
            "width",
            "height",
            "keepAspectRatio",
            "scaleBeforeRotation",
            "rotateAngle",
            "rotateOrigin",
            "clip",
            "BoundingBox",
            "draft",
            "display",
            "lyxscale",
            "darkModeSensitive",
            "groupId",
            "special",
        ];
        self.options.sort_by_key(|l| {
            let key = Self::line_key(l);
            ORDER.iter().position(|k| *k == key).unwrap_or(ORDER.len())
        });
    }

    pub fn scale_percent(&self) -> f32 {
        self.option("scale")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(100.0)
    }
    pub fn set_scale_percent(&mut self, value: f32) {
        if (value - 100.0).abs() < 0.001 {
            self.remove_option("scale");
        } else {
            self.set_option("scale", Some(&format_lyx_number(value)));
        }
    }
    pub fn width(&self) -> Option<String> {
        self.option("width").filter(|v| !v.trim().is_empty())
    }
    pub fn height(&self) -> Option<String> {
        self.option("height").filter(|v| !v.trim().is_empty())
    }
    pub fn keep_aspect_ratio(&self) -> bool {
        self.has_flag("keepAspectRatio")
    }
    pub fn rotate_angle(&self) -> f32 {
        self.option("rotateAngle")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
    }
    pub fn rotate_origin(&self) -> String {
        self.option("rotateOrigin")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "center".to_string())
    }
    pub fn clip(&self) -> bool {
        self.has_flag("clip")
    }
    pub fn draft(&self) -> bool {
        self.has_flag("draft")
    }
    pub fn bounding_box(&self) -> Option<String> {
        self.option("BoundingBox").filter(|v| !v.trim().is_empty())
    }
    pub fn group_id(&self) -> Option<String> {
        self.option("groupId").filter(|v| !v.trim().is_empty())
    }
    pub fn special(&self) -> Option<String> {
        self.option("special").filter(|v| !v.trim().is_empty())
    }

    /// Convert this inset to LaTeX `\includegraphics` options, mirroring LyX's exporter.
    pub fn latex_options(&self) -> String {
        let mut opts: Vec<String> = Vec::new();
        if let Some(bb) = self.bounding_box() {
            opts.push(format!("bb={bb}"));
        }
        if self.draft() {
            opts.push("draft".to_string());
        }
        if self.clip() {
            opts.push("clip".to_string());
        }
        let width = self.width();
        let height = self.height();
        if width.is_some() || height.is_some() {
            if let Some(w) = width {
                opts.push(format!("width={}", lyx_length_to_tex(&w)));
            }
            if self.keep_aspect_ratio() {
                opts.push("keepaspectratio".to_string());
            }
        } else if let Some(s) = self.option("scale")
            && let Ok(v) = s.trim().parse::<f32>()
            && v.is_finite()
            && (v - 100.0).abs() > 0.001
        {
            opts.push(format!("scale={}", trim_tex_float(v / 100.0)));
        }
        let angle = self.rotate_angle();
        if angle.abs() > 0.0001 {
            opts.push(format!("angle={}", trim_tex_float(angle)));
            if let Some(origin) = rotate_origin_to_tex(&self.rotate_origin()) {
                opts.push(format!("origin={origin}"));
            }
        }
        if let Some(h) = height {
            opts.push(format!("height={}", lyx_length_to_tex(&h)));
        }
        if let Some(special) = self.special() {
            opts.push(special.trim().to_string());
        }
        opts.join(",")
    }
}

fn format_lyx_number(value: f32) -> String {
    if (value.fract()).abs() < 0.001 {
        format!("{}", value as i64)
    } else {
        trim_tex_float(value)
    }
}

fn trim_tex_float(value: f32) -> String {
    let mut s = format!("{value:.3}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

pub fn lyx_length_to_tex(raw: &str) -> String {
    let t = raw.trim();
    // LyX relative units: `50col%` is half the column width, `1.1em` is already TeX.
    for (suffix, macro_name) in [
        ("col%", "\\columnwidth"),
        ("text%", "\\textwidth"),
        ("line%", "\\linewidth"),
        ("baselineskip%", "\\baselineskip"),
    ] {
        if let Some(num) = t.strip_suffix(suffix)
            && let Ok(v) = num.trim().parse::<f32>()
        {
            let factor = trim_tex_float(v / 100.0);
            if factor == "1" {
                return macro_name.to_string();
            }
            return format!("{factor}{macro_name}");
        }
    }
    if let Some(num) = t.strip_suffix('%')
        && let Ok(v) = num.trim().parse::<f32>()
    {
        let factor = trim_tex_float(v / 100.0);
        if factor == "1" {
            return "\\columnwidth".to_string();
        }
        return format!("{factor}\\columnwidth");
    }
    if t.is_empty() || t.contains('\\') {
        return t.to_string();
    }
    if t.chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit() || c == '.')
    {
        for unit in ["cm", "mm", "in", "pt", "bp", "pc", "em", "ex", "px"] {
            if t.ends_with(unit) {
                return t.to_string();
            }
        }
        return format!("{t}pt");
    }
    t.to_string()
}

fn rotate_origin_to_tex(origin: &str) -> Option<&'static str> {
    match origin.trim() {
        "" | "center" => Some("c"),
        "leftBottom" => Some("bl"),
        "rightBottom" => Some("br"),
        "leftTop" => Some("tl"),
        "rightTop" => Some("tr"),
        "leftCenter" => Some("l"),
        "rightCenter" => Some("r"),
        "centerTop" => Some("t"),
        "centerBottom" => Some("b"),
        "baseline" => Some("baseline"),
        "centerBaseline" => Some("B"),
        _ => None,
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
    /// Raw `<row ...>` tags, parallel to `rows` (empty entries mean plain `<row>`).
    #[serde(default)]
    pub row_tags: Vec<String>,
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
        let mut table = Self {
            open_tag: "<lyxtabular version=\"3\" rows=\"0\" columns=\"0\">".to_string(),
            features: "<features tabularvalignment=\"middle\">".to_string(),
            columns,
            rows: cells,
            row_tags: Vec::new(),
        };
        table.sync_tags();
        table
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

    fn default_cell_tag(_col: usize, _cols: usize) -> String {
        "<cell alignment=\"center\" valignment=\"top\" topline=\"true\" leftline=\"true\" usebox=\"none\">"
            .to_string()
    }

    /// Insert a row at `at` (0..=rows), copying column count and column alignment.
    pub fn insert_row(&mut self, at: usize) {
        let cols = self.cols().max(1);
        if self.rows.is_empty() {
            self.rows.push(Vec::new());
        }
        let at = at.min(self.rows.len());
        let row: Vec<TableCell> = (0..cols)
            .map(|c| TableCell {
                open_tag: Self::default_cell_tag(c, cols),
                blocks: vec![Block::new("Plain Layout")],
            })
            .collect();
        self.rows.insert(at, row);
        if self.row_tags.len() < self.rows.len() - 1 {
            self.row_tags
                .resize(self.rows.len() - 1, "<row>".to_string());
        }
        self.row_tags
            .insert(at.min(self.row_tags.len()), "<row>".to_string());
        self.sync_tags();
    }

    /// Insert a column at `at` (0..=cols).
    pub fn insert_col(&mut self, at: usize) {
        let cols = self.cols().max(1);
        let at = at.min(cols);
        let template = self
            .columns
            .get(at.min(cols.saturating_sub(1)))
            .cloned()
            .unwrap_or_else(|| {
                "<column alignment=\"center\" valignment=\"top\" width=\"0pt\">".to_string()
            });
        self.columns.insert(at.min(self.columns.len()), template);
        for row in &mut self.rows {
            row.insert(
                at.min(row.len()),
                TableCell {
                    open_tag: Self::default_cell_tag(at, cols + 1),
                    blocks: vec![Block::new("Plain Layout")],
                },
            );
        }
        self.sync_tags();
    }

    /// Remove a row; the table always keeps at least one row.
    pub fn remove_row(&mut self, at: usize) -> bool {
        if self.rows.len() <= 1 || at >= self.rows.len() {
            return false;
        }
        self.rows.remove(at);
        if at < self.row_tags.len() {
            self.row_tags.remove(at);
        }
        self.sync_tags();
        true
    }

    /// Remove a column; the table always keeps at least one column.
    pub fn remove_col(&mut self, at: usize) -> bool {
        let cols = self.cols();
        if cols <= 1 || at >= cols {
            return false;
        }
        if at < self.columns.len() {
            self.columns.remove(at);
        }
        for row in &mut self.rows {
            if at < row.len() {
                row.remove(at);
            }
        }
        self.sync_tags();
        true
    }

    /// Copy a row and insert it immediately below.
    pub fn copy_row(&mut self, at: usize) -> bool {
        let Some(row) = self.rows.get(at).cloned() else {
            return false;
        };
        let insert_at = (at + 1).min(self.rows.len());
        let tag = self
            .row_tags
            .get(at)
            .cloned()
            .unwrap_or_else(|| "<row>".to_string());
        self.rows.insert(insert_at, row);
        if self.row_tags.len() < self.rows.len() - 1 {
            self.row_tags
                .resize(self.rows.len() - 1, "<row>".to_string());
        }
        self.row_tags
            .insert(insert_at.min(self.row_tags.len()), tag);
        self.sync_tags();
        true
    }

    /// Copy a column and insert it immediately to the right.
    pub fn copy_col(&mut self, at: usize) -> bool {
        let cols = self.cols();
        if at >= cols {
            return false;
        }
        let template = self.columns.get(at).cloned().unwrap_or_else(|| {
            "<column alignment=\"center\" valignment=\"top\" width=\"0pt\">".to_string()
        });
        let insert_at = (at + 1).min(self.columns.len());
        self.columns.insert(insert_at, template);
        for row in &mut self.rows {
            if let Some(cell) = row.get(at).cloned() {
                let cell_at = (at + 1).min(row.len());
                row.insert(cell_at, cell);
            }
        }
        self.sync_tags();
        true
    }

    /// Move a row one position up; returns whether anything moved.
    pub fn move_row_up(&mut self, at: usize) -> bool {
        if at == 0 || at >= self.rows.len() {
            return false;
        }
        self.rows.swap(at, at - 1);
        if at < self.row_tags.len() && at - 1 < self.row_tags.len() {
            self.row_tags.swap(at, at - 1);
        }
        self.sync_tags();
        true
    }

    /// Move a row one position down; returns whether anything moved.
    pub fn move_row_down(&mut self, at: usize) -> bool {
        if at + 1 >= self.rows.len() {
            return false;
        }
        self.rows.swap(at, at + 1);
        if at + 1 < self.row_tags.len() && at < self.row_tags.len() {
            self.row_tags.swap(at, at + 1);
        }
        self.sync_tags();
        true
    }

    /// Move a column one position left.
    pub fn move_col_left(&mut self, at: usize) -> bool {
        if at == 0 || at >= self.cols() {
            return false;
        }
        if at < self.columns.len() {
            self.columns.swap(at, at - 1);
        }
        for row in &mut self.rows {
            if at < row.len() {
                row.swap(at, at - 1);
            }
        }
        self.sync_tags();
        true
    }

    /// Move a column one position right.
    pub fn move_col_right(&mut self, at: usize) -> bool {
        if at + 1 >= self.cols() {
            return false;
        }
        if at + 1 < self.columns.len() {
            self.columns.swap(at, at + 1);
        }
        for row in &mut self.rows {
            if at + 1 < row.len() {
                row.swap(at, at + 1);
            }
        }
        self.sync_tags();
        true
    }

    /// Set the LaTeX alignment of one column (left/center/right/block/decimal) on the
    /// column and cells. `justify` is accepted as an alias for LyX's `block`.
    pub fn set_column_alignment(&mut self, col: usize, alignment: &str) {
        let alignment = match alignment {
            "left" | "right" | "center" | "block" | "decimal" => alignment,
            "justify" | "justified" => "block",
            _ => "center",
        };
        if let Some(line) = self.columns.get_mut(col) {
            *line = set_tag_attr(line, "alignment", alignment);
        }
        for row in &mut self.rows {
            if let Some(cell) = row.get_mut(col) {
                cell.open_tag = set_tag_attr(&cell.open_tag, "alignment", alignment);
            }
        }
    }

    pub fn set_table_valignment(&mut self, valign: &str) {
        let valign = match valign {
            "top" | "middle" | "bottom" => valign,
            _ => "middle",
        };
        self.features = set_tag_attr(&self.features, "tabularvalignment", valign);
    }

    pub fn set_column_valignment(&mut self, col: usize, valign: &str) {
        let valign = match valign {
            "top" | "middle" | "bottom" => valign,
            _ => "top",
        };
        if let Some(line) = self.columns.get_mut(col) {
            *line = set_tag_attr(line, "valignment", valign);
        }
        for row in &mut self.rows {
            if let Some(cell) = row.get_mut(col) {
                cell.open_tag = set_tag_attr(&cell.open_tag, "valignment", valign);
            }
        }
    }

    pub fn set_cell_valignment(&mut self, r: usize, c: usize, valign: &str) {
        let valign = match valign {
            "top" | "middle" | "bottom" => valign,
            _ => "top",
        };
        if let Some(cell) = self.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
            cell.open_tag = set_tag_attr(&cell.open_tag, "valignment", valign);
        }
    }

    pub fn set_column_width(&mut self, col: usize, width: &str) {
        if let Some(line) = self.columns.get_mut(col) {
            *line = set_tag_attr(line, "width", width.trim());
            if !matches!(
                tag_attr(line, "alignment").as_deref(),
                Some("left" | "right" | "center" | "block" | "decimal")
            ) {
                *line = set_tag_attr(line, "alignment", "left");
            }
        }
    }

    pub fn set_column_varwidth(&mut self, col: usize, variable: bool) {
        if let Some(line) = self.columns.get_mut(col) {
            *line = set_tag_attr(line, "varwidth", if variable { "true" } else { "false" });
            if variable {
                *line = set_tag_attr(line, "width", "0pt");
            }
        }
    }

    pub fn column_is_varwidth(&self, col: usize) -> bool {
        self.columns
            .get(col)
            .and_then(|line| tag_attr(line, "varwidth"))
            .as_deref()
            == Some("true")
    }

    pub fn set_row_attr(&mut self, row: usize, attr: &str, enabled: bool) {
        self.sync_tags();
        if row >= self.rows.len()
            || !matches!(attr, "endfirsthead" | "endhead" | "endfoot" | "endlastfoot")
        {
            return;
        }
        if self.row_tags.len() < self.rows.len() {
            self.row_tags.resize(self.rows.len(), "<row>".to_string());
        }
        let value = if enabled { "true" } else { "false" };
        if let Some(tag) = self.row_tags.get_mut(row) {
            if tag.trim().is_empty() {
                *tag = "<row>".to_string();
            }
            *tag = set_tag_attr(tag, attr, value);
        }
    }

    pub fn row_has_attr(&self, row: usize, attr: &str) -> bool {
        self.row_tags
            .get(row)
            .and_then(|tag| tag_attr(tag, attr))
            .as_deref()
            == Some("true")
    }

    pub fn set_table_rotation(&mut self, degrees: i32) {
        if degrees == 0 {
            self.features = set_tag_attr(&self.features, "rotate", "0");
        } else {
            self.features = set_tag_attr(&self.features, "rotate", &degrees.to_string());
        }
    }

    pub fn set_cell_rotation(&mut self, r: usize, c: usize, degrees: i32) {
        if let Some(cell) = self.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
            cell.open_tag = set_tag_attr(&cell.open_tag, "rotate", &degrees.to_string());
        }
    }

    pub fn set_booktabs(&mut self, enabled: bool) {
        self.features = set_tag_attr(
            &self.features,
            "booktabs",
            if enabled { "true" } else { "false" },
        );
    }

    pub fn is_booktabs(&self) -> bool {
        tag_attr(&self.features, "booktabs").as_deref() == Some("true")
    }

    pub fn set_longtable(&mut self, enabled: bool) {
        self.features = set_tag_attr(
            &self.features,
            "islongtable",
            if enabled { "true" } else { "false" },
        );
    }

    pub fn is_longtable(&self) -> bool {
        tag_attr(&self.features, "islongtable").as_deref() == Some("true")
    }

    fn cell_line_mut(&mut self, r: usize, c: usize, side: &str) -> Option<&mut TableCell> {
        let cell = self.rows.get_mut(r)?.get_mut(c)?;
        let current = tag_attr(&cell.open_tag, side).as_deref() == Some("true");
        cell.open_tag = set_tag_attr(&cell.open_tag, side, if current { "false" } else { "true" });
        Some(cell)
    }

    pub fn toggle_cell_line(&mut self, r: usize, c: usize, side: &str) -> bool {
        if !matches!(side, "topline" | "bottomline" | "leftline" | "rightline") {
            return false;
        }
        self.cell_line_mut(r, c, side).is_some()
    }

    pub fn set_all_borders(&mut self, enabled: bool) {
        let value = if enabled { "true" } else { "false" };
        for row in &mut self.rows {
            for cell in row {
                for side in ["topline", "bottomline", "leftline", "rightline"] {
                    cell.open_tag = set_tag_attr(&cell.open_tag, side, value);
                }
            }
        }
    }

    pub fn set_outer_borders(&mut self, enabled: bool) {
        let rows = self.rows.len();
        let cols = self.cols();
        let value = if enabled { "true" } else { "false" };
        for (ri, row) in self.rows.iter_mut().enumerate() {
            for (ci, cell) in row.iter_mut().enumerate() {
                if ri == 0 {
                    cell.open_tag = set_tag_attr(&cell.open_tag, "topline", value);
                }
                if ri + 1 == rows {
                    cell.open_tag = set_tag_attr(&cell.open_tag, "bottomline", value);
                }
                if ci == 0 {
                    cell.open_tag = set_tag_attr(&cell.open_tag, "leftline", value);
                }
                if ci + 1 == cols {
                    cell.open_tag = set_tag_attr(&cell.open_tag, "rightline", value);
                }
            }
        }
    }

    pub fn toggle_inner_lines(&mut self) {
        let rows = self.rows.len();
        let cols = self.cols();
        for (ri, row) in self.rows.iter_mut().enumerate() {
            for (ci, cell) in row.iter_mut().enumerate() {
                if ri + 1 < rows {
                    let cur = tag_attr(&cell.open_tag, "bottomline").as_deref() == Some("true");
                    cell.open_tag = set_tag_attr(
                        &cell.open_tag,
                        "bottomline",
                        if cur { "false" } else { "true" },
                    );
                }
                if ci + 1 < cols {
                    let cur = tag_attr(&cell.open_tag, "rightline").as_deref() == Some("true");
                    cell.open_tag = set_tag_attr(
                        &cell.open_tag,
                        "rightline",
                        if cur { "false" } else { "true" },
                    );
                }
            }
        }
    }

    /// Merge the selected cell with the next normal cell to the right.
    pub fn merge_right(&mut self, r: usize, c: usize) -> bool {
        let cols = self.cols();
        let Some(row) = self.rows.get_mut(r) else {
            return false;
        };
        if c + 1 >= cols {
            return false;
        }
        let mut target = None;
        let mut k = c;
        while k < cols {
            let val = tag_attr(&row[k].open_tag, "multicolumn");
            if k == c {
                if matches!(val.as_deref(), Some("2" | "4")) {
                    return false;
                }
                k += 1;
                continue;
            }
            if matches!(val.as_deref(), Some("2")) {
                k += 1;
                continue;
            }
            target = Some(k);
            break;
        }
        let Some(t) = target else {
            return false;
        };
        row[c].open_tag = set_tag_attr(&row[c].open_tag, "multicolumn", "1");
        row[t].open_tag = set_tag_attr(&row[t].open_tag, "multicolumn", "2");
        true
    }

    /// Merge the selected cell with the next normal cell below.
    pub fn merge_down(&mut self, r: usize, c: usize) -> bool {
        let rows = self.rows.len();
        if r + 1 >= rows {
            return false;
        }
        let mut target = None;
        let mut k = r + 1;
        while k < rows {
            let val = self.rows[k]
                .get(c)
                .and_then(|cell| tag_attr(&cell.open_tag, "multirow"));
            if matches!(val.as_deref(), Some("4")) {
                k += 1;
                continue;
            }
            target = Some(k);
            break;
        }
        let Some(t) = target else {
            return false;
        };
        if let Some(cell) = self.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
            cell.open_tag = set_tag_attr(&cell.open_tag, "multirow", "3");
        }
        if let Some(cell) = self.rows.get_mut(t).and_then(|row| row.get_mut(c)) {
            cell.open_tag = set_tag_attr(&cell.open_tag, "multirow", "4");
        }
        true
    }

    pub fn split_cell(&mut self, r: usize, c: usize) {
        let cols = self.cols();
        let rows = self.rows.len();
        if let Some(row) = self.rows.get_mut(r) {
            let mut k = c;
            while k < cols {
                let part = row
                    .get(k)
                    .and_then(|cell| tag_attr(&cell.open_tag, "multicolumn"));
                if k == c || matches!(part.as_deref(), Some("2")) {
                    if let Some(cell) = row.get_mut(k) {
                        cell.open_tag = set_tag_attr(&cell.open_tag, "multicolumn", "0");
                    }
                    k += 1;
                } else {
                    break;
                }
            }
        }
        for k in r..rows {
            let part = self.rows[k]
                .get(c)
                .and_then(|cell| tag_attr(&cell.open_tag, "multirow"));
            if k == r || matches!(part.as_deref(), Some("4")) {
                if let Some(cell) = self.rows[k].get_mut(c) {
                    cell.open_tag = set_tag_attr(&cell.open_tag, "multirow", "0");
                }
            } else {
                break;
            }
        }
    }

    /// Bring column/cell XML-ish tags in sync with the current row/column count and borders.
    pub fn sync_tags(&mut self) {
        let cols = self.cols();
        while self.columns.len() < cols {
            self.columns
                .push("<column alignment=\"center\" valignment=\"top\" width=\"0pt\">".to_string());
        }
        self.columns.truncate(cols);
        if self.row_tags.len() < self.rows.len() {
            self.row_tags.resize(self.rows.len(), "<row>".to_string());
        }
        self.row_tags.truncate(self.rows.len());
        self.open_tag = set_tag_attr(&self.open_tag, "rows", &self.rows.len().to_string());
        self.open_tag = set_tag_attr(&self.open_tag, "columns", &cols.to_string());
        let align_of = |i: usize, columns: &[String]| {
            columns
                .get(i)
                .and_then(|tag| tag_attr(tag, "alignment"))
                .unwrap_or_else(|| "center".to_string())
        };
        let aligns: Vec<String> = (0..cols).map(|c| align_of(c, &self.columns)).collect();
        let row_count = self.rows.len();
        for (ri, row) in self.rows.iter_mut().enumerate() {
            for (ci, cell) in row.iter_mut().enumerate() {
                let mut tag = cell.open_tag.clone();
                if let Some(a) = aligns.get(ci) {
                    tag = set_tag_attr(&tag, "alignment", a);
                }
                // Preserve explicit border toggles; supply LyX grid defaults only when an
                // attribute is missing (top/left on every cell, bottom/right on the edges).
                if !tag_has_attr(&tag, "topline") {
                    tag = set_tag_attr(&tag, "topline", "true");
                }
                if !tag_has_attr(&tag, "leftline") {
                    tag = set_tag_attr(&tag, "leftline", "true");
                }
                if !tag_has_attr(&tag, "bottomline") {
                    let bottom = ri + 1 == row_count;
                    tag = set_tag_attr(&tag, "bottomline", if bottom { "true" } else { "false" });
                }
                if !tag_has_attr(&tag, "rightline") {
                    let right = ci + 1 == cols;
                    tag = set_tag_attr(&tag, "rightline", if right { "true" } else { "false" });
                }
                cell.open_tag = tag;
            }
            while row.len() < cols {
                let c = row.len();
                row.push(TableCell {
                    open_tag: Self::default_cell_tag(c, cols),
                    blocks: vec![Block::new("Plain Layout")],
                });
            }
            row.truncate(cols);
        }
    }
}

fn tag_has_attr(tag: &str, key: &str) -> bool {
    tag.contains(&format!("{key}=\""))
}

fn tag_attr(tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

fn set_tag_attr(tag: &str, key: &str, value: &str) -> String {
    let needle = format!("{key}=\"");
    if let Some(start) = tag.find(&needle) {
        let rest = &tag[start + needle.len()..];
        if let Some(end_rel) = rest.find('"') {
            let end = start + needle.len() + end_rel;
            let mut out = String::with_capacity(tag.len() + value.len());
            out.push_str(&tag[..start]);
            out.push_str(&needle);
            out.push_str(value);
            out.push_str(&tag[end..]);
            return out;
        }
    }
    // Insert before the closing `>`.
    if let Some(close) = tag.rfind('>') {
        let mut out = String::with_capacity(tag.len() + key.len() + value.len() + 4);
        out.push_str(&tag[..close]);
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        out.push_str(value);
        out.push('"');
        out.push_str(&tag[close..]);
        out
    } else {
        tag.to_string()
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
                "newpage" => "\n[new page]\n".to_string(),
                "pagebreak" => "\n[page break]\n".to_string(),
                "nopagebreak" => "\n[no page break]\n".to_string(),
                "clearpage" => "\n[clear page]\n".to_string(),
                "cleardoublepage" => "\n[clear double page]\n".to_string(),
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
                "counter" => format!(
                    "[counter {}: {}]",
                    c.unquoted("counter").unwrap_or_default(),
                    c.unquoted("LatexCommand").unwrap_or_default()
                ),
                other => format!("[{other}]"),
            },
            Inline::Graphics(g) => format!("[graphic: {}]", g.filename().unwrap_or_default()),
            Inline::Nested(n) => match n.name() {
                "Foot" => format!("[footnote: {}]", nested_plain(n).trim()),
                "Marginal" => format!("[margin note: {}]", nested_plain(n).trim()),
                "Note" => match n.variant() {
                    "Comment" => format!("[comment: {}]", nested_plain(n).trim()),
                    "Greyedout" => format!("[greyed out: {}]", nested_plain(n).trim()),
                    _ => format!("[note: {}]", nested_plain(n).trim()),
                },
                "ERT" => format!("[TeX: {}]", nested_plain(n).trim()),
                "Flex" if n.variant() == "URL" => nested_plain(n),
                "Index" => format!("[index: {}]", nested_plain(n).trim()),
                "VSpace" => format!("[vspace: {}]", n.variant()),
                "Phantom" => {
                    format!("[phantom {}: {}]", n.variant(), nested_plain(n).trim())
                }
                "Info" => {
                    let ty = n
                        .raw_body
                        .iter()
                        .find_map(|l| l.trim().strip_prefix("type").map(str::trim))
                        .unwrap_or("")
                        .trim_matches('"');
                    let arg = n
                        .raw_body
                        .iter()
                        .find_map(|l| l.trim().strip_prefix("arg").map(str::trim))
                        .unwrap_or("")
                        .trim_matches('"');
                    if arg.is_empty() {
                        format!("[info: {ty}]")
                    } else {
                        format!("[info: {ty} {arg}]")
                    }
                }
                "Branch" => format!("[branch {}: {}]", n.variant(), nested_plain(n).trim()),
                "Wrap" => format!("[wrap {}: {}]", n.variant(), nested_plain(n).trim()),
                "Preview" => format!("[preview: {}]", nested_plain(n).trim()),
                "listings" | "Listings" => {
                    format!(
                        "[listing: {}]",
                        nested_plain(n).lines().next().unwrap_or("").trim()
                    )
                }
                "External" | "external" => {
                    let file = n
                        .opts
                        .iter()
                        .chain(n.raw_body.iter())
                        .find_map(|l| l.trim().strip_prefix("filename ").map(str::trim))
                        .unwrap_or("");
                    format!("[external: {}]", file.trim_matches('"'))
                }
                "FloatList" => format!("[list of {}]", n.variant()),
                "IndexMacro" => format!("[index {}: {}]", n.variant(), nested_plain(n).trim()),
                "IPA" | "ipa" => format!("[IPA: {}]", nested_plain(n).trim()),
                "IPADeco" => format!("[IPA deco {}: {}]", n.variant(), nested_plain(n).trim()),
                "script" => {
                    let body = nested_plain(n);
                    if n.variant() == "subscript" {
                        format!("_{{{}}}", body.trim())
                    } else {
                        format!("^{{{}}}", body.trim())
                    }
                }
                "Caption" => format!("[caption: {}]", nested_plain(n).trim()),
                "Float" => format!("[float {}: {}]", n.variant(), nested_plain(n).trim()),
                "Box" => format!("[box {}: {}]", n.variant(), nested_plain(n).trim()),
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
        "LyX" => "LaTeXCraft",
        "LaTeX" => "LaTeX",
        "TeX" => "TeX",
        "LaTeX2e" => "LaTeX2e",
        "menuseparator" => "»",
        "ldots" => "…",
        "endofsentence" => ".",
        "softhyphen" | "hyphenation" => "",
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
    let k = kind.trim();
    match k {
        "~" => "\u{00A0}".to_string(),
        "\\space{}" | "space" => " ".to_string(),
        "\\textvisiblespace{}" | "textvisiblespace" => "␣".to_string(),
        "\\thinspace{}" | "thinspace" => "\u{2009}".to_string(),
        "\\medspace{}" | "medspace" => "\u{205F}".to_string(),
        "\\thickspace{}" | "thickspace" => "\u{2005}".to_string(),
        "\\negthinspace{}" | "negthinspace" => "·".to_string(),
        "\\negmedspace{}" | "negmedspace" => "·".to_string(),
        "\\negthickspace{}" | "negthickspace" => "·".to_string(),
        "\\quad{}" | "quad" => "\u{2003}".to_string(),
        "\\qquad{}" | "qquad" => "\u{2003}\u{2003}".to_string(),
        "\\enspace{}" | "enspace" => "\u{2002}".to_string(),
        "\\enskip{}" | "enskip" => "\u{2002}".to_string(),
        "\\hfill{}" | "\\hspace*{\\fill}" => "\u{2003}".to_string(),
        "\\dotfill{}" => "…".to_string(),
        "\\hrulefill{}" | "\\leftarrowfill{}" | "\\rightarrowfill{}" | "\\upbracefill{}"
        | "\\downbracefill{}" => "———".to_string(),
        k if k.contains("hspace") => "\u{2003}".to_string(),
        k if k.contains("hfill") || k.contains("fill") => "\u{2003}".to_string(),
        k if k.contains("space") => " ".to_string(),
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
        "LyX-Code" => "Code Block",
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
        "LyX-Code" => "Code Block".to_string(),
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
