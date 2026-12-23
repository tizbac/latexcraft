//! The page editor: LyX-like WYSIWYM paragraphs, inline formatting, RaTeX equations and
//! block insertion helpers.

use crate::theme::Palette;
use crate::{Action, FmtToggle, InlineFormulaEdit, LatexApp};
use eframe::egui;
use egui::text::LayoutJob;
use egui::{Align2, Color32, FontFamily, FontId, Stroke, TextFormat, Ui};
use latexcraft_core::{Align, Block, CharFmt, Inline, Table, TableCell};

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
    let top_space = match layout {
        "Title" => 8.0,
        "Section" | "Chapter" | "Part" | "Section*" => 14.0,
        "Subsection" | "Subsection*" => 8.0,
        "Subsubsection" | "Subsubsection*" => 5.0,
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
        _ => run.display_text().len(),
    }
}

#[derive(Clone)]
struct UiSpan {
    start: usize,
    end: usize,
    fmt: CharFmt,
    formula: bool,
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
        let height_em = match run {
            Inline::Formula { source } => crate::math_render::layout_cached(source)
                .map(|l| l.total_height())
                .unwrap_or(1.25),
            _ => 0.0,
        };
        let fmt = run.fmt().cloned().unwrap_or_default();
        spans.push(UiSpan {
            start: pos,
            end: pos + len,
            fmt,
            formula,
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

fn render_inline_editor(
    ui: &mut Ui,
    anchor: egui::Rect,
    edit: &mut InlineFormulaEdit,
    palette: &Palette,
    commit: &mut Option<(Vec<usize>, usize, String, bool)>,
    cancel: &mut bool,
) {
    let screen = ui.ctx().content_rect();
    let width = 300.0_f32.min(screen.width() - 16.0).max(190.0);
    let height = 108.0;
    let mut x = anchor.left().clamp(
        screen.left() + 8.0,
        (screen.right() - width - 8.0).max(screen.left() + 8.0),
    );
    if !x.is_finite() {
        x = screen.left() + 8.0;
    }
    let mut y = anchor.top();
    if y + height > screen.bottom() - 8.0 {
        y = (screen.bottom() - height - 8.0).max(screen.top() + 8.0);
    }
    y = y.max(screen.top() + 8.0);
    egui::Area::new(ui.make_persistent_id(("inline-formula-editor", &edit.path, edit.index)))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(x, y))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .fill(palette.raised)
                .stroke(Stroke::new(1.2, palette.accent))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(width - 12.0);
                    let (card, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 54.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(card, 3.0, palette.page);
                    ui.painter().rect_stroke(
                        card,
                        3.0,
                        Stroke::new(1.0, palette.page_edge),
                        egui::StrokeKind::Inside,
                    );
                    let cleaned = crate::math_render::clean_source(&edit.text);
                    if cleaned.trim().is_empty() {
                        ui.painter().text(
                            card.center(),
                            Align2::CENTER_CENTER,
                            "Type math…",
                            FontId::proportional(11.5),
                            palette.faint,
                        );
                    } else {
                        match crate::math_render::layout_cached(&edit.text) {
                            Ok(list) if !list.items.is_empty() => {
                                let p = ui.painter().with_clip_rect(card);
                                crate::math_render::paint_fitted(
                                    &p,
                                    card.shrink(4.0),
                                    &list,
                                    palette.text,
                                    3.0,
                                );
                            }
                            Err(err) => {
                                ui.painter().text(
                                    card.center(),
                                    Align2::CENTER_CENTER,
                                    format!("Error: {}", err.message),
                                    FontId::proportional(10.5),
                                    palette.bad,
                                );
                            }
                            Ok(_) => {}
                        }
                    }
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut edit.text)
                            .font(FontId::monospace(12.0))
                            .desired_width(f32::INFINITY)
                            .hint_text("x^2 + y^2 = z^2"),
                    );
                    if edit.focus_requested {
                        resp.request_focus();
                        edit.focus_requested = false;
                    }
                    if resp.has_focus() {
                        edit.had_focus = true;
                    }
                    let enter =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    let esc =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                    if esc {
                        *cancel = true;
                    } else if enter || (edit.had_focus && resp.lost_focus()) {
                        *commit = Some((
                            edit.path.clone(),
                            edit.index,
                            edit.text.trim().to_string(),
                            edit.display,
                        ));
                    }
                    ui.label(
                        egui::RichText::new("Enter applies · Esc cancels · click outside applies")
                            .size(9.5)
                            .color(palette.faint),
                    );
                });
        });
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

fn add_table_row(table: &mut Table) {
    let cols = table.cols().max(1);
    table
        .rows
        .push((0..cols).map(|c| default_table_cell(cols, c)).collect());
}

fn add_table_col(table: &mut Table) {
    table
        .columns
        .push("<column alignment=\"center\" valignment=\"top\" width=\"0pt\">".to_string());
    let cols = table.columns.len().max(1);
    for row in &mut table.rows {
        let c = row.len();
        row.push(default_table_cell(cols, c));
    }
}

fn remove_table_col(table: &mut Table) {
    if table.columns.len() > 1 {
        table.columns.pop();
        for row in &mut table.rows {
            if row.len() > 1 {
                row.pop();
            }
        }
    }
}

impl LatexApp {
    pub(crate) fn editor(&mut self, ui: &mut Ui, _actions: &mut Vec<Action>) {
        let mut inline_edit = self.inline_formula.take();
        let mut inline_commit: Option<(Vec<usize>, usize, String, bool)> = None;
        let mut inline_cancel = false;
        let mut start_inline: Option<(Vec<usize>, usize, String, bool)> = None;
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
                                    let editing_this = inline_edit
                                        .as_ref()
                                        .is_some_and(|e| e.path == path && e.index == run_index);
                                    let live_source = if editing_this {
                                        inline_edit
                                            .as_ref()
                                            .map(|e| e.text.clone())
                                            .unwrap_or_default()
                                    } else {
                                        source.clone()
                                    };
                                    let layout_result =
                                        crate::math_render::layout_cached(&live_source);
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
                                    if editing_this {
                                        if let Some(edit) = inline_edit.as_mut() {
                                            render_inline_editor(
                                                ui,
                                                rect,
                                                edit,
                                                &self.palette,
                                                &mut inline_commit,
                                                &mut inline_cancel,
                                            );
                                        }
                                    } else if resp.clicked() {
                                        self.selected = Some(path.clone());
                                        self.dialog = None;
                                        self.selection_range = None;
                                        start_inline = Some((
                                            path.clone(),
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

                            // A table block renders as a real editable grid.
                            if let Some(table_idx) = table_only(&block) {
                                let Some(Inline::Tabular { table }) =
                                    block.runs.get(table_idx).cloned()
                                else {
                                    continue;
                                };
                                let mut table = table;
                                let cols = table.cols().max(1);
                                for (ri, row) in table.rows.iter_mut().enumerate() {
                                    while row.len() < cols {
                                        let c = row.len();
                                        row.push(default_table_cell(cols, c));
                                    }
                                    let _ = ri;
                                }
                                let mut table_changed = false;
                                let mut table_focus = false;
                                let mut add_row = false;
                                let mut add_col = false;
                                let mut rem_row = false;
                                let mut rem_col = false;
                                let mut delete_table = false;
                                let rows = table.rows.len();
                                let palette = self.palette.clone();
                                ui.horizontal(|ui| {
                                    let sz = self.zoom / 100.0;
                                    if depth > 0 || style.indent > 0.0 {
                                        ui.add_space(depth as f32 * 22.0 * sz + style.indent);
                                    }
                                    ui.vertical(|ui| {
                                        let avail = (ui.available_width() - 16.0).max(160.0);
                                        let cell_w =
                                            ((avail / cols as f32) - 2.0).clamp(78.0, 260.0);
                                        let mut changes: Vec<(usize, usize, String)> = Vec::new();
                                        egui::Grid::new(
                                            ui.make_persistent_id(("table_grid", &path)),
                                        )
                                        .num_columns(cols)
                                        .spacing(egui::vec2(0.0, 0.0))
                                        .show(ui, |ui| {
                                            for r in 0..rows {
                                                for c in 0..cols {
                                                    let original = table.cell_text(r, c);
                                                    let mut text = original.clone();
                                                    let frame_resp = egui::Frame::new()
                                                        .fill(palette.page)
                                                        .stroke(Stroke::new(1.0, palette.border))
                                                        .inner_margin(egui::Margin::same(4))
                                                        .show(ui, |ui| {
                                                            ui.add(
                                                                egui::TextEdit::multiline(
                                                                    &mut text,
                                                                )
                                                                .id(ui.make_persistent_id((
                                                                    "cell_edit",
                                                                    &path,
                                                                    r,
                                                                    c,
                                                                )))
                                                                .frame(egui::Frame::NONE)
                                                                .margin(egui::Margin::ZERO)
                                                                .desired_width(
                                                                    (cell_w - 12.0).max(40.0),
                                                                )
                                                                .desired_rows(1)
                                                                .font(FontId::proportional(
                                                                    style.size * 0.95,
                                                                ))
                                                                .text_color(palette.text)
                                                                .background_color(
                                                                    Color32::TRANSPARENT,
                                                                ),
                                                            )
                                                        });
                                                    if frame_resp.inner.has_focus()
                                                        || frame_resp.inner.clicked()
                                                        || frame_resp.response.clicked()
                                                    {
                                                        table_focus = true;
                                                    }
                                                    if text != original {
                                                        changes.push((r, c, text));
                                                    }
                                                }
                                                ui.end_row();
                                            }
                                        });
                                        for (r, c, text) in changes {
                                            if table.set_cell_text(r, c, &text) {
                                                table_changed = true;
                                            }
                                        }
                                        if is_selected || table_focus {
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .small_button("+ Row")
                                                    .on_hover_text("Append a row")
                                                    .clicked()
                                                {
                                                    add_row = true;
                                                }
                                                if ui
                                                    .small_button("+ Column")
                                                    .on_hover_text("Append a column")
                                                    .clicked()
                                                {
                                                    add_col = true;
                                                }
                                                if ui
                                                    .small_button("− Row")
                                                    .on_hover_text("Remove the last row")
                                                    .clicked()
                                                {
                                                    rem_row = true;
                                                }
                                                if ui
                                                    .small_button("− Column")
                                                    .on_hover_text("Remove the last column")
                                                    .clicked()
                                                {
                                                    rem_col = true;
                                                }
                                                ui.separator();
                                                if ui.small_button("Delete table").clicked() {
                                                    delete_table = true;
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
                                    self.dialog = None;
                                    self.selection_range = None;
                                }
                                if delete_table {
                                    self.push_undo();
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
                                if add_row
                                    || add_col
                                    || (rem_row && table.rows.len() > 1)
                                    || rem_col
                                {
                                    if !(table_focus && self.focus_prev.as_ref() == Some(&path)) {
                                        self.push_undo();
                                    }
                                    if add_row {
                                        add_table_row(&mut table);
                                    }
                                    if add_col {
                                        add_table_col(&mut table);
                                    }
                                    if rem_row && table.rows.len() > 1 {
                                        table.rows.pop();
                                    }
                                    if rem_col {
                                        remove_table_col(&mut table);
                                    }
                                    table_changed = true;
                                }
                                if table_changed {
                                    if let Some(b) = self.block_mut(&path) {
                                        if let Some(Inline::Tabular { table: slot }) =
                                            b.runs.get_mut(table_idx)
                                        {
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
                                        let s = buf.as_str();
                                        let mut job = LayoutJob::default();
                                        job.wrap.max_width = wrap_width;
                                        let base_format = TextFormat {
                                            font_id: FontId::new(
                                                base_size,
                                                if base_bold {
                                                    FontFamily::Name(
                                                        crate::math_render::BOLD.into(),
                                                    )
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
                                            for span in &spans_for_ui {
                                                let a = floor_boundary(s, span.start);
                                                let b = floor_boundary(s, span.end);
                                                if a > pos {
                                                    job.append(
                                                        &s[pos..a],
                                                        0.0,
                                                        base_format.clone(),
                                                    );
                                                    pos = a;
                                                }
                                                if b > a && a >= pos {
                                                    let mut tf = base_format.clone();
                                                    if span.formula {
                                                        tf.color = Color32::TRANSPARENT;
                                                        tf.line_height = Some(
                                                            (span.height_em * base_size * 1.02
                                                                + 4.0)
                                                                .max(base_size * 1.25),
                                                        );
                                                    } else {
                                                        let f = &span.fmt;
                                                        if f.bold() {
                                                            tf.font_id = FontId::new(
                                                                base_size,
                                                                FontFamily::Name(
                                                                    crate::math_render::BOLD.into(),
                                                                ),
                                                            );
                                                        }
                                                        if f.italic() || f.emph {
                                                            tf.italics = true;
                                                        }
                                                        if f.typewriter() {
                                                            tf.font_id = FontId::new(
                                                                base_size,
                                                                FontFamily::Monospace,
                                                            );
                                                        } else if f.sans() {
                                                            tf.font_id = FontId::new(
                                                                base_size,
                                                                FontFamily::Proportional,
                                                            );
                                                        }
                                                        if f.underline() {
                                                            tf.underline = Stroke::new(
                                                                1.0,
                                                                palette_for_ui.text,
                                                            );
                                                        }
                                                        if f.strikeout || f.xout {
                                                            tf.strikethrough = Stroke::new(
                                                                1.0,
                                                                palette_for_ui.text,
                                                            );
                                                        }
                                                        if !f.color.is_empty() {
                                                            tf.color = parse_color(&f.color)
                                                                .unwrap_or(palette_for_ui.text);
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

                                // Paint inline equations over their transparent placeholders and
                                // remember their rectangles for double-click editing.
                                let formulas: Vec<(usize, String)> = block
                                    .runs
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(i, r)| match r {
                                        Inline::Formula { source } => Some((i, source.clone())),
                                        _ => None,
                                    })
                                    .collect();
                                let mut formula_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                if !formulas.is_empty() {
                                    let mut hits: Vec<(f32, f32, f32, usize)> = Vec::new();
                                    let sentinel = crate::math_render::sentinel();
                                    for row in &output.galley.rows {
                                        let mut fi = 0usize;
                                        let mut gi = 0usize;
                                        while gi < row.glyphs.len() {
                                            let g = &row.glyphs[gi];
                                            if g.chr == sentinel {
                                                let x = output.galley_pos.x + row.pos.x + g.pos.x;
                                                let baseline =
                                                    output.galley_pos.y + row.pos.y + g.pos.y;
                                                let mut width_px = g.advance_width;
                                                let mut k = gi + 1;
                                                while k < row.glyphs.len()
                                                    && row.glyphs[k].chr == '\u{00A0}'
                                                {
                                                    width_px += row.glyphs[k].advance_width;
                                                    k += 1;
                                                }
                                                hits.push((x, baseline, width_px, fi));
                                                fi += 1;
                                                gi = k;
                                                continue;
                                            }
                                            gi += 1;
                                        }
                                    }
                                    let painter = ui.painter().with_clip_rect(
                                        ui.clip_rect().intersect(output.text_clip_rect),
                                    );
                                    let ink = palette.text;
                                    for (x, baseline, width_px, fi) in hits {
                                        let Some((run_index, source)) = formulas.get(fi).cloned()
                                        else {
                                            continue;
                                        };
                                        let editing_this = inline_edit.as_ref().is_some_and(|e| {
                                            e.path == path && e.index == run_index
                                        });
                                        let live_source = if editing_this {
                                            inline_edit
                                                .as_ref()
                                                .map(|e| e.text.clone())
                                                .unwrap_or_default()
                                        } else {
                                            source.clone()
                                        };
                                        let layout_result =
                                            crate::math_render::layout_cached(&live_source);
                                        let placeholder_rect = egui::Rect::from_min_size(
                                            egui::pos2(x, baseline - style.size),
                                            egui::vec2(width_px.max(70.0), style.size * 1.45),
                                        );
                                        if editing_this {
                                            let anchor = match &layout_result {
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
                                                    layout_result_size(list, scale)
                                                        .map(|sz| {
                                                            egui::Rect::from_min_size(origin, sz)
                                                        })
                                                        .unwrap_or(placeholder_rect)
                                                }
                                                _ => placeholder_rect,
                                            };
                                            formula_rects.push((run_index, anchor));
                                            if let Some(edit) = inline_edit.as_mut() {
                                                render_inline_editor(
                                                    ui,
                                                    anchor,
                                                    edit,
                                                    &self.palette,
                                                    &mut inline_commit,
                                                    &mut inline_cancel,
                                                );
                                            }
                                            continue;
                                        }
                                        match layout_result {
                                            Ok(list) if !list.items.is_empty() => {
                                                let base_scale = style.size * 1.02;
                                                let scale = if list.width * base_scale > width_px
                                                    && width_px > 1.0
                                                {
                                                    width_px / list.width.max(0.01)
                                                } else {
                                                    base_scale
                                                };
                                                let origin =
                                                    egui::pos2(x, baseline - list.height * scale);
                                                crate::math_render::paint_at(
                                                    &painter, origin, &list, ink, scale,
                                                );
                                                if let Some(sz) = layout_result_size(&list, scale) {
                                                    formula_rects.push((
                                                        run_index,
                                                        egui::Rect::from_min_size(origin, sz),
                                                    ));
                                                }
                                            }
                                            Err(err) => {
                                                let size = (style.size * 0.85).max(8.0);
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
                                }
                                if resp.has_focus() {
                                    if self.focus_prev.as_ref() != Some(&path) {
                                        self.push_undo();
                                        self.focus_prev = Some(path.clone());
                                    }
                                    if self.selected.as_ref() != Some(&path) {
                                        self.selected = Some(path.clone());
                                    }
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
                                    self.dialog = None;
                                    if let Some(pointer) = ui.ctx().pointer_interact_pos()
                                        && let Some((run_index, _)) = formula_rects
                                            .iter()
                                            .find(|(_, r)| r.expand(3.0).contains(pointer))
                                    {
                                        let editing_this = inline_edit.as_ref().is_some_and(|e| {
                                            e.path == path && e.index == *run_index
                                        });
                                        if !editing_this
                                            && let Some((idx, source)) =
                                                block.runs.iter().enumerate().find_map(|(i, r)| {
                                                    match r {
                                                        Inline::Formula { source }
                                                            if i == *run_index =>
                                                        {
                                                            Some((i, source.clone()))
                                                        }
                                                        _ => None,
                                                    }
                                                })
                                        {
                                            start_inline = Some((
                                                path.clone(),
                                                idx,
                                                crate::math_render::clean_source(&source),
                                                crate::math_render::is_display_source(&source),
                                            ));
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

        if let Some((path, index, text, display)) = inline_commit {
            let inner = crate::math_render::clean_source(&text);
            if !inner.is_empty() {
                let source = if display {
                    format!("\\[\n{inner}\n\\]")
                } else {
                    format!("${inner}$")
                };
                self.push_undo();
                if let Some(b) = self.block_mut(&path) {
                    if let Some(Inline::Formula { source: slot }) = b.runs.get_mut(index) {
                        *slot = source;
                    }
                    let t = ui_text(b);
                    self.edit_buf.insert(path.clone(), t);
                }
                self.dirty = true;
                self.status = "Formula updated".to_string();
            } else if let Some(edit) = inline_edit.as_ref()
                && edit.original.trim() == "$ $"
            {
                self.push_undo();
                if let Some(b) = self.block_mut(&path) {
                    if index < b.runs.len() {
                        b.runs.remove(index);
                    }
                    let t = ui_text(b);
                    self.edit_buf.insert(path.clone(), t);
                }
                self.dirty = true;
            }
            inline_edit = None;
        } else if inline_cancel {
            inline_edit = None;
        }
        if let Some((path, index, text, display)) = start_inline {
            if inline_edit.is_none() {
                let original = self
                    .block(&path)
                    .and_then(|b| match b.runs.get(index) {
                        Some(Inline::Formula { source }) => Some(source.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                inline_edit = Some(InlineFormulaEdit {
                    path,
                    index,
                    text,
                    original,
                    display,
                    focus_requested: true,
                    had_focus: false,
                });
            }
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

    pub(crate) fn start_inline_formula(&mut self, display: bool) {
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
                index: 0,
                text: String::new(),
                original: "\\[\n\n\\]".to_string(),
                display: true,
                focus_requested: true,
                had_focus: false,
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
            index: inserted_index,
            text: String::new(),
            original: "$ $".to_string(),
            display: false,
            focus_requested: true,
            had_focus: false,
        });
        self.status = "Type an inline formula".to_string();
    }

    pub(crate) fn apply_edited_text(&mut self, path: &[usize], old_text: &str, new_text: &str) {
        if old_text == new_text {
            return;
        }
        let Some(block) = self.block(path).cloned() else {
            return;
        };
        let has_hard = block.runs.iter().any(is_hard);
        let mut new_runs: Vec<Inline> = Vec::new();
        if !has_hard {
            let spans = ui_spans(&block);
            let old = old_text;
            let mut prefix = 0usize;
            let min_len = old.len().min(new_text.len());
            while prefix < min_len && old.as_bytes()[prefix] == new_text.as_bytes()[prefix] {
                prefix += 1;
            }
            while prefix > 0
                && (!old.is_char_boundary(prefix) || !new_text.is_char_boundary(prefix))
            {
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
                        let na =
                            (new_end as isize + (a as isize - old_end as isize)).max(0) as usize;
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
                if let Inline::Formula { .. } = run {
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
        if let Some(b) = self.block_mut(path) {
            b.runs = new_runs;
            latexcraft_core::normalize_runs(&mut b.runs);
        }
        self.edit_buf.insert(path.to_vec(), new_text.to_string());
        self.dirty = true;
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
        let total = flat.len();
        let (mut start, mut end) = self.selection_range.unwrap_or((0, total));
        if start == end {
            // With no selection, format the word under the caret; if there is no word, the
            // whole paragraph (as before).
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
