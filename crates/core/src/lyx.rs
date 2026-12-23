//! Reader and writer for LyX's `.lyx` document format.

use crate::model::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyxError {
    pub message: String,
    pub line: usize,
}

impl std::fmt::Display for LyxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for LyxError {}

type Result<T> = std::result::Result<T, LyxError>;

/// Parse a `.lyx` file into the structured document model.
pub fn parse(input: &str) -> Result<Document> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let lines: Vec<&str> = input.lines().map(|l| l.trim_end_matches('\r')).collect();
    let version_line = lines.first().copied().unwrap_or("").to_string();
    let mut lyx_format = 620u32;
    for l in lines.iter().take(10) {
        if let Some(rest) = l.strip_prefix("\\lyxformat ") {
            if let Ok(n) = rest.trim().parse::<u32>() {
                lyx_format = n;
            }
            break;
        }
    }
    let header_start = lines
        .iter()
        .position(|l| l.trim() == "\\begin_header")
        .ok_or_else(|| LyxError {
            message: "missing \\begin_header".into(),
            line: 1,
        })?;
    let header_end = lines
        .iter()
        .skip(header_start + 1)
        .position(|l| l.trim() == "\\end_header")
        .map(|p| p + header_start + 1)
        .ok_or_else(|| LyxError {
            message: "missing \\end_header".into(),
            line: header_start + 1,
        })?;
    let header = Header {
        lines: lines[header_start + 1..header_end]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };
    let body_start = lines
        .iter()
        .skip(header_end + 1)
        .position(|l| l.trim() == "\\begin_body")
        .map(|p| p + header_end + 1)
        .ok_or_else(|| LyxError {
            message: "missing \\begin_body".into(),
            line: header_end + 1,
        })?;
    let body_end = lines
        .iter()
        .skip(body_start + 1)
        .position(|l| l.trim() == "\\end_body")
        .map(|p| p + body_start + 1)
        .unwrap_or(lines.len());
    let mut parser = BodyParser {
        lines: &lines[body_start + 1..body_end],
        pos: 0,
    };
    let blocks = parser.parse_blocks(false)?;
    let mut doc = Document {
        lyx_format,
        version_line,
        header,
        blocks,
    };
    if doc.blocks.is_empty() {
        doc.blocks.push(Block::new("Standard"));
    }
    doc.normalize();
    Ok(doc)
}

struct BodyParser<'a> {
    lines: &'a [&'a str],
    pos: usize,
}

impl<'a> BodyParser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.pos).copied()
    }
    fn next(&mut self) -> Option<&'a str> {
        let l = self.lines.get(self.pos).copied();
        if l.is_some() {
            self.pos += 1;
        }
        l
    }
    fn skip_blank(&mut self) {
        while let Some(l) = self.peek() {
            if l.trim().is_empty() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_blocks(&mut self, in_deeper: bool) -> Result<Vec<Block>> {
        let mut blocks: Vec<Block> = Vec::new();
        loop {
            self.skip_blank();
            let Some(line) = self.peek() else { break };
            let t = line.trim();
            if t == "\\end_deeper" {
                if in_deeper {
                    self.pos += 1;
                }
                break;
            }
            if !in_deeper && (t == "\\end_body" || t == "\\end_document") {
                break;
            }
            if t.starts_with("\\begin_deeper") {
                self.pos += 1;
                let children = self.parse_blocks(true)?;
                if let Some(last) = blocks.last_mut() {
                    last.deeper.extend(children);
                } else {
                    blocks.extend(children);
                }
                continue;
            }
            if let Some(rest) = t.strip_prefix("\\begin_layout ") {
                let layout = rest.trim().to_string();
                self.pos += 1;
                let block = self.parse_block_body(layout)?;
                blocks.push(block);
                continue;
            }
            // Unknown top-level line: skip it rather than rejecting a slightly newer LyX file.
            self.pos += 1;
        }
        Ok(blocks)
    }

    fn parse_block_body(&mut self, layout: String) -> Result<Block> {
        let mut block = Block::new(layout);
        let mut fmt = CharFmt::default();
        loop {
            let Some(line) = self.next() else { break };
            let trimmed = line.trim();
            if trimmed == "\\end_layout" {
                break;
            }
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("\\begin_inset ") {
                let inline = self.parse_inset(rest.trim(), &fmt)?;
                block.runs.push(inline);
                continue;
            }
            if let Some(pos) = line.find("\\begin_inset ") {
                if pos > 0 {
                    parse_content_line(&line[..pos], &mut fmt, &mut block);
                    let header = line[pos + "\\begin_inset ".len()..].trim().to_string();
                    let inline = self.parse_inset(&header, &fmt)?;
                    block.runs.push(inline);
                    continue;
                }
            }
            if trimmed.starts_with("\\begin_layout") {
                // Malformed nesting: ignore the stray layout opener.
                continue;
            }
            if trimmed == "\\begin_deeper" || trimmed == "\\end_deeper" {
                // Deeper sections belong at the body level; ignore here if encountered.
                continue;
            }
            parse_content_line(line, &mut fmt, &mut block);
        }
        normalize_runs(&mut block.runs);
        Ok(block)
    }

    /// Consume lines up to the matching `\end_inset`, handling nested insets.
    fn collect_inset_body(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        while let Some(line) = self.next() {
            let t = line.trim();
            if t.starts_with("\\begin_inset ") {
                depth += 1;
                out.push(line.to_string());
            } else if t == "\\end_inset" {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                out.push(line.to_string());
            } else {
                out.push(line.to_string());
            }
        }
        out
    }

    fn parse_inset(&mut self, header: &str, fmt: &CharFmt) -> Result<Inline> {
        let (name, rest) = match header.split_once(char::is_whitespace) {
            Some((n, r)) => (n, r.trim()),
            None => (header.trim(), ""),
        };
        match name {
            "space" => {
                let body = self.collect_inset_body();
                let mut length = None;
                for l in body {
                    let t = l.trim();
                    if let Some(v) = t.strip_prefix("\\length ") {
                        length = Some(v.trim().to_string());
                    }
                }
                Ok(Inline::Space {
                    kind: rest.to_string(),
                    length,
                    fmt: fmt.clone(),
                })
            }
            "Quotes" => {
                self.collect_inset_body();
                Ok(Inline::Quotes {
                    kind: rest.to_string(),
                    fmt: fmt.clone(),
                })
            }
            "Newline" => {
                self.collect_inset_body();
                Ok(Inline::Newline {
                    kind: rest.to_string(),
                })
            }
            "Newpage" => {
                self.collect_inset_body();
                Ok(Inline::Newline {
                    kind: rest.to_string(),
                })
            }
            "Formula" => {
                let body = self.collect_inset_body();
                let mut parts: Vec<String> = Vec::new();
                if !rest.is_empty() {
                    parts.push(rest.to_string());
                }
                let mut body_trimmed: Vec<String> = body;
                while body_trimmed.last().is_some_and(|l| l.trim().is_empty()) {
                    body_trimmed.pop();
                }
                while body_trimmed.first().is_some_and(|l| l.trim().is_empty()) && parts.is_empty()
                {
                    body_trimmed.remove(0);
                }
                parts.extend(body_trimmed);
                let source = parts.join("\n").trim().to_string();
                Ok(Inline::Formula { source })
            }
            "CommandInset" => {
                let kind = rest.to_string();
                let body = self.collect_inset_body();
                let mut props = Vec::new();
                for l in body {
                    let t = l.trim();
                    if t.is_empty() {
                        continue;
                    }
                    if let Some((k, v)) = t.split_once(char::is_whitespace) {
                        props.push((k.to_string(), v.trim().to_string()));
                    } else {
                        props.push((t.to_string(), String::new()));
                    }
                }
                Ok(Inline::Command(CommandInset { kind, props }))
            }
            "Graphics" => {
                let body = self.collect_inset_body();
                let options = body
                    .into_iter()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                Ok(Inline::Graphics(GraphicsInset { options }))
            }
            "Tabular" => {
                let body = self.collect_inset_body();
                let table = parse_table(&body);
                Ok(Inline::Tabular { table })
            }
            _ => {
                let body = self.collect_inset_body();
                Ok(parse_nested_inset(header.trim(), &body))
            }
        }
    }
}

fn parse_nested_inset(header: &str, body: &[String]) -> Inline {
    let first_layout = body
        .iter()
        .position(|l| l.trim_start().starts_with("\\begin_layout"));
    if let Some(start) = first_layout {
        let mut opts = Vec::new();
        for l in &body[..start] {
            let t = l.trim_end();
            if !t.trim().is_empty() {
                opts.push(t.to_string());
            }
        }
        let sub_lines: Vec<&str> = body[start..].iter().map(String::as_str).collect();
        let mut parser = BodyParser {
            lines: &sub_lines,
            pos: 0,
        };
        let blocks = parser.parse_blocks(false).unwrap_or_default();
        Inline::Nested(NestedInset {
            kind: header.to_string(),
            opts,
            blocks,
            raw_body: Vec::new(),
        })
    } else {
        let raw_body = body
            .iter()
            .map(|l| l.trim_end().to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        Inline::Nested(NestedInset {
            kind: header.to_string(),
            opts: Vec::new(),
            blocks: Vec::new(),
            raw_body,
        })
    }
}

fn parse_content_line(line: &str, fmt: &mut CharFmt, block: &mut Block) {
    let mut text_buf = String::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' {
            // A backslash command in text.
            let start = i;
            i += 1;
            let mut name = String::new();
            while i < chars.len()
                && (chars[i].is_ascii_alphabetic() || chars[i].is_ascii_digit() || chars[i] == '_')
            {
                name.push(chars[i]);
                i += 1;
            }
            if name.is_empty() {
                // A literal escaped character or unknown control symbol.
                if i < chars.len() {
                    let c = chars[i];
                    if c == '\\' || c == ' ' {
                        text_buf.push(c);
                    } else {
                        text_buf.push(c);
                    }
                    i += 1;
                } else {
                    text_buf.push('\\');
                }
                continue;
            }
            let rest: String = chars[i..].iter().collect();
            let rest_trim = rest.trim_start();
            let consumed_rest = {
                flush_text(&mut text_buf, fmt, block);
                match name.as_str() {
                    "SpecialChar" => {
                        let arg = rest_trim.split_whitespace().next().unwrap_or("");
                        block.runs.push(Inline::SpecialChar {
                            name: arg.to_string(),
                            fmt: fmt.clone(),
                        });
                        true
                    }
                    "backslash" => {
                        block.runs.push(Inline::Text {
                            text: "\\".to_string(),
                            fmt: fmt.clone(),
                        });
                        // `\backslash` normally occupies its own line; if more text follows,
                        // continue after it rather than swallowing it.
                        true
                    }
                    "family" => {
                        let v = value(rest_trim);
                        fmt.family = if v == "default" {
                            "default".into()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "series" => {
                        let v = value(rest_trim);
                        fmt.series = if v == "default" || v == "medium" {
                            "default".into()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "shape" => {
                        let v = value(rest_trim);
                        fmt.shape = if v == "default" || v == "up" {
                            "default".into()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "size" => {
                        let v = value(rest_trim);
                        fmt.size = if v == "default" {
                            "default".into()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "lang" => {
                        fmt.lang = value(rest_trim).to_string();
                        true
                    }
                    "color" => {
                        let v = value(rest_trim);
                        fmt.color = if v == "none" || v == "inherit" || v == "default" {
                            String::new()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "bar" => {
                        let v = value(rest_trim);
                        fmt.bar = if v == "default" {
                            "no".into()
                        } else {
                            v.to_string()
                        };
                        true
                    }
                    "emph" => {
                        fmt.emph = match value(rest_trim) {
                            "on" => true,
                            "off" | "default" => false,
                            "toggle" => !fmt.emph,
                            _ => false,
                        };
                        true
                    }
                    "noun" => {
                        fmt.noun = match value(rest_trim) {
                            "on" => true,
                            "off" | "default" => false,
                            "toggle" => !fmt.noun,
                            _ => false,
                        };
                        true
                    }
                    "nospellcheck" => {
                        fmt.nospellcheck = matches!(value(rest_trim), "on" | "toggle");
                        true
                    }
                    "strikeout" => {
                        fmt.strikeout = matches!(value(rest_trim), "on" | "toggle");
                        true
                    }
                    "uuline" => {
                        fmt.uuline = matches!(value(rest_trim), "on" | "toggle");
                        true
                    }
                    "uwave" => {
                        fmt.uwave = matches!(value(rest_trim), "on" | "toggle");
                        true
                    }
                    "xout" => {
                        fmt.xout = matches!(value(rest_trim), "on" | "toggle");
                        true
                    }
                    "align" => {
                        let v = value(rest_trim);
                        block.align = Align::from_lyx(v);
                        block.props.push(line.trim_end().to_string());
                        true
                    }
                    "labelwidthstring" => {
                        let v = rest_trim.trim().trim_matches('"').to_string();
                        block.labelwidth = Some(v);
                        block.props.push(line.trim_end().to_string());
                        true
                    }
                    "noindent" | "start_of_appendix" | "paragraph_spacing" | "leftmargin"
                    | "rightmargin" | "topmargin" | "bottommargin" | "intop"
                    | "baselinestretch" => {
                        block.props.push(line.trim_end().to_string());
                        true
                    }
                    _ => {
                        // Unknown LyX directive: keep the source line as a raw inline so it is
                        // written back, and does not corrupt surrounding text.
                        let raw = format!("\\{name}{rest}");
                        let _ = start;
                        block.runs.push(Inline::Raw {
                            lines: vec![raw.trim_end().to_string()],
                            fmt: fmt.clone(),
                        });
                        true
                    }
                }
            };
            if consumed_rest {
                i = chars.len();
            }
        } else {
            text_buf.push(chars[i]);
            i += 1;
        }
    }
    flush_text(&mut text_buf, fmt, block);
}

fn value(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn flush_text(buf: &mut String, fmt: &CharFmt, block: &mut Block) {
    if !buf.is_empty() {
        block.runs.push(Inline::Text {
            text: std::mem::take(buf),
            fmt: fmt.clone(),
        });
    }
}

// =============================================================================================
// Tables

fn parse_table(lines: &[String]) -> Table {
    let mut open_tag = String::from("<lyxtabular version=\"3\" rows=\"0\" columns=\"0\">");
    let mut features = String::new();
    let mut columns = Vec::new();
    let mut rows: Vec<Vec<TableCell>> = Vec::new();
    let mut row_tags: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let t = lines[i].trim();
        if t.starts_with("<lyxtabular") {
            open_tag = t.to_string();
            i += 1;
        } else if t.starts_with("<features") {
            features = t.to_string();
            i += 1;
        } else if t.starts_with("<column") {
            columns.push(t.to_string());
            i += 1;
        } else if t.starts_with("<row") {
            row_tags.push(t.to_string());
            i += 1;
            let mut row = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if t.starts_with("</row") {
                    i += 1;
                    break;
                }
                if t.starts_with("<cell") {
                    let open_tag = t.to_string();
                    i += 1;
                    let mut cell_lines: Vec<String> = Vec::new();
                    let mut depth = 0usize;
                    while i < lines.len() {
                        let ct = lines[i].trim();
                        if ct.starts_with("</cell") && depth == 0 {
                            i += 1;
                            break;
                        }
                        if ct.starts_with("\\begin_inset ") {
                            depth += 1;
                        } else if ct == "\\end_inset" && depth > 0 {
                            depth -= 1;
                        }
                        cell_lines.push(lines[i].clone());
                        i += 1;
                    }
                    let blocks = parse_cell_blocks(&cell_lines);
                    row.push(TableCell { open_tag, blocks });
                } else {
                    i += 1;
                }
            }
            rows.push(row);
        } else {
            i += 1;
        }
    }
    if rows.is_empty() {
        rows.push(Vec::new());
    }
    if row_tags.len() < rows.len() {
        row_tags.resize(rows.len(), "<row>".to_string());
    }
    Table {
        open_tag,
        features,
        columns,
        rows,
        row_tags,
    }
}

fn parse_cell_blocks(lines: &[String]) -> Vec<Block> {
    // The common LyX cell body is `\begin_inset Text ... \end_inset` holding layouts.
    let mut inner: Vec<&str> = Vec::new();
    let mut inside_text = false;
    let mut depth = 0usize;
    for line in lines {
        let t = line.trim();
        if t.starts_with("\\begin_inset Text") {
            inside_text = true;
            depth = 1;
            continue;
        }
        if inside_text {
            if t.starts_with("\\begin_inset ") {
                depth += 1;
            } else if t == "\\end_inset" {
                depth -= 1;
                if depth == 0 {
                    inside_text = false;
                    continue;
                }
            }
            inner.push(line.as_str());
        }
    }
    if inner.is_empty() {
        // Fall back to any layouts directly in the cell.
        for line in lines {
            inner.push(line.as_str());
        }
    }
    let mut parser = BodyParser {
        lines: &inner,
        pos: 0,
    };
    let mut blocks = parser.parse_blocks(false).unwrap_or_default();
    if blocks.is_empty() {
        blocks.push(Block::new("Plain Layout"));
    }
    blocks
}

// =============================================================================================
// Writer

/// Serialize a document to the LyX `.lyx` format.
pub fn write(doc: &Document) -> String {
    let mut out = String::new();
    if doc.version_line.is_empty() {
        out.push_str("#LyX 2.4 created this file. For more info see https://www.lyx.org/\n");
    } else {
        out.push_str(&doc.version_line);
        out.push('\n');
    }
    out.push_str(&format!("\\lyxformat {}\n", doc.lyx_format));
    out.push_str("\\begin_document\n\\begin_header\n");
    if doc.header.lines.is_empty() {
        for l in Header::default_article().lines {
            out.push_str(&l);
            out.push('\n');
        }
    } else {
        for l in &doc.header.lines {
            out.push_str(l);
            out.push('\n');
        }
    }
    out.push_str("\\end_header\n\n\\begin_body\n\n");
    write_blocks(&doc.blocks, &mut out);
    out.push_str("\\end_body\n\\end_document\n");
    out
}

fn write_blocks(blocks: &[Block], out: &mut String) {
    for block in blocks {
        out.push_str(&format!("\\begin_layout {}\n", block.layout));
        for prop in &block.props {
            out.push_str(prop);
            out.push('\n');
        }
        let mut cur = CharFmt::default();
        for run in &block.runs {
            write_inline(run, &mut cur, out);
        }
        if cur != CharFmt::default() {
            emit_fmt(&mut cur, &CharFmt::default(), out);
        }
        out.push_str("\\end_layout\n\n");
        if !block.deeper.is_empty() {
            out.push_str("\\begin_deeper\n");
            write_blocks(&block.deeper, out);
            out.push_str("\\end_deeper\n\n");
        }
    }
}

fn write_inline(run: &Inline, cur: &mut CharFmt, out: &mut String) {
    match run {
        Inline::Text { text, fmt } => {
            emit_fmt(cur, fmt, out);
            write_lyx_text(text, out);
        }
        Inline::SpecialChar { name, fmt } => {
            emit_fmt(cur, fmt, out);
            out.push_str(&format!("\\SpecialChar {name}\n"));
        }
        Inline::Formula { source } => {
            if source.contains('\n') {
                out.push_str("\\begin_inset Formula \n");
                out.push_str(source.trim());
                out.push_str("\n\n\\end_inset\n");
            } else {
                out.push_str(&format!(
                    "\\begin_inset Formula {}\n\\end_inset\n",
                    source.trim()
                ));
            }
        }
        Inline::Space { kind, length, .. } => {
            out.push_str(&format!("\\begin_inset space {kind}\n"));
            if let Some(len) = length {
                out.push_str(&format!("\\length {len}\n"));
            }
            out.push_str("\\end_inset\n");
        }
        Inline::Quotes { kind, .. } => {
            out.push_str(&format!("\\begin_inset Quotes {kind}\n\\end_inset\n"));
        }
        Inline::Newline { kind } => {
            let inset = if matches!(
                kind.as_str(),
                "newpage" | "pagebreak" | "nopagebreak" | "clearpage" | "cleardoublepage"
            ) {
                "Newpage"
            } else {
                "Newline"
            };
            out.push_str(&format!("\\begin_inset {inset} {kind}\n\\end_inset\n"));
        }
        Inline::Command(cmd) => {
            out.push_str(&format!("\\begin_inset CommandInset {}\n", cmd.kind));
            for (k, v) in &cmd.props {
                if v.is_empty() {
                    out.push_str(k);
                    out.push('\n');
                } else {
                    out.push_str(&format!("{k} {v}\n"));
                }
            }
            out.push_str("\n\\end_inset\n");
        }
        Inline::Graphics(g) => {
            out.push_str("\\begin_inset Graphics\n");
            for opt in &g.options {
                out.push_str(&format!("\t{}\n", opt.trim()));
            }
            out.push_str("\n\\end_inset\n");
        }
        Inline::Nested(n) => {
            out.push_str(&format!("\\begin_inset {}\n", n.kind));
            for opt in &n.opts {
                out.push_str(opt);
                out.push('\n');
            }
            if !n.blocks.is_empty() {
                out.push('\n');
                write_blocks(&n.blocks, out);
                out.push_str("\\end_inset\n");
            } else {
                for l in &n.raw_body {
                    out.push_str(l);
                    out.push('\n');
                }
                out.push_str("\\end_inset\n");
            }
        }
        Inline::Tabular { table } => {
            out.push_str("\\begin_inset Tabular\n");
            write_table(table, out);
            out.push_str("\n\\end_inset\n");
        }
        Inline::Raw { lines, .. } => {
            for l in lines {
                out.push_str(l);
                out.push('\n');
            }
        }
    }
}

fn write_lyx_text(text: &str, out: &mut String) {
    let mut buf = String::new();
    for c in text.chars() {
        match c {
            '\\' => {
                if !buf.is_empty() {
                    out.push_str(&buf);
                    out.push('\n');
                    buf.clear();
                }
                out.push_str("\\backslash\n");
            }
            '\n' => {
                if !buf.is_empty() {
                    out.push_str(&buf);
                    out.push('\n');
                    buf.clear();
                }
                out.push_str("\\begin_inset Newline newline\n\\end_inset\n");
            }
            _ => buf.push(c),
        }
    }
    if !buf.is_empty() {
        out.push_str(&buf);
        out.push('\n');
    }
}

fn emit_fmt(cur: &mut CharFmt, target: &CharFmt, out: &mut String) {
    if cur.family != target.family {
        out.push_str(&format!("\\family {}\n", target.family));
    }
    if cur.series != target.series {
        out.push_str(&format!("\\series {}\n", target.series));
    }
    if cur.shape != target.shape {
        out.push_str(&format!("\\shape {}\n", target.shape));
    }
    if cur.size != target.size {
        out.push_str(&format!("\\size {}\n", target.size));
    }
    if cur.color != target.color {
        if target.color.is_empty() {
            out.push_str("\\color none\n");
        } else {
            out.push_str(&format!("\\color {}\n", target.color));
        }
    }
    if cur.bar != target.bar {
        out.push_str(&format!("\\bar {}\n", target.bar));
    }
    if cur.lang != target.lang {
        let v = if target.lang.is_empty() {
            "english"
        } else {
            &target.lang
        };
        out.push_str(&format!("\\lang {v}\n"));
    }
    if cur.emph != target.emph {
        out.push_str(if target.emph {
            "\\emph on\n"
        } else {
            "\\emph default\n"
        });
    }
    if cur.noun != target.noun {
        out.push_str(if target.noun {
            "\\noun on\n"
        } else {
            "\\noun default\n"
        });
    }
    if cur.nospellcheck != target.nospellcheck {
        out.push_str(if target.nospellcheck {
            "\\nospellcheck on\n"
        } else {
            "\\nospellcheck default\n"
        });
    }
    if cur.strikeout != target.strikeout {
        out.push_str(if target.strikeout {
            "\\strikeout on\n"
        } else {
            "\\strikeout default\n"
        });
    }
    if cur.uuline != target.uuline {
        out.push_str(if target.uuline {
            "\\uuline on\n"
        } else {
            "\\uuline default\n"
        });
    }
    if cur.uwave != target.uwave {
        out.push_str(if target.uwave {
            "\\uwave on\n"
        } else {
            "\\uwave default\n"
        });
    }
    if cur.xout != target.xout {
        out.push_str(if target.xout {
            "\\xout on\n"
        } else {
            "\\xout default\n"
        });
    }
    *cur = target.clone();
}

fn write_table(table: &Table, out: &mut String) {
    let rows = table.rows.len();
    let cols = table.cols();
    let open = update_table_tag(&table.open_tag, rows, cols);
    out.push_str(&open);
    out.push('\n');
    if !table.features.is_empty() {
        out.push_str(&table.features);
        out.push('\n');
    }
    for c in &table.columns {
        out.push_str(c);
        out.push('\n');
    }
    for (ri, row) in table.rows.iter().enumerate() {
        let row_tag = table
            .row_tags
            .get(ri)
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .unwrap_or("<row>");
        out.push_str(row_tag);
        out.push('\n');
        for cell in row {
            out.push_str(&cell.open_tag);
            out.push('\n');
            out.push_str("\\begin_inset Text\n\n");
            if cell.blocks.is_empty() {
                write_blocks(&[Block::new("Plain Layout")], out);
            } else {
                write_blocks(&cell.blocks, out);
            }
            out.push_str("\\end_inset\n");
            out.push_str("</cell>\n");
        }
        out.push_str("</row>\n");
    }
    out.push_str("</lyxtabular>\n");
}

fn update_table_tag(tag: &str, rows: usize, cols: usize) -> String {
    let mut s = tag.trim().to_string();
    s = replace_attr(&s, "rows", &rows.to_string());
    s = replace_attr(&s, "columns", &cols.to_string());
    s
}

fn replace_attr(tag: &str, key: &str, value: &str) -> String {
    let needle = format!("{key}=\"");
    if let Some(start) = tag.find(&needle) {
        let vstart = start + needle.len();
        if let Some(rel_end) = tag[vstart..].find('"') {
            let vend = vstart + rel_end;
            let mut out = String::new();
            out.push_str(&tag[..vstart]);
            out.push_str(value);
            out.push_str(&tag[vend..]);
            return out;
        }
    }
    tag.to_string()
}
