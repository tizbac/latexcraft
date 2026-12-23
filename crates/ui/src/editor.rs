//! The page editor: LyX-like WYSIWYM paragraphs, inline formatting, RaTeX equations and
//! block insertion helpers.

use crate::theme::Palette;
use crate::{Action, FmtToggle, InlineFormulaEdit, LatexApp};
use eframe::egui;
use egui::text::LayoutJob;
use egui::{Align2, Color32, FontFamily, FontId, Stroke, TextFormat, Ui};
use latexcraft_core::{Align, Block, CharFmt, GraphicsInset, Inline, TableCell};

#[derive(Clone)]
struct LayoutStyle {
    size: f32,
    bold: bool,
    italic: bool,
    mono: bool,
    center: bool,
    indent: f32,
    top_space: f32,
}

fn style_for(layout: &str, zoom: f32) -> LayoutStyle {
    let z = zoom / 100.0;
    let (size, bold, italic, mono, center) = match layout.trim_end_matches('*') {
        "Title" => (25.0, true, false, false, true),
        "Author" => (14.0, false, false, false, true),
        "Date" => (13.0, false, false, false, true),
        "Part" => (20.0, true, false, false, false),
        "Chapter" => (21.0, true, false, false, false),
        "Section" => (19.0, true, false, false, false),
        "Subsection" => (16.5, true, false, false, false),
        "Subsubsection" => (14.5, true, false, false, false),
        "Paragraph" => (13.0, true, false, false, false),
        "Subparagraph" => (12.5, true, true, false, false),
        "Quote" | "Quotation" => (12.5, false, true, false, false),
        "Verse" => (12.5, false, true, false, false),
        "Verbatim" | "LyX-Code" => (11.5, false, false, true, false),
        "Abstract" => (12.0, false, false, false, false),
        "Bibliography" => (12.0, false, false, false, false),
        "Itemize" | "Enumerate" | "Description" | "Labeling" => (12.5, false, false, false, false),
        "Section*" | "Subsection*" | "Subsubsection*" | "Chapter*" | "Paragraph*" => {
            (15.0, true, false, false, false)
        }
        _ => (12.8, false, false, false, false),
    };
    let indent = match layout {
        "Quote" | "Quotation" | "Verse" => 28.0,
        _ => 0.0,
    };
    let top_space = match layout.trim_end_matches('*') {
        "Title" => 8.0,
        "Section" | "Chapter" | "Part" => 14.0,
        "Subsection" => 8.0,
        "Subsubsection" => 5.0,
        _ => 2.0,
    };
    LayoutStyle {
        size: size * z,
        bold,
        italic,
        mono,
        center,
        indent: indent * z,
        top_space: top_space * z,
    }
}

fn floor_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn nested_run_at(block: &Block, text: &str, char_index: usize) -> Option<usize> {
    let byte = char_to_byte(text, char_index);
    let mut pos = 0usize;
    for (i, run) in block.runs.iter().enumerate() {
        let len = ui_run_len(run);
        if byte >= pos && byte < pos + len {
            return matches!(run, Inline::Nested(_)).then_some(i);
        }
        if len == 0 && matches!(run, Inline::Nested(_)) && byte == pos {
            return Some(i);
        }
        pos += len;
    }
    None
}

fn run_index_at_char(block: &Block, text: &str, char_index: usize) -> Option<usize> {
    let byte = char_to_byte(text, char_index);
    let mut pos = 0usize;
    for (i, run) in block.runs.iter().enumerate() {
        let len = ui_run_len(run);
        if byte >= pos && byte < pos + len {
            return Some(i);
        }
        if len == 0 && byte == pos && is_hard(run) {
            return Some(i);
        }
        pos += len;
    }
    block.runs.len().checked_sub(1)
}

fn block_paths(
    blocks: &[Block],
    prefix: &mut Vec<usize>,
    depth: usize,
    out: &mut Vec<(Vec<usize>, usize)>,
) {
    for (i, b) in blocks.iter().enumerate() {
        prefix.push(i);
        out.push((prefix.clone(), depth));
        if !b.deeper.is_empty() {
            block_paths(&b.deeper, prefix, depth + 1, out);
        }
        prefix.pop();
    }
}

fn is_hard(run: &Inline) -> bool {
    !matches!(
        run,
        Inline::Text { .. }
            | Inline::SpecialChar { .. }
            | Inline::Space { .. }
            | Inline::Quotes { .. }
            | Inline::Newline { .. }
    )
}

/// The string shown in the TextEdit for a block. Formulas become a single sentinel plus
/// transparent non-breaking spaces reserving their typeset width.
pub(crate) fn ui_text(block: &Block) -> String {
    let mut out = String::new();
    for run in &block.runs {
        match run {
            Inline::Formula { source } => out.push_str(&math_render_placeholder(source)),
            Inline::Graphics(g) => out.push_str(&crate::graphics::placeholder(g)),
            _ => out.push_str(&run.display_text()),
        }
    }
    out
}

fn math_render_placeholder(source: &str) -> String {
    let mut s = String::new();
    s.push(crate::math_render::sentinel());
    let count = match crate::math_render::layout_cached(source) {
        Ok(list) => ((list.width / 0.25).ceil() as usize).clamp(1, 256),
        Err(_) => (source.chars().count() * 2).clamp(1, 256),
    };
    for _ in 0..count {
        s.push('\u{00A0}');
    }
    s
}

fn ui_run_len(run: &Inline) -> usize {
    match run {
        Inline::Formula { source } => math_render_placeholder(source).len(),
        Inline::Graphics(g) => crate::graphics::placeholder(g).len(),
        _ => run.display_text().len(),
    }
}

#[derive(Clone)]
struct UiSpan {
    start: usize,
    end: usize,
    fmt: CharFmt,
    formula: bool,
    graphics: bool,
    height_em: f32,
}

/// Formatting spans over `ui_text(block)`.
fn ui_spans(block: &Block) -> Vec<UiSpan> {
    let mut spans = Vec::new();
    let mut pos = 0usize;
    for run in &block.runs {
        let len = ui_run_len(run);
        if len == 0 {
            continue;
        }
        let formula = matches!(run, Inline::Formula { .. });
        let graphics = matches!(run, Inline::Graphics(_));
        let height_em = match run {
            Inline::Formula { source } => crate::math_render::layout_cached(source)
                .map(|l| l.total_height())
                .unwrap_or(1.25),
            Inline::Graphics(g) => crate::graphics::display_size_em(g).1,
            _ => 0.0,
        };
        let fmt = run.fmt().cloned().unwrap_or_default();
        spans.push(UiSpan {
            start: pos,
            end: pos + len,
            fmt,
            formula,
            graphics,
            height_em,
        });
        pos += len;
    }
    spans
}

fn fmt_at(spans: &[UiSpan], offset: usize) -> CharFmt {
    for span in spans {
        if offset >= span.start && offset < span.end {
            return span.fmt.clone();
        }
    }
    spans.last().map(|s| s.fmt.clone()).unwrap_or_default()
}

#[derive(Clone, Copy)]
struct GlyphHit {
    x: f32,
    baseline: f32,
    row_top: f32,
    row_height: f32,
    width_px: f32,
    obj: usize,
}

/// Find transparent placeholders (formula/graphics sentinels) in a laid-out TextEdit galley.
fn sentinel_hits(galley_pos: egui::Pos2, galley: &egui::Galley) -> Vec<GlyphHit> {
    let sentinel = crate::math_render::sentinel();
    let mut hits = Vec::new();
    let mut obj = 0usize;
    for row in &galley.rows {
        let mut gi = 0usize;
        while gi < row.glyphs.len() {
            let g = &row.glyphs[gi];
            if g.chr == sentinel {
                let x = galley_pos.x + row.pos.x + g.pos.x;
                let baseline = galley_pos.y + row.pos.y + g.pos.y;
                let mut width_px = g.advance_width;
                let mut k = gi + 1;
                while k < row.glyphs.len() && row.glyphs[k].chr == '\u{00A0}' {
                    width_px += row.glyphs[k].advance_width;
                    k += 1;
                }
                hits.push(GlyphHit {
                    x,
                    baseline,
                    row_top: galley_pos.y + row.pos.y,
                    row_height: row.size.y,
                    width_px,
                    obj,
                });
                obj += 1;
                gi = k;
                continue;
            }
            gi += 1;
        }
    }
    hits
}

enum BlockObject {
    Formula { run_index: usize, source: String },
    Graphic { run_index: usize, g: GraphicsInset },
}

fn block_objects(block: &Block) -> Vec<BlockObject> {
    block
        .runs
        .iter()
        .enumerate()
        .filter_map(|(i, r)| match r {
            Inline::Formula { source } => Some(BlockObject::Formula {
                run_index: i,
                source: source.clone(),
            }),
            Inline::Graphics(g) => Some(BlockObject::Graphic {
                run_index: i,
                g: g.clone(),
            }),
            _ => None,
        })
        .collect()
}

fn graphic_hit_rect(hit: &GlyphHit, g: &GraphicsInset, base_size: f32) -> egui::Rect {
    let (w_em, h_em) = crate::graphics::display_size_em(g);
    let w_px = (hit.width_px.max(w_em * base_size * 0.55)).max(6.0);
    let h_px = (w_px * h_em / w_em.max(0.01)).min(hit.row_height.max(h_em * base_size));
    let top = hit.row_top + ((hit.row_height - h_px) / 2.0).max(0.0);
    egui::Rect::from_min_size(egui::pos2(hit.x, top), egui::vec2(w_px, h_px))
}

/// Byte range formatted by text operations: the selection, or the word at the caret, or
/// the whole paragraph when the caret is not in a word.
fn selection_bounds(selection_range: Option<(usize, usize)>, flat: &str) -> (usize, usize) {
    let total = flat.len();
    let (mut start, mut end) = selection_range.unwrap_or((0, total));
    if start == end {
        let caret = start.min(total);
        let before = flat[..caret]
            .char_indices()
            .rev()
            .find(|(_, c)| !c.is_alphanumeric() && *c != '\'')
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        let after = flat[caret..]
            .char_indices()
            .find(|(_, c)| !c.is_alphanumeric() && *c != '\'')
            .map(|(i, _)| caret + i)
            .unwrap_or(total);
        if after > before {
            start = before;
            end = after;
        } else {
            start = 0;
            end = total;
        }
    }
    start = start.min(total);
    end = end.min(total);
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    (start, end)
}

/// If a block holds only one displayed equation, return its run index and source.
fn display_formula_only(block: &Block) -> Option<(usize, String)> {
    let mut found: Option<(usize, String)> = None;
    for (i, run) in block.runs.iter().enumerate() {
        match run {
            Inline::Formula { source } if crate::math_render::is_display_source(source) => {
                if found.is_some() {
                    return None;
                }
                found = Some((i, source.clone()));
            }
            Inline::Text { text, .. } if text.trim().is_empty() => {}
            Inline::SpecialChar { .. } | Inline::Space { .. } => {}
            _ => return None,
        }
    }
    found
}

#[derive(Clone, Copy, Default)]
struct MathEditOutcome {
    changed: bool,
    enter: bool,
    escape: bool,
    clicked_outside: bool,
}

/// Render an active math element directly inside the document flow (no floating window).
/// The element shows a live typeset preview and an inline source field; it stays active
/// even if keyboard focus moves away (for example when a math palette is clicked).
fn render_math_element(
    ui: &mut Ui,
    edit: &mut InlineFormulaEdit,
    palette: &Palette,
    base_size: f32,
    display: bool,
) -> MathEditOutcome {
    let mut outcome = MathEditOutcome::default();
    egui::Frame::new()
        .fill(palette.raised)
        .stroke(Stroke::new(1.2, palette.accent))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let cleaned = crate::math_render::clean_source(&edit.text);
                let layout_result = crate::math_render::layout_cached(&edit.text);
                let max_preview_w = if display { 460.0 } else { 220.0 };
                let (preview_w, preview_h, scale) = match &layout_result {
                    Ok(list) if !list.items.is_empty() => {
                        let s = (base_size * 1.08).max(8.0);
                        let w = (list.width * s).clamp(34.0, max_preview_w);
                        let scale = if list.width * s > max_preview_w {
                            max_preview_w / list.width.max(0.01)
                        } else {
                            s
                        };
                        let h = (list.total_height() * scale)
                            .max(base_size * 1.45)
                            .clamp(24.0, 180.0);
                        (w.max(34.0), h, scale)
                    }
                    _ => (
                        if cleaned.trim().is_empty() {
                            74.0
                        } else {
                            96.0
                        },
                        (base_size * 1.5).max(26.0),
                        base_size,
                    ),
                };
                let (preview_rect, _) =
                    ui.allocate_exact_size(egui::vec2(preview_w, preview_h), egui::Sense::hover());
                ui.painter().rect_filled(preview_rect, 2.0, palette.page);
                ui.painter().rect_stroke(
                    preview_rect,
                    2.0,
                    Stroke::new(1.0, palette.page_edge),
                    egui::StrokeKind::Inside,
                );
                if cleaned.trim().is_empty() {
                    ui.painter().text(
                        preview_rect.center(),
                        Align2::CENTER_CENTER,
                        "Type math…",
                        FontId::proportional(11.0),
                        palette.faint,
                    );
                } else {
                    match &layout_result {
                        Ok(list) if !list.items.is_empty() => {
                            let size = egui::vec2(list.width * scale, list.total_height() * scale);
                            let origin = egui::pos2(
                                preview_rect.left() + 4.0,
                                preview_rect.center().y - size.y * 0.5,
                            );
                            crate::math_render::paint_at(
                                &ui.painter().with_clip_rect(preview_rect.shrink(1.0)),
                                origin,
                                list,
                                palette.text,
                                scale,
                            );
                        }
                        Err(err) => {
                            ui.painter().text(
                                preview_rect.center(),
                                Align2::CENTER_CENTER,
                                format!("Error: {}", err.message),
                                FontId::proportional(10.5),
                                palette.bad,
                            );
                        }
                        Ok(_) => {}
                    }
                }

                let old_text = edit.text.clone();
                let char_width = (base_size * 0.62).max(6.5);
                let desired = ((edit.text.chars().count() as f32 + 2.0) * char_width).clamp(
                    if display { 140.0 } else { 64.0 },
                    if display { 520.0 } else { 250.0 },
                );
                let id =
                    ui.make_persistent_id(("inline_math_edit", &edit.path, edit.cell, edit.index));
                let pending_focus = edit.focus_requested;
                let pending_cursor = edit.cursor;
                let mut output = egui::TextEdit::singleline(&mut edit.text)
                    .id(id)
                    .font(FontId::monospace((base_size * 0.92).max(10.0)))
                    .desired_width(desired)
                    .margin(egui::Margin::symmetric(4, 2))
                    .hint_text("x^2 + y^2 = z^2")
                    .show(ui);
                if pending_focus {
                    output.response.request_focus();
                    let byte = pending_cursor
                        .unwrap_or(edit.text.len())
                        .min(edit.text.len());
                    let byte = floor_boundary(&edit.text, byte);
                    let char_idx = edit.text[..byte].chars().count();
                    output
                        .state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(char_idx),
                        )));
                    output.state.store(ui.ctx(), output.response.id);
                    edit.focus_requested = false;
                    edit.cursor = Some(byte);
                } else if let Some(range) = output.cursor_range {
                    let char_idx = range.primary.index.0;
                    let byte = char_to_byte(&edit.text, char_idx);
                    edit.cursor = Some(byte);
                }
                if output.response.has_focus() {
                    edit.had_focus = true;
                }
                if edit.text != old_text {
                    outcome.changed = true;
                }
                let can_keys = output.response.has_focus() || ui.memory(|m| m.focused().is_none());
                if can_keys
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                {
                    outcome.enter = true;
                }
                if can_keys
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    outcome.escape = true;
                }
            });
        });
    outcome
}

fn merge_outcome(total: &mut MathEditOutcome, part: MathEditOutcome) {
    total.changed |= part.changed;
    total.enter |= part.enter;
    total.escape |= part.escape;
    total.clicked_outside |= part.clicked_outside;
}

/// Render a paragraph whose formula is currently active as an inline flow of static text
/// segments and the live math element, directly in the page.
fn render_math_flow_block(
    ui: &mut Ui,
    block: &Block,
    active_index: usize,
    edit: &mut InlineFormulaEdit,
    palette: &Palette,
    base_size: f32,
    display_only: bool,
) -> MathEditOutcome {
    let mut outcome = MathEditOutcome::default();
    if display_only {
        ui.vertical_centered(|ui| {
            let part = render_math_element(ui, edit, palette, base_size * 1.15, true);
            merge_outcome(&mut outcome, part);
        });
        return outcome;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 4.0);
        for (i, run) in block.runs.iter().enumerate() {
            if i == active_index {
                let part = render_math_element(ui, edit, palette, base_size, false);
                merge_outcome(&mut outcome, part);
                continue;
            }
            let text = run.display_text();
            if text.is_empty() {
                continue;
            }
            let fmt = run.fmt().cloned().unwrap_or_default();
            for chunk in text.split_inclusive(' ') {
                let mut rt = egui::RichText::new(chunk).size(base_size);
                if fmt.bold() {
                    rt = rt.strong();
                }
                if fmt.italic() {
                    rt = rt.italics();
                }
                if fmt.typewriter() {
                    rt = rt.monospace();
                }
                if fmt.underline() {
                    rt = rt.underline();
                }
                let resp = ui.add(egui::Label::new(rt).sense(egui::Sense::click()));
                if resp.clicked() {
                    outcome.clicked_outside = true;
                }
            }
        }
    });
    outcome
}

fn table_only(block: &Block) -> Option<usize> {
    let mut found = None;
    for (i, run) in block.runs.iter().enumerate() {
        match run {
            Inline::Tabular { .. } => {
                if found.is_some() {
                    return None;
                }
                found = Some(i);
            }
            Inline::Text { text, .. } if text.trim().is_empty() => {}
            _ => return None,
        }
    }
    found
}

fn default_table_cell(cols: usize, c: usize) -> TableCell {
    TableCell {
        open_tag: format!(
            "<cell alignment=\"center\" valignment=\"top\" topline=\"true\" bottomline=\"true\" leftline=\"true\"{} usebox=\"none\">",
            if c + 1 == cols {
                " rightline=\"true\""
            } else {
                ""
            }
        ),
        blocks: vec![Block::new("Plain Layout")],
    }
}

fn apply_edited_block(block: &mut Block, old_text: &str, new_text: &str) {
    if old_text == new_text {
        return;
    }
    let has_hard = block.runs.iter().any(is_hard);
    let mut new_runs: Vec<Inline> = Vec::new();
    if !has_hard {
        let spans = ui_spans(block);
        let old = old_text;
        let mut prefix = 0usize;
        let min_len = old.len().min(new_text.len());
        while prefix < min_len && old.as_bytes()[prefix] == new_text.as_bytes()[prefix] {
            prefix += 1;
        }
        while prefix > 0 && (!old.is_char_boundary(prefix) || !new_text.is_char_boundary(prefix)) {
            prefix -= 1;
        }
        let max_suffix = min_len.saturating_sub(prefix);
        let mut suffix = 0usize;
        while suffix < max_suffix
            && old.as_bytes()[old.len() - 1 - suffix]
                == new_text.as_bytes()[new_text.len() - 1 - suffix]
        {
            suffix += 1;
        }
        while suffix > 0
            && (!old.is_char_boundary(old.len() - suffix)
                || !new_text.is_char_boundary(new_text.len() - suffix))
        {
            suffix -= 1;
        }
        let old_end = old.len() - suffix;
        let new_end = new_text.len() - suffix;
        let delta = new_end as isize - old_end as isize;
        let inserted_fmt = fmt_at(&spans, prefix);
        let mut new_spans: Vec<(usize, usize, CharFmt)> = Vec::new();
        for span in &spans {
            let (a, b) = (span.start, span.end);
            if b <= prefix {
                new_spans.push((a, b, span.fmt.clone()));
            } else if a >= old_end {
                let na = (a as isize + delta).max(0) as usize;
                let nb = (b as isize + delta).max(0) as usize;
                new_spans.push((na, nb, span.fmt.clone()));
            } else {
                if a < prefix {
                    new_spans.push((a, prefix, span.fmt.clone()));
                }
                if b > old_end {
                    let na = (new_end as isize + (a as isize - old_end as isize)).max(0) as usize;
                    let nb = (b as isize + delta).max(0) as usize;
                    if nb > na {
                        new_spans.push((na, nb, span.fmt.clone()));
                    }
                }
            }
        }
        if new_end > prefix {
            new_spans.push((prefix, new_end, inserted_fmt.clone()));
        }
        new_spans.sort_by_key(|(a, _, _)| *a);
        let mut pos = 0usize;
        for (a, b, f) in new_spans {
            let a = floor_boundary(new_text, a.min(new_text.len()));
            let b = floor_boundary(new_text, b.min(new_text.len()));
            if a > pos {
                new_runs.push(Inline::Text {
                    text: new_text[pos..a].to_string(),
                    fmt: CharFmt::default(),
                });
                pos = a;
            }
            if b > a && a >= pos {
                new_runs.push(Inline::Text {
                    text: new_text[a..b].to_string(),
                    fmt: f,
                });
                pos = b;
            }
        }
        if pos < new_text.len() {
            new_runs.push(Inline::Text {
                text: new_text[pos..].to_string(),
                fmt: CharFmt::default(),
            });
        }
    } else {
        // Preserve hard objects (formulas, graphics, commands, notes, tables) that still
        // appear in the edited text, filling the text around them.
        let sentinel = crate::math_render::sentinel();
        let mut rest = new_text;
        for run in &block.runs {
            if !is_hard(run) {
                continue;
            }
            if matches!(run, Inline::Formula { .. } | Inline::Graphics(_)) {
                if let Some(idx) = rest.find(sentinel) {
                    if idx > 0 {
                        new_runs.push(Inline::Text {
                            text: rest[..idx].to_string(),
                            fmt: CharFmt::default(),
                        });
                    }
                    new_runs.push(run.clone());
                    let mut after = &rest[idx + sentinel.len_utf8()..];
                    while let Some(stripped) = after.strip_prefix('\u{00A0}') {
                        after = stripped;
                    }
                    rest = after;
                }
                continue;
            }
            let disp = run.display_text();
            if !disp.is_empty()
                && let Some(idx) = rest.find(&disp)
            {
                if idx > 0 {
                    new_runs.push(Inline::Text {
                        text: rest[..idx].to_string(),
                        fmt: CharFmt::default(),
                    });
                }
                new_runs.push(run.clone());
                rest = &rest[idx + disp.len()..];
            }
        }
        if !rest.is_empty() {
            new_runs.push(Inline::Text {
                text: rest.to_string(),
                fmt: CharFmt::default(),
            });
        }
    }
    block.runs = new_runs;
    latexcraft_core::normalize_runs(&mut block.runs);
}

fn size_scale(size: &str) -> f32 {
    match size {
        "tiny" => 0.50,
        "scriptsize" => 0.70,
        "footnotesize" => 0.80,
        "small" => 0.90,
        "large" => 1.20,
        "larger" => 1.44,
        "largest" => 1.73,
        "huge" => 2.07,
        "giant" => 2.49,
        _ => 1.0,
    }
}

fn layout_block_text(
    ui: &Ui,
    buf: &dyn egui::TextBuffer,
    wrap_width: f32,
    base_size: f32,
    base_family: &FontFamily,
    base_bold: bool,
    base_italic: bool,
    spans_for_ui: &[UiSpan],
    palette_for_ui: &Palette,
) -> std::sync::Arc<egui::Galley> {
    let s = buf.as_str();
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let base_format = TextFormat {
        font_id: FontId::new(
            base_size,
            if base_bold {
                FontFamily::Name(crate::math_render::BOLD.into())
            } else {
                base_family.clone()
            },
        ),
        color: palette_for_ui.text,
        italics: base_italic,
        ..Default::default()
    };
    if spans_for_ui.is_empty() {
        job.append(s, 0.0, base_format);
    } else {
        let mut pos = 0usize;
        for span in spans_for_ui {
            let a = floor_boundary(s, span.start);
            let b = floor_boundary(s, span.end);
            if a > pos {
                job.append(&s[pos..a], 0.0, base_format.clone());
                pos = a;
            }
            if b > a && a >= pos {
                let mut tf = base_format.clone();
                if span.formula {
                    tf.color = Color32::TRANSPARENT;
                    tf.line_height =
                        Some((span.height_em * base_size * 1.02 + 4.0).max(base_size * 1.25));
                } else if span.graphics {
                    tf.color = Color32::TRANSPARENT;
                    tf.line_height = Some((span.height_em * base_size + 8.0).max(base_size * 1.35));
                } else {
                    let f = &span.fmt;
                    let mut family = tf.font_id.family.clone();
                    if f.bold() {
                        family = FontFamily::Name(crate::math_render::BOLD.into());
                    }
                    if f.italic() || f.emph {
                        tf.italics = true;
                    }
                    if f.typewriter() {
                        family = FontFamily::Monospace;
                    } else if f.sans() {
                        family = FontFamily::Proportional;
                    }
                    let size = base_size * size_scale(&f.size);
                    if (size - base_size).abs() > 0.01 || family != tf.font_id.family || f.bold() {
                        tf.font_id = FontId::new(size, family);
                    }
                    if f.underline() {
                        tf.underline = Stroke::new(1.0, palette_for_ui.text);
                    }
                    if f.strikeout || f.xout {
                        tf.strikethrough = Stroke::new(1.0, palette_for_ui.text);
                    }
                    if !f.color.is_empty() {
                        tf.color = parse_color(&f.color).unwrap_or(palette_for_ui.text);
                    }
                }
                job.append(&s[a..b], 0.0, tf);
                pos = b;
            }
        }
        if pos < s.len() {
            let pos2 = ceil_boundary(s, pos);
            if pos2 < s.len() {
                job.append(&s[pos2..], 0.0, base_format);
            }
        }
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

impl LatexApp {
    pub(crate) fn editor(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let mut inline_edit = self.inline_formula.take();
        let mut commit_inline = false;
        let mut cancel_inline = false;
        let mut live_changed = false;
        let mut focus_after_math: Option<Vec<usize>> = None;
        let mut block_text_focused = false;
        let mut start_inline: Option<(
            Vec<usize>,
            Option<(usize, usize, usize)>,
            usize,
            String,
            bool,
        )> = None;
        let page_width = (820.0 * self.zoom / 100.0)
            .min(ui.available_width() - 24.0)
            .max(320.0);
        let margin = (40.0 * self.zoom / 100.0).max(14.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let page_frame = egui::Frame::new()
                        .fill(self.palette.page)
                        .stroke(Stroke::new(1.0, self.palette.page_edge))
                        .corner_radius(egui::CornerRadius::same(2))
                        .inner_margin(egui::Margin::same(margin as i8));
                    let viewport_height = ui.available_height();
                    page_frame.show(ui, |ui| {
                        ui.set_width(page_width - margin * 2.0);
                        ui.set_min_height((viewport_height - margin * 2.0 - 24.0).max(360.0));
                        let mut paths = Vec::new();
                        block_paths(&self.doc.blocks, &mut Vec::new(), 0, &mut paths);
                        let mut enum_counter = 0usize;
                        for (path, depth) in paths {
                            let Some(block) = self.block(&path).cloned() else {
                                continue;
                            };
                            let layout = block.layout.clone();
                            if layout == "Enumerate" {
                                enum_counter += 1;
                            } else if !matches!(
                                layout.as_str(),
                                "Itemize" | "Description" | "Labeling"
                            ) {
                                enum_counter = 0;
                            }
                            let prefix = match layout.as_str() {
                                "Itemize" => Some("•".to_string()),
                                "Labeling" => Some("•".to_string()),
                                "Enumerate" => Some(format!("{enum_counter}.")),
                                "Description" => Some("".to_string()),
                                _ => None,
                            };
                            let style = style_for(&layout, self.zoom);
                            let is_selected = self.selected.as_ref() == Some(&path);
                            let has_content = !ui_text(&block).trim().is_empty();
                            if style.top_space > 0.0
                                && !(path.len() == 1 && path[0] == 0 && !has_content)
                            {
                                ui.add_space(style.top_space);
                            }

                            // The paragraph containing the active math element renders as
                            // an inline flow with a real, in-document math widget (no popup).
                            if inline_edit
                                .as_ref()
                                .is_some_and(|e| e.cell.is_none() && e.path == path)
                            {
                                let display_only = display_formula_only(&block).is_some()
                                    || inline_edit.as_ref().is_some_and(|e| e.display);
                                let palette = self.palette.clone();
                                let out = if display_only {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(3.0);
                                        let part = inline_edit
                                            .as_mut()
                                            .map(|edit| {
                                                render_math_element(
                                                    ui,
                                                    edit,
                                                    &palette,
                                                    style.size * 1.15,
                                                    true,
                                                )
                                            })
                                            .unwrap_or_default();
                                        ui.add_space(3.0);
                                        part
                                    })
                                    .inner
                                } else {
                                    ui.horizontal(|ui| {
                                        let sz = self.zoom / 100.0;
                                        if depth > 0 || prefix.is_some() {
                                            ui.add_space(
                                                (depth as f32) * 22.0 * sz + style.indent,
                                            );
                                        }
                                        if let Some(p) = &prefix {
                                            ui.add_space(4.0 * sz);
                                            ui.label(
                                                egui::RichText::new(p)
                                                    .size(style.size)
                                                    .color(self.palette.muted),
                                            );
                                        }
                                        inline_edit
                                            .as_mut()
                                            .map(|edit| {
                                                render_math_flow_block(
                                                    ui,
                                                    &block,
                                                    edit.index,
                                                    edit,
                                                    &palette,
                                                    style.size,
                                                    false,
                                                )
                                            })
                                            .unwrap_or_default()
                                    })
                                    .inner
                                };
                                if out.changed {
                                    live_changed = true;
                                }
                                if out.enter || out.clicked_outside {
                                    commit_inline = true;
                                    focus_after_math = Some(path.clone());
                                }
                                if out.escape {
                                    cancel_inline = true;
                                }
                                if self.scroll_to.as_ref() == Some(&path) {
                                    self.scroll_to = None;
                                }
                                continue;
                            }

                            // A paragraph that is just a displayed equation renders as a
                            // standalone typeset equation on the page.
                            if let Some((run_index, source)) = display_formula_only(&block) {
                                ui.horizontal(|ui| {
                                    let sz = self.zoom / 100.0;
                                    if depth > 0 {
                                        ui.add_space(depth as f32 * 22.0 * sz + style.indent);
                                    }
                                    let avail = (ui.available_width() - 12.0).max(80.0);
                                    let base_scale = style.size * 1.18;
                                    let layout_result =
                                        crate::math_render::layout_cached(&source);
                                    let height = match &layout_result {
                                        Ok(list) => {
                                            let s = (base_scale.min(
                                                (avail - 16.0).max(1.0) / list.width.max(0.01),
                                            ))
                                            .max(6.0);
                                            (list.total_height() * s).max(style.size * 1.7) + 12.0
                                        }
                                        Err(_) => style.size * 2.4,
                                    };
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(avail, height),
                                        egui::Sense::click(),
                                    );
                                    if is_selected {
                                        ui.painter().rect_filled(
                                            rect,
                                            3.0,
                                            self.palette.page_edge.gamma_multiply(0.10),
                                        );
                                    }
                                    match layout_result {
                                        Ok(list) if !list.items.is_empty() => {
                                            let s = (base_scale.min(
                                                (rect.width() - 16.0).max(1.0)
                                                    / list.width.max(0.01),
                                            ))
                                            .clamp(4.0, 400.0);
                                            let origin = egui::pos2(
                                                rect.center().x - list.width * s / 2.0,
                                                rect.center().y - list.total_height() * s / 2.0,
                                            );
                                            crate::math_render::paint_at(
                                                &ui.painter().with_clip_rect(rect),
                                                origin,
                                                &list,
                                                self.palette.text,
                                                s,
                                            );
                                        }
                                        Ok(_) => {}
                                        Err(err) => {
                                            ui.painter().text(
                                                rect.center(),
                                                Align2::CENTER_CENTER,
                                                format!("Formula error: {}", err.message),
                                                FontId::proportional(style.size * 0.9),
                                                self.palette.bad,
                                            );
                                        }
                                    }
                                    if resp.clicked() {
                                        self.selected = Some(path.clone());
                                        self.selected_cell = None;
                                        self.dialog = None;
                                        self.selection_range = None;
                                        start_inline = Some((
                                            path.clone(),
                                            None,
                                            run_index,
                                            crate::math_render::clean_source(&source),
                                            true,
                                        ));
                                    }
                                    if self.scroll_to.as_ref() == Some(&path) {
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                        self.scroll_to = None;
                                    }
                                });
                                continue;
                            }

                            // A table block renders as a real editable grid. Cell blocks are
                            // rich paragraphs, so formulas and other insets work inside cells.
                            if let Some(table_idx) = table_only(&block) {
                                let Some(Inline::Tabular { table }) =
                                    block.runs.get(table_idx).cloned()
                                else {
                                    continue;
                                };
                                let mut table = table;
                                let cols = table.cols().max(1);
                                let mut table_changed = false;
                                for row in table.rows.iter_mut() {
                                    while row.len() < cols {
                                        let c = row.len();
                                        row.push(default_table_cell(cols, c));
                                    }
                                    for cell in row.iter_mut() {
                                        if cell.blocks.is_empty() {
                                            cell.blocks.push(Block::new("Plain Layout"));
                                            table_changed = true;
                                        }
                                    }
                                }
                                let rows = table.rows.len();
                                let mut table_focus = false;
                                let mut focused_cell: Option<(usize, usize, usize)> = None;
                                let mut insert_row_above = false;
                                let mut insert_row_below = false;
                                let mut insert_col_left = false;
                                let mut insert_col_right = false;
                                let mut rem_row = false;
                                let mut rem_col = false;
                                let mut copy_row = false;
                                let mut copy_col = false;
                                let mut move_row_up = false;
                                let mut move_row_down = false;
                                let mut move_col_left = false;
                                let mut move_col_right = false;
                                let mut set_align: Option<String> = None;
                                let mut set_col_valign: Option<String> = None;
                                let mut set_cell_valign: Option<String> = None;
                                let mut set_table_valign: Option<String> = None;
                                let mut toggle_lines = [false; 4];
                                let mut all_borders: Option<bool> = None;
                                let mut outer_borders: Option<bool> = None;
                                let mut inner_lines = false;
                                let mut booktabs_toggle = false;
                                let mut longtable_toggle = false;
                                let mut rotate_table = false;
                                let mut rotate_cell = false;
                                let mut merge_right_cell = false;
                                let mut merge_down_cell = false;
                                let mut split_cell = false;
                                let mut set_width = false;
                                let mut varwidth_toggle = false;
                                let mut toggle_row_endhead = false;
                                let mut toggle_row_endfirsthead = false;
                                let mut toggle_row_endfoot = false;
                                let mut toggle_row_endlastfoot = false;
                                let mut delete_table = false;
                                let selected_here = self.selected_cell;
                                let palette = self.palette.clone();
                                ui.horizontal(|ui| {
                                    let sz = self.zoom / 100.0;
                                    if depth > 0 || style.indent > 0.0 {
                                        ui.add_space(depth as f32 * 22.0 * sz + style.indent);
                                    }
                                    ui.vertical(|ui| {
                                        let avail = (ui.available_width() - 16.0).max(160.0);
                                        let cell_w = ((avail / cols as f32) - 2.0).clamp(78.0, 300.0);
                                        egui::Grid::new(ui.make_persistent_id(("table_grid", &path)))
                                            .num_columns(cols)
                                            .spacing(egui::vec2(0.0, 0.0))
                                            .show(ui, |ui| {
                                                for r in 0..rows {
                                                    for c in 0..cols {
                                                        let mut cell_blocks = table.rows[r][c].blocks.clone();
                                                        if cell_blocks.is_empty() {
                                                            cell_blocks.push(Block::new("Plain Layout"));
                                                        }
                                                        let mut cell_changed = false;
                                                        let cell_selected = selected_here
                                                            .is_some_and(|(sr, sc, _)| sr == r && sc == c);
                                                        let frame_resp = egui::Frame::new()
                                                            .fill(palette.page)
                                                            .stroke(Stroke::new(
                                                                if cell_selected { 1.6 } else { 1.0 },
                                                                if cell_selected {
                                                                    palette.accent
                                                                } else {
                                                                    palette.border
                                                                },
                                                            ))
                                                            .inner_margin(egui::Margin::same(4))
                                                            .show(ui, |ui| {
                                                                ui.set_width((cell_w - 12.0).max(40.0));
                                                                ui.vertical(|ui| {
                                                                    for (bi, cell_block) in cell_blocks.iter_mut().enumerate() {
                                                                        if inline_edit.as_ref().is_some_and(|e| {
                                                                            e.path == path
                                                                                && e.cell == Some((r, c, bi))
                                                                        }) {
                                                                            let base_size = style.size * 0.95;
                                                                            let display_only = inline_edit
                                                                                .as_ref()
                                                                                .is_some_and(|e| e.display);
                                                                            let out = inline_edit
                                                                                .as_mut()
                                                                                .map(|edit| {
                                                                                    render_math_flow_block(
                                                                                        ui,
                                                                                        cell_block,
                                                                                        edit.index,
                                                                                        edit,
                                                                                        &palette,
                                                                                        base_size,
                                                                                        display_only,
                                                                                    )
                                                                                })
                                                                                .unwrap_or_default();
                                                                            if out.changed {
                                                                                live_changed = true;
                                                                            }
                                                                            if out.enter
                                                                                || out.clicked_outside
                                                                            {
                                                                                commit_inline = true;
                                                                                focus_after_math =
                                                                                    Some(path.clone());
                                                                            }
                                                                            if out.escape {
                                                                                cancel_inline = true;
                                                                            }
                                                                            table_focus = true;
                                                                            focused_cell =
                                                                                Some((r, c, bi));
                                                                            continue;
                                                                        }
                                                                        let spans = ui_spans(cell_block);
                                                                        let old_text = ui_text(cell_block);
                                                                        let mut text = old_text.clone();
                                                                        let base_size = style.size * 0.95;
                                                                        let base_family = FontFamily::Proportional;
                                                                        let base_font = FontId::new(base_size, base_family.clone());
                                                                        let spans_for_ui = spans.clone();
                                                                        let palette_for_ui = palette.clone();
                                                                        let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                                                            layout_block_text(
                                                                                ui,
                                                                                buf,
                                                                                wrap_width,
                                                                                base_size,
                                                                                &base_family,
                                                                                false,
                                                                                false,
                                                                                &spans_for_ui,
                                                                                &palette_for_ui,
                                                                            )
                                                                        };
                                                                        let edit_id = ui.make_persistent_id(("cell_edit", &path, r, c, bi));
                                                                        let output = egui::TextEdit::multiline(&mut text)
                                                                            .id(edit_id)
                                                                            .frame(egui::Frame::NONE)
                                                                            .margin(egui::Margin::ZERO)
                                                                            .desired_width(f32::INFINITY)
                                                                            .desired_rows(1)
                                                                            .font(base_font.clone())
                                                                            .text_color(palette.text)
                                                                            .background_color(Color32::TRANSPARENT)
                                                                            .layouter(&mut layouter)
                                                                            .show(ui);
                                                                        let resp = &output.response;
                                                                        if resp.has_focus() || resp.clicked() {
                                                                            table_focus = true;
                                                                            focused_cell = Some((r, c, bi));
                                                                        }
                                                                        if resp.has_focus()
                                                                            && inline_edit.is_some()
                                                                        {
                                                                            block_text_focused = true;
                                                                        }
                                                                        let objects = block_objects(cell_block);
                                                                        let mut formula_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                                                        let mut graphic_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                                                        if !objects.is_empty() {
                                                                            let hits = sentinel_hits(output.galley_pos, &output.galley);
                                                                            let painter = ui.painter().with_clip_rect(ui.clip_rect());
                                                                            for hit in hits {
                                                                                let Some(object) = objects.get(hit.obj) else { continue; };
                                                                                match object {
                                                                                    BlockObject::Formula { run_index, source } => {
                                                                                        let run_index = *run_index;
                                                                                        let source = source.clone();
                                                                                        let (x, baseline, width_px) = (hit.x, hit.baseline, hit.width_px);
                                                                                        let layout_result = crate::math_render::layout_cached(&source);
                                                                                        let placeholder_rect = egui::Rect::from_min_size(
                                                                                            egui::pos2(x, baseline - base_size),
                                                                                            egui::vec2(width_px.max(60.0), base_size * 1.45),
                                                                                        );
                                                                                        match layout_result {
                                                                                            Ok(list) if !list.items.is_empty() => {
                                                                                                let base_scale = base_size * 1.02;
                                                                                                let scale = if list.width * base_scale > width_px && width_px > 1.0 {
                                                                                                    width_px / list.width.max(0.01)
                                                                                                } else {
                                                                                                    base_scale
                                                                                                };
                                                                                                let origin = egui::pos2(x, baseline - list.height * scale);
                                                                                                crate::math_render::paint_at(
                                                                                                    &painter,
                                                                                                    origin,
                                                                                                    &list,
                                                                                                    palette.text,
                                                                                                    scale,
                                                                                                );
                                                                                                if let Some(sz) = layout_result_size(&list, scale) {
                                                                                                    formula_rects.push((run_index, egui::Rect::from_min_size(origin, sz)));
                                                                                                }
                                                                                            }
                                                                                            Err(err) => {
                                                                                                let size = (base_size * 0.85).max(8.0);
                                                                                                painter.text(
                                                                                                    egui::pos2(x, baseline - size),
                                                                                                    Align2::LEFT_TOP,
                                                                                                    format!("[{err}]"),
                                                                                                    FontId::new(size, FontFamily::Monospace),
                                                                                                    palette.bad,
                                                                                                );
                                                                                                formula_rects.push((run_index, placeholder_rect));
                                                                                            }
                                                                                            Ok(_) => {
                                                                                                formula_rects.push((run_index, placeholder_rect));
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                    BlockObject::Graphic { run_index, g } => {
                                                                                        let rect = graphic_hit_rect(&hit, g, base_size);
                                                                                        let filename = g.filename().unwrap_or_default();
                                                                                        let texture = self.graphics_texture_for(
                                                                                            &filename,
                                                                                            g.has_flag("darkModeSensitive"),
                                                                                            palette.dark,
                                                                                        );
                                                                                        crate::graphics::paint_graphic(
                                                                                            ui,
                                                                                            &painter,
                                                                                            rect,
                                                                                            g,
                                                                                            texture,
                                                                                            &palette,
                                                                                            false,
                                                                                        );
                                                                                        graphic_rects.push((*run_index, rect));
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                        if resp.clicked() {
                                                                            if resp.double_clicked()
                                                                                && let Some(range) = output.cursor_range
                                                                                && let Some(idx) = nested_run_at(
                                                                                    cell_block,
                                                                                    &text,
                                                                                    range.primary.index.0.min(range.secondary.index.0),
                                                                                )
                                                                            {
                                                                                self.open_nested_editor(
                                                                                    path.clone(),
                                                                                    Some((r, c, bi)),
                                                                                    idx,
                                                                                );
                                                                            }
                                                                            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                                                                                let mut handled = false;
                                                                                if let Some((run_index, _)) = formula_rects
                                                                                    .iter()
                                                                                    .find(|(_, rect)| rect.expand(3.0).contains(pointer))
                                                                                    && let Some((idx, source)) = cell_block.runs.iter().enumerate().find_map(|(i, run)| match run {
                                                                                        Inline::Formula { source } if i == *run_index => Some((i, source.clone())),
                                                                                        _ => None,
                                                                                    })
                                                                                {
                                                                                    start_inline = Some((
                                                                                        path.clone(),
                                                                                        Some((r, c, bi)),
                                                                                        idx,
                                                                                        crate::math_render::clean_source(&source),
                                                                                        crate::math_render::is_display_source(&source),
                                                                                    ));
                                                                                    handled = true;
                                                                                }
                                                                                if !handled
                                                                                    && let Some((run_index, _)) = graphic_rects
                                                                                        .iter()
                                                                                        .find(|(_, rect)| rect.expand(2.0).contains(pointer))
                                                                                {
                                                                                    self.open_graphics_edit(
                                                                                        path.clone(),
                                                                                        Some((r, c, bi)),
                                                                                        *run_index,
                                                                                    );
                                                                                }
                                                                            }
                                                                        }
                                                                        if resp.changed() {
                                                                            apply_edited_block(cell_block, &old_text, &text);
                                                                            cell_changed = true;
                                                                        }
                                                                        ui.add_space(1.0);
                                                                    }
                                                                });
                                                            });
                                                        if frame_resp.response.clicked() {
                                                            table_focus = true;
                                                        }
                                                        if cell_changed {
                                                            table.rows[r][c].blocks = cell_blocks;
                                                            table_changed = true;
                                                        }
                                                    }
                                                    ui.end_row();
                                                }
                                            });
                                        if is_selected || table_focus {
                                            ui.horizontal_wrapped(|ui| {
                                                if ui
                                                    .small_button("+ Row Below")
                                                    .on_hover_text("Insert an empty row below the current cell")
                                                    .clicked()
                                                {
                                                    insert_row_below = true;
                                                }
                                                if ui
                                                    .small_button("+ Row Above")
                                                    .on_hover_text("Insert an empty row above the current cell")
                                                    .clicked()
                                                {
                                                    insert_row_above = true;
                                                }
                                                if ui
                                                    .small_button("Copy Row")
                                                    .on_hover_text("Copy the current row below itself")
                                                    .clicked()
                                                {
                                                    copy_row = true;
                                                }
                                                if ui
                                                    .small_button("↑ Row")
                                                    .on_hover_text("Move the current row up")
                                                    .clicked()
                                                {
                                                    move_row_up = true;
                                                }
                                                if ui
                                                    .small_button("↓ Row")
                                                    .on_hover_text("Move the current row down")
                                                    .clicked()
                                                {
                                                    move_row_down = true;
                                                }
                                                if ui
                                                    .small_button("− Row")
                                                    .on_hover_text("Delete the current row")
                                                    .clicked()
                                                {
                                                    rem_row = true;
                                                }
                                                ui.separator();
                                                if ui
                                                    .small_button("+ Column Right")
                                                    .on_hover_text("Insert an empty column right of the current cell")
                                                    .clicked()
                                                {
                                                    insert_col_right = true;
                                                }
                                                if ui
                                                    .small_button("+ Column Left")
                                                    .on_hover_text("Insert an empty column left of the current cell")
                                                    .clicked()
                                                {
                                                    insert_col_left = true;
                                                }
                                                if ui
                                                    .small_button("Copy Col")
                                                    .on_hover_text("Copy the current column to its right")
                                                    .clicked()
                                                {
                                                    copy_col = true;
                                                }
                                                if ui
                                                    .small_button("← Col")
                                                    .on_hover_text("Move the current column left")
                                                    .clicked()
                                                {
                                                    move_col_left = true;
                                                }
                                                if ui
                                                    .small_button("→ Col")
                                                    .on_hover_text("Move the current column right")
                                                    .clicked()
                                                {
                                                    move_col_right = true;
                                                }
                                                if ui
                                                    .small_button("− Column")
                                                    .on_hover_text("Delete the current column")
                                                    .clicked()
                                                {
                                                    rem_col = true;
                                                }
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                let align_col = selected_here
                                                    .map(|(_, c, _)| c)
                                                    .unwrap_or(cols.saturating_sub(1))
                                                    .min(cols.saturating_sub(1));
                                                let current_align = table
                                                    .columns
                                                    .get(align_col)
                                                    .map(|tag| {
                                                        if tag.contains("alignment=\"left\"") {
                                                            "left"
                                                        } else if tag.contains("alignment=\"right\"") {
                                                            "right"
                                                        } else if tag.contains("alignment=\"block\"") {
                                                            "block"
                                                        } else if tag.contains("alignment=\"decimal\"") {
                                                            "decimal"
                                                        } else {
                                                            "center"
                                                        }
                                                    })
                                                    .unwrap_or("center");
                                                ui.label("Align column:");
                                                egui::ComboBox::from_id_salt("table_col_align_combo")
                                                    .selected_text(match current_align {
                                                        "left" => "Left",
                                                        "right" => "Right",
                                                        "block" => "Justified",
                                                        "decimal" => "At decimal separator",
                                                        _ => "Center",
                                                    })
                                                    .show_ui(ui, |ui| {
                                                        for (value, label) in [
                                                            ("left", "Left"),
                                                            ("center", "Center"),
                                                            ("right", "Right"),
                                                            ("block", "Justified"),
                                                            ("decimal", "At decimal separator"),
                                                        ] {
                                                            if ui
                                                                .selectable_label(
                                                                    current_align == value,
                                                                    label,
                                                                )
                                                                .clicked()
                                                            {
                                                                set_align = Some(value.to_string());
                                                            }
                                                        }
                                                    });
                                                ui.separator();
                                                if ui.small_button("Delete table").clicked() {
                                                    delete_table = true;
                                                }
                                            });
                                            let ctrl_cell = selected_here
                                                .unwrap_or((rows.saturating_sub(1), cols.saturating_sub(1), 0));
                                            let ctrl_row = ctrl_cell.0.min(rows.saturating_sub(1));
                                            let ctrl_col = ctrl_cell.1.min(cols.saturating_sub(1));
                                            let col_tag = table.columns.get(ctrl_col).cloned().unwrap_or_default();
                                            let cur_col_valign = if col_tag.contains("valignment=\"middle\"") {
                                                "middle"
                                            } else if col_tag.contains("valignment=\"bottom\"") {
                                                "bottom"
                                            } else {
                                                "top"
                                            };
                                            let cell_tag = table
                                                .rows
                                                .get(ctrl_row)
                                                .and_then(|r| r.get(ctrl_col))
                                                .map(|c| c.open_tag.clone())
                                                .unwrap_or_default();
                                            let cur_cell_valign = if cell_tag.contains("valignment=\"middle\"") {
                                                "middle"
                                            } else if cell_tag.contains("valignment=\"bottom\"") {
                                                "bottom"
                                            } else {
                                                "top"
                                            };
                                            let cur_table_valign = if table.features.contains("tabularvalignment=\"top\"") {
                                                "top"
                                            } else if table.features.contains("tabularvalignment=\"bottom\"") {
                                                "bottom"
                                            } else {
                                                "middle"
                                            };
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label("Column valign:");
                                                egui::ComboBox::from_id_salt("table_col_valign_combo")
                                                    .selected_text(cur_col_valign)
                                                    .show_ui(ui, |ui| {
                                                        for v in ["top", "middle", "bottom"] {
                                                            if ui.selectable_label(cur_col_valign == v, v).clicked() {
                                                                set_col_valign = Some(v.to_string());
                                                            }
                                                        }
                                                    });
                                                ui.label("Cell valign:");
                                                egui::ComboBox::from_id_salt("table_cell_valign_combo")
                                                    .selected_text(cur_cell_valign)
                                                    .show_ui(ui, |ui| {
                                                        for v in ["top", "middle", "bottom"] {
                                                            if ui.selectable_label(cur_cell_valign == v, v).clicked() {
                                                                set_cell_valign = Some(v.to_string());
                                                            }
                                                        }
                                                    });
                                                ui.label("Table valign:");
                                                egui::ComboBox::from_id_salt("table_valign_combo")
                                                    .selected_text(cur_table_valign)
                                                    .show_ui(ui, |ui| {
                                                        for v in ["top", "middle", "bottom"] {
                                                            if ui.selectable_label(cur_table_valign == v, v).clicked() {
                                                                set_table_valign = Some(v.to_string());
                                                            }
                                                        }
                                                    });
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                if ui.small_button("Top line").clicked() { toggle_lines[0] = true; }
                                                if ui.small_button("Bottom line").clicked() { toggle_lines[1] = true; }
                                                if ui.small_button("Left line").clicked() { toggle_lines[2] = true; }
                                                if ui.small_button("Right line").clicked() { toggle_lines[3] = true; }
                                                if ui.small_button("All borders").clicked() { all_borders = Some(true); }
                                                if ui.small_button("No borders").clicked() { all_borders = Some(false); }
                                                if ui.small_button("Outer borders").clicked() { outer_borders = Some(true); }
                                                if ui.small_button("Inner lines").clicked() { inner_lines = true; }
                                                if ui.selectable_label(table.is_booktabs(), "Booktabs").clicked() { booktabs_toggle = true; }
                                                if ui.selectable_label(table.is_longtable(), "Longtable").clicked() { longtable_toggle = true; }
                                                if ui
                                                    .selectable_label(
                                                        table.features.contains("rotate=\"90\"") || table.features.contains("rotate=\"-90\""),
                                                        "Rotate table",
                                                    )
                                                    .clicked()
                                                {
                                                    rotate_table = true;
                                                }
                                                if ui
                                                    .selectable_label(cell_tag.contains("rotate=\"90\""), "Rotate cell")
                                                    .clicked()
                                                {
                                                    rotate_cell = true;
                                                }
                                                if ui.small_button("Merge right").clicked() { merge_right_cell = true; }
                                                if ui.small_button("Merge down").clicked() { merge_down_cell = true; }
                                                if ui.small_button("Split").clicked() { split_cell = true; }
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                if ui
                                                    .selectable_label(table.column_is_varwidth(ctrl_col), "Variable width")
                                                    .on_hover_text("Use an X tabularx column that stretches to the text width")
                                                    .clicked()
                                                {
                                                    varwidth_toggle = true;
                                                }
                                                if ui
                                                    .selectable_label(table.row_has_attr(ctrl_row, "endhead"), "Header row")
                                                    .on_hover_text("Mark this row as the end of the repeated longtable header")
                                                    .clicked()
                                                {
                                                    toggle_row_endhead = true;
                                                }
                                                if ui
                                                    .selectable_label(table.row_has_attr(ctrl_row, "endfirsthead"), "First-page header")
                                                    .clicked()
                                                {
                                                    toggle_row_endfirsthead = true;
                                                }
                                                if ui
                                                    .selectable_label(table.row_has_attr(ctrl_row, "endfoot"), "Footer row")
                                                    .clicked()
                                                {
                                                    toggle_row_endfoot = true;
                                                }
                                                if ui
                                                    .selectable_label(table.row_has_attr(ctrl_row, "endlastfoot"), "Last-page footer")
                                                    .clicked()
                                                {
                                                    toggle_row_endlastfoot = true;
                                                }
                                                if ui.small_button("Table Settings…").clicked() {
                                                    actions.push(Action::OpenDialog(crate::DialogKind::TableSettings));
                                                }
                                            });
                                            ui.horizontal(|ui| {
                                                ui.label("Column width:");
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut self.table_col_width)
                                                        .desired_width(80.0)
                                                        .hint_text("2cm, 0pt"),
                                                );
                                                if ui.small_button("Set width").clicked() {
                                                    set_width = true;
                                                }
                                            });
                                        }
                                    });
                                });

                                if table_focus {
                                    if self.focus_prev.as_ref() != Some(&path) {
                                        self.push_undo();
                                        self.focus_prev = Some(path.clone());
                                    }
                                    self.selected = Some(path.clone());
                                    if let Some(cell) = focused_cell {
                                        self.selected_cell = Some(cell);
                                    }
                                    self.dialog = None;
                                    self.selection_range = None;
                                }
                                if delete_table {
                                    self.push_undo();
                                    self.selected_cell = None;
                                    if let Some(b) = self.block_mut(&path) {
                                        if table_idx < b.runs.len() {
                                            b.runs.remove(table_idx);
                                        }
                                        let t = ui_text(b);
                                        self.edit_buf.insert(path.clone(), t);
                                    }
                                    self.dirty = true;
                                    self.status = "Table deleted".to_string();
                                    continue;
                                }
                                if insert_row_above
                                    || insert_row_below
                                    || insert_col_left
                                    || insert_col_right
                                    || rem_row
                                    || rem_col
                                    || copy_row
                                    || copy_col
                                    || move_row_up
                                    || move_row_down
                                    || move_col_left
                                    || move_col_right
                                    || set_align.is_some()
                                    || set_col_valign.is_some()
                                    || set_cell_valign.is_some()
                                    || set_table_valign.is_some()
                                    || toggle_lines.iter().any(|v| *v)
                                    || all_borders.is_some()
                                    || outer_borders.is_some()
                                    || inner_lines
                                    || booktabs_toggle
                                    || longtable_toggle
                                    || rotate_table
                                    || rotate_cell
                                    || merge_right_cell
                                    || merge_down_cell
                                    || split_cell
                                    || set_width
                                    || varwidth_toggle
                                    || toggle_row_endhead
                                    || toggle_row_endfirsthead
                                    || toggle_row_endfoot
                                    || toggle_row_endlastfoot
                                {
                                    if !(table_focus && self.focus_prev.as_ref() == Some(&path)) {
                                        self.push_undo();
                                    }
                                    let target = focused_cell
                                        .or(self.selected_cell)
                                        .unwrap_or((rows.saturating_sub(1), cols.saturating_sub(1), 0));
                                    let target_row = target.0.min(table.rows.len().saturating_sub(1));
                                    let target_col = target.1.min(table.cols().saturating_sub(1));
                                    let keep_selection = table_focus || self.selected_cell.is_some();
                                    if insert_row_above {
                                        let at = target_row.min(table.rows.len());
                                        table.insert_row(at);
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                at,
                                                target_col.min(table.cols().saturating_sub(1)),
                                                0,
                                            ));
                                        }
                                    }
                                    if insert_row_below {
                                        let at = (target_row + 1).min(table.rows.len());
                                        table.insert_row(at);
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                at,
                                                target_col.min(table.cols().saturating_sub(1)),
                                                0,
                                            ));
                                        }
                                    }
                                    if insert_col_left {
                                        let at = target_col.min(table.cols());
                                        table.insert_col(at);
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                target_row.min(table.rows.len().saturating_sub(1)),
                                                at,
                                                0,
                                            ));
                                        }
                                    }
                                    if insert_col_right {
                                        let at = (target_col + 1).min(table.cols());
                                        table.insert_col(at);
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                target_row.min(table.rows.len().saturating_sub(1)),
                                                at,
                                                0,
                                            ));
                                        }
                                    }
                                    if rem_row && table.remove_row(target_row) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.0 = cell.0.min(table.rows.len().saturating_sub(1));
                                            cell.2 = 0;
                                        }
                                    }
                                    if rem_col && table.remove_col(target_col) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.1 = cell.1.min(table.cols().saturating_sub(1));
                                            cell.2 = 0;
                                        }
                                    }
                                    if copy_row && table.copy_row(target_row) {
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                (target_row + 1).min(table.rows.len().saturating_sub(1)),
                                                target_col.min(table.cols().saturating_sub(1)),
                                                0,
                                            ));
                                        }
                                    }
                                    if copy_col && table.copy_col(target_col) {
                                        if keep_selection {
                                            self.selected_cell = Some((
                                                target_row.min(table.rows.len().saturating_sub(1)),
                                                (target_col + 1).min(table.cols().saturating_sub(1)),
                                                0,
                                            ));
                                        }
                                    }
                                    if move_row_up && table.move_row_up(target_row) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.0 = cell.0.saturating_sub(1);
                                        }
                                    }
                                    if move_row_down && table.move_row_down(target_row) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.0 = (cell.0 + 1).min(table.rows.len().saturating_sub(1));
                                        }
                                    }
                                    if move_col_left && table.move_col_left(target_col) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.1 = cell.1.saturating_sub(1);
                                        }
                                    }
                                    if move_col_right && table.move_col_right(target_col) {
                                        if let Some(cell) = &mut self.selected_cell {
                                            cell.1 = (cell.1 + 1).min(table.cols().saturating_sub(1));
                                        }
                                    }
                                    if let Some(align) = set_align.as_deref() {
                                        table.set_column_alignment(target_col, align);
                                    }
                                    if let Some(v) = set_col_valign.as_deref() {
                                        table.set_column_valignment(target_col, v);
                                    }
                                    if let Some(v) = set_cell_valign.as_deref() {
                                        table.set_cell_valignment(target_row, target_col, v);
                                    }
                                    if let Some(v) = set_table_valign.as_deref() {
                                        table.set_table_valignment(v);
                                    }
                                    for (i, side) in ["topline", "bottomline", "leftline", "rightline"]
                                        .iter()
                                        .enumerate()
                                    {
                                        if toggle_lines[i] {
                                            table.toggle_cell_line(target_row, target_col, side);
                                        }
                                    }
                                    if let Some(on) = all_borders {
                                        table.set_all_borders(on);
                                    }
                                    if outer_borders.is_some() {
                                        table.set_outer_borders(true);
                                    }
                                    if inner_lines {
                                        table.toggle_inner_lines();
                                    }
                                    if booktabs_toggle {
                                        let next = !table.is_booktabs();
                                        table.set_booktabs(next);
                                    }
                                    if longtable_toggle {
                                        let next = !table.is_longtable();
                                        table.set_longtable(next);
                                    }
                                    if rotate_table {
                                        let current = if table.features.contains("rotate=\"90\"")
                                            || table.features.contains("rotate=\"-90\"")
                                        {
                                            0
                                        } else {
                                            90
                                        };
                                        table.set_table_rotation(current);
                                    }
                                    if rotate_cell {
                                        let current = table
                                            .rows
                                            .get(target_row)
                                            .and_then(|r| r.get(target_col))
                                            .map(|c| {
                                                if c.open_tag.contains("rotate=\"90\"") {
                                                    0
                                                } else {
                                                    90
                                                }
                                            })
                                            .unwrap_or(0);
                                        table.set_cell_rotation(target_row, target_col, current);
                                    }
                                    if merge_right_cell {
                                        table.merge_right(target_row, target_col);
                                    }
                                    if merge_down_cell {
                                        table.merge_down(target_row, target_col);
                                    }
                                    if split_cell {
                                        table.split_cell(target_row, target_col);
                                    }
                                    if set_width {
                                        let width = self.table_col_width.trim().to_string();
                                        table.set_column_width(target_col, &width);
                                    }
                                    if varwidth_toggle {
                                        let next = !table.column_is_varwidth(target_col);
                                        table.set_column_varwidth(target_col, next);
                                    }
                                    if toggle_row_endhead {
                                        let next = !table.row_has_attr(target_row, "endhead");
                                        table.set_row_attr(target_row, "endhead", next);
                                    }
                                    if toggle_row_endfirsthead {
                                        let next = !table.row_has_attr(target_row, "endfirsthead");
                                        table.set_row_attr(target_row, "endfirsthead", next);
                                    }
                                    if toggle_row_endfoot {
                                        let next = !table.row_has_attr(target_row, "endfoot");
                                        table.set_row_attr(target_row, "endfoot", next);
                                    }
                                    if toggle_row_endlastfoot {
                                        let next = !table.row_has_attr(target_row, "endlastfoot");
                                        table.set_row_attr(target_row, "endlastfoot", next);
                                    }
                                    table.sync_tags();
                                    table_changed = true;
                                }
                                if table_changed {
                                    if let Some(b) = self.block_mut(&path) {
                                        if let Some(Inline::Tabular { table: slot }) = b.runs.get_mut(table_idx) {
                                            *slot = table;
                                        }
                                        let t = ui_text(b);
                                        self.edit_buf.insert(path.clone(), t);
                                    }
                                    self.dirty = true;
                                }
                                if self.scroll_to.as_ref() == Some(&path) {
                                    self.scroll_to = None;
                                }
                                continue;
                            }

                            ui.horizontal(|ui| {
                                let sz = self.zoom / 100.0;
                                if depth > 0 || prefix.is_some() {
                                    ui.add_space((depth as f32) * 22.0 * sz + style.indent);
                                }
                                if let Some(p) = &prefix {
                                    ui.add_space(4.0 * sz);
                                    let width = if layout == "Enumerate" {
                                        22.0 * sz
                                    } else {
                                        12.0 * sz
                                    };
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(width, style.size * 1.35),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(p)
                                                    .size(style.size)
                                                    .color(self.palette.muted),
                                            );
                                        },
                                    );
                                }
                                let spans = ui_spans(&block);
                                let mut text = self
                                    .edit_buf
                                    .get(&path)
                                    .cloned()
                                    .unwrap_or_else(|| ui_text(&block));
                                let old_text = ui_text(&block);
                                let palette = self.palette.clone();
                                let base_family = if style.mono {
                                    FontFamily::Monospace
                                } else {
                                    FontFamily::Proportional
                                };
                                let base_font = FontId::new(style.size, base_family.clone());
                                let base_size = style.size;
                                let base_bold = style.bold;
                                let base_italic = style.italic;
                                let spans_for_ui = spans.clone();
                                let palette_for_ui = palette.clone();
                                let mut layouter =
                                    |ui: &Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                        layout_block_text(
                                            ui,
                                            buf,
                                            wrap_width,
                                            base_size,
                                            &base_family,
                                            base_bold,
                                            base_italic,
                                            &spans_for_ui,
                                            &palette_for_ui,
                                        )
                                    };
                                let align = if style.center {
                                    Align2::CENTER_TOP
                                } else {
                                    match block.align {
                                        Align::Center => Align2::CENTER_TOP,
                                        Align::Right => Align2::RIGHT_TOP,
                                        _ => Align2::LEFT_TOP,
                                    }
                                };
                                let width = (ui.available_width() - 6.0).max(60.0);
                                let edit_id = ui.make_persistent_id(("block_edit", &path));
                                let enter_pressed = ui.memory(|m| m.has_focus(edit_id))
                                    && ui.input_mut(|i| {
                                        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                    });
                                let output = egui::TextEdit::multiline(&mut text)
                                    .id(edit_id)
                                    .frame(egui::Frame::NONE)
                                    .margin(egui::Margin::ZERO)
                                    .desired_width(width)
                                    .desired_rows(1)
                                    .font(base_font.clone())
                                    .text_color(palette.text)
                                    .background_color(Color32::TRANSPARENT)
                                    .align(align)
                                    .layouter(&mut layouter)
                                    .show(ui);
                                let resp = &output.response;
                                let nested_in_block: Option<(usize, String)> = block
                                    .runs
                                    .iter()
                                    .enumerate()
                                    .find_map(|(i, r)| match r {
                                        Inline::Nested(n) => Some((i, n.kind.clone())),
                                        _ => None,
                                    });
                                let cursor_char = output
                                    .cursor_range
                                    .map(|r| r.primary.index.0)
                                    .unwrap_or(0);
                                let context_run = run_index_at_char(&block, &text, cursor_char)
                                    .or_else(|| nested_in_block.as_ref().map(|(i, _)| *i));
                                let context_info = context_run.and_then(|idx| {
                                    block.runs.get(idx).map(|run| (idx, run.clone()))
                                });
                                resp.context_menu(|ui| {
                                    match &context_info {
                                        Some((index, Inline::Nested(n))) => {
                                            if ui
                                                .button(format!("Edit Inset: {}…", n.kind))
                                                .clicked()
                                            {
                                                actions.push(Action::OpenNestedEditor {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            if ui.button("Delete Inset").clicked() {
                                                actions.push(Action::DeleteInline {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        Some((index, Inline::Formula { .. })) => {
                                            if ui.button("Edit Formula…").clicked() {
                                                actions.push(Action::EditInlineFormula {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            if ui.button("Delete Formula").clicked() {
                                                actions.push(Action::DeleteInline {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        Some((index, Inline::Graphics(_))) => {
                                            if ui.button("Edit Graphics…").clicked() {
                                                actions.push(Action::EditGraphics {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            if ui.button("Delete Graphic").clicked() {
                                                actions.push(Action::DeleteInline {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        Some((index, Inline::Command(cmd))) => {
                                            let label = match cmd.kind.as_str() {
                                                "citation" => "Citation",
                                                "ref" => "Cross-Reference",
                                                "label" => "Label",
                                                "nomenclature" => "Nomenclature Entry",
                                                "include" | "input" => "Include File",
                                                "counter" => "Counter",
                                                "info" => "Info Field",
                                                "index_print" => "List of Index Entries",
                                                "nomencl_print" => "List of Nomenclatures",
                                                _ => "Command Inset",
                                            };
                                            if ui.button(format!("Edit {label}…")).clicked() {
                                                actions.push(Action::EditCommandInset {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            if ui.button("Delete Inset").clicked() {
                                                actions.push(Action::DeleteInline {
                                                    path: path.clone(),
                                                    cell: None,
                                                    index: *index,
                                                });
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        Some((_, Inline::Tabular { .. })) => {
                                            if ui.button("Table Settings…").clicked() {
                                                actions.push(Action::OpenDialog(
                                                    crate::DialogKind::TableSettings,
                                                ));
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        _ => {}
                                    }
                                    if ui.button("Paragraph Settings…").clicked() {
                                        actions.push(Action::OpenDialog(
                                            crate::DialogKind::Paragraph,
                                        ));
                                        ui.close();
                                    }
                                    if ui.button("Text Properties…").clicked() {
                                        actions.push(Action::OpenDialog(
                                            crate::DialogKind::TextProperties,
                                        ));
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui.button("Move Paragraph Up").clicked() {
                                        actions.push(Action::MoveUp);
                                        ui.close();
                                    }
                                    if ui.button("Move Paragraph Down").clicked() {
                                        actions.push(Action::MoveDown);
                                        ui.close();
                                    }
                                    if ui.button("Delete Paragraph").clicked() {
                                        actions.push(Action::DeleteParagraph);
                                        ui.close();
                                    }
                                    ui.separator();
                                    ui.menu_button("Layout", |ui| {
                                        for layout in latexcraft_core::LAYOUTS {
                                            let label = latexcraft_core::layout_menu_label(layout);
                                            if ui.button(label).clicked() {
                                                actions.push(Action::SetLayout(layout.to_string()));
                                                ui.close();
                                            }
                                        }
                                    });
                                });

                                // Paint equations and graphics over their transparent
                                // placeholders; remember rectangles for editing.
                                let objects = block_objects(&block);
                                let mut formula_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                let mut graphic_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                if !objects.is_empty() {
                                    let hits = sentinel_hits(output.galley_pos, &output.galley);
                                    let painter = ui.painter().with_clip_rect(
                                        ui.clip_rect().intersect(output.text_clip_rect),
                                    );
                                    let ink = palette.text;
                                    for hit in hits {
                                        let Some(object) = objects.get(hit.obj) else {
                                            continue;
                                        };
                                        match object {
                                            BlockObject::Formula { run_index, source } => {
                                                let run_index = *run_index;
                                                let source = source.clone();
                                                let (x, baseline, width_px) =
                                                    (hit.x, hit.baseline, hit.width_px);
                                                let layout_result =
                                                    crate::math_render::layout_cached(&source);
                                                let placeholder_rect = egui::Rect::from_min_size(
                                                    egui::pos2(x, baseline - style.size),
                                                    egui::vec2(
                                                        width_px.max(70.0),
                                                        style.size * 1.45,
                                                    ),
                                                );
                                                match layout_result {
                                                    Ok(list) if !list.items.is_empty() => {
                                                        let base_scale = style.size * 1.02;
                                                        let scale = if list.width * base_scale
                                                            > width_px
                                                            && width_px > 1.0
                                                        {
                                                            width_px / list.width.max(0.01)
                                                        } else {
                                                            base_scale
                                                        };
                                                        let origin = egui::pos2(
                                                            x,
                                                            baseline - list.height * scale,
                                                        );
                                                        crate::math_render::paint_at(
                                                            &painter, origin, &list, ink, scale,
                                                        );
                                                        if let Some(sz) =
                                                            layout_result_size(&list, scale)
                                                        {
                                                            formula_rects.push((
                                                                run_index,
                                                                egui::Rect::from_min_size(
                                                                    origin, sz,
                                                                ),
                                                            ));
                                                        }
                                                    }
                                                    Err(err) => {
                                                        let size = (style.size * 0.85).max(8.0);
                                                        painter.text(
                                                            egui::pos2(x, baseline - size),
                                                            Align2::LEFT_TOP,
                                                            format!("[{err}]"),
                                                            FontId::new(
                                                                size,
                                                                FontFamily::Monospace,
                                                            ),
                                                            palette.bad,
                                                        );
                                                        formula_rects
                                                            .push((run_index, placeholder_rect));
                                                    }
                                                    Ok(_) => {
                                                        formula_rects
                                                            .push((run_index, placeholder_rect));
                                                    }
                                                }
                                            }
                                            BlockObject::Graphic { run_index, g } => {
                                                let rect = graphic_hit_rect(&hit, g, base_size);
                                                let filename = g.filename().unwrap_or_default();
                                                let texture = self.graphics_texture_for(
                                                    &filename,
                                                    g.has_flag("darkModeSensitive"),
                                                    palette.dark,
                                                );
                                                crate::graphics::paint_graphic(
                                                    ui,
                                                    &painter,
                                                    rect,
                                                    g,
                                                    texture,
                                                    &palette,
                                                    false,
                                                );
                                                graphic_rects.push((*run_index, rect));
                                            }
                                        }
                                    }
                                }
                                if resp.has_focus() {
                                    if inline_edit.is_some() {
                                        block_text_focused = true;
                                    }
                                    if self.focus_prev.as_ref() != Some(&path) {
                                        self.push_undo();
                                        self.focus_prev = Some(path.clone());
                                    }
                                    if self.selected.as_ref() != Some(&path) {
                                        self.selected = Some(path.clone());
                                    }
                                    self.selected_cell = None;
                                    if let Some(range) = output.cursor_range {
                                        let a = char_to_byte(&text, range.primary.index.0);
                                        let b = char_to_byte(&text, range.secondary.index.0);
                                        self.selection_range = Some((a.min(b), a.max(b)));
                                    } else {
                                        self.selection_range = None;
                                    }
                                }
                                if resp.clicked() {
                                    self.selected = Some(path.clone());
                                    self.selected_cell = None;
                                    self.dialog = None;
                                    if resp.double_clicked()
                                        && let Some(range) = output.cursor_range
                                        && let Some(idx) = nested_run_at(
                                            &block,
                                            &text,
                                            range.primary.index.0.min(range.secondary.index.0),
                                        )
                                    {
                                        self.open_nested_editor(path.clone(), None, idx);
                                    }
                                    if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                                        let mut handled = false;
                                        if let Some((run_index, _)) = formula_rects
                                            .iter()
                                            .find(|(_, r)| r.expand(3.0).contains(pointer))
                                        {
                                            if let Some((idx, source)) =
                                                block.runs.iter().enumerate().find_map(
                                                    |(i, r)| match r {
                                                        Inline::Formula { source }
                                                            if i == *run_index =>
                                                        {
                                                            Some((i, source.clone()))
                                                        }
                                                        _ => None,
                                                    },
                                                )
                                            {
                                                start_inline = Some((
                                                    path.clone(),
                                                    None,
                                                    idx,
                                                    crate::math_render::clean_source(&source),
                                                    crate::math_render::is_display_source(&source),
                                                ));
                                                handled = true;
                                            }
                                        }
                                        if !handled
                                            && let Some((run_index, _)) = graphic_rects
                                                .iter()
                                                .find(|(_, r)| r.expand(2.0).contains(pointer))
                                        {
                                            self.open_graphics_edit(
                                                path.clone(),
                                                None,
                                                *run_index,
                                            );
                                        }
                                    }
                                }
                                if enter_pressed {
                                    let offset = output
                                        .cursor_range
                                        .map(|r| {
                                            let idx = r.primary.index.0.min(r.secondary.index.0);
                                            char_to_byte(&text, idx)
                                        })
                                        .unwrap_or(text.len());
                                    self.split_paragraph_at(&path, offset);
                                } else if resp.changed() {
                                    self.apply_edited_text(&path, &old_text, &text);
                                } else if self.edit_buf.get(&path) != Some(&text) {
                                    self.edit_buf.insert(path.clone(), text);
                                }
                                if self.focus_request.as_ref() == Some(&path) {
                                    resp.request_focus();
                                    self.focus_request = None;
                                }
                                if self.scroll_to.as_ref() == Some(&path) {
                                    resp.scroll_to_me(Some(egui::Align::Center));
                                    self.scroll_to = None;
                                }
                            });
                        }
                        ui.add_space(40.0);
                    });
                });
            });

        if live_changed && let Some(edit) = inline_edit.clone() {
            self.apply_inline_formula_text(&edit);
        }
        if cancel_inline {
            if let Some(edit) = inline_edit.take() {
                focus_after_math.get_or_insert_with(|| edit.path.clone());
                self.cancel_inline_formula_edit(&edit);
            }
        } else if commit_inline || block_text_focused || start_inline.is_some() {
            if let Some(edit) = inline_edit.take() {
                self.commit_inline_formula_edit(edit);
            }
        }
        if let Some((path, cell, index, text, display)) = start_inline {
            if inline_edit.is_none() {
                let original = self
                    .formula_block(&path, cell)
                    .and_then(|b| match b.runs.get(index) {
                        Some(Inline::Formula { source }) => Some(source.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                self.push_undo();
                inline_edit = Some(InlineFormulaEdit {
                    path,
                    cell,
                    index,
                    text,
                    original,
                    display,
                    focus_requested: true,
                    had_focus: false,
                    cursor: None,
                });
            }
        }
        if let Some(path) = focus_after_math {
            self.selected = Some(path.clone());
            self.focus_request = Some(path);
            self.focus_prev = None;
            self.selection_range = None;
        }
        self.inline_formula = inline_edit;
    }

    pub(crate) fn split_paragraph_at(&mut self, path: &[usize], offset: usize) {
        let Some(block) = self.block(path).cloned() else {
            return;
        };
        let flat = ui_text(&block);
        let offset = floor_boundary(&flat, offset.min(flat.len()));
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut pos = 0usize;
        let mut split_done = false;
        for run in &block.runs {
            let len = ui_run_len(run);
            let start = pos;
            let end = pos + len;
            pos = end;
            if split_done {
                right.push(run.clone());
                continue;
            }
            if end <= offset {
                left.push(run.clone());
                continue;
            }
            if start >= offset {
                right.push(run.clone());
                split_done = true;
                continue;
            }
            let local = offset - start;
            match run {
                Inline::Text { text, fmt } => {
                    let b = floor_boundary(text, local.min(text.len()));
                    if b > 0 {
                        left.push(Inline::Text {
                            text: text[..b].to_string(),
                            fmt: fmt.clone(),
                        });
                    }
                    if b < text.len() {
                        right.push(Inline::Text {
                            text: text[b..].to_string(),
                            fmt: fmt.clone(),
                        });
                    }
                }
                other => right.push(other.clone()),
            }
            split_done = true;
        }
        latexcraft_core::normalize_runs(&mut left);
        latexcraft_core::normalize_runs(&mut right);
        let new_layout = match block.layout.as_str() {
            "Itemize" | "Enumerate" | "Description" | "Labeling" | "Quote" | "Quotation"
            | "Verse" | "LyX-Code" | "Verbatim" => block.layout.clone(),
            _ => "Standard".to_string(),
        };
        self.push_undo();
        if let Some(b) = self.block_mut(path) {
            b.runs = left;
        }
        let mut new_block = Block::new(new_layout);
        new_block.runs = right;
        crate::insert_block_after(&mut self.doc.blocks, path, new_block);
        let new_path = crate::next_path(path, &self.doc.blocks);
        self.selected = Some(new_path.clone());
        self.focus_request = Some(new_path.clone());
        self.focus_prev = None;
        self.selection_range = Some((0, 0));
        self.dirty = true;
        self.rebuild_cache();
        self.status = "New paragraph".to_string();
    }

    pub(crate) fn commit_inline_formula_edit(&mut self, edit: InlineFormulaEdit) {
        let inner = crate::math_render::clean_source(&edit.text);
        if inner.trim().is_empty() {
            if let Some(b) = self.formula_block_mut(&edit.path, edit.cell)
                && edit.index < b.runs.len()
            {
                b.runs.remove(edit.index);
            }
            if let Some(top) = self.block(&edit.path).cloned() {
                let t = ui_text(&top);
                self.edit_buf.insert(edit.path.clone(), t);
            }
            self.dirty = true;
        } else {
            self.apply_inline_formula_text(&edit);
        }
        self.selected = Some(edit.path);
        self.selected_cell = edit.cell;
        self.focus_prev = None;
        self.status = "Math formula updated".to_string();
    }

    pub(crate) fn cancel_inline_formula_edit(&mut self, edit: &InlineFormulaEdit) {
        let orig = edit.original.trim();
        if orig == "$ $" || orig == "\\[\n\n\\]" || orig.is_empty() {
            if let Some(b) = self.formula_block_mut(&edit.path, edit.cell)
                && edit.index < b.runs.len()
            {
                b.runs.remove(edit.index);
            }
        } else if let Some(b) = self.formula_block_mut(&edit.path, edit.cell)
            && let Some(Inline::Formula { source }) = b.runs.get_mut(edit.index)
        {
            *source = edit.original.clone();
        }
        if let Some(top) = self.block(&edit.path).cloned() {
            let t = ui_text(&top);
            self.edit_buf.insert(edit.path.clone(), t);
        }
        self.dirty = true;
        self.focus_prev = None;
        self.selected = Some(edit.path.clone());
        self.selected_cell = edit.cell;
    }

    pub(crate) fn start_inline_formula(&mut self, display: bool) {
        // A focused table cell receives its own inline formula.
        if let Some(cell) = self.selected_cell {
            let path = self.selected.clone().unwrap_or_else(|| vec![0]);
            let is_table = self
                .block(&path)
                .is_some_and(|b| b.runs.iter().any(|r| matches!(r, Inline::Tabular { .. })));
            if is_table {
                let source = if display {
                    "\\[\n\n\\]".to_string()
                } else {
                    "$ $".to_string()
                };
                self.push_undo();
                let Some(b) = self.formula_block_mut(&path, Some(cell)) else {
                    return;
                };
                let index = b.runs.len();
                b.runs.push(Inline::Formula {
                    source: source.clone(),
                });
                if let Some(top) = self.block(&path).cloned() {
                    let t = ui_text(&top);
                    self.edit_buf.insert(path.clone(), t);
                }
                self.dirty = true;
                self.inline_formula = Some(InlineFormulaEdit {
                    path,
                    cell: Some(cell),
                    index,
                    text: String::new(),
                    original: source,
                    display,
                    focus_requested: true,
                    had_focus: false,
                    cursor: None,
                });
                self.status = if display {
                    "Type a displayed formula".to_string()
                } else {
                    "Type an inline formula in the table cell".to_string()
                };
                return;
            }
        }
        if display {
            let pos = self
                .selected
                .clone()
                .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
            self.push_undo();
            let mut b = Block::new("Standard");
            b.runs.push(Inline::Formula {
                source: "\\[\n\n\\]".to_string(),
            });
            crate::insert_block_after(&mut self.doc.blocks, &pos, b);
            let new_path = crate::next_path(&pos, &self.doc.blocks);
            self.selected = Some(new_path.clone());
            self.dirty = true;
            self.rebuild_cache();
            self.inline_formula = Some(InlineFormulaEdit {
                path: new_path,
                cell: None,
                index: 0,
                text: String::new(),
                original: "\\[\n\n\\]".to_string(),
                display: true,
                focus_requested: true,
                had_focus: false,
                cursor: None,
            });
            self.status = "Type a displayed formula".to_string();
            return;
        }
        let path = self.selected.clone().unwrap_or_else(|| vec![0]);
        let Some(block) = self.block(&path).cloned() else {
            return;
        };
        let flat = ui_text(&block);
        let offset = self
            .selection_range
            .map(|(s, _)| s)
            .unwrap_or(flat.len())
            .min(flat.len());
        let offset = floor_boundary(&flat, offset);
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut pos = 0usize;
        let mut inserted_index = 0usize;
        let mut placed = false;
        for run in &block.runs {
            let len = ui_run_len(run);
            let start = pos;
            let end = pos + len;
            pos = end;
            if placed {
                right.push(run.clone());
                continue;
            }
            if end <= offset {
                left.push(run.clone());
                continue;
            }
            if start >= offset {
                inserted_index = left.len();
                left.push(Inline::Formula {
                    source: "$ $".to_string(),
                });
                right.push(run.clone());
                placed = true;
                continue;
            }
            // Split inside this run.
            let local = offset - start;
            match run {
                Inline::Text { text, fmt } => {
                    let b = floor_boundary(text, local.min(text.len()));
                    if b > 0 {
                        left.push(Inline::Text {
                            text: text[..b].to_string(),
                            fmt: fmt.clone(),
                        });
                    }
                    inserted_index = left.len();
                    left.push(Inline::Formula {
                        source: "$ $".to_string(),
                    });
                    if b < text.len() {
                        right.push(Inline::Text {
                            text: text[b..].to_string(),
                            fmt: fmt.clone(),
                        });
                    }
                }
                other => {
                    right.push(other.clone());
                    inserted_index = left.len().saturating_sub(1);
                }
            }
            placed = true;
        }
        if !placed {
            inserted_index = left.len();
            left.push(Inline::Formula {
                source: "$ $".to_string(),
            });
            right.extend(Vec::<Inline>::new());
        }
        latexcraft_core::normalize_runs(&mut left);
        latexcraft_core::normalize_runs(&mut right);
        self.push_undo();
        if let Some(b) = self.block_mut(&path) {
            b.runs = left;
        }
        self.dirty = true;
        self.edit_buf.insert(
            path.clone(),
            ui_text(&self.block(&path).cloned().unwrap_or_default()),
        );
        self.selected = Some(path.clone());
        self.inline_formula = Some(InlineFormulaEdit {
            path,
            cell: None,
            index: inserted_index,
            text: String::new(),
            original: "$ $".to_string(),
            display: false,
            focus_requested: true,
            had_focus: false,
            cursor: None,
        });
        self.status = "Type an inline formula".to_string();
    }

    pub(crate) fn apply_edited_text(&mut self, path: &[usize], old_text: &str, new_text: &str) {
        if old_text == new_text {
            return;
        }
        if let Some(b) = self.block_mut(path) {
            apply_edited_block(b, old_text, new_text);
        }
        self.edit_buf.insert(path.to_vec(), new_text.to_string());
        self.dirty = true;
    }

    /// Character format at the start of the current selection (for the Text Properties dialog).
    pub(crate) fn current_char_fmt(&self) -> CharFmt {
        let Some(path) = self.selected.as_deref() else {
            return CharFmt::default();
        };
        let Some(block) = self.block(path) else {
            return CharFmt::default();
        };
        let flat = ui_text(block);
        let (start, _) = selection_bounds(self.selection_range, &flat);
        let spans = ui_spans(block);
        if let Some(span) = spans
            .iter()
            .find(|span| start >= span.start && start < span.end && !span.formula && !span.graphics)
        {
            span.fmt.clone()
        } else {
            spans
                .iter()
                .find(|span| !span.formula && !span.graphics)
                .map(|span| span.fmt.clone())
                .unwrap_or_default()
        }
    }

    /// Apply a complete character format to the selection, word at caret, or paragraph.
    pub(crate) fn apply_char_fmt(&mut self, target: &CharFmt) {
        let Some(path) = self.selected.clone() else {
            self.status = "Select a paragraph first".to_string();
            return;
        };
        let Some(block) = self.block(&path).cloned() else {
            return;
        };
        let flat = ui_text(&block);
        let (start, end) = selection_bounds(self.selection_range, &flat);
        self.push_undo();
        let mut new_runs = Vec::new();
        let mut pos = 0usize;
        for run in &block.runs {
            let disp_len = ui_run_len(run);
            if let Inline::Text { text, .. } = run.clone() {
                let run_start = pos;
                let run_end = pos + disp_len;
                pos = run_end;
                if run_end <= start || run_start >= end {
                    new_runs.push(Inline::Text {
                        text,
                        fmt: run.fmt().cloned().unwrap_or_default(),
                    });
                    continue;
                }
                let local_start = floor_boundary(&text, start.saturating_sub(run_start));
                let local_end = floor_boundary(&text, end.saturating_sub(run_start));
                if local_start > 0 {
                    new_runs.push(Inline::Text {
                        text: text[..local_start].to_string(),
                        fmt: run.fmt().cloned().unwrap_or_default(),
                    });
                }
                if local_end > local_start {
                    new_runs.push(Inline::Text {
                        text: text[local_start..local_end].to_string(),
                        fmt: target.clone(),
                    });
                }
                if local_end < text.len() {
                    new_runs.push(Inline::Text {
                        text: text[local_end..].to_string(),
                        fmt: run.fmt().cloned().unwrap_or_default(),
                    });
                }
            } else {
                pos += disp_len;
                new_runs.push(run.clone());
            }
        }
        if let Some(b) = self.block_mut(&path) {
            b.runs = new_runs;
            latexcraft_core::normalize_runs(&mut b.runs);
            let t = ui_text(b);
            self.edit_buf.insert(path, t);
        }
        self.dirty = true;
        self.status = "Text properties updated".to_string();
    }

    pub(crate) fn toggle_format(&mut self, kind: FmtToggle) {
        let Some(path) = self.selected.clone() else {
            self.status = "Select a paragraph first".to_string();
            return;
        };
        let Some(block) = self.block(&path).cloned() else {
            return;
        };
        let flat = ui_text(&block);
        let (start, end) = selection_bounds(self.selection_range, &flat);
        self.push_undo();
        let mut new_runs = Vec::new();
        let mut pos = 0usize;
        for run in &block.runs {
            let disp_len = ui_run_len(run);
            if let Inline::Text { text, mut fmt } = run.clone() {
                let run_start = pos;
                let run_end = pos + disp_len;
                pos = run_end;
                if run_end <= start || run_start >= end {
                    new_runs.push(Inline::Text { text, fmt });
                    continue;
                }
                let local_start = floor_boundary(&text, start.saturating_sub(run_start));
                let local_end = floor_boundary(&text, end.saturating_sub(run_start));
                if local_start > 0 {
                    new_runs.push(Inline::Text {
                        text: text[..local_start].to_string(),
                        fmt: fmt.clone(),
                    });
                }
                if local_end > local_start {
                    apply_fmt_toggle(&mut fmt, kind);
                    new_runs.push(Inline::Text {
                        text: text[local_start..local_end].to_string(),
                        fmt: fmt.clone(),
                    });
                }
                if local_end < text.len() {
                    new_runs.push(Inline::Text {
                        text: text[local_end..].to_string(),
                        fmt,
                    });
                }
            } else {
                pos += disp_len;
                new_runs.push(run.clone());
            }
        }
        if let Some(b) = self.block_mut(&path) {
            b.runs = new_runs;
            latexcraft_core::normalize_runs(&mut b.runs);
            let t = ui_text(b);
            self.edit_buf.insert(path.clone(), t);
        }
        self.dirty = true;
        self.status = match kind {
            FmtToggle::Bold => "Toggled bold",
            FmtToggle::Emph => "Toggled emphasis",
            FmtToggle::Underline => "Toggled underline",
            FmtToggle::Typewriter => "Toggled typewriter",
            FmtToggle::Strikeout => "Toggled strikeout",
            FmtToggle::Noun => "Toggled noun",
            FmtToggle::SmallCaps => "Toggled small caps",
            FmtToggle::Sans => "Set sans-serif family",
            FmtToggle::Roman => "Set Roman family",
            FmtToggle::Reset => "Reset text properties",
        }
        .to_string();
    }
}

fn layout_result_size(list: &latexcraft_math::MathList, scale: f32) -> Option<egui::Vec2> {
    if list.width <= 0.0 || list.total_height() <= 0.0 {
        return None;
    }
    Some(egui::vec2(list.width * scale, list.total_height() * scale))
}

fn apply_fmt_toggle(fmt: &mut CharFmt, kind: FmtToggle) {
    match kind {
        FmtToggle::Bold => {
            if fmt.series == "bold" {
                fmt.series = "default".into();
            } else {
                fmt.series = "bold".into();
            }
        }
        FmtToggle::Emph => fmt.emph = !fmt.emph,
        FmtToggle::Underline => {
            fm_underline(fmt);
        }
        FmtToggle::Typewriter => {
            if fmt.family == "typewriter" {
                fmt.family = "default".into();
            } else {
                fmt.family = "typewriter".into();
            }
        }
        FmtToggle::Sans => {
            if fmt.family == "sans" {
                fmt.family = "default".into();
            } else {
                fmt.family = "sans".into();
            }
        }
        FmtToggle::Roman => fmt.family = "roman".into(),
        FmtToggle::Strikeout => fmt.strikeout = !fmt.strikeout,
        FmtToggle::Noun => fmt.noun = !fmt.noun,
        FmtToggle::SmallCaps => {
            if fmt.shape == "smallcaps" {
                fmt.shape = "default".into();
            } else {
                fmt.shape = "smallcaps".into();
            }
        }
        FmtToggle::Reset => *fmt = CharFmt::default(),
    }
}

fn fm_underline(fmt: &mut CharFmt) {
    if fmt.bar == "under" {
        fmt.bar = "no".into();
    } else {
        fmt.bar = "under".into();
    }
}

fn parse_color(c: &str) -> Option<Color32> {
    let t = c.trim();
    if let Some(hex) = t.strip_prefix('#') {
        let digits = hex.trim_start_matches('#');
        if digits.len() >= 6 {
            let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
            let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
            let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
            return Some(Color32::from_rgb(r, g, b));
        }
    }
    match t {
        "red" => Some(Color32::from_rgb(200, 40, 40)),
        "blue" => Some(Color32::from_rgb(40, 80, 200)),
        "green" => Some(Color32::from_rgb(30, 140, 60)),
        "black" => Some(Color32::from_rgb(20, 20, 20)),
        "yellow" => Some(Color32::from_rgb(170, 140, 0)),
        "magenta" => Some(Color32::from_rgb(170, 40, 160)),
        "cyan" => Some(Color32::from_rgb(20, 130, 150)),
        _ => None,
    }
}
