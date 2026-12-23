//! Modal-style dialogs for inserting LyX constructs, document settings and help.

use crate::{Action, DialogKind, LatexApp};
use eframe::egui;
use egui::{Align2, RichText};
use latexcraft_core::{
    Block, CommandInset, Document, Engine, GraphicsInset, Inline, NestedInset, Table,
    quote_if_needed, quote_prop,
};

impl LatexApp {
    pub(crate) fn open_dialog(&mut self, kind: DialogKind) {
        if let DialogKind::Formula { display } = kind {
            self.start_inline_formula(display);
            return;
        }
        match &kind {
            DialogKind::Formula { display } => {
                self.formula_text.clear();
                let _ = display;
            }
            DialogKind::EditFormula { path, index, .. } => {
                let source = self.block(path).and_then(|b| match b.runs.get(*index) {
                    Some(Inline::Formula { source }) => Some(source.clone()),
                    _ => None,
                });
                self.formula_text = source
                    .map(|s| crate::math_render::clean_source(&s))
                    .unwrap_or_default();
            }
            DialogKind::Graphics => {
                self.graphics_name.clear();
                self.graphics_scale = "100".to_string();
            }
            DialogKind::Link => {
                self.link_url.clear();
                self.link_text.clear();
            }
            DialogKind::Label => self.label_name.clear(),
            DialogKind::Reference => self.ref_name.clear(),
            DialogKind::Citation => self.cite_key.clear(),
            DialogKind::Include => self.include_name.clear(),
            DialogKind::Note { .. } => self.note_text.clear(),
            DialogKind::TexCode => self.tex_code.clear(),
            DialogKind::DocumentSettings => {
                self.settings_class = self.doc.header.textclass();
                self.settings_language = self.doc.header.language();
                self.settings_paper = self.doc.header.paper_size();
                self.settings_font = self.doc.header.font_size();
                self.settings_preamble = self.doc.header.preamble().unwrap_or_default();
            }
            _ => {}
        }
        self.dialog = Some(kind);
    }

    pub(crate) fn confirm_dialog(&mut self) {
        let Some(kind) = self.dialog.take() else {
            return;
        };
        match kind {
            DialogKind::EditFormula {
                path,
                index,
                display,
            } => {
                let inner = crate::math_render::clean_source(&self.formula_text);
                if inner.is_empty() {
                    return;
                }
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
                    let text = crate::editor::ui_text(b);
                    self.edit_buf.insert(path.clone(), text);
                }
                self.dirty = true;
                self.status = "Formula updated".to_string();
            }
            DialogKind::Formula { display } => {
                let source = self.formula_text.trim().to_string();
                if source.is_empty() {
                    return;
                }
                if display {
                    let source = if source.starts_with("\\[") || source.starts_with("\\begin") {
                        source
                    } else {
                        format!("\\[\n{source}\n\\]")
                    };
                    let mut b = Block::new("Standard");
                    b.runs.push(Inline::Formula { source });
                    let pos = self
                        .selected
                        .clone()
                        .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                    self.push_undo();
                    insert_after_public(&mut self.doc.blocks, &pos, b);
                    self.selected = Some(next_after_public(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = "Display formula inserted".to_string();
                } else {
                    let source = if source.starts_with('$') {
                        source
                    } else {
                        format!("${source}$")
                    };
                    self.append_inline(Inline::Formula { source });
                    self.status = "Formula inserted".to_string();
                }
            }
            DialogKind::Table => {
                let table = Table::new(self.table_rows.max(1), self.table_cols.max(1));
                self.append_inline(Inline::Tabular { table });
                self.status = "Table inserted".to_string();
            }
            DialogKind::Graphics => {
                let name = self.graphics_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                let mut options = vec![format!("filename {}", quote_if_needed(&name))];
                if let Ok(scale) = self.graphics_scale.trim().parse::<f32>()
                    && (scale - 100.0).abs() > 0.01
                {
                    if (scale.fract()).abs() < 0.001 {
                        options.push(format!("scale {}", scale as i64));
                    } else {
                        options.push(format!("scale {scale}"));
                    }
                }
                self.append_inline(Inline::Graphics(GraphicsInset { options }));
                self.status = format!("Graphics {name} inserted");
            }
            DialogKind::Link => {
                let target = self.link_url.trim().to_string();
                if target.is_empty() {
                    return;
                }
                let name = if self.link_text.trim().is_empty() {
                    target.clone()
                } else {
                    self.link_text.trim().to_string()
                };
                self.append_inline(Inline::Command(CommandInset {
                    kind: "href".into(),
                    props: vec![
                        ("LatexCommand".into(), "href".into()),
                        ("name".into(), quote_prop(&name)),
                        ("target".into(), quote_prop(&target)),
                        ("literal".into(), "\"false\"".into()),
                    ],
                }));
                self.status = "Hyperlink inserted".to_string();
            }
            DialogKind::Url => {
                let target = self.link_url.trim().to_string();
                if target.is_empty() {
                    return;
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "href".into(),
                    props: vec![
                        ("LatexCommand".into(), "href".into()),
                        ("target".into(), quote_prop(&target)),
                        ("literal".into(), "\"true\"".into()),
                    ],
                }));
                self.status = "URL inserted".to_string();
            }
            DialogKind::Label => {
                let name = self.label_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "label".into(),
                    props: vec![
                        ("LatexCommand".into(), "label".into()),
                        ("name".into(), quote_prop(&name)),
                    ],
                }));
                self.status = format!("Label {name} inserted");
            }
            DialogKind::Reference => {
                let name = self.ref_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "ref".into(),
                    props: vec![
                        ("LatexCommand".into(), "ref".into()),
                        ("reference".into(), quote_prop(&name)),
                        ("nolink".into(), "\"false\"".into()),
                    ],
                }));
                self.status = format!("Reference to {name} inserted");
            }
            DialogKind::Citation => {
                let key = self.cite_key.trim().to_string();
                if key.is_empty() {
                    return;
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "citation".into(),
                    props: vec![
                        ("LatexCommand".into(), "cite".into()),
                        ("key".into(), quote_prop(&key)),
                        ("literal".into(), "\"false\"".into()),
                    ],
                }));
                self.status = format!("Citation {key} inserted");
            }
            DialogKind::Include => {
                let name = self.include_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "include".into(),
                    props: vec![
                        ("LatexCommand".into(), "include".into()),
                        ("filename".into(), quote_prop(&name)),
                        ("literal".into(), "\"true\"".into()),
                    ],
                }));
                self.status = format!("Include {name} inserted");
            }
            DialogKind::Note { kind } => {
                let text = self.note_text.clone();
                if text.trim().is_empty() {
                    return;
                }
                let mut b = Block::new("Plain Layout");
                b.set_plain_text(&text);
                self.append_inline(Inline::Nested(NestedInset {
                    kind,
                    opts: vec!["status collapsed".to_string()],
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = "Note inserted".to_string();
            }
            DialogKind::TexCode => {
                let code = self.tex_code.clone();
                if code.trim().is_empty() {
                    return;
                }
                let blocks: Vec<Block> = code
                    .lines()
                    .map(|line| {
                        let mut b = Block::new("Plain Layout");
                        b.set_plain_text(line);
                        b
                    })
                    .collect();
                let blocks = if blocks.is_empty() {
                    vec![Block::new("Plain Layout")]
                } else {
                    blocks
                };
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "ERT".into(),
                    opts: vec!["status collapsed".to_string()],
                    blocks,
                    raw_body: Vec::new(),
                }));
                self.status = "TeX code inserted".to_string();
            }
            DialogKind::DocumentSettings => {
                let class = self.settings_class.trim().to_string();
                let lang = self.settings_language.trim().to_string();
                let paper = self.settings_paper.trim().to_string();
                let font = self.settings_font.trim().to_string();
                let preamble = self.settings_preamble.clone();
                let engine = self.engine;
                self.push_undo();
                self.doc.header.set(
                    "textclass",
                    if class.is_empty() { "article" } else { &class },
                );
                self.doc
                    .header
                    .set("language", if lang.is_empty() { "english" } else { &lang });
                self.doc.header.set(
                    "papersize",
                    if paper.is_empty() { "default" } else { &paper },
                );
                self.doc.header.set(
                    "paperfontsize",
                    if font.is_empty() { "default" } else { &font },
                );
                self.doc.header.set_preamble(&preamble);
                self.engine = engine;
                self.dirty = true;
                self.status = "Document settings updated".to_string();
            }
            _ => {}
        }
    }

    pub(crate) fn dialogs(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(kind) = self.dialog.clone() else {
            return;
        };
        let title = match &kind {
            DialogKind::About => "About LaTeXCraft",
            DialogKind::Shortcuts => "Keyboard Shortcuts",
            DialogKind::Statistics => "Statistics",
            DialogKind::DocumentSettings => "Document Settings",
            DialogKind::Formula { display: true } => "Display Formula",
            DialogKind::Formula { display: false } => "Math (inline)",
            DialogKind::EditFormula { .. } => "Edit Formula",
            DialogKind::Table => "Insert Table",
            DialogKind::Graphics => "Insert Graphics",
            DialogKind::Link => "Insert Hyperlink",
            DialogKind::Label => "Insert Label",
            DialogKind::Reference => "Insert Cross-Reference",
            DialogKind::Citation => "Insert Citation",
            DialogKind::Include => "Include File",
            DialogKind::Url => "Insert URL",
            DialogKind::Note { kind } => match kind.as_str() {
                "Foot" => "Insert Footnote",
                "Marginal" => "Insert Marginal Note",
                _ => "Insert LyX Note",
            },
            DialogKind::TexCode => "Insert TeX Code",
            DialogKind::Find => "Find & Replace",
        };
        egui::Window::new(title)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                match &kind {
                    DialogKind::About => {
                        ui.heading("LaTeXCraft");
                        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                        ui.add_space(4.0);
                        ui.label("A LyX-style document processor built with the StoryTold craft libraries.");
                        ui.label("Reads and writes LyX .lyx documents, imports/exports LaTeX .tex files, and compiles PDFs with the system LaTeX on Linux.");
                        if self.backend.is_web() {
                            ui.add_space(6.0);
                            ui.label(RichText::new("Web edition: edit .lyx documents, save .lyx, export .tex or a .zip project. PDF compilation uses the desktop app.").color(self.palette.accent));
                        }
                        ui.add_space(6.0);
                        ui.label("Core libraries: craft-flow, craft-wordmodel, craft-latex, craft-math, craft-theme, craft-host.");
                        ui.horizontal(|ui| {
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Shortcuts => {
                        ui.label("LyX-compatible default shortcuts (CUA bindings):");
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            for (key, desc) in SHORTCUTS {
                                ui.horizontal(|ui| {
                                    ui.add_sized([170.0, 18.0], egui::Label::new(RichText::new(*key).monospace()));
                                    ui.label(*desc);
                                });
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Statistics => {
                        let stats = stats_for(&self.doc);
                        egui::Grid::new("stats_grid").num_columns(2).show(ui, |ui| {
                            ui.label("Paragraphs");
                            ui.label(stats.paragraphs.to_string());
                            ui.end_row();
                            ui.label("Words");
                            ui.label(stats.words.to_string());
                            ui.end_row();
                            ui.label("Characters");
                            ui.label(stats.chars.to_string());
                            ui.end_row();
                            ui.label("Headings");
                            ui.label(stats.headings.to_string());
                            ui.end_row();
                            ui.label("Formulas");
                            ui.label(stats.formulas.to_string());
                            ui.end_row();
                            ui.label("Tables");
                            ui.label(stats.tables.to_string());
                            ui.end_row();
                            ui.label("Graphics");
                            ui.label(stats.graphics.to_string());
                            ui.end_row();
                            ui.label("Footnotes / notes");
                            ui.label(stats.notes.to_string());
                            ui.end_row();
                        });
                        ui.add_space(6.0);
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::DocumentSettings => {
                        egui::Grid::new("settings_grid").num_columns(2).show(ui, |ui| {
                            ui.label("Document class");
                            egui::ComboBox::from_id_salt("class_combo")
                                .selected_text(self.settings_class.clone())
                                .show_ui(ui, |ui| {
                                    for c in ["article", "report", "book", "letter", "beamer", "scrartcl", "scrbook", "scrreprt"] {
                                        if ui.selectable_label(self.settings_class == c, c).clicked() {
                                            self.settings_class = c.to_string();
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Language");
                            egui::ComboBox::from_id_salt("lang_combo")
                                .selected_text(self.settings_language.clone())
                                .show_ui(ui, |ui| {
                                    for l in ["english", "italian", "french", "german", "spanish", "portuguese", "dutch", "polish", "russian", "swedish", "greek"] {
                                        if ui.selectable_label(self.settings_language == l, l).clicked() {
                                            self.settings_language = l.to_string();
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Paper size");
                            egui::ComboBox::from_id_salt("paper_combo")
                                .selected_text(self.settings_paper.clone())
                                .show_ui(ui, |ui| {
                                    for p in ["default", "a4", "a5", "b5", "letter"] {
                                        if ui.selectable_label(self.settings_paper == p, p).clicked() {
                                            self.settings_paper = p.to_string();
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Font size");
                            egui::ComboBox::from_id_salt("font_combo")
                                .selected_text(self.settings_font.clone())
                                .show_ui(ui, |ui| {
                                    for f in ["default", "10", "11", "12"] {
                                        if ui.selectable_label(self.settings_font == f, f).clicked() {
                                            self.settings_font = f.to_string();
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label("Default engine");
                            let before = self.engine;
                            egui::ComboBox::from_id_salt("engine_combo")
                                .selected_text(self.engine.label())
                                .show_ui(ui, |ui| {
                                    for e in [Engine::Auto, Engine::PdfLatex, Engine::XeLatex, Engine::LuaLatex] {
                                        if ui.selectable_label(self.engine == e, e.label()).clicked() {
                                            self.engine = e;
                                        }
                                    }
                                });
                            let _ = before;
                            ui.end_row();
                        });
                        ui.label("LaTeX preamble:");
                        ui.add(egui::TextEdit::multiline(&mut self.settings_preamble).font(egui::FontId::monospace(12.0)).desired_rows(5).desired_width(f32::INFINITY));
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Formula { display } | DialogKind::EditFormula { display, .. } => {
                        let is_edit = matches!(&kind, DialogKind::EditFormula { .. });
                        ui.label("LaTeX math source:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.formula_text)
                                .font(egui::FontId::monospace(13.0))
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("x^2 + y^2 = z^2"),
                        );
                        ui.add_space(4.0);
                        crate::math_render::preview(ui, &self.formula_text, &self.palette);
                        ui.add_space(4.0);
                        ui.label(if *display { if is_edit { "Displayed formula (\\[...\\])" } else { "Inserted as a displayed formula \\[...\\]." } } else if is_edit { "Inline formula ($...$)" } else { "Inserted inline as $...$." });
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Table => {
                        ui.horizontal(|ui| {
                            ui.label("Rows:");
                            ui.add(egui::DragValue::new(&mut self.table_rows).range(1..=50));
                            ui.label("Columns:");
                            ui.add(egui::DragValue::new(&mut self.table_cols).range(1..=20));
                        });
                        ui.label("The table is inserted as a LyX Tabular inset and in the LaTeX export.");
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Graphics => {
                        ui.label("Filename (relative to the document):");
                        ui.text_edit_singleline(&mut self.graphics_name);
                        ui.horizontal(|ui| {
                            ui.label("Scale (%):");
                            ui.text_edit_singleline(&mut self.graphics_scale);
                        });
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Link => {
                        ui.label("Target URL:");
                        ui.text_edit_singleline(&mut self.link_url);
                        ui.label("Text to show:");
                        ui.text_edit_singleline(&mut self.link_text);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Url => {
                        ui.label("URL:");
                        ui.text_edit_singleline(&mut self.link_url);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Label => {
                        ui.label("Label name:");
                        ui.text_edit_singleline(&mut self.label_name);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Reference => {
                        ui.label("Reference target:");
                        ui.text_edit_singleline(&mut self.ref_name);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Citation => {
                        ui.label("Citation key:");
                        ui.text_edit_singleline(&mut self.cite_key);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Include => {
                        ui.label("Filename to include:");
                        ui.text_edit_singleline(&mut self.include_name);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Note { .. } => {
                        ui.label("Note text:");
                        ui.add(egui::TextEdit::multiline(&mut self.note_text).desired_rows(4).desired_width(f32::INFINITY));
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::TexCode => {
                        ui.label("Raw LaTeX inserted into the document (ERT inset):");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.tex_code)
                                .font(egui::FontId::monospace(12.5))
                                .desired_rows(5)
                                .desired_width(f32::INFINITY),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Find => {}
                }
            });
    }
}

fn insert_after_public(blocks: &mut Vec<Block>, pos: &[usize], block: Block) {
    if pos.len() <= 1 {
        if blocks.is_empty() || pos.is_empty() {
            blocks.push(block);
            return;
        }
        let idx = pos[0].min(blocks.len().saturating_sub(1));
        blocks.insert((idx + 1).min(blocks.len()), block);
        return;
    }
    let parent_idx = pos[0];
    if let Some(parent) = blocks.get_mut(parent_idx) {
        insert_after_public(&mut parent.deeper, &pos[1..], block);
    } else {
        blocks.push(block);
    }
}

fn next_after_public(pos: &[usize], blocks: &[Block]) -> Vec<usize> {
    if pos.is_empty() {
        return vec![blocks.len().saturating_sub(1)];
    }
    if pos.len() == 1 {
        return vec![(pos[0] + 1).min(blocks.len().saturating_sub(1))];
    }
    let mut p = pos.to_vec();
    if let Some(last) = p.last_mut() {
        *last += 1;
    }
    p
}

struct Stats {
    paragraphs: usize,
    words: usize,
    chars: usize,
    headings: usize,
    formulas: usize,
    tables: usize,
    graphics: usize,
    notes: usize,
}

fn stats_for(doc: &Document) -> Stats {
    fn walk(blocks: &[Block], s: &mut Stats) {
        for b in blocks {
            s.paragraphs += 1;
            if latexcraft_core::Document::outline(&Document {
                blocks: vec![b.clone()],
                ..Document::new()
            })
            .len()
                > 0
            {
                s.headings += 1;
            }
            fn run(r: &Inline, s: &mut Stats) {
                match r {
                    Inline::Formula { .. } => s.formulas += 1,
                    Inline::Graphics(_) => s.graphics += 1,
                    Inline::Tabular { table } => {
                        s.tables += 1;
                        for row in &table.rows {
                            for cell in row {
                                walk(&cell.blocks, s);
                            }
                        }
                    }
                    Inline::Nested(n) => {
                        if matches!(n.name(), "Foot" | "Marginal" | "Note") {
                            s.notes += 1;
                        }
                        walk(&n.blocks, s);
                    }
                    _ => {}
                }
            }
            for r in &b.runs {
                run(r, s);
            }
            walk(&b.deeper, s);
        }
    }
    let mut s = Stats {
        paragraphs: 0,
        words: doc.word_count(),
        chars: doc.char_count(),
        headings: 0,
        formulas: 0,
        tables: 0,
        graphics: 0,
        notes: 0,
    };
    walk(&doc.blocks, &mut s);
    s
}

const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+N", "New document"),
    ("Ctrl+O", "Open document"),
    ("Ctrl+S", "Save document"),
    ("Ctrl+Shift+S", "Save As"),
    ("Ctrl+R", "View PDF (compile)"),
    ("Ctrl+Shift+R", "Update / compile PDF"),
    ("Ctrl+Q", "Quit"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y / Ctrl+Shift+Z", "Redo"),
    ("Ctrl+F", "Find & Replace"),
    ("Ctrl+E", "Toggle emphasis"),
    ("Ctrl+Alt+B", "Toggle bold"),
    ("Ctrl+U", "Toggle underline"),
    ("Ctrl+Shift+P", "Toggle typewriter"),
    ("Ctrl+Shift+O", "Toggle strikeout"),
    ("Ctrl+M", "Insert inline math"),
    ("Ctrl+Shift+M", "Insert display math"),
    ("Ctrl+L", "Insert TeX code (ERT)"),
    ("F2", "Save document"),
    ("Alt+Up / Alt+Down", "Move paragraph up / down"),
    ("Alt+Shift+Right", "Increase list depth"),
    ("Alt+Shift+Left", "Decrease list depth"),
    ("Ctrl+Alt+O", "Toggle Outline pane"),
    ("Ctrl+Alt+P", "Toggle LaTeX Code Preview pane"),
    ("Ctrl+Alt+M", "Toggle Messages pane"),
    ("Ctrl++ / Ctrl+- / Ctrl+0", "Zoom in / out / reset"),
    ("F11", "Toggle fullscreen"),
];
