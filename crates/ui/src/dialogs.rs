//! Modal-style dialogs for inserting LyX constructs, document settings and help.

use crate::{Action, DialogKind, GraphicsTarget, LatexApp};
use eframe::egui;
use egui::{Align2, RichText};
use latexcraft_core::{
    Block, CharFmt, CommandInset, Document, Engine, GraphicsInset, Inline, NestedInset, Table,
    quote_if_needed, quote_prop,
};

fn collect_command_values(blocks: &[Block], kind: &str, key: &str, out: &mut Vec<String>) {
    for b in blocks {
        for run in &b.runs {
            match run {
                Inline::Command(c) if c.kind == kind => {
                    if let Some(v) = c.unquoted(key) {
                        let v = v.trim().to_string();
                        if !v.is_empty() && !out.contains(&v) {
                            out.push(v);
                        }
                    }
                }
                Inline::Nested(n) => collect_command_values(&n.blocks, kind, key, out),
                Inline::Tabular { table } => {
                    for row in &table.rows {
                        for cell in row {
                            collect_command_values(&cell.blocks, kind, key, out);
                        }
                    }
                }
                _ => {}
            }
        }
        collect_command_values(&b.deeper, kind, key, out);
    }
}

fn bib_keys_from_bytes(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut keys = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        if !t.starts_with('@') {
            continue;
        }
        let rest = &t[1..];
        let Some(open) = rest.find(|c: char| c == '{' || c == '(') else {
            continue;
        };
        let ty = rest[..open].trim().to_ascii_lowercase();
        if matches!(ty.as_str(), "string" | "comment" | "preamble") {
            continue;
        }
        let after = &rest[open + 1..];
        let key: String = after
            .chars()
            .take_while(|c| *c != ',' && *c != '}' && *c != ')' && !c.is_whitespace())
            .collect();
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

const SPACE_KINDS: &[(&str, &str)] = &[
    ("~", "Protected space (non-breaking)"),
    ("\\space{}", "Interword space"),
    ("\\textvisiblespace{}", "Visible space"),
    ("\\thinspace{}", "Thin space"),
    ("\\medspace{}", "Medium space"),
    ("\\thickspace{}", "Thick space"),
    ("\\negthinspace{}", "Negative thin space"),
    ("\\negmedspace{}", "Negative medium space"),
    ("\\negthickspace{}", "Negative thick space"),
    ("\\quad{}", "Quad (1em)"),
    ("\\qquad{}", "QQuad (2em)"),
    ("\\enspace{}", "Enspace (unbreakable 0.5em)"),
    ("\\enskip{}", "Enskip (breakable 0.5em)"),
    ("\\hfill{}", "Horizontal fill"),
    ("\\hspace*{\\fill}", "Protected horizontal fill"),
    ("\\dotfill{}", "Dotted fill"),
    ("\\hrulefill{}", "Rule fill"),
    ("\\leftarrowfill{}", "Left arrow fill"),
    ("\\rightarrowfill{}", "Right arrow fill"),
    ("\\upbracefill{}", "Up brace fill"),
    ("\\downbracefill{}", "Down brace fill"),
    ("\\hspace{}", "Custom horizontal space"),
    ("\\hspace*{}", "Custom protected horizontal space"),
];

fn space_label(value: &str) -> &str {
    SPACE_KINDS
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| *l)
        .unwrap_or("Custom horizontal space")
}

const SYMBOL_CATEGORIES: &[(&str, &[(&str, &str)])] = &[
    (
        "Greek",
        &[
            ("α", "alpha"),
            ("β", "beta"),
            ("γ", "gamma"),
            ("δ", "delta"),
            ("ε", "epsilon"),
            ("ζ", "zeta"),
            ("η", "eta"),
            ("θ", "theta"),
            ("ι", "iota"),
            ("κ", "kappa"),
            ("λ", "lambda"),
            ("μ", "mu"),
            ("ν", "nu"),
            ("ξ", "xi"),
            ("π", "pi"),
            ("ρ", "rho"),
            ("σ", "sigma"),
            ("τ", "tau"),
            ("υ", "upsilon"),
            ("φ", "phi"),
            ("χ", "chi"),
            ("ψ", "psi"),
            ("ω", "omega"),
            ("Γ", "Gamma"),
            ("Δ", "Delta"),
            ("Θ", "Theta"),
            ("Λ", "Lambda"),
            ("Ξ", "Xi"),
            ("Π", "Pi"),
            ("Σ", "Sigma"),
            ("Φ", "Phi"),
            ("Ψ", "Psi"),
            ("Ω", "Omega"),
        ],
    ),
    (
        "Arrows",
        &[
            ("←", "leftwards arrow"),
            ("→", "rightwards arrow"),
            ("↔", "left right arrow"),
            ("↑", "upwards arrow"),
            ("↓", "downwards arrow"),
            ("⇒", "rightwards double arrow"),
            ("⇐", "leftwards double arrow"),
            ("⇔", "left right double arrow"),
            ("↦", "maps to"),
            ("↗", "north east arrow"),
            ("↘", "south east arrow"),
            ("↩", "leftwards arrow with hook"),
        ],
    ),
    (
        "Operators",
        &[
            ("∑", "sum"),
            ("∏", "product"),
            ("∫", "integral"),
            ("∮", "contour integral"),
            ("∂", "partial differential"),
            ("∇", "nabla"),
            ("∞", "infinity"),
            ("√", "square root"),
            ("±", "plus-minus"),
            ("∓", "minus-plus"),
            ("×", "multiplication"),
            ("÷", "division"),
            ("·", "middle dot"),
            ("∘", "ring operator"),
            ("⊕", "circled plus"),
            ("⊗", "circled times"),
            ("⋃", "n-ary union"),
            ("⋂", "n-ary intersection"),
            ("⋁", "n-ary or"),
            ("⋀", "n-ary and"),
        ],
    ),
    (
        "Relations",
        &[
            ("≤", "less than or equal"),
            ("≥", "greater than or equal"),
            ("≠", "not equal"),
            ("≈", "approximately equal"),
            ("≡", "identical to"),
            ("∼", "similar"),
            ("≅", "congruent"),
            ("∝", "proportional to"),
            ("∈", "element of"),
            ("∉", "not an element of"),
            ("⊂", "proper subset"),
            ("⊆", "subset or equal"),
            ("⊃", "proper superset"),
            ("⊇", "superset or equal"),
            ("⊥", "perpendicular"),
            ("∥", "parallel"),
            ("≪", "much less than"),
            ("≫", "much greater than"),
        ],
    ),
    (
        "Sets & Logic",
        &[
            ("∀", "for all"),
            ("∃", "there exists"),
            ("∄", "there does not exist"),
            ("∅", "empty set"),
            ("ℕ", "natural numbers"),
            ("ℤ", "integers"),
            ("ℚ", "rationals"),
            ("ℝ", "reals"),
            ("ℂ", "complex numbers"),
            ("∧", "logical and"),
            ("∨", "logical or"),
            ("¬", "logical not"),
            ("⊢", "turnstile"),
            ("⊨", "models"),
            ("∴", "therefore"),
            ("∵", "because"),
        ],
    ),
    (
        "Punctuation & Misc",
        &[
            ("…", "ellipsis"),
            ("⋯", "midline ellipsis"),
            ("⋮", "vertical ellipsis"),
            ("⋱", "diagonal ellipsis"),
            ("′", "prime"),
            ("″", "double prime"),
            ("°", "degree"),
            ("‰", "per mille"),
            ("©", "copyright"),
            ("®", "registered"),
            ("™", "trademark"),
            ("§", "section"),
            ("¶", "pilcrow"),
            ("†", "dagger"),
            ("‡", "double dagger"),
            ("•", "bullet"),
            ("€", "euro"),
            ("£", "pound"),
            ("¥", "yen"),
            ("¢", "cent"),
        ],
    ),
    (
        "IPA",
        &[
            ("ə", "schwa"),
            ("ɛ", "open e"),
            ("ɔ", "open o"),
            ("ɪ", "near-close near-front unrounded"),
            ("ʊ", "near-close near-back rounded"),
            ("ʃ", "esh"),
            ("ʒ", "ezh"),
            ("θ", "theta"),
            ("ð", "eth"),
            ("ŋ", "eng"),
            ("ɹ", "turned r"),
            ("ɾ", "flap"),
            ("ʔ", "glottal stop"),
            ("ˈ", "primary stress"),
            ("ˌ", "secondary stress"),
            ("ː", "length mark"),
            ("ã", "nasal a"),
            ("ẽ", "nasal e"),
            ("ĩ", "nasal i"),
            ("õ", "nasal o"),
            ("ũ", "nasal u"),
        ],
    ),
];

/// Reset the graphics dialog to LyX's defaults for a new inset.
pub(crate) fn open_graphics_new(app: &mut LatexApp) {
    app.graphics_target = None;
    app.graphics_name.clear();
    app.graphics_scale = "100".to_string();
    app.graphics_width.clear();
    app.graphics_height.clear();
    app.graphics_keep_aspect = false;
    app.graphics_scale_before_rotation = false;
    app.graphics_dark_mode_sensitive = false;
    app.graphics_rotate = "0".to_string();
    app.graphics_origin = "center".to_string();
    app.graphics_clip = false;
    app.graphics_draft = false;
    app.graphics_bbox = [
        "0bp".to_string(),
        "0bp".to_string(),
        "0bp".to_string(),
        "0bp".to_string(),
    ];
    app.graphics_special.clear();
    app.graphics_group.clear();
    app.graphics_lyxscale = "100".to_string();
    app.graphics_tab = 0;
}

/// Load an existing inset's LyX options into the graphics dialog fields.
pub(crate) fn open_graphics_fields(
    app: &mut LatexApp,
    g: &GraphicsInset,
    target: Option<GraphicsTarget>,
    _filename: Option<&GraphicsInset>,
) {
    open_graphics_new(app);
    app.graphics_target = target;
    app.graphics_name = g.filename().unwrap_or_default();
    app.graphics_scale = trim_number(g.scale_percent());
    app.graphics_width = g.width().unwrap_or_default();
    app.graphics_height = g.height().unwrap_or_default();
    app.graphics_keep_aspect = g.keep_aspect_ratio();
    app.graphics_scale_before_rotation = g.has_flag("scaleBeforeRotation");
    app.graphics_dark_mode_sensitive = g.has_flag("darkModeSensitive");
    app.graphics_rotate = trim_number(g.rotate_angle());
    app.graphics_origin = g.rotate_origin();
    app.graphics_clip = g.clip();
    app.graphics_draft = g.draft();
    if let Some(bb) = g.bounding_box() {
        app.graphics_bbox = crate::graphics::parse_bbox(&bb);
    }
    app.graphics_special = g.special().unwrap_or_default();
    app.graphics_group = g.group_id().unwrap_or_default();
    app.graphics_lyxscale = g.option("lyxscale").unwrap_or_else(|| "100".to_string());
}

fn trim_number(value: f32) -> String {
    if (value.fract()).abs() < 0.001 {
        format!("{}", value as i64)
    } else {
        let mut s = format!("{value:.3}");
        while s.contains('.') && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        s
    }
}

impl LatexApp {
    pub(crate) fn text_properties_from_fields(&self) -> CharFmt {
        let mut fmt = CharFmt::default();
        fmt.family = match self.text_family.as_str() {
            "roman" | "sans" | "typewriter" => self.text_family.clone(),
            _ => "default".to_string(),
        };
        fmt.series = match self.text_series.as_str() {
            "bold" => "bold".to_string(),
            _ => "default".to_string(),
        };
        fmt.shape = match self.text_shape.as_str() {
            "italic" | "slanted" | "smallcaps" | "up" => self.text_shape.clone(),
            _ => "default".to_string(),
        };
        fmt.size = match self.text_size.as_str() {
            "tiny" | "scriptsize" | "footnotesize" | "small" | "normal" | "large" | "larger"
            | "largest" | "huge" | "giant" => self.text_size.clone(),
            _ => "default".to_string(),
        };
        fmt.color = self.text_color.trim().to_string();
        fmt.emph = self.text_emph;
        fmt.noun = self.text_noun;
        fmt.bar = if self.text_underline { "under" } else { "no" }.to_string();
        fmt.strikeout = self.text_strikeout;
        fmt.lang = self.text_language.trim().to_string();
        fmt.nospellcheck = self.text_nospellcheck;
        fmt
    }

    pub(crate) fn open_dialog(&mut self, kind: DialogKind) {
        if let DialogKind::Formula { display } = kind {
            self.start_inline_formula(display);
            return;
        }
        match &kind {
            DialogKind::Formula { display } => {
                self.formula_text.clear();
                self.math_label.clear();
                let _ = display;
            }
            DialogKind::EditFormula { path, index, .. } => {
                let source = self.block(path).and_then(|b| match b.runs.get(*index) {
                    Some(Inline::Formula { source }) => Some(source.clone()),
                    _ => None,
                });
                let raw = source.unwrap_or_default();
                self.math_label = extract_math_label(&raw);
                self.formula_text = crate::math_render::clean_source(&raw);
            }
            DialogKind::Graphics => open_graphics_new(self),
            DialogKind::Link => {
                self.link_url.clear();
                self.link_text.clear();
            }
            DialogKind::Label => {
                self.label_name.clear();
                self.label_target = None;
            }
            DialogKind::Reference => {
                self.ref_name.clear();
                self.ref_format = "ref".to_string();
                self.ref_plural = false;
                self.ref_caps = false;
                self.ref_noprefix = false;
                self.ref_nolink = false;
                self.ref_filter.clear();
                self.ref_sort = "none".to_string();
                self.ref_group = false;
                self.ref_in_buffer = true;
            }
            DialogKind::Citation => {
                self.cite_key.clear();
                self.citation_command = "cite".to_string();
                self.citation_before.clear();
                self.citation_after.clear();
                self.citation_literal = false;
                self.citation_force_upper = false;
                self.citation_all_authors = false;
                self.citation_filter.clear();
                self.citation_style = "basic".to_string();
                self.citation_pretextlist.clear();
                self.citation_posttextlist.clear();
            }
            DialogKind::Include => {
                self.include_name.clear();
                self.include_kind = "include".to_string();
                self.include_listparams.clear();
                self.include_preview = false;
                self.include_bypass_validation = false;
                self.include_mark_spaces = false;
            }
            DialogKind::Bibtex => {
                self.bib_files.clear();
                self.bib_style = "plain".to_string();
                self.bib_print = "btPrintCited".to_string();
                self.bib_options.clear();
                self.bib_discovered.clear();
                self.bib_preview.clear();
            }
            DialogKind::Index => {
                self.index_term.clear();
                self.index_name = "idx".to_string();
                self.index_sortkey.clear();
                self.index_subentry.clear();
                self.index_see.clear();
                self.index_seealso.clear();
                self.index_range = "none".to_string();
                self.index_pageformat = "default".to_string();
            }
            DialogKind::IndexPrint { nomenclature } => {
                if *nomenclature {
                    self.nomencl_print_width_mode = "auto".to_string();
                    self.nomencl_print_width = "3cm".to_string();
                } else {
                    self.index_print_name = "idx".to_string();
                }
            }
            DialogKind::Nomenclature => {
                self.nomencl_symbol.clear();
                self.nomencl_description.clear();
                self.nomencl_prefix.clear();
                self.nomencl_literal = false;
            }
            DialogKind::Space => {
                self.space_kind = "~".to_string();
                self.space_length = "1em".to_string();
            }
            DialogKind::Box => {
                self.box_kind = "Frameless".to_string();
                self.box_content.clear();
                self.box_width.clear();
                self.box_height.clear();
                self.box_align = "c".to_string();
                self.box_valign = "c".to_string();
                self.box_inner = "none".to_string();
                self.box_thickness = "0.4pt".to_string();
                self.box_separation = "3pt".to_string();
                self.box_shadowsize = "4pt".to_string();
                self.box_framecolor = "black".to_string();
                self.box_backgroundcolor = "none".to_string();
                self.box_allow_page_breaks = false;
            }
            DialogKind::Float => {
                self.float_kind = "figure".to_string();
                self.float_caption.clear();
                self.float_content.clear();
                self.float_placement_mode = "document".to_string();
                self.float_alignment_mode = "document".to_string();
                self.float_wide = false;
                self.float_sideways = false;
            }
            DialogKind::VSpace => {
                self.vspace_kind = "medskip".to_string();
                self.vspace_length = "1em".to_string();
                self.vspace_keep = false;
            }
            DialogKind::Phantom => {
                self.phantom_kind = "Phantom".to_string();
                self.phantom_content.clear();
            }
            DialogKind::Line => {
                self.line_width = "100line%".to_string();
                self.line_height = "1pt".to_string();
                self.line_offset = "0.5ex".to_string();
            }
            DialogKind::TextProperties => {
                let fmt = self.current_char_fmt();
                self.text_family = fmt.family.clone();
                self.text_series = fmt.series.clone();
                self.text_shape = fmt.shape.clone();
                self.text_size = fmt.size.clone();
                self.text_color = fmt.color.clone();
                self.text_emph = fmt.emph;
                self.text_noun = fmt.noun;
                self.text_underline = fmt.underline();
                self.text_strikeout = fmt.strikeout;
                self.text_language = fmt.lang.clone();
                self.text_nospellcheck = fmt.nospellcheck;
                self.text_apply_immediate = false;
            }
            DialogKind::Paragraph => {
                if let Some(b) = self.selected_block().cloned() {
                    self.para_align = match b.align {
                        crate::Align::Left => "left",
                        crate::Align::Center => "center",
                        crate::Align::Right => "right",
                        crate::Align::Default => "default",
                    }
                    .to_string();
                    let spacing_line = b
                        .props
                        .iter()
                        .find_map(|p| p.trim().strip_prefix("\\paragraph_spacing "));
                    self.para_line_spacing = "default".to_string();
                    self.para_spacing_value.clear();
                    if let Some(v) = spacing_line {
                        let v = v.trim();
                        match v {
                            "single" | "onehalf" | "double" | "other" => {
                                self.para_line_spacing = v.to_string();
                            }
                            _ => {
                                self.para_line_spacing = "custom".to_string();
                                self.para_spacing_value = v.to_string();
                            }
                        }
                    }
                    self.para_label_width = b.labelwidth.clone().unwrap_or_default();
                    self.para_noindent = b.props.iter().any(|p| p.trim() == "\\noindent");
                } else {
                    self.para_align = "default".to_string();
                    self.para_line_spacing = "default".to_string();
                    self.para_spacing_value.clear();
                    self.para_label_width.clear();
                    self.para_noindent = false;
                }
            }
            DialogKind::Info => {
                self.info_type = "date".to_string();
                self.info_arg = "ISO".to_string();
                self.info_format = "ISO".to_string();
            }
            DialogKind::Counter => {
                self.counter_action = "set".to_string();
                self.counter_name = "section".to_string();
                self.counter_value = "1".to_string();
                self.counter_lyxonly = false;
            }
            DialogKind::Branch => {
                self.branch_name.clear();
                self.branch_inverted = false;
                self.branch_selected = true;
                self.branch_content.clear();
            }
            DialogKind::Wrap => {
                self.wrap_kind = "figure".to_string();
                self.wrap_placement = "l".to_string();
                self.wrap_width = "40col%".to_string();
                self.wrap_overhang = "0cm".to_string();
                self.wrap_lines = 0;
                self.wrap_content.clear();
                self.wrap_caption.clear();
            }
            DialogKind::Script => {
                self.script_kind = "superscript".to_string();
                self.script_content.clear();
            }
            DialogKind::Preview => self.preview_content.clear(),
            DialogKind::Listings => {
                self.listing_code.clear();
                self.listing_language = "Python".to_string();
                self.listing_caption.clear();
                self.listing_label.clear();
                self.listing_params.clear();
                self.listing_inline = false;
            }
            DialogKind::External => {
                self.external_template = "RasterImage".to_string();
                self.external_filename.clear();
                self.external_extra.clear();
                self.external_rotate = "0".to_string();
                self.external_options.clear();
                self.external_output.clear();
            }
            DialogKind::Symbols => {
                self.symbol_category = "Greek".to_string();
            }
            DialogKind::MathMatrix => {
                self.matrix_env = "pmatrix".to_string();
                self.matrix_rows = 2;
                self.matrix_cols = 2;
            }
            DialogKind::MathDelimiter => {
                self.delimiter_left = "(".to_string();
                self.delimiter_right = ")".to_string();
                self.delimiter_content = "x".to_string();
            }
            DialogKind::MathMacro => {
                self.macro_name = "mycommand".to_string();
                self.macro_args = 1;
                self.macro_body.clear();
                self.macro_optional = false;
                self.macro_default.clear();
                self.macro_greedy = false;
            }
            DialogKind::Spellchecker => self.spell_output.clear(),
            DialogKind::Thesaurus => {
                self.thesaurus_word.clear();
                self.thesaurus_output.clear();
            }
            DialogKind::CheckTex => self.spell_output.clear(),
            DialogKind::TexInfo => {
                self.tex_info_text = self.backend.tex_info();
            }
            DialogKind::Compare => self.compare_output.clear(),
            DialogKind::Preferences => {
                self.prefs_tab = 0;
                self.reconfigure_output.clear();
            }
            DialogKind::Manual(_) => {}
            DialogKind::Ipa => {
                self.ipa_kind = "ipa".to_string();
                self.ipa_content.clear();
            }
            DialogKind::CommandBuffer => {
                self.command_output.clear();
            }
            DialogKind::Templates => {}
            DialogKind::Examples => {}
            DialogKind::Quotes => {
                self.quote_kind = "eld".to_string();
            }
            DialogKind::CodeBlock => {
                self.code_text.clear();
                self.code_layout = "Verbatim".to_string();
                self.code_use_listing = false;
                self.code_language = "Python".to_string();
            }
            DialogKind::TableSettings => {
                self.table_settings_tab = 0;
                if let Some(table) = self.selected_table().cloned() {
                    let features = table.features.clone();
                    self.table_settings_valign = tag_attr_public(&features, "tabularvalignment")
                        .unwrap_or_else(|| "middle".to_string());
                    self.table_settings_rotate =
                        tag_attr_public(&features, "rotate").unwrap_or_else(|| "0".to_string());
                    self.table_settings_booktabs = table.is_booktabs();
                    self.table_settings_longtable = table.is_longtable();
                    let col = self.selected_cell.map(|c| c.1).unwrap_or(0);
                    let col_tag = table.columns.get(col).cloned().unwrap_or_default();
                    self.table_settings_col_width = tag_attr_public(&col_tag, "width")
                        .filter(|w| w != "0pt")
                        .unwrap_or_else(|| "2cm".to_string());
                    self.table_settings_varwidth = table.column_is_varwidth(col);
                    let cell = self.selected_cell.unwrap_or((0, 0, 0));
                    let cell_tag = table
                        .rows
                        .get(cell.0)
                        .and_then(|r| r.get(cell.1))
                        .map(|c| c.open_tag.clone())
                        .unwrap_or_default();
                    self.table_settings_cell_valign = tag_attr_public(&cell_tag, "valignment")
                        .unwrap_or_else(|| "top".to_string());
                    self.table_settings_cell_align = tag_attr_public(&cell_tag, "alignment")
                        .unwrap_or_else(|| "center".to_string());
                    self.table_settings_cell_rotate =
                        tag_attr_public(&cell_tag, "rotate").unwrap_or_else(|| "0".to_string());
                    self.table_settings_header_row = table.row_has_attr(0, "endhead");
                    self.table_settings_first_header = table.row_has_attr(0, "endfirsthead");
                    let last = table.rows.len().saturating_sub(1);
                    self.table_settings_footer_row = table.row_has_attr(last, "endfoot");
                    self.table_settings_last_footer = table.row_has_attr(last, "endlastfoot");
                }
            }
            DialogKind::DocumentSettings => {
                self.settings_class = self.doc.header.textclass();
                self.settings_language = self.doc.header.language();
                self.settings_paper = self.doc.header.paper_size();
                self.settings_font = self.doc.header.font_size();
                self.settings_preamble = self.doc.header.preamble().unwrap_or_default();
                self.settings_tab = 0;
                self.settings_orientation = self
                    .doc
                    .header
                    .get("paperorientation")
                    .unwrap_or_else(|| "portrait".to_string());
                self.settings_spacing = self
                    .doc
                    .header
                    .get("spacing")
                    .unwrap_or_else(|| "single".to_string());
                self.settings_use_geometry = self.doc.header.use_geometry();
                self.settings_margin_left = self
                    .doc
                    .header
                    .get("leftmargin")
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "2.5cm".to_string());
                self.settings_margin_top = self
                    .doc
                    .header
                    .get("topmargin")
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "2cm".to_string());
                self.settings_margin_right = self
                    .doc
                    .header
                    .get("rightmargin")
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "3cm".to_string());
                self.settings_margin_bottom = self
                    .doc
                    .header
                    .get("bottommargin")
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "2.5cm".to_string());
                self.settings_font_default = self
                    .doc
                    .header
                    .get("font_default_family")
                    .unwrap_or_else(|| "default".to_string());
                let font_value = |key: &str, fallback: &str| -> String {
                    self.doc
                        .header
                        .get(key)
                        .map(|v| v.trim().trim_matches('"').to_string())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| fallback.to_string())
                };
                self.settings_roman = font_value("font_roman", "default");
                self.settings_sans = font_value("font_sans", "default");
                self.settings_typewriter = font_value("font_typewriter", "default");
                self.settings_math = font_value("font_math", "auto");
                self.settings_non_tex_fonts = self
                    .doc
                    .header
                    .get("use_non_tex_fonts")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_font_sc = self
                    .doc
                    .header
                    .get("font_sc")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_font_osf = self
                    .doc
                    .header
                    .get("font_roman_osf")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_microtype = self
                    .doc
                    .header
                    .get("use_microtype")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_dash_ligatures = !self
                    .doc
                    .header
                    .get("use_dash_ligatures")
                    .is_some_and(|v| v.trim() == "false");
                self.settings_paragraph_sep = self
                    .doc
                    .header
                    .get("paragraph_separation")
                    .unwrap_or_else(|| "indent".to_string());
                self.settings_paragraph_indent = self
                    .doc
                    .header
                    .get("paragraph_indentation")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_defskip = self
                    .doc
                    .header
                    .get("defskip")
                    .unwrap_or_else(|| "medskip".to_string());
                self.settings_tablestyle = self
                    .doc
                    .header
                    .get("tablestyle")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_paper_width = self.doc.header.get("paperwidth").unwrap_or_default();
                self.settings_paper_height = self.doc.header.get("paperheight").unwrap_or_default();
                self.settings_sides = self
                    .doc
                    .header
                    .get("papersides")
                    .unwrap_or_else(|| "1".to_string());
                self.settings_pagestyle = self
                    .doc
                    .header
                    .get("paperpagestyle")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_suppress_date = self
                    .doc
                    .header
                    .get("suppress_date")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_justification = !self
                    .doc
                    .header
                    .get("justification")
                    .is_some_and(|v| v.trim() == "false");
                self.settings_headheight = self.doc.header.get("headheight").unwrap_or_default();
                self.settings_headsep = self.doc.header.get("headsep").unwrap_or_default();
                self.settings_footskip = self.doc.header.get("footskip").unwrap_or_default();
                self.settings_columnsep = self.doc.header.get("columnsep").unwrap_or_default();
                self.settings_quotes_style = self
                    .doc
                    .header
                    .get("quotes_style")
                    .unwrap_or_else(|| "english".to_string());
                self.settings_secnumdepth = self
                    .doc
                    .header
                    .get("secnumdepth")
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(3);
                self.settings_tocdepth = self
                    .doc
                    .header
                    .get("tocdepth")
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(3);
                self.settings_cite_engine = self
                    .doc
                    .header
                    .get("cite_engine")
                    .unwrap_or_else(|| "basic".to_string());
                self.settings_cite_engine_type = self
                    .doc
                    .header
                    .get("cite_engine_type")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_biblio_style = self
                    .doc
                    .header
                    .get("biblio_style")
                    .unwrap_or_else(|| "plain".to_string());
                self.settings_biblio_opts =
                    self.doc.header.get("biblio_options").unwrap_or_default();
                self.settings_use_bibtopic = self
                    .doc
                    .header
                    .get("use_bibtopic")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_math_indent = self
                    .doc
                    .header
                    .get("is_math_indent")
                    .is_some_and(|v| v.trim() != "0" && v.trim() != "false");
                self.settings_math_indent_value = self
                    .doc
                    .header
                    .get("math_indentation")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_math_numbering_side = self
                    .doc
                    .header
                    .get("math_numbering_side")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_default_output_format = self
                    .doc
                    .header
                    .get("default_output_format")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_output_sync = self
                    .doc
                    .header
                    .get("output_sync")
                    .is_some_and(|v| v.trim() != "0" && v.trim() != "false");
                self.settings_modules = self
                    .doc
                    .header
                    .section_lines("\\begin_modules", "\\end_modules")
                    .join("\n");
                self.settings_local_layout = self
                    .doc
                    .header
                    .section_lines("\\begin_local_layout", "\\end_local_layout")
                    .join("\n");
                self.settings_includeonly = self
                    .doc
                    .header
                    .section_lines("\\begin_includeonly", "\\end_includeonly")
                    .join("\n");
                let as_bool = |key: &str| {
                    self.doc
                        .header
                        .get(key)
                        .is_some_and(|v| !matches!(v.trim(), "0" | "false"))
                };
                self.settings_tracking_changes = as_bool("tracking_changes");
                self.settings_output_changes = as_bool("output_changes");
                self.settings_use_indices = as_bool("use_indices");
                self.settings_hyperref = as_bool("use_hyperref");
                self.settings_refstyle = as_bool("use_refstyle");
                self.settings_formatted_ref = as_bool("use_formatted_ref");
                self.settings_float_placement =
                    self.doc.header.get("float_placement").unwrap_or_default();
                self.settings_float_alignment =
                    self.doc.header.get("float_alignment").unwrap_or_default();
                self.settings_listings_params = self
                    .doc
                    .header
                    .get("listings_params")
                    .unwrap_or_default()
                    .trim_matches('"')
                    .to_string();
                self.settings_use_minted = as_bool("use_minted");
                self.settings_bullets = self
                    .doc
                    .header
                    .lines
                    .iter()
                    .filter(|l| {
                        let t = l.trim();
                        t.starts_with("\\bullet ") || t.starts_with("\\bulletLaTeX ")
                    })
                    .map(|l| l.trim().to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                self.settings_branches = self.doc.header.branches();
                self.settings_new_branch.clear();
                self.settings_color_font = self.doc.header.get("fontcolor").unwrap_or_default();
                self.settings_color_note = self.doc.header.get("notefontcolor").unwrap_or_default();
                self.settings_color_background =
                    self.doc.header.get("backgroundcolor").unwrap_or_default();
                self.settings_color_box = self.doc.header.get("boxbgcolor").unwrap_or_default();
                self.settings_encoding = self
                    .doc
                    .header
                    .get("inputencoding")
                    .unwrap_or_else(|| "utf8".to_string());
                self.settings_fontencoding = self
                    .doc
                    .header
                    .get("fontencoding")
                    .unwrap_or_else(|| "auto".to_string());
                self.settings_font_options = self
                    .doc
                    .header
                    .get("font_options")
                    .unwrap_or_default()
                    .trim_matches('"')
                    .to_string();
                self.settings_font_scale_sf = self
                    .doc
                    .header
                    .get("font_sf_scale")
                    .and_then(|v| v.split_whitespace().next().map(str::to_string))
                    .unwrap_or_else(|| "100".to_string());
                self.settings_font_scale_tt = self
                    .doc
                    .header
                    .get("font_tt_scale")
                    .and_then(|v| v.split_whitespace().next().map(str::to_string))
                    .unwrap_or_else(|| "100".to_string());
                self.settings_language_package = self
                    .doc
                    .header
                    .get("language_package")
                    .unwrap_or_else(|| "default".to_string());
                self.settings_shell_escape = self
                    .doc
                    .header
                    .get("shell_escape")
                    .is_some_and(|v| !matches!(v.trim(), "0" | "false"));
                self.settings_html_math_output = self
                    .doc
                    .header
                    .get("html_math_output")
                    .unwrap_or_else(|| "0".to_string());
                self.settings_html_css_as_file = self
                    .doc
                    .header
                    .get("html_css_as_file")
                    .is_some_and(|v| !matches!(v.trim(), "0" | "false"));
                self.settings_html_be_strict = self
                    .doc
                    .header
                    .get("html_be_strict")
                    .is_some_and(|v| v.trim() == "true");
                self.settings_docbook_table_output = self
                    .doc
                    .header
                    .get("docbook_table_output")
                    .unwrap_or_else(|| "0".to_string());
                const MATH_PACKAGES: [&str; 10] = [
                    "amsmath",
                    "amssymb",
                    "cancel",
                    "esint",
                    "mathdots",
                    "mathtools",
                    "mhchem",
                    "stackrel",
                    "stmaryrd",
                    "undertilde",
                ];
                self.settings_math_packages = MATH_PACKAGES
                    .iter()
                    .map(|pkg| {
                        let mode = self
                            .doc
                            .header
                            .get(&format!("use_package {pkg}"))
                            .and_then(|v| {
                                v.split_whitespace()
                                    .next()
                                    .and_then(|n| n.parse::<u8>().ok())
                            })
                            .unwrap_or_else(|| {
                                self.doc
                                    .header
                                    .lines
                                    .iter()
                                    .find_map(|line| {
                                        let rest = line.trim().strip_prefix("\\use_package ")?;
                                        let mut parts = rest.split_whitespace();
                                        let name = parts.next()?;
                                        if name == *pkg {
                                            parts.next().and_then(|n| n.parse::<u8>().ok())
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(1)
                            });
                        ((*pkg).to_string(), mode)
                    })
                    .collect();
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
                let inner = apply_math_label(&inner, self.math_label.trim());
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
                let source = apply_math_label(&source, self.math_label.trim());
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
                let mut table = Table::new(self.table_rows.max(1), self.table_cols.max(1));
                for c in 0..table.cols() {
                    table.set_column_alignment(c, &self.table_align);
                }
                table.sync_tags();
                self.append_inline(Inline::Tabular { table });
                self.status = "Table inserted".to_string();
            }
            DialogKind::TableSettings => {
                let Some(cell) = self.selected_cell else {
                    self.status = "Select a table cell first".to_string();
                    return;
                };
                self.push_undo();
                let valign = self.table_settings_valign.clone();
                let rotate = self
                    .table_settings_rotate
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(0);
                let booktabs = self.table_settings_booktabs;
                let longtable = self.table_settings_longtable;
                let col_width = self.table_settings_col_width.clone();
                let varwidth = self.table_settings_varwidth;
                let cell_valign = self.table_settings_cell_valign.clone();
                let cell_align = self.table_settings_cell_align.clone();
                let cell_rotate = self
                    .table_settings_cell_rotate
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(0);
                let header = self.table_settings_header_row;
                let first_header = self.table_settings_first_header;
                let footer = self.table_settings_footer_row;
                let last_footer = self.table_settings_last_footer;
                if let Some(table) = self.selected_table_mut() {
                    table.set_table_valignment(&valign);
                    table.set_table_rotation(rotate);
                    table.set_booktabs(booktabs);
                    table.set_longtable(longtable);
                    table.set_column_width(cell.1, col_width.trim());
                    table.set_column_varwidth(cell.1, varwidth);
                    table.set_column_alignment(cell.1, &cell_align);
                    table.set_cell_valignment(cell.0, cell.1, &cell_valign);
                    table.set_cell_rotation(cell.0, cell.1, cell_rotate);
                    let last = table.rows.len().saturating_sub(1);
                    table.set_row_attr(0, "endhead", header);
                    table.set_row_attr(0, "endfirsthead", first_header);
                    table.set_row_attr(last, "endfoot", footer);
                    table.set_row_attr(last, "endlastfoot", last_footer);
                }
                if let Some(path) = self.selected.clone()
                    && let Some(top) = self.block(&path).cloned()
                {
                    let t = crate::editor::ui_text(&top);
                    self.edit_buf.insert(path, t);
                }
                self.dirty = true;
                self.status = "Table settings updated".to_string();
            }
            DialogKind::Graphics => {
                let Some(g) = self.graphics_from_fields() else {
                    return;
                };
                let name = g.filename().unwrap_or_default();
                if name.trim().is_empty() {
                    return;
                }
                if let Some(target) = self.graphics_target.take() {
                    self.push_undo();
                    let sync_source = g.clone();
                    if let Some(b) = self.formula_block_mut(&target.path, target.cell)
                        && let Some(slot) = b.runs.get_mut(target.index)
                    {
                        *slot = Inline::Graphics(g.clone());
                    }
                    if let Some(group) = g.group_id() {
                        let shared = sync_source.clone();
                        fn walk(blocks: &mut [Block], group: &str, shared: &GraphicsInset) {
                            for b in blocks {
                                for run in &mut b.runs {
                                    match run {
                                        Inline::Graphics(other) => {
                                            if other.group_id().as_deref() == Some(group)
                                                && other.filename() != shared.filename()
                                            {
                                                let filename = other.filename().unwrap_or_default();
                                                let mut updated = shared.clone();
                                                updated.set_filename(&filename);
                                                *other = updated;
                                            }
                                        }
                                        Inline::Nested(n) => walk(&mut n.blocks, group, shared),
                                        Inline::Tabular { table } => {
                                            for row in &mut table.rows {
                                                for cell in row {
                                                    walk(&mut cell.blocks, group, shared);
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                walk(&mut b.deeper, group, shared);
                            }
                        }
                        walk(&mut self.doc.blocks, &group, &shared);
                    }
                    if let Some(top) = self.block(&target.path).cloned() {
                        let text = crate::editor::ui_text(&top);
                        self.edit_buf.insert(target.path.clone(), text);
                    }
                    self.dirty = true;
                    self.status = format!("Graphics {name} updated");
                } else if let Some(cell) = self.selected_cell {
                    let path = self.selected.clone().unwrap_or_else(|| vec![0]);
                    let is_table = self.block(&path).is_some_and(|b| {
                        b.runs.iter().any(|r| matches!(r, Inline::Tabular { .. }))
                    });
                    if is_table {
                        self.push_undo();
                        if let Some(b) = self.formula_block_mut(&path, Some(cell)) {
                            b.runs.push(Inline::Graphics(g));
                        }
                        if let Some(top) = self.block(&path).cloned() {
                            let text = crate::editor::ui_text(&top);
                            self.edit_buf.insert(path, text);
                        }
                        self.dirty = true;
                        self.status = format!("Graphics {name} inserted in table");
                    } else {
                        self.append_inline(Inline::Graphics(g));
                        self.status = format!("Graphics {name} inserted");
                    }
                } else {
                    // A table block must stay a single Tabular inset; insert the graphic in a
                    // fresh paragraph right after it, as LyX does for a block-level inset.
                    let is_table_only = self
                        .selected
                        .as_deref()
                        .and_then(|p| self.block(p))
                        .is_some_and(|b| {
                            b.runs.iter().all(|r| match r {
                                Inline::Tabular { .. } => true,
                                Inline::Text { text, .. } => text.trim().is_empty(),
                                _ => false,
                            }) && b.runs.iter().any(|r| matches!(r, Inline::Tabular { .. }))
                        });
                    if is_table_only {
                        let pos = self.selected.clone().unwrap_or_else(|| vec![0]);
                        self.push_undo();
                        let mut block = Block::new("Standard");
                        block.runs.push(Inline::Graphics(g));
                        insert_after_public(&mut self.doc.blocks, &pos, block);
                        self.selected = Some(next_after_public(&pos, &self.doc.blocks));
                        self.dirty = true;
                        self.rebuild_cache();
                    } else {
                        self.append_inline(Inline::Graphics(g));
                    }
                    self.status = format!("Graphics {name} inserted");
                }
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
                if let Some((path, index)) = self.label_target.clone() {
                    if let Some(b) = self.block_mut(&path) {
                        if let Some(Inline::Command(cmd)) = b.runs.get_mut(index) {
                            if let Some((_, v)) = cmd.props.iter_mut().find(|(k, _)| k == "name") {
                                *v = quote_prop(&name);
                            }
                            let t = crate::editor::ui_text(b);
                            self.edit_buf.insert(path, t);
                            self.dirty = true;
                            self.status = format!("Label updated to {name}");
                            return;
                        }
                    }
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
                let format = match self.ref_format.as_str() {
                    "pageref" | "eqref" | "nameref" | "vref" | "vpageref" | "formatted"
                    | "labelonly" | "prettyref" => self.ref_format.clone(),
                    _ => "ref".to_string(),
                };
                let mut props = vec![
                    ("LatexCommand".into(), format.clone()),
                    ("reference".into(), quote_prop(&name)),
                    (
                        "nolink".into(),
                        if self.ref_nolink {
                            "\"true\"".to_string()
                        } else {
                            "\"false\"".to_string()
                        },
                    ),
                ];
                if self.ref_plural {
                    props.push(("plural".into(), "\"true\"".into()));
                }
                if self.ref_caps {
                    props.push(("caps".into(), "\"true\"".into()));
                }
                if self.ref_noprefix {
                    props.push(("noprefix".into(), "\"true\"".into()));
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "ref".into(),
                    props,
                }));
                self.status = format!("Reference ({format}) to {name} inserted");
            }
            DialogKind::Citation => {
                let key = self.cite_key.trim().to_string();
                if key.is_empty() {
                    return;
                }
                let mut command = match self.citation_command.as_str() {
                    "citep" | "citet" | "citealt" | "citealp" | "citeauthor" | "citeyear"
                    | "citeyearpar" | "autocite" | "textcite" | "parencite" => {
                        self.citation_command.clone()
                    }
                    _ => "cite".to_string(),
                };
                if self.citation_force_upper {
                    let mut chars = command.chars();
                    if let Some(first) = chars.next() {
                        command = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
                    }
                }
                if self.citation_all_authors {
                    command.push('*');
                }
                let mut props = vec![
                    ("LatexCommand".into(), command.clone()),
                    ("key".into(), quote_prop(&key)),
                    (
                        "literal".into(),
                        if self.citation_literal {
                            "\"true\"".to_string()
                        } else {
                            "\"false\"".to_string()
                        },
                    ),
                ];
                let before = self.citation_before.trim();
                if !before.is_empty() {
                    props.push(("before".into(), quote_prop(before)));
                }
                let after = self.citation_after.trim();
                if !after.is_empty() {
                    props.push(("after".into(), quote_prop(after)));
                }
                if !self.citation_pretextlist.trim().is_empty() {
                    props.push((
                        "pretextlist".into(),
                        quote_prop(self.citation_pretextlist.trim()),
                    ));
                }
                if !self.citation_posttextlist.trim().is_empty() {
                    props.push((
                        "posttextlist".into(),
                        quote_prop(self.citation_posttextlist.trim()),
                    ));
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "citation".into(),
                    props,
                }));
                self.status = format!("Citation ({command}) {key} inserted");
            }
            DialogKind::Include => {
                let name = self.include_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                let latex_cmd = match self.include_kind.as_str() {
                    "input" => "input",
                    "verbatiminput" => {
                        if self.include_mark_spaces {
                            "verbatiminput*"
                        } else {
                            "verbatiminput"
                        }
                    }
                    "verbatiminput*" => "verbatiminput*",
                    "lstinputlisting" => "lstinputlisting",
                    _ => "include",
                };
                let mut props = vec![
                    ("LatexCommand".into(), latex_cmd.into()),
                    ("filename".into(), quote_prop(&name)),
                    ("literal".into(), "\"true\"".into()),
                ];
                if latex_cmd == "lstinputlisting" && !self.include_listparams.trim().is_empty() {
                    props.push((
                        "lstparams".into(),
                        quote_prop(self.include_listparams.trim()),
                    ));
                }
                self.append_inline(Inline::Command(CommandInset {
                    kind: "include".into(),
                    props,
                }));
                let label = match latex_cmd {
                    "input" => "Input",
                    "verbatiminput" | "verbatiminput*" => "Verbatim input",
                    "lstinputlisting" => "Program listing",
                    _ => "Include",
                };
                self.status = format!("{label} {name} inserted");
            }
            DialogKind::Bibtex => {
                let files = self.bib_files.trim().to_string();
                if files.is_empty() {
                    return;
                }
                let print = match self.bib_print.as_str() {
                    "btPrintAll" | "btPrintNotCited" | "bibbysection" => self.bib_print.as_str(),
                    _ => "btPrintCited",
                };
                self.append_inline(Inline::Command(CommandInset {
                    kind: "bibtex".into(),
                    props: vec![
                        ("LatexCommand".into(), "bibtex".into()),
                        ("btprint".into(), quote_prop(print)),
                        ("bibfiles".into(), quote_prop(&files)),
                        (
                            "options".into(),
                            quote_prop(if self.bib_style.trim().is_empty() {
                                "plain"
                            } else {
                                self.bib_style.trim()
                            }),
                        ),
                        ("encoding".into(), "\"default\"".into()),
                        ("biblatexopts".into(), quote_prop(self.bib_options.trim())),
                    ],
                }));
                self.status = format!("Bibliography {files} inserted");
            }
            DialogKind::Index => {
                let term = self.index_term.trim().to_string();
                if term.is_empty() {
                    return;
                }
                let mut b = Block::new("Plain Layout");
                b.set_plain_text(&term);
                let add_macro = |b: &mut Block, variant: &str, value: &str| {
                    if value.trim().is_empty() {
                        return;
                    }
                    let mut inner = Block::new("Plain Layout");
                    inner.set_plain_text(value.trim());
                    b.runs.push(Inline::Nested(NestedInset {
                        kind: format!("IndexMacro {variant}"),
                        opts: vec!["status open".into()],
                        blocks: vec![inner],
                        raw_body: Vec::new(),
                    }));
                };
                add_macro(&mut b, "sortkey", &self.index_sortkey);
                for sub in self.index_subentry.split(';') {
                    add_macro(&mut b, "subentry", sub);
                }
                add_macro(&mut b, "see", &self.index_see);
                for other in self.index_seealso.split(';') {
                    add_macro(&mut b, "seealso", other);
                }
                let index_name = if self.index_name.trim().is_empty() {
                    "idx".to_string()
                } else {
                    self.index_name.trim().to_string()
                };
                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Index {index_name}"),
                    opts: vec![
                        format!("range {}", self.index_range),
                        format!("pageformat {}", self.index_pageformat),
                        "status collapsed".into(),
                    ],
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = format!("Index entry {term} inserted");
            }
            DialogKind::Nomenclature => {
                let symbol = self.nomencl_symbol.trim().to_string();
                let desc = self.nomencl_description.trim().to_string();
                if symbol.is_empty() && desc.is_empty() {
                    return;
                }
                let mut props = vec![
                    ("LatexCommand".into(), "nomenclature".into()),
                    ("symbol".into(), quote_prop(&symbol)),
                    ("description".into(), quote_prop(&desc)),
                ];
                let prefix = self.nomencl_prefix.trim();
                if !prefix.is_empty() {
                    props.push(("prefix".into(), quote_prop(prefix)));
                }
                props.push((
                    "literal".into(),
                    if self.nomencl_literal {
                        "\"true\""
                    } else {
                        "\"false\""
                    }
                    .to_string(),
                ));
                self.append_inline(Inline::Command(CommandInset {
                    kind: "nomenclature".into(),
                    props,
                }));
                self.status = "Nomenclature entry inserted".to_string();
            }
            DialogKind::IndexPrint { nomenclature } => {
                if nomenclature {
                    let mut props = vec![
                        ("LatexCommand".into(), "printnomenclature".into()),
                        (
                            "set_width".into(),
                            quote_prop(self.nomencl_print_width_mode.trim()),
                        ),
                    ];
                    if self.nomencl_print_width_mode == "custom" {
                        props.push(("width".into(), quote_prop(self.nomencl_print_width.trim())));
                    }
                    self.append_inline(Inline::Command(CommandInset {
                        kind: "nomencl_print".into(),
                        props,
                    }));
                    self.status = "List of nomenclatures inserted".to_string();
                } else {
                    let name = if self.index_print_name.trim().is_empty() {
                        "idx".to_string()
                    } else {
                        self.index_print_name.trim().to_string()
                    };
                    let mut props = vec![
                        ("LatexCommand".into(), "printindex".into()),
                        ("type".into(), quote_prop(&name)),
                    ];
                    if name != "idx" {
                        props.push(("name".into(), quote_prop(&name)));
                    }
                    self.append_inline(Inline::Command(CommandInset {
                        kind: "index_print".into(),
                        props,
                    }));
                    self.status = "List of index entries inserted".to_string();
                }
            }
            DialogKind::Space => {
                let kind = self.space_kind.clone();
                let length = if kind == "\\hspace*{\\fill}" {
                    None
                } else if kind.contains("hspace") {
                    let l = self.space_length.trim();
                    Some(if l.is_empty() {
                        "1em".to_string()
                    } else {
                        l.to_string()
                    })
                } else {
                    None
                };
                self.append_inline(Inline::Space {
                    kind,
                    length,
                    fmt: CharFmt::default(),
                });
                self.status = "Space inserted".to_string();
            }
            DialogKind::Box => {
                let content = self.box_content.clone();
                let mut variant = match self.box_kind.as_str() {
                    "Boxed" | "Framed" | "ovalbox" | "Ovalbox" | "Shadowbox" | "Shaded"
                    | "Doublebox" => self.box_kind.clone(),
                    _ => "Frameless".to_string(),
                };
                if self.box_allow_page_breaks && variant == "Boxed" {
                    variant = "Framed".to_string();
                }
                let mut b = Block::new("Plain Layout");
                if !content.is_empty() {
                    b.set_plain_text(&content);
                }
                let inner = match self.box_inner.as_str() {
                    "parbox" => "parbox",
                    "minipage" => "minipage",
                    _ => "none",
                };
                let width = self.box_width.trim();
                let width = if width.is_empty() { "100col%" } else { width };
                let height = self.box_height.trim();
                let height = if height.is_empty() { "1in" } else { height };
                let align = match self.box_align.as_str() {
                    "l" | "left" => "l",
                    "r" | "right" => "r",
                    _ => "c",
                };
                let valign = match self.box_valign.as_str() {
                    "t" | "top" => "t",
                    "b" | "bottom" => "b",
                    "s" | "stretch" => "s",
                    _ => "c",
                };
                let opts = vec![
                    format!("position \"{valign}\""),
                    format!("hor_pos \"{align}\""),
                    format!("has_inner_box {}", if inner == "none" { 0 } else { 1 }),
                    format!("inner_pos \"{valign}\""),
                    format!("use_parbox {}", if inner == "parbox" { 1 } else { 0 }),
                    format!("use_makebox {}", if inner == "minipage" { 0 } else { 1 }),
                    format!("width \"{width}\""),
                    "special \"none\"".to_string(),
                    format!("height \"{height}\""),
                    "height_special \"totalheight\"".to_string(),
                    format!("thickness \"{}\"", self.box_thickness.trim()),
                    format!("separation \"{}\"", self.box_separation.trim()),
                    format!("shadowsize \"{}\"", self.box_shadowsize.trim()),
                    format!("framecolor \"{}\"", self.box_framecolor.trim()),
                    format!("backgroundcolor \"{}\"", self.box_backgroundcolor.trim()),
                    "status collapsed".to_string(),
                ];

                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Box {variant}"),
                    opts,
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = "Box inserted".to_string();
            }
            DialogKind::Float => {
                let env = if self.float_kind == "table" {
                    "table"
                } else {
                    "figure"
                };
                let mut blocks = Vec::new();
                if !self.float_content.trim().is_empty() {
                    let mut b = Block::new("Plain Layout");
                    b.set_plain_text(self.float_content.trim());
                    blocks.push(b);
                }
                if !self.float_caption.trim().is_empty() {
                    let mut cap_content = Block::new("Plain Layout");
                    cap_content.set_plain_text(self.float_caption.trim());
                    let caption = NestedInset {
                        kind: "Caption Standard".into(),
                        opts: Vec::new(),
                        blocks: vec![cap_content],
                        raw_body: Vec::new(),
                    };
                    let mut cap_block = Block::new("Plain Layout");
                    cap_block.runs.push(Inline::Nested(caption));
                    blocks.push(cap_block);
                }
                if blocks.is_empty() {
                    blocks.push(Block::new("Plain Layout"));
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Float {env}"),
                    opts: vec![
                        format!("placement {}", self.float_placement_mode),
                        format!("alignment {}", self.float_alignment_mode),
                        format!("wide {}", if self.float_wide { "true" } else { "false" }),
                        format!(
                            "sideways {}",
                            if self.float_sideways { "true" } else { "false" }
                        ),
                        "status open".into(),
                    ],
                    blocks,
                    raw_body: Vec::new(),
                }));
                self.status = format!("Float {env} inserted");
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
            DialogKind::VSpace => {
                let variant = if self.vspace_kind == "custom" {
                    let l = self.vspace_length.trim();
                    if l.is_empty() {
                        "1em".to_string()
                    } else {
                        l.to_string()
                    }
                } else {
                    self.vspace_kind.clone()
                };
                let mut kind = format!("VSpace {variant}");
                if self.vspace_keep {
                    kind.push_str(" keep");
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind,
                    opts: Vec::new(),
                    blocks: Vec::new(),
                    raw_body: Vec::new(),
                }));
                self.status = "Vertical space inserted".to_string();
            }
            DialogKind::Phantom => {
                let content = self.phantom_content.clone();
                let mut b = Block::new("Plain Layout");
                if !content.is_empty() {
                    b.set_plain_text(&content);
                }
                let variant = match self.phantom_kind.as_str() {
                    "HPhantom" | "VPhantom" => self.phantom_kind.clone(),
                    _ => "Phantom".to_string(),
                };
                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Phantom {variant}"),
                    opts: vec!["status open".into()],
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = format!("{variant} inserted");
            }
            DialogKind::Line => {
                let width = self.line_width.trim();
                let height = self.line_height.trim();
                let offset = self.line_offset.trim();
                let width = if width.is_empty() { "100line%" } else { width };
                let height = if height.is_empty() { "1pt" } else { height };
                let offset = if offset.is_empty() { "0pt" } else { offset };
                self.append_inline(Inline::Command(CommandInset {
                    kind: "line".into(),
                    props: vec![
                        ("LatexCommand".into(), "rule".into()),
                        ("offset".into(), quote_prop(offset)),
                        ("width".into(), quote_prop(width)),
                        ("height".into(), quote_prop(height)),
                    ],
                }));
                self.status = "Horizontal line inserted".to_string();
            }
            DialogKind::TextProperties => {
                let fmt = self.text_properties_from_fields();
                self.apply_char_fmt(&fmt);
            }
            DialogKind::Paragraph => {
                let Some(path) = self.selected.clone() else {
                    return;
                };
                self.push_undo();
                let align = match self.para_align.as_str() {
                    "left" => crate::Align::Left,
                    "center" => crate::Align::Center,
                    "right" => crate::Align::Right,
                    _ => crate::Align::Default,
                };
                let spacing = if self.para_line_spacing == "custom" {
                    let v = self.para_spacing_value.trim();
                    if v.is_empty() {
                        None
                    } else {
                        Some(v.to_string())
                    }
                } else {
                    match self.para_line_spacing.as_str() {
                        "single" | "onehalf" | "double" | "other" => {
                            Some(self.para_line_spacing.clone())
                        }
                        _ => None,
                    }
                };
                let label_width = self.para_label_width.trim().to_string();
                let noindent = self.para_noindent;
                if let Some(b) = self.block_mut(&path) {
                    b.align = align;
                    b.props.retain(|p| {
                        let t = p.trim_start();
                        !(t.starts_with("\\align")
                            || t.starts_with("\\paragraph_spacing")
                            || t.starts_with("\\labelwidthstring")
                            || t.trim() == "\\noindent")
                    });
                    if let Some(v) = align.as_lyx() {
                        b.props.push(format!("\\align {v}"));
                    }
                    if let Some(sp) = spacing {
                        b.props.push(format!("\\paragraph_spacing {sp}"));
                    }
                    if label_width.is_empty() {
                        b.labelwidth = None;
                    } else {
                        b.labelwidth = Some(label_width.clone());
                        b.props.push(format!(
                            "\\labelwidthstring \"{}\"",
                            label_width.replace('"', "\\\"")
                        ));
                    }
                    if noindent {
                        b.props.push("\\noindent".to_string());
                    }
                }
                if let Some(top) = self.block(&path).cloned() {
                    let text = crate::editor::ui_text(&top);
                    self.edit_buf.insert(path, text);
                }
                self.dirty = true;
                self.status = "Paragraph settings updated".to_string();
            }
            DialogKind::Info => {
                let ty = self.info_type.clone();
                let arg = if ty == "date" || ty == "time" || ty == "moddate" || ty == "modtime" {
                    if self.info_format.trim().is_empty() {
                        self.info_arg.clone()
                    } else {
                        self.info_format.clone()
                    }
                } else {
                    self.info_arg.clone()
                };
                let arg_quoted = format!("\"{}\"", arg.replace('"', "\\\""));
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "Info".into(),
                    opts: Vec::new(),
                    blocks: Vec::new(),
                    raw_body: vec![format!("type  \"{ty}\""), format!("arg   {arg_quoted}")],
                }));
                self.status = format!("Information field {ty} inserted");
            }
            DialogKind::Counter => {
                let action = match self.counter_action.as_str() {
                    "addto" => "addto",
                    "reset" => "reset",
                    "save" => "save",
                    "restore" => "restore",
                    _ => "set",
                };
                let counter = self.counter_name.trim().to_string();
                if counter.is_empty() {
                    return;
                }
                let mut props = vec![
                    ("LatexCommand".into(), action.into()),
                    ("counter".into(), quote_prop(&counter)),
                ];
                if matches!(action, "set" | "addto") {
                    props.push(("value".into(), quote_prop(self.counter_value.trim())));
                }
                props.push((
                    "lyxonly".into(),
                    if self.counter_lyxonly {
                        "\"true\"".to_string()
                    } else {
                        "\"false\"".to_string()
                    },
                ));
                self.append_inline(Inline::Command(CommandInset {
                    kind: "counter".into(),
                    props,
                }));
                self.status = format!("Counter {action} {counter} inserted");
            }
            DialogKind::Branch => {
                let name = self.branch_name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                self.push_undo();
                self.doc.header.ensure_branch(&name, self.branch_selected);
                let mut b = Block::new("Plain Layout");
                if !self.branch_content.is_empty() {
                    b.set_plain_text(&self.branch_content);
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Branch {name}"),
                    opts: vec![
                        format!("inverted {}", if self.branch_inverted { 1 } else { 0 }),
                        "status open".to_string(),
                    ],
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.dirty = true;
                self.status = format!("Branch {name} inserted");
            }
            DialogKind::Wrap => {
                let env = if self.wrap_kind == "table" {
                    "table"
                } else {
                    "figure"
                };
                let mut blocks = Vec::new();
                if !self.wrap_content.trim().is_empty() {
                    let mut b = Block::new("Plain Layout");
                    b.set_plain_text(self.wrap_content.trim());
                    blocks.push(b);
                }
                if !self.wrap_caption.trim().is_empty() {
                    let mut cap_content = Block::new("Plain Layout");
                    cap_content.set_plain_text(self.wrap_caption.trim());
                    let caption = NestedInset {
                        kind: "Caption Standard".into(),
                        opts: Vec::new(),
                        blocks: vec![cap_content],
                        raw_body: Vec::new(),
                    };
                    let mut cap_block = Block::new("Plain Layout");
                    cap_block.runs.push(Inline::Nested(caption));
                    blocks.push(cap_block);
                }
                if blocks.is_empty() {
                    blocks.push(Block::new("Plain Layout"));
                }
                let width = self.wrap_width.trim();
                let width = if width.is_empty() { "40col%" } else { width };
                let overhang = self.wrap_overhang.trim();
                let overhang = if overhang.is_empty() { "0cm" } else { overhang };
                self.append_inline(Inline::Nested(NestedInset {
                    kind: format!("Wrap {env}"),
                    opts: vec![
                        format!("lines {}", self.wrap_lines.max(0)),
                        format!("placement {}", self.wrap_placement),
                        format!("overhang {overhang}"),
                        format!("width \"{width}\""),
                        "status open".to_string(),
                    ],
                    blocks,
                    raw_body: Vec::new(),
                }));
                self.status = format!("Wrapped {env} inserted");
            }
            DialogKind::Script => {
                let content = self.script_content.clone();
                let mut b = Block::new("Plain Layout");
                if !content.is_empty() {
                    b.set_plain_text(&content);
                }
                let kind = if self.script_kind == "subscript" {
                    "script subscript"
                } else {
                    "script superscript"
                };
                self.append_inline(Inline::Nested(NestedInset {
                    kind: kind.into(),
                    opts: Vec::new(),
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = format!("{kind} inserted");
            }
            DialogKind::Preview => {
                let content = self.preview_content.clone();
                let mut b = Block::new("Plain Layout");
                if !content.is_empty() {
                    b.set_plain_text(&content);
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "Preview".into(),
                    opts: Vec::new(),
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = "Preview inset inserted".to_string();
            }
            DialogKind::Listings => {
                if self.listing_code.is_empty() {
                    return;
                }
                let mut params: Vec<String> = Vec::new();
                if !self.listing_language.trim().is_empty() {
                    params.push(format!("language={}", self.listing_language.trim()));
                }
                if !self.listing_caption.trim().is_empty() {
                    params.push(format!("caption={{{}}}", self.listing_caption.trim()));
                }
                if !self.listing_label.trim().is_empty() {
                    params.push(format!("label={{{}}}", self.listing_label.trim()));
                }
                if !self.listing_params.trim().is_empty() {
                    params.push(self.listing_params.trim().trim_matches(',').to_string());
                }
                let blocks: Vec<Block> = self
                    .listing_code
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
                let mut opts = Vec::new();
                if !params.is_empty() {
                    opts.push(format!(
                        "lstparams \"{}\"",
                        params.join(",").replace('"', "\\\"")
                    ));
                }
                opts.push(format!(
                    "inline {}",
                    if self.listing_inline { "true" } else { "false" }
                ));
                opts.push("status open".to_string());
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "listings".into(),
                    opts,
                    blocks,
                    raw_body: Vec::new(),
                }));
                self.status = "Program listing inserted".to_string();
            }
            DialogKind::External => {
                let file = self.external_filename.trim().to_string();
                if file.is_empty() {
                    return;
                }
                let template = self.external_template.clone();
                let mut raw = vec![
                    format!("template {template}"),
                    format!("filename {}", quote_if_needed(&file)),
                ];
                if !self.external_extra.trim().is_empty() {
                    raw.push(format!(
                        "extra LaTeX \"{}\"",
                        self.external_extra.trim().replace('"', "\\\"")
                    ));
                }
                for opt in self.external_options.lines() {
                    let opt = opt.trim();
                    if !opt.is_empty() {
                        raw.push(format!("option \"{}\"", opt.replace('"', "\\\"")));
                    }
                }
                if let Ok(a) = self.external_rotate.trim().parse::<f32>()
                    && a.abs() > 0.001
                {
                    raw.push(format!("rotateAngle {}", trim_number(a)));
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "External".into(),
                    opts: Vec::new(),
                    blocks: Vec::new(),
                    raw_body: raw,
                }));
                self.status = format!("External material {file} inserted");
            }
            DialogKind::MathMatrix => {
                let rows = self.matrix_rows.clamp(1, 20);
                let cols = self.matrix_cols.clamp(1, 20);
                let env = match self.matrix_env.as_str() {
                    "bmatrix" | "Bmatrix" | "vmatrix" | "Vmatrix" | "matrix" | "cases"
                    | "aligned" | "gathered" => self.matrix_env.clone(),
                    _ => "pmatrix".to_string(),
                };
                let mut body = String::new();
                for r in 0..rows {
                    for c in 0..cols {
                        if c > 0 {
                            body.push_str(" & ");
                        }
                        let _ = r;
                    }
                    if r + 1 < rows {
                        body.push_str(" \\\\ ");
                    }
                }
                let source = if env == "aligned" || env == "gathered" {
                    format!("\\begin{{{env}}}\n{body}\n\\end{{{env}}}")
                } else if env == "cases" {
                    format!("\\begin{{cases}}\n{body}\n\\end{{cases}}")
                } else {
                    format!("\\begin{{{env}}}\n{body}\n\\end{{{env}}}")
                };
                let pos = self
                    .selected
                    .clone()
                    .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                self.push_undo();
                let mut b = Block::new("Standard");
                b.runs.push(Inline::Formula {
                    source: format!("{source}"),
                });
                insert_after_public(&mut self.doc.blocks, &pos, b);
                self.selected = Some(next_after_public(&pos, &self.doc.blocks));
                self.dirty = true;
                self.rebuild_cache();
                self.status = format!("{env} matrix inserted");
            }
            DialogKind::MathDelimiter => {
                let left = self.delimiter_left.trim();
                let right = self.delimiter_right.trim();
                let content = self.delimiter_content.trim();
                if content.is_empty() {
                    return;
                }
                let source = format!("$\\left{left} {content} \\right{right}$");
                self.append_inline(Inline::Formula { source });
                self.status = "Delimited formula inserted".to_string();
            }
            DialogKind::MathMacro => {
                let name = self.macro_name.trim().trim_start_matches('\\').to_string();
                if name.is_empty() {
                    return;
                }
                let required = self.macro_args.min(9);
                let optional = self.macro_optional;
                let total = (required + usize::from(optional)).min(9);
                let mut definition = format!("\\newcommand{{\\{name}}}");
                if total > 0 {
                    definition.push_str(&format!("[{total}]"));
                }
                if optional {
                    let default = if self.macro_default.trim().is_empty() {
                        "default".to_string()
                    } else {
                        self.macro_default.trim().to_string()
                    };
                    definition.push_str(&format!("[{default}]"));
                }
                definition.push('{');
                definition.push_str(self.macro_body.trim());
                if self.macro_greedy {
                    // LyX treats the last parameter as greedy; keep the placeholder visible.
                    definition.push_str("% greedy");
                }
                definition.push('}');
                self.push_undo();
                if let Some(preamble_inset) = self.selected_block().cloned() {
                    let _ = preamble_inset;
                }
                self.append_inline(Inline::Nested(NestedInset {
                    kind: "FormulaMacro".into(),
                    opts: Vec::new(),
                    blocks: Vec::new(),
                    raw_body: vec![definition.clone()],
                }));
                self.dirty = true;
                self.status = format!("Macro \\{name} defined with {total} argument(s)");
            }
            DialogKind::EditNested => {
                let Some(target) = self.nested_target.clone() else {
                    return;
                };
                let content = self.nested_content.clone();
                let caption = self.nested_caption.clone();
                let opts_text = self.nested_opts.clone();
                let raw_text = self.nested_raw.clone();
                let has_caption = self.nested_has_caption;
                self.push_undo();
                if let Some(b) = self.formula_block_mut(&target.path, target.cell)
                    && let Some(Inline::Nested(n)) = b.runs.get_mut(target.index)
                {
                    let name = n.name().to_string();
                    if matches!(name.as_str(), "External" | "external") {
                        n.raw_body = raw_text
                            .lines()
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty())
                            .collect();
                    } else {
                        if name == "listings" {
                            n.opts = opts_text
                                .lines()
                                .map(|l| l.trim().to_string())
                                .filter(|l| !l.is_empty())
                                .collect();
                        }
                        let mut new_blocks = Vec::new();
                        if name == "listings" {
                            for line in content.lines() {
                                let mut blk = Block::new("Plain Layout");
                                blk.set_plain_text(line);
                                new_blocks.push(blk);
                            }
                            if new_blocks.is_empty() {
                                new_blocks.push(Block::new("Plain Layout"));
                            }
                        } else {
                            let mut content_block = Block::new("Plain Layout");
                            if !content.is_empty() {
                                content_block.set_plain_text(&content);
                            }
                            if !name.eq_ignore_ascii_case("VSpace") {
                                new_blocks.push(content_block);
                            }
                        }
                        if has_caption || !caption.is_empty() {
                            let mut cap_content = Block::new("Plain Layout");
                            if !caption.is_empty() {
                                cap_content.set_plain_text(&caption);
                            }
                            let caption_inset = NestedInset {
                                kind: "Caption Standard".into(),
                                opts: Vec::new(),
                                blocks: vec![cap_content],
                                raw_body: Vec::new(),
                            };
                            let mut cap_block = Block::new("Plain Layout");
                            cap_block.runs.push(Inline::Nested(caption_inset));
                            // replace existing caption wrapper if present, else append
                            let existing = n.blocks.iter().position(|block| {
                                block.runs.iter().any(
                                    |r| matches!(r, Inline::Nested(c) if c.name() == "Caption"),
                                )
                            });
                            if let Some(pos) = existing {
                                if pos <= new_blocks.len() {
                                    new_blocks.insert(pos, cap_block);
                                } else {
                                    new_blocks.push(cap_block);
                                }
                            } else {
                                new_blocks.push(cap_block);
                            }
                        }
                        if !new_blocks.is_empty() {
                            n.blocks = new_blocks;
                        }
                    }
                }
                if let Some(top) = self.block(&target.path).cloned() {
                    let text = crate::editor::ui_text(&top);
                    self.edit_buf.insert(target.path.clone(), text);
                }
                self.dirty = true;
                self.status = "Inset updated".to_string();
            }
            DialogKind::Ipa => {
                let content = self.ipa_content.clone();
                let mut b = Block::new("Plain Layout");
                if !content.is_empty() {
                    b.set_plain_text(&content);
                }
                let kind = if self.ipa_kind == "toptiebar" || self.ipa_kind == "bottomtiebar" {
                    format!("IPADeco {}", self.ipa_kind)
                } else {
                    "IPA".to_string()
                };
                self.append_inline(Inline::Nested(NestedInset {
                    kind,
                    opts: vec!["status open".into()],
                    blocks: vec![b],
                    raw_body: Vec::new(),
                }));
                self.status = "IPA inset inserted".to_string();
            }
            DialogKind::CommandBuffer => {
                self.dialog = None;
            }
            DialogKind::Quotes => {
                let kind = self.quote_kind.clone();
                self.append_inline(Inline::Quotes {
                    kind,
                    fmt: CharFmt::default(),
                });
                self.status = "Quotation mark inserted".to_string();
            }
            DialogKind::CodeBlock => {
                let code = self.code_text.clone();
                if code.trim().is_empty() {
                    return;
                }
                if self.code_use_listing {
                    let lang = self.code_language.trim();
                    let opts = if lang.is_empty() {
                        vec!["status open".to_string()]
                    } else {
                        vec![
                            format!("lstparams \"language={lang}\""),
                            "status open".to_string(),
                        ]
                    };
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
                        kind: "listings".into(),
                        opts,
                        blocks,
                        raw_body: Vec::new(),
                    }));
                    self.status = "Program listing inserted".to_string();
                    return;
                }
                let layout = if self.code_layout == "LyX-Code" {
                    "LyX-Code"
                } else {
                    "Verbatim"
                };
                let mut b = Block::new(layout);
                b.set_plain_text(&code);
                let pos = self
                    .selected
                    .clone()
                    .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                self.push_undo();
                insert_after_public(&mut self.doc.blocks, &pos, b);
                self.selected = Some(next_after_public(&pos, &self.doc.blocks));
                self.dirty = true;
                self.rebuild_cache();
                self.status = format!("{layout} block inserted");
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
                let orientation = if self.settings_orientation == "landscape" {
                    "landscape"
                } else {
                    "portrait"
                };
                self.doc.header.set("paperorientation", orientation);
                let spacing = match self.settings_spacing.as_str() {
                    "onehalf" | "double" => self.settings_spacing.as_str(),
                    _ => "single",
                };
                self.doc.header.set("spacing", spacing);
                self.doc.header.set(
                    "use_geometry",
                    if self.settings_use_geometry {
                        "true"
                    } else {
                        "false"
                    },
                );
                if self.settings_use_geometry {
                    for (key, value) in [
                        ("leftmargin", self.settings_margin_left.trim()),
                        ("topmargin", self.settings_margin_top.trim()),
                        ("rightmargin", self.settings_margin_right.trim()),
                        ("bottommargin", self.settings_margin_bottom.trim()),
                    ] {
                        if value.is_empty() {
                            self.doc.header.remove(key);
                        } else {
                            self.doc.header.set(key, value);
                        }
                    }
                } else {
                    for key in ["leftmargin", "topmargin", "rightmargin", "bottommargin"] {
                        self.doc.header.remove(key);
                    }
                }
                let set_bool = |header: &mut latexcraft_core::Header, key: &str, value: bool| {
                    header.set(key, if value { "true" } else { "false" });
                };
                self.doc.header.set(
                    "font_default_family",
                    if self.settings_font_default.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_font_default.trim()
                    },
                );
                for (key, value) in [
                    ("font_roman", self.settings_roman.trim()),
                    ("font_sans", self.settings_sans.trim()),
                    ("font_typewriter", self.settings_typewriter.trim()),
                    ("font_math", self.settings_math.trim()),
                ] {
                    let v = if value.is_empty() { "default" } else { value };
                    self.doc.header.set(key, &format!("\"{v}\" \"{v}\""));
                }
                set_bool(
                    &mut self.doc.header,
                    "use_non_tex_fonts",
                    self.settings_non_tex_fonts,
                );
                set_bool(&mut self.doc.header, "font_sc", self.settings_font_sc);
                set_bool(
                    &mut self.doc.header,
                    "font_roman_osf",
                    self.settings_font_osf,
                );
                set_bool(
                    &mut self.doc.header,
                    "font_sans_osf",
                    self.settings_font_osf,
                );
                set_bool(
                    &mut self.doc.header,
                    "font_typewriter_osf",
                    self.settings_font_osf,
                );
                set_bool(
                    &mut self.doc.header,
                    "use_microtype",
                    self.settings_microtype,
                );
                set_bool(
                    &mut self.doc.header,
                    "use_dash_ligatures",
                    self.settings_dash_ligatures,
                );
                self.doc.header.set(
                    "inputencoding",
                    if self.settings_encoding.trim().is_empty() {
                        "utf8"
                    } else {
                        self.settings_encoding.trim()
                    },
                );
                self.doc.header.set(
                    "fontencoding",
                    if self.settings_fontencoding.trim().is_empty() {
                        "auto"
                    } else {
                        self.settings_fontencoding.trim()
                    },
                );
                let fopts = self.settings_font_options.trim();
                if fopts.is_empty() {
                    self.doc.header.remove("font_options");
                } else {
                    self.doc.header.set("font_options", &format!("\"{fopts}\""));
                }
                let sf_scale = self.settings_font_scale_sf.trim();
                let sf_scale = if sf_scale.is_empty() { "100" } else { sf_scale };
                self.doc
                    .header
                    .set("font_sf_scale", &format!("{sf_scale} {sf_scale}"));
                let tt_scale = self.settings_font_scale_tt.trim();
                let tt_scale = if tt_scale.is_empty() { "100" } else { tt_scale };
                self.doc
                    .header
                    .set("font_tt_scale", &format!("{tt_scale} {tt_scale}"));
                self.doc.header.set(
                    "language_package",
                    if self.settings_language_package.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_language_package.trim()
                    },
                );
                set_bool(
                    &mut self.doc.header,
                    "shell_escape",
                    self.settings_shell_escape,
                );
                self.doc
                    .header
                    .set("html_math_output", self.settings_html_math_output.trim());
                self.doc.header.set(
                    "html_css_as_file",
                    if self.settings_html_css_as_file {
                        "1"
                    } else {
                        "0"
                    },
                );
                self.doc.header.set(
                    "html_be_strict",
                    if self.settings_html_be_strict {
                        "true"
                    } else {
                        "false"
                    },
                );
                self.doc.header.set(
                    "docbook_table_output",
                    self.settings_docbook_table_output.trim(),
                );
                for (pkg, mode) in &self.settings_math_packages {
                    self.doc
                        .header
                        .set(&format!("use_package {pkg}"), &mode.to_string());
                }
                let psep = if self.settings_paragraph_sep == "skip" {
                    "skip"
                } else {
                    "indent"
                };
                self.doc.header.set("paragraph_separation", psep);
                let indent = self.settings_paragraph_indent.trim();
                if psep == "indent" && !indent.is_empty() && indent != "default" {
                    self.doc.header.set("paragraph_indentation", indent);
                } else {
                    self.doc.header.remove("paragraph_indentation");
                }
                let defskip = self.settings_defskip.trim();
                if defskip.is_empty() || defskip == "defskip" {
                    self.doc.header.remove("defskip");
                } else {
                    self.doc.header.set("defskip", defskip);
                }
                self.doc.header.set(
                    "tablestyle",
                    if self.settings_tablestyle.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_tablestyle.trim()
                    },
                );
                for (key, value) in [
                    ("paperwidth", self.settings_paper_width.trim()),
                    ("paperheight", self.settings_paper_height.trim()),
                    ("headheight", self.settings_headheight.trim()),
                    ("headsep", self.settings_headsep.trim()),
                    ("footskip", self.settings_footskip.trim()),
                    ("columnsep", self.settings_columnsep.trim()),
                ] {
                    if value.is_empty() {
                        self.doc.header.remove(key);
                    } else {
                        self.doc.header.set(key, value);
                    }
                }
                self.doc.header.set(
                    "papersides",
                    if self.settings_sides == "2" { "2" } else { "1" },
                );
                self.doc.header.set(
                    "paperpagestyle",
                    if self.settings_pagestyle.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_pagestyle.trim()
                    },
                );
                set_bool(
                    &mut self.doc.header,
                    "suppress_date",
                    self.settings_suppress_date,
                );
                set_bool(
                    &mut self.doc.header,
                    "justification",
                    self.settings_justification,
                );
                self.doc.header.set(
                    "quotes_style",
                    if self.settings_quotes_style.trim().is_empty() {
                        "english"
                    } else {
                        self.settings_quotes_style.trim()
                    },
                );
                self.doc
                    .header
                    .set("secnumdepth", &self.settings_secnumdepth.to_string());
                self.doc
                    .header
                    .set("tocdepth", &self.settings_tocdepth.to_string());
                self.doc.header.set(
                    "cite_engine",
                    if self.settings_cite_engine.trim().is_empty() {
                        "basic"
                    } else {
                        self.settings_cite_engine.trim()
                    },
                );
                self.doc.header.set(
                    "cite_engine_type",
                    if self.settings_cite_engine_type.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_cite_engine_type.trim()
                    },
                );
                self.doc.header.set(
                    "biblio_style",
                    if self.settings_biblio_style.trim().is_empty() {
                        "plain"
                    } else {
                        self.settings_biblio_style.trim()
                    },
                );
                let bopts = self.settings_biblio_opts.trim();
                if bopts.is_empty() {
                    self.doc.header.remove("biblio_options");
                } else {
                    self.doc.header.set("biblio_options", bopts);
                }
                set_bool(
                    &mut self.doc.header,
                    "use_bibtopic",
                    self.settings_use_bibtopic,
                );
                set_bool(
                    &mut self.doc.header,
                    "is_math_indent",
                    self.settings_math_indent,
                );
                let mindent = self.settings_math_indent_value.trim();
                if mindent.is_empty() || mindent == "default" {
                    self.doc.header.remove("math_indentation");
                } else {
                    self.doc.header.set("math_indentation", mindent);
                }
                self.doc.header.set(
                    "math_numbering_side",
                    if self.settings_math_numbering_side.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_math_numbering_side.trim()
                    },
                );
                self.doc.header.set(
                    "default_output_format",
                    if self.settings_default_output_format.trim().is_empty() {
                        "default"
                    } else {
                        self.settings_default_output_format.trim()
                    },
                );
                set_bool(
                    &mut self.doc.header,
                    "output_sync",
                    self.settings_output_sync,
                );
                let modules: Vec<String> = self
                    .settings_modules
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                self.doc
                    .header
                    .set_section_lines("\\begin_modules", "\\end_modules", &modules);
                let local: Vec<String> = self
                    .settings_local_layout
                    .lines()
                    .map(str::to_string)
                    .collect();
                self.doc.header.set_section_lines(
                    "\\begin_local_layout",
                    "\\end_local_layout",
                    &local,
                );
                let children: Vec<String> = self
                    .settings_includeonly
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                self.doc.header.set_section_lines(
                    "\\begin_includeonly",
                    "\\end_includeonly",
                    &children,
                );
                set_bool(
                    &mut self.doc.header,
                    "tracking_changes",
                    self.settings_tracking_changes,
                );
                set_bool(
                    &mut self.doc.header,
                    "output_changes",
                    self.settings_output_changes,
                );
                set_bool(
                    &mut self.doc.header,
                    "use_indices",
                    self.settings_use_indices,
                );
                set_bool(&mut self.doc.header, "use_hyperref", self.settings_hyperref);
                self.doc.header.set(
                    "use_refstyle",
                    if self.settings_refstyle { "1" } else { "0" },
                );
                if self.settings_formatted_ref {
                    self.doc.header.set("use_formatted_ref", "1");
                } else {
                    self.doc.header.remove("use_formatted_ref");
                }
                for (key, value) in [
                    ("float_placement", self.settings_float_placement.trim()),
                    ("float_alignment", self.settings_float_alignment.trim()),
                ] {
                    if value.is_empty() {
                        self.doc.header.remove(key);
                    } else {
                        self.doc.header.set(key, value);
                    }
                }
                let lp = self.settings_listings_params.trim();
                if lp.is_empty() {
                    self.doc.header.remove("listings_params");
                } else {
                    self.doc.header.set(
                        "listings_params",
                        &format!("\"{}\"", lp.replace('"', "\\\"")),
                    );
                }
                self.doc.header.set(
                    "use_minted",
                    if self.settings_use_minted { "1" } else { "0" },
                );
                let bullets: Vec<String> = self
                    .settings_bullets
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                self.doc
                    .header
                    .set_prefixed_lines(&["\\bullet ", "\\bulletLaTeX "], &bullets);
                let mut branches = self.settings_branches.clone();
                branches.retain(|(name, _)| !name.trim().is_empty());
                self.doc.header.set_branches(&branches);
                for (key, value) in [
                    ("fontcolor", self.settings_color_font.trim()),
                    ("notefontcolor", self.settings_color_note.trim()),
                    ("backgroundcolor", self.settings_color_background.trim()),
                    ("boxbgcolor", self.settings_color_box.trim()),
                ] {
                    if value.is_empty() {
                        self.doc.header.remove(key);
                    } else {
                        self.doc.header.set(key, value);
                    }
                }
                self.engine = engine;
                self.dirty = true;
                self.status = "Document settings updated".to_string();
            }
            _ => {}
        }
    }

    /// Open the shared editor for a nested inset (double-click an inset in the page).
    pub(crate) fn open_nested_editor(
        &mut self,
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    ) {
        let Some(n) = self
            .formula_block(&path, cell)
            .and_then(|b| b.runs.get(index))
            .and_then(|r| match r {
                Inline::Nested(n) => Some(n.clone()),
                _ => None,
            })
        else {
            return;
        };
        self.nested_target = Some(crate::NestedTarget { path, cell, index });
        self.nested_kind = n.kind.clone();
        self.nested_opts = n.opts.join("\n");
        self.nested_raw = n.raw_body.join("\n");
        self.nested_has_caption = false;
        self.nested_caption.clear();
        let mut content_blocks: Vec<String> = Vec::new();
        for b in &n.blocks {
            let mut caption_text: Option<String> = None;
            for r in &b.runs {
                if let Inline::Nested(cap) = r
                    && cap.name() == "Caption"
                {
                    caption_text = Some(
                        cap.blocks
                            .iter()
                            .map(|b| b.plain_text())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                }
            }
            if let Some(cap) = caption_text {
                self.nested_has_caption = true;
                self.nested_caption = cap;
            } else {
                content_blocks.push(b.plain_text());
            }
        }
        self.nested_content = if n.name() == "listings" {
            n.blocks
                .iter()
                .map(|b| b.plain_text())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            content_blocks.join("\n")
        };
        self.dialog = Some(DialogKind::EditNested);
    }

    /// Build a LyX Graphics inset from the graphics dialog fields. Unknown options on an
    /// edited inset are preserved by merging into the original option list.
    pub(crate) fn graphics_from_fields(&self) -> Option<GraphicsInset> {
        let name = self.graphics_name.trim().to_string();
        let mut g = if let Some(target) = &self.graphics_target {
            self.formula_block(&target.path, target.cell)
                .and_then(|b| b.runs.get(target.index))
                .and_then(|r| match r {
                    Inline::Graphics(existing) => Some(existing.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| GraphicsInset::new(&name))
        } else {
            GraphicsInset::new(&name)
        };
        g.set_filename(&name);
        if let Ok(v) = self.graphics_scale.trim().parse::<f32>()
            && v.is_finite()
            && v > 0.0
        {
            g.set_scale_percent(v);
        }
        let width = self.graphics_width.trim().to_string();
        if width.is_empty() {
            g.remove_option("width");
        } else {
            g.set_option("width", Some(&width));
        }
        let height = self.graphics_height.trim().to_string();
        if height.is_empty() {
            g.remove_option("height");
        } else {
            g.set_option("height", Some(&height));
        }
        g.set_flag("keepAspectRatio", self.graphics_keep_aspect);
        g.set_flag("scaleBeforeRotation", self.graphics_scale_before_rotation);
        g.set_flag("darkModeSensitive", self.graphics_dark_mode_sensitive);
        let angle = self.graphics_rotate.trim().parse::<f32>().ok();
        if let Some(a) = angle.filter(|a| a.is_finite() && a.abs() > 0.0001) {
            g.set_option("rotateAngle", Some(&trim_number(a)));
            if !self.graphics_origin.trim().is_empty() {
                g.set_option("rotateOrigin", Some(self.graphics_origin.trim()));
            }
        } else {
            g.remove_option("rotateAngle");
            if self.graphics_origin.trim() != "center" && !self.graphics_origin.trim().is_empty() {
                g.set_option("rotateOrigin", Some(self.graphics_origin.trim()));
            } else {
                g.remove_option("rotateOrigin");
            }
        }
        g.set_flag("clip", self.graphics_clip);
        let bbox_vals: Vec<String> = self
            .graphics_bbox
            .iter()
            .map(|v| {
                let t = v.trim();
                if t.is_empty() {
                    "0bp".to_string()
                } else {
                    t.to_string()
                }
            })
            .collect();
        let bbox_nonzero = bbox_vals.iter().any(|v| {
            let num = v.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            num.parse::<f32>().map(|n| n.abs() > 0.0001).unwrap_or(true)
        });
        if bbox_nonzero {
            g.set_option("BoundingBox", Some(&bbox_vals.join(" ")));
        } else {
            g.remove_option("BoundingBox");
        }
        g.set_flag("draft", self.graphics_draft);
        let special = self.graphics_special.trim().to_string();
        if special.is_empty() {
            g.remove_option("special");
        } else {
            g.set_option("special", Some(&special));
        }
        let group = self.graphics_group.trim().to_string();
        if group.is_empty() {
            g.remove_option("groupId");
        } else {
            g.set_option("groupId", Some(&quote_if_needed(&group)));
        }
        if let Ok(lyxscale) = self.graphics_lyxscale.trim().parse::<f32>()
            && lyxscale.is_finite()
            && lyxscale > 0.0
            && (lyxscale - 100.0).abs() > 0.001
        {
            g.set_option("lyxscale", Some(&trim_number(lyxscale)));
        } else {
            g.remove_option("lyxscale");
        }
        g.normalize();
        Some(g)
    }

    fn document_graphics_groups(&self) -> Vec<String> {
        fn walk(blocks: &[Block], out: &mut Vec<String>) {
            for b in blocks {
                for r in &b.runs {
                    match r {
                        Inline::Graphics(g) => {
                            if let Some(group) = g.group_id() {
                                if !out.contains(&group) {
                                    out.push(group);
                                }
                            }
                        }
                        Inline::Nested(n) => walk(&n.blocks, out),
                        Inline::Tabular { table } => {
                            for row in &table.rows {
                                for cell in row {
                                    walk(&cell.blocks, out);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                walk(&b.deeper, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.doc.blocks, &mut out);
        out
    }

    fn find_label_path(&self, label: &str) -> Option<Vec<usize>> {
        fn walk(blocks: &[Block], prefix: &mut Vec<usize>, label: &str) -> Option<Vec<usize>> {
            for (i, b) in blocks.iter().enumerate() {
                prefix.push(i);
                for r in &b.runs {
                    if let Inline::Command(c) = r
                        && c.kind == "label"
                        && c.unquoted("name").as_deref() == Some(label)
                    {
                        return Some(prefix.clone());
                    }
                }
                if let Some(found) = walk(&b.deeper, prefix, label) {
                    return Some(found);
                }
                prefix.pop();
            }
            None
        }
        walk(&self.doc.blocks, &mut Vec::new(), label)
    }

    fn document_labels(&self) -> Vec<String> {
        let mut labels = Vec::new();
        collect_command_values(&self.doc.blocks, "label", "name", &mut labels);
        labels
    }

    fn citation_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for file in latexcraft_core::referenced_files(&self.doc) {
            if file.to_ascii_lowercase().ends_with(".bib") {
                if let Some(bytes) = self.read_asset_bytes(&file) {
                    for key in bib_keys_from_bytes(&bytes) {
                        if !keys.contains(&key) {
                            keys.push(key);
                        }
                    }
                }
            }
        }
        keys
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
            DialogKind::TableSettings => "Table Settings",
            DialogKind::Graphics => {
                if self.graphics_target.is_some() {
                    "Graphics"
                } else {
                    "Insert Graphics"
                }
            }
            DialogKind::Link => "Insert Hyperlink",
            DialogKind::Label => "Insert Label",
            DialogKind::Reference => "Insert Cross-Reference",
            DialogKind::Citation => "Insert Citation",
            DialogKind::Include => "Include File",
            DialogKind::Index => "Insert Index Entry",
            DialogKind::IndexPrint { nomenclature } => {
                if *nomenclature {
                    "List of Nomenclatures"
                } else {
                    "List of Index Entries"
                }
            }
            DialogKind::Nomenclature => "Insert Nomenclature Entry",
            DialogKind::TextProperties => "Text Properties",
            DialogKind::Paragraph => "Paragraph Settings",
            DialogKind::Info => "Insert Information Field",
            DialogKind::Counter => "Set Counter Value",
            DialogKind::Branch => "Insert Branch",
            DialogKind::Wrap => "Insert Wrapped Float",
            DialogKind::Script => "Insert Script",
            DialogKind::Preview => "Insert Preview",
            DialogKind::Listings => "Insert Program Listing",
            DialogKind::External => "Insert External Material",
            DialogKind::Bibtex => "Insert Bibliography",
            DialogKind::MathMatrix => "Insert Matrix",
            DialogKind::MathDelimiter => "Insert Delimiters",
            DialogKind::MathMacro => "Define Math Macro",
            DialogKind::EditNested => "Edit Inset",
            DialogKind::Spellchecker => "Spellchecker",
            DialogKind::Thesaurus => "Thesaurus",
            DialogKind::CheckTex => "Check TeX",
            DialogKind::TexInfo => "TeX Information",
            DialogKind::Compare => "Compare",
            DialogKind::Preferences => "Preferences",
            DialogKind::Manual(name) => match name.as_str() {
                "Intro" => "Introduction Manual",
                "Tutorial" => "Tutorial Manual",
                "User Guide" => "User Guide Manual",
                "Additional" => "Additional Features Manual",
                "Embedded Objects" => "Embedded Objects Manual",
                "Math" => "Math Manual",
                "Customization" => "Customization Manual",
                "Shortcuts" => "Keyboard Shortcuts Manual",
                "Commands" => "Command Reference Manual",
                "LaTeX Configuration" => "LaTeX Configuration Manual",
                _ => "Manual",
            },
            DialogKind::Ipa => "Insert IPA",
            DialogKind::CommandBuffer => "Command Buffer",
            DialogKind::Templates => "New from Template",
            DialogKind::Examples => "Open Example",
            DialogKind::Quotes => "Insert Quotation Marks",
            DialogKind::CodeBlock => "Insert Code Block",
            DialogKind::Symbols => "Symbols",
            DialogKind::Space => "Insert Space",
            DialogKind::Box => "Insert Box",
            DialogKind::Float => "Insert Float",
            DialogKind::VSpace => "Insert Vertical Space",
            DialogKind::Phantom => "Insert Phantom",
            DialogKind::Line => "Insert Horizontal Line",
            DialogKind::Url => "Insert URL",
            DialogKind::Note { kind } => match kind.as_str() {
                "Foot" => "Insert Footnote",
                "Marginal" => "Insert Marginal Note",
                "Note Comment" => "Insert Comment",
                "Note Greyedout" => "Insert Greyed Out Note",
                _ => "Insert Note",
            },
            DialogKind::TexCode => "Insert TeX Code",
            DialogKind::Find => "Find & Replace",
            DialogKind::UnsavedChanges { .. } => "Save Changes?",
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
                        ui.label("A LaTeXCraft document processor built with the StoryTold craft libraries.");
                        ui.label("Reads and writes LaTeXCraft documents, imports/exports LaTeX .tex files, and compiles PDFs with the system LaTeX on Linux.");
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
                        ui.label("LaTeXCraft default shortcuts (CUA bindings):");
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
                        ui.set_min_width(560.0);
                        let tabs = [
                            "Document Class",
                            "Fonts",
                            "Text Layout",
                            "Page Layout",
                            "Page Margins",
                            "Language",
                            "Numbering & TOC",
                            "Bibliography",
                            "Math Options",
                            "Output",
                            "LaTeX Preamble",
                            "Child Documents",
                            "Modules",
                            "Local Layout",
                            "Colors",
                            "Change Tracking",
                            "Indexes",
                            "PDF Properties",
                            "Float Settings",
                            "Listings",
                            "Bullets",
                            "Branches",
                        ];
                        ui.horizontal_wrapped(|ui| {
                            for (idx, label) in tabs.iter().enumerate() {
                                if ui
                                    .selectable_label(self.settings_tab == idx as u8, *label)
                                    .clicked()
                                {
                                    self.settings_tab = idx as u8;
                                }
                            }
                        });
                        ui.separator();
                        match self.settings_tab {
                            0 => {
                                egui::Grid::new("settings_class_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Document class");
                                        egui::ComboBox::from_id_salt("class_combo")
                                            .selected_text(self.settings_class.clone())
                                            .show_ui(ui, |ui| {
                                                for c in [
                                                    "article", "report", "book", "letter",
                                                    "beamer", "scrartcl", "scrbook", "scrreprt",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_class == c,
                                                            c,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_class = c.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                    });
                                ui.label(
                                    RichText::new(
                                        "Standard LaTeX document classes, matching the Document Class settings.",
                                    )
                                    .small()
                                    .color(self.palette.muted),
                                );
                            }
                            1 => {
                                egui::Grid::new("settings_fonts_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Default family");
                                        egui::ComboBox::from_id_salt("font_default_combo")
                                            .selected_text(self.settings_font_default.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "default", "roman", "sans", "typewriter",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_font_default == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_font_default =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        for (label, value) in [
                                            ("Roman", &mut self.settings_roman),
                                            ("Sans Serif", &mut self.settings_sans),
                                            ("Typewriter", &mut self.settings_typewriter),
                                            ("Math", &mut self.settings_math),
                                        ] {
                                            ui.label(label);
                                            ui.add(
                                                egui::TextEdit::singleline(value)
                                                    .desired_width(180.0)
                                                    .hint_text("default / font name"),
                                            );
                                            ui.end_row();
                                        }
                                        ui.label("Base size");
                                        egui::ComboBox::from_id_salt("font_combo")
                                            .selected_text(self.settings_font.clone())
                                            .show_ui(ui, |ui| {
                                                for f in ["default", "10", "11", "12"] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_font == f,
                                                            f,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_font = f.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                    });
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(
                                        &mut self.settings_non_tex_fonts,
                                        "Use non-TeX fonts (fontspec)",
                                    );
                                    ui.checkbox(&mut self.settings_font_sc, "True small caps");
                                    ui.checkbox(&mut self.settings_font_osf, "Old style figures");
                                    ui.checkbox(&mut self.settings_microtype, "Microtype");
                                    ui.checkbox(
                                        &mut self.settings_dash_ligatures,
                                        "Allow line breaks after dashes",
                                    );
                                });
                                egui::Grid::new("settings_fonts_adv_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Input encoding");
                                        egui::ComboBox::from_id_salt("inputenc_combo")
                                            .selected_text(self.settings_encoding.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "utf8", "latin1", "latin2", "latin5",
                                                    "koi8-r", "cp1250", "cp1251", "cp1252",
                                                    "utf8x", "auto",
                                                ] {
                                                    if ui
                                                        .selectable_label(self.settings_encoding == v, v)
                                                        .clicked()
                                                    {
                                                        self.settings_encoding = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Font encoding");
                                        egui::ComboBox::from_id_salt("fontenc_combo")
                                            .selected_text(self.settings_fontencoding.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "auto", "T1", "T2A", "T2B", "T2C",
                                                    "T3", "T4", "T5", "OT1", "LGR", "C70",
                                                    "LY1",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_fontencoding == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_fontencoding = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Font options");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.settings_font_options)
                                                .desired_width(200.0)
                                                .hint_text("e.g. ligatures=TeX, Scale=1.1"),
                                        );
                                        ui.end_row();
                                        ui.label("Sans scale / TT scale");
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_font_scale_sf,
                                                )
                                                .desired_width(55.0)
                                                .hint_text("100"),
                                            );
                                            ui.label("%");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_font_scale_tt,
                                                )
                                                .desired_width(55.0)
                                                .hint_text("100"),
                                            );
                                            ui.label("%");
                                        });
                                        ui.end_row();
                                    });
                            }
                            2 => {
                                egui::Grid::new("settings_text_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Paragraph separation");
                                        egui::ComboBox::from_id_salt("parasep_combo")
                                            .selected_text(if self.settings_paragraph_sep == "skip"
                                            {
                                                "Skip (vertical space)"
                                            } else {
                                                "Indent"
                                            })
                                            .show_ui(ui, |ui| {
                                                for (value, label) in [
                                                    ("indent", "Indent"),
                                                    ("skip", "Skip (vertical space)"),
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_paragraph_sep == value,
                                                            label,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_paragraph_sep =
                                                            value.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Paragraph indentation");
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.settings_paragraph_indent,
                                            )
                                            .desired_width(110.0)
                                            .hint_text("default, 1em, 2cm"),
                                        );
                                        ui.end_row();
                                        ui.label("Default skip");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.settings_defskip)
                                                .desired_width(110.0)
                                                .hint_text("medskip, bigskip, 1cm"),
                                        );
                                        ui.end_row();
                                        ui.label("Table style");
                                        egui::ComboBox::from_id_salt("tablestyle_combo")
                                            .selected_text(self.settings_tablestyle.clone())
                                            .show_ui(ui, |ui| {
                                                for v in ["default", "formal", "booktabs"] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_tablestyle == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_tablestyle =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Line spacing");
                                        egui::ComboBox::from_id_salt("spacing_combo")
                                            .selected_text(match self.settings_spacing.as_str() {
                                                "onehalf" => "One-and-a-half",
                                                "double" => "Double",
                                                _ => "Single",
                                            })
                                            .show_ui(ui, |ui| {
                                                for (v, label) in [
                                                    ("single", "Single"),
                                                    ("onehalf", "One-and-a-half"),
                                                    ("double", "Double"),
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_spacing == v,
                                                            label,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_spacing = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                    });
                            }
                            3 => {
                                egui::Grid::new("settings_page_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Paper size");
                                        egui::ComboBox::from_id_salt("paper_combo")
                                            .selected_text(self.settings_paper.clone())
                                            .show_ui(ui, |ui| {
                                                for p in [
                                                    "default", "letter", "legal", "executive",
                                                    "a0", "a1", "a2", "a3", "a4", "a5", "a6",
                                                    "b0", "b1", "b2", "b3", "b4", "b5", "b6",
                                                    "c0", "c1", "c2", "c3", "c4", "c5", "c6",
                                                    "jisb0", "jisb1", "jisb2", "jisb3", "jisb4",
                                                    "jisb5", "jisb6", "custom",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_paper == p,
                                                            p,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_paper = p.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Orientation");
                                        egui::ComboBox::from_id_salt("orientation_combo")
                                            .selected_text(self.settings_orientation.clone())
                                            .show_ui(ui, |ui| {
                                                for o in ["portrait", "landscape"] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_orientation == o,
                                                            o,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_orientation =
                                                            o.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Page style");
                                        egui::ComboBox::from_id_salt("pagestyle_combo")
                                            .selected_text(self.settings_pagestyle.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "default", "empty", "plain", "headings",
                                                    "fancy",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_pagestyle == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_pagestyle =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        if self.settings_paper == "custom" {
                                            ui.label("Custom width");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_paper_width,
                                                )
                                                .desired_width(100.0)
                                                .hint_text("21cm"),
                                            );
                                            ui.end_row();
                                            ui.label("Custom height");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_paper_height,
                                                )
                                                .desired_width(100.0)
                                                .hint_text("29.7cm"),
                                            );
                                            ui.end_row();
                                        }
                                    });
                                let mut two_sided = self.settings_sides == "2";
                                if ui.checkbox(&mut two_sided, "Two-sided document").changed() {
                                    self.settings_sides = if two_sided { "2" } else { "1" }
                                        .to_string();
                                }
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut self.settings_suppress_date, "Suppress date");
                                    ui.checkbox(
                                        &mut self.settings_justification,
                                        "Justified text",
                                    );
                                });
                            }
                            4 => {
                                let mut default_margins = !self.settings_use_geometry;
                                if ui
                                    .checkbox(&mut default_margins, "Default margins (use document class)")
                                    .changed()
                                {
                                    self.settings_use_geometry = !default_margins;
                                }
                                ui.add_enabled_ui(self.settings_use_geometry, |ui| {
                                    egui::Grid::new("settings_margins_grid")
                                        .num_columns(4)
                                        .spacing([8.0, 6.0])
                                        .show(ui, |ui| {
                                            let (left_label, right_label) = if self.settings_sides == "2" {
                                                ("Inner", "Outer")
                                            } else {
                                                ("Left", "Right")
                                            };
                                            ui.label(left_label);
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_margin_left,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.label(right_label);
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_margin_right,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.end_row();
                                            ui.label("Top");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_margin_top,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.label("Bottom");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_margin_bottom,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.end_row();
                                        });
                                    egui::Grid::new("settings_margins_extra_grid")
                                        .num_columns(4)
                                        .spacing([8.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.label("Head height");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_headheight,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.label("Head sep");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_headsep,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.end_row();
                                            ui.label("Foot skip");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_footskip,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.label("Column sep");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_columnsep,
                                                )
                                                .desired_width(80.0),
                                            );
                                            ui.end_row();
                                        });
                                });
                            }
                            5 => {
                                egui::Grid::new("settings_lang_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Language");
                                        egui::ComboBox::from_id_salt("lang_combo")
                                            .selected_text(self.settings_language.clone())
                                            .show_ui(ui, |ui| {
                                                for l in [
                                                    "english", "italian", "french", "german",
                                                    "spanish", "portuguese", "dutch", "polish",
                                                    "russian", "swedish", "greek", "czech",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_language == l,
                                                            l,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_language = l.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Quotation style");
                                        egui::ComboBox::from_id_salt("quotes_style_combo")
                                            .selected_text(self.settings_quotes_style.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "english", "swedish", "german", "polish",
                                                    "swiss", "danish", "plain", "british",
                                                    "french", "frenchin", "russian", "cjk",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_quotes_style == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_quotes_style =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Language package");
                                        egui::ComboBox::from_id_salt("lang_package_combo")
                                            .selected_text(match self.settings_language_package.as_str() {
                                                "babel" => "Babel",
                                                "polyglossia" => "Polyglossia (XeTeX/LuaTeX)",
                                                "none" => "None",
                                                _ => "Automatic",
                                            })
                                            .show_ui(ui, |ui| {
                                                for (v, label) in [
                                                    ("default", "Automatic"),
                                                    ("babel", "Babel"),
                                                    ("polyglossia", "Polyglossia (XeTeX/LuaTeX)"),
                                                    ("none", "None"),
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_language_package == v,
                                                            label,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_language_package =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Input encoding");
                                        egui::ComboBox::from_id_salt("lang_inputenc_combo")
                                            .selected_text(self.settings_encoding.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "utf8", "latin1", "latin2", "latin5",
                                                    "koi8-r", "cp1250", "cp1251", "cp1252",
                                                    "utf8x", "auto",
                                                ] {
                                                    if ui
                                                        .selectable_label(self.settings_encoding == v, v)
                                                        .clicked()
                                                    {
                                                        self.settings_encoding = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                    });
                            }
                            6 => {
                                ui.horizontal(|ui| {
                                    ui.label("Section numbering depth:");
                                    ui.add(
                                        egui::DragValue::new(&mut self.settings_secnumdepth)
                                            .range(-1..=6),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Table of contents depth:");
                                    ui.add(
                                        egui::DragValue::new(&mut self.settings_tocdepth)
                                            .range(-1..=6),
                                    );
                                });
                            }
                            7 => {
                                egui::Grid::new("settings_bib_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Citation engine");
                                        egui::ComboBox::from_id_salt("cite_engine_combo")
                                            .selected_text(self.settings_cite_engine.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "basic", "natbib", "biblatex",
                                                    "biblatex-natbib", "jurabib",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_cite_engine == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_cite_engine =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Engine type");
                                        egui::ComboBox::from_id_salt("cite_type_combo")
                                            .selected_text(self.settings_cite_engine_type.clone())
                                            .show_ui(ui, |ui| {
                                                for v in [
                                                    "default", "numerical", "authoryear",
                                                    "authornumber",
                                                ] {
                                                    if ui
                                                        .selectable_label(
                                                            self.settings_cite_engine_type == v,
                                                            v,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.settings_cite_engine_type =
                                                            v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Bibliography style");
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.settings_biblio_style,
                                            )
                                            .desired_width(140.0),
                                        );
                                        ui.end_row();
                                        ui.label("Bibliography options");
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.settings_biblio_opts,
                                            )
                                            .desired_width(220.0)
                                            .hint_text("style options"),
                                        );
                                        ui.end_row();
                                    });
                                ui.checkbox(
                                    &mut self.settings_use_bibtopic,
                                    "Multiple bibliographies (bibtopic)",
                                );
                            }
                            8 => {
                                ui.checkbox(
                                    &mut self.settings_math_indent,
                                    "Indent displayed formulas instead of centering",
                                );
                                ui.horizontal(|ui| {
                                    ui.label("Indentation:");
                                    ui.add_enabled(
                                        self.settings_math_indent,
                                        egui::TextEdit::singleline(
                                            &mut self.settings_math_indent_value,
                                        )
                                        .desired_width(90.0)
                                        .hint_text("default, 2em"),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Formula numbering side:");
                                    egui::ComboBox::from_id_salt("math_side_combo")
                                        .selected_text(self.settings_math_numbering_side.clone())
                                        .show_ui(ui, |ui| {
                                            for v in ["default", "left", "right"] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings_math_numbering_side == v,
                                                        v,
                                                    )
                                                    .clicked()
                                                {
                                                    self.settings_math_numbering_side =
                                                        v.to_string();
                                                }
                                            }
                                        });
                                });
                                ui.separator();
                                ui.label("Math package loading:");
                                egui::Grid::new("math_packages_grid")
                                    .num_columns(4)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label("Package");
                                        ui.label("Auto");
                                        ui.label("Always");
                                        ui.label("Never");
                                        ui.end_row();
                                        for (pkg, mode) in &mut self.settings_math_packages {
                                            ui.label(pkg.as_str());
                                            for value in [1u8, 2u8, 0u8] {
                                                if ui
                                                    .selectable_label(*mode == value, if *mode == value { "●" } else { "○" })
                                                    .clicked()
                                                {
                                                    *mode = value;
                                                }
                                            }
                                            ui.end_row();
                                        }
                                    });
                            }
                            9 => {
                                ui.horizontal(|ui| {
                                    ui.label("Default output format:");
                                    egui::ComboBox::from_id_salt("default_output_combo")
                                        .selected_text(
                                            self.settings_default_output_format.clone(),
                                        )
                                        .show_ui(ui, |ui| {
                                            for v in [
                                                "default", "pdf2", "pdf", "dvi", "html",
                                                "docbook", "text",
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings_default_output_format == v,
                                                        v,
                                                    )
                                                    .clicked()
                                                {
                                                    self.settings_default_output_format =
                                                        v.to_string();
                                                }
                                            }
                                        });
                                });
                                ui.checkbox(
                                    &mut self.settings_output_sync,
                                    "Synchronize with output (SyncTeX)",
                                );
                                ui.checkbox(
                                    &mut self.settings_shell_escape,
                                    "Allow running external programs (shell escape)",
                                );
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("HTML math output:");
                                    egui::ComboBox::from_id_salt("html_math_combo")
                                        .selected_text(match self.settings_html_math_output.as_str() {
                                            "1" => "MathML",
                                            "2" => "HTML",
                                            "3" => "Images",
                                            _ => "MathJax (TeX)",
                                        })
                                        .show_ui(ui, |ui| {
                                            for (v, label) in [
                                                ("0", "MathJax (TeX)"),
                                                ("1", "MathML"),
                                                ("2", "HTML"),
                                                ("3", "Images"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings_html_math_output == v,
                                                        label,
                                                    )
                                                    .clicked()
                                                {
                                                    self.settings_html_math_output = v.to_string();
                                                }
                                            }
                                        });
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(
                                        &mut self.settings_html_css_as_file,
                                        "Write CSS as separate file",
                                    );
                                    ui.checkbox(
                                        &mut self.settings_html_be_strict,
                                        "Strict XHTML 1.0",
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label("DocBook table output:");
                                    egui::ComboBox::from_id_salt("docbook_table_combo")
                                        .selected_text(match self.settings_docbook_table_output.as_str() {
                                            "1" => "CALS tables",
                                            "2" => "HTML tables",
                                            _ => "Default",
                                        })
                                        .show_ui(ui, |ui| {
                                            for (v, label) in [
                                                ("0", "Default"),
                                                ("1", "CALS tables"),
                                                ("2", "HTML tables"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings_docbook_table_output == v,
                                                        label,
                                                    )
                                                    .clicked()
                                                {
                                                    self.settings_docbook_table_output = v.to_string();
                                                }
                                            }
                                        });
                                });
                            }
                            10 => {
                                ui.horizontal(|ui| {
                                    ui.label("Default engine");
                                    let before = self.engine;
                                    egui::ComboBox::from_id_salt("engine_combo")
                                        .selected_text(self.engine.label())
                                        .show_ui(ui, |ui| {
                                            for e in [
                                                Engine::Auto,
                                                Engine::PdfLatex,
                                                Engine::XeLatex,
                                                Engine::LuaLatex,
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.engine == e,
                                                        e.label(),
                                                    )
                                                    .clicked()
                                                {
                                                    self.engine = e;
                                                }
                                            }
                                        });
                                    let _ = before;
                                });
                                ui.label("LaTeX preamble:");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.settings_preamble)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_rows(8)
                                        .desired_width(f32::INFINITY),
                                );
                            }
                            11 => {
                                ui.label("Child documents included in output (one per line):");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.settings_includeonly)
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("chapter1.tex"),
                                );
                                ui.label(
                                    RichText::new("Child documents are inserted in the document with Include/Input insets; this list controls LaTeX \\includeonly.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            12 => {
                                ui.label("Available modules (click to add/remove):");
                                let current: Vec<String> = self
                                    .settings_modules
                                    .lines()
                                    .map(|l| l.trim().to_string())
                                    .filter(|l| !l.is_empty())
                                    .collect();
                                egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        for module in [
                                            "logicalmkup",
                                            "theorems-ams",
                                            "theorems-ams-extended",
                                            "theorems-starred",
                                            "theorems-numbered",
                                            "enumitem",
                                            "foottoenote",
                                            "hanging",
                                            "initials",
                                            "lettrine",
                                            "linguistics",
                                            "multicol",
                                            "multilingual-captions",
                                            "pdfpages",
                                            "shapepar",
                                            "tcolorbox",
                                            "variable-width-table",
                                            "varwidth",
                                            "xcolor",
                                            "acronym",
                                            "customHeadersFooters",
                                            "deleted-footnote",
                                        ] {
                                            let present = current.iter().any(|c| c == module);
                                            if ui
                                                .selectable_label(present, module)
                                                .clicked()
                                            {
                                                let mut list = current.clone();
                                                if present {
                                                    list.retain(|m| m != module);
                                                } else {
                                                    list.push(module.to_string());
                                                }
                                                self.settings_modules = list.join("\n");
                                            }
                                        }
                                    });
                                });
                                ui.label("Layout modules (one name per line):");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.settings_modules)
                                        .desired_rows(6)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("logicalmkup\ntheorems-ams"),
                                );
                                ui.label(
                                    RichText::new("Module names are stored in the document header's \\begin_modules block. Custom layouts and commands can be defined in the Local Layout tab.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            13 => {
                                ui.label("Local layout definition:");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.settings_local_layout)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_rows(10)
                                        .desired_width(f32::INFINITY),
                                );
                            }
                            14 => {
                                egui::Grid::new("colors_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        for (label, value) in [
                                            ("Main text", &mut self.settings_color_font),
                                            ("Greyed-out notes", &mut self.settings_color_note),
                                            ("Page background", &mut self.settings_color_background),
                                            ("Shaded box background", &mut self.settings_color_box),
                                        ] {
                                            ui.label(label);
                                            ui.add(
                                                egui::TextEdit::singleline(value)
                                                    .desired_width(160.0)
                                                    .hint_text("#rrggbb"),
                                            );
                                            ui.end_row();
                                        }
                                    });
                            }
                            15 => {
                                ui.checkbox(&mut self.settings_tracking_changes, "Track changes");
                                ui.checkbox(
                                    &mut self.settings_output_changes,
                                    "Show changes in output",
                                );
                                ui.label(
                                    RichText::new("Tracking flags are stored in the header and round-trip; change decoration UI is limited.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            16 => {
                                ui.checkbox(&mut self.settings_use_indices, "Use multiple indexes");
                                ui.label(
                                    RichText::new("Index entries and print-index insets are inserted from Insert → Field.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            17 => {
                                ui.checkbox(&mut self.settings_hyperref, "Use hyperref");
                                ui.checkbox(&mut self.settings_refstyle, "Use refstyle");
                                ui.checkbox(
                                    &mut self.settings_formatted_ref,
                                    "Use formatted references",
                                );
                            }
                            18 => {
                                ui.horizontal(|ui| {
                                    ui.label("Float placement:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.settings_float_placement)
                                            .desired_width(180.0)
                                            .hint_text("document, top, bottom, here"),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Float alignment:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.settings_float_alignment)
                                            .desired_width(180.0)
                                            .hint_text("document, left, center, right"),
                                    );
                                });
                            }
                            19 => {
                                ui.label("Global listings parameters:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.settings_listings_params)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("basicstyle=\\ttfamily, breaklines=true"),
                                );
                                ui.checkbox(&mut self.settings_use_minted, "Use minted package");
                            }
                            20 => {
                                ui.label("Custom bullet definitions (raw header lines):");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.settings_bullets)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("\\bulletLaTeX 0 \"•\""),
                                );
                            }
                            21 => {
                                let mut remove_idx: Option<usize> = None;
                                for (i, (name, selected)) in
                                    self.settings_branches.iter_mut().enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(selected, name.as_str());
                                        if ui.small_button("Remove").clicked() {
                                            remove_idx = Some(i);
                                        }
                                    });
                                }
                                if let Some(i) = remove_idx {
                                    self.settings_branches.remove(i);
                                }
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.settings_new_branch)
                                            .desired_width(160.0)
                                            .hint_text("new branch name"),
                                    );
                                    if ui.button("Add").clicked() {
                                        let name = self.settings_new_branch.trim().to_string();
                                        if !name.is_empty()
                                            && !self
                                                .settings_branches
                                                .iter()
                                                .any(|(n, _)| *n == name)
                                        {
                                            self.settings_branches.push((name, true));
                                            self.settings_new_branch.clear();
                                        }
                                    }
                                });
                            }
                            _ => {}
                        }
                        ui.add_space(8.0);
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
                        ui.horizontal(|ui| {
                            ui.label("Label (optional):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.math_label)
                                    .desired_width(220.0)
                                    .hint_text("eq:energy"),
                            );
                        });
                        ui.add_space(4.0);
                        crate::math_render::preview(ui, &self.formula_text, &self.palette);
                        ui.add_space(4.0);
                        ui.label(if *display { if is_edit { "Displayed formula (\\[...\\])" } else { "Inserted as a displayed formula \\[...\\]." } } else if is_edit { "Inline formula ($...$)" } else { "Inserted inline as $...$." });
                        ui.label(RichText::new("A label is written as \\label{...} inside the formula and can be referenced with the (reference) — equation format (\\eqref).").small().color(self.palette.muted));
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
                        egui::Grid::new("table_insert_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Number of rows:");
                                ui.add(egui::DragValue::new(&mut self.table_rows).range(1..=50));
                                ui.end_row();
                                ui.label("Number of columns:");
                                ui.add(egui::DragValue::new(&mut self.table_cols).range(1..=20));
                                ui.end_row();
                                ui.label("Alignment:");
                                ui.horizontal(|ui| {
                                    for (value, label) in [
                                        ("left", "Left"),
                                        ("center", "Center"),
                                        ("right", "Right"),
                                        ("block", "Justified"),
                                        ("decimal", "At decimal separator"),
                                    ] {
                                        if ui
                                            .selectable_label(self.table_align == value, label)
                                            .clicked()
                                        {
                                            self.table_align = value.to_string();
                                        }
                                    }
                                });
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "The table is inserted as a Tabular inset. After insertion, click a cell to edit it, insert math with Ctrl+M, and use the buttons under the table to add/remove rows and columns.",
                            )
                            .small()
                            .color(self.palette.muted),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::TableSettings => {
                        ui.set_min_width(500.0);
                        ui.horizontal(|ui| {
                            for (i, label) in ["Table", "Column & Cell", "Longtable Rows"].iter().enumerate() {
                                if ui
                                    .selectable_label(self.table_settings_tab == i as u8, *label)
                                    .clicked()
                                {
                                    self.table_settings_tab = i as u8;
                                }
                            }
                        });
                        ui.separator();
                        match self.table_settings_tab {
                            0 => {
                                egui::Grid::new("table_settings_general")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Vertical alignment");
                                        egui::ComboBox::from_id_salt("tbl_valign_combo")
                                            .selected_text(self.table_settings_valign.clone())
                                            .show_ui(ui, |ui| {
                                                for v in ["top", "middle", "bottom"] {
                                                    if ui
                                                        .selectable_label(self.table_settings_valign == v, v)
                                                        .clicked()
                                                    {
                                                        self.table_settings_valign = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Rotate table (degrees)");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.table_settings_rotate)
                                                .desired_width(80.0)
                                                .hint_text("0, 90, -90, 180"),
                                        );
                                        ui.end_row();
                                    });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.table_settings_booktabs, "Booktabs style");
                                    ui.checkbox(&mut self.table_settings_longtable, "Multi-page table (longtable)");
                                });
                            }
                            1 => {
                                ui.label("Selected column:");
                                ui.checkbox(&mut self.table_settings_varwidth, "Variable width (X column, tabularx)");
                                ui.horizontal(|ui| {
                                    ui.label("Fixed width:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.table_settings_col_width)
                                            .desired_width(100.0)
                                            .hint_text("2cm, 0pt"),
                                    );
                                });
                                ui.separator();
                                ui.label("Selected cell:");
                                egui::Grid::new("table_settings_cell_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Alignment");
                                        egui::ComboBox::from_id_salt("tbl_cell_align_combo")
                                            .selected_text(self.table_settings_cell_align.clone())
                                            .show_ui(ui, |ui| {
                                                for v in ["left", "center", "right", "block", "decimal"] {
                                                    if ui
                                                        .selectable_label(self.table_settings_cell_align == v, v)
                                                        .clicked()
                                                    {
                                                        self.table_settings_cell_align = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Vertical alignment");
                                        egui::ComboBox::from_id_salt("tbl_cell_valign_combo")
                                            .selected_text(self.table_settings_cell_valign.clone())
                                            .show_ui(ui, |ui| {
                                                for v in ["top", "middle", "bottom"] {
                                                    if ui
                                                        .selectable_label(self.table_settings_cell_valign == v, v)
                                                        .clicked()
                                                    {
                                                        self.table_settings_cell_valign = v.to_string();
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("Rotate cell (degrees)");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.table_settings_cell_rotate)
                                                .desired_width(80.0),
                                        );
                                        ui.end_row();
                                    });
                            }
                            _ => {
                                ui.label("Longtable repeating rows (used when Multi-page table is enabled):");
                                egui::Grid::new("table_settings_longtable_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 5.0])
                                    .show(ui, |ui| {
                                        ui.checkbox(&mut self.table_settings_first_header, "First row is end of first-page header (endfirsthead)");
                                        ui.end_row();
                                        ui.checkbox(&mut self.table_settings_header_row, "First row is end of header on later pages (endhead)");
                                        ui.end_row();
                                        ui.checkbox(&mut self.table_settings_footer_row, "Last row is end of footer (endfoot)");
                                        ui.end_row();
                                        ui.checkbox(&mut self.table_settings_last_footer, "Last row is end of last-page footer (endlastfoot)");
                                        ui.end_row();
                                    });
                                ui.label(
                                    RichText::new("Use the inline table controls below a table to mark a specific row as a header/footer boundary.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Apply").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Graphics => {
                        let name = self.graphics_name.trim().to_string();
                        if !name.is_empty() && !self.image_textures.contains_key(&name) {
                            self.ensure_image_loaded(ctx, &name);
                        }
                        let preview_inset = self
                            .graphics_from_fields()
                            .unwrap_or_else(|| GraphicsInset::new(&name));
                        let texture = if name.is_empty() {
                            None
                        } else {
                            self.graphics_texture_for(
                                &name,
                                preview_inset.has_flag("darkModeSensitive"),
                                self.palette.dark,
                            )
                        };
                        let existing_groups = self.document_graphics_groups();
                        crate::graphics::preview_card(
                            ui,
                            &preview_inset,
                            texture,
                            &self.palette,
                        );
                        let dims = crate::graphics::image_dimensions(&name);
                        let info = match dims {
                            Some((w, h)) => format!(
                                "{name}  ·  {w} × {h} px  ·  displayed {} × {}",
                                trim_number(crate::graphics::display_size_em(&preview_inset).0 * 12.8),
                                trim_number(crate::graphics::display_size_em(&preview_inset).1 * 12.8)
                            ),
                            None if name.is_empty() => "Choose an image file to insert.".to_string(),
                            None if !name.is_empty() => {
                                format!("{name}  ·  preview unavailable (file missing or not a raster image)")
                            }
                            None => String::new(),
                        };
                        ui.label(RichText::new(info).small().color(self.palette.muted));
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            for (idx, label) in [
                                "Graphics",
                                "Coordinates & Clipping",
                                "LaTeX & Editor Options",
                            ]
                            .iter()
                            .enumerate()
                            {
                                let selected = self.graphics_tab == idx as u8;
                                if ui.selectable_label(selected, *label).clicked() {
                                    self.graphics_tab = idx as u8;
                                }
                            }
                        });
                        ui.separator();
                        match self.graphics_tab {
                            0 => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("File").strong());
                                    if ui.button("Browse…").clicked() {
                                        self.backend.request_image(ctx);
                                    }
                                    if ui.button("Edit Externally").clicked() {
                                        let name = self.graphics_name.trim().to_string();
                                        if name.is_empty() {
                                            self.status = "No image file selected".to_string();
                                        } else {
                                            let path = self
                                                .path
                                                .as_deref()
                                                .and_then(std::path::Path::parent)
                                                .map(|dir| dir.join(&name))
                                                .unwrap_or_else(|| std::path::PathBuf::from(&name));
                                            let s = path.to_string_lossy().to_string();
                                            self.backend.open_external_path(&s);
                                            self.status = format!("Opened {s} externally");
                                        }
                                    }
                                    if ui
                                        .button("Convert to PNG")
                                        .on_hover_text("Decode the image and save a PNG copy for preview and portable export")
                                        .clicked()
                                    {
                                        let name = self.graphics_name.trim().to_string();
                                        if name.is_empty() {
                                            self.status = "No image file selected".to_string();
                                        } else {
                                            let bytes = self
                                                .image_assets
                                                .get(&name)
                                                .cloned()
                                                .or_else(|| self.backend.read_asset(&name))
                                                .or_else(|| {
                                                    let path = self
                                                        .path
                                                        .as_deref()
                                                        .and_then(std::path::Path::parent)
                                                        .map(|dir| dir.join(&name))
                                                        .unwrap_or_else(|| {
                                                            std::path::PathBuf::from(&name)
                                                        });
                                                    self.backend
                                                        .read_binary_file(&path.to_string_lossy())
                                                });
                                            match bytes {
                                                Some(bytes) => match image::load_from_memory(&bytes) {
                                                    Ok(img) => {
                                                        let mut out = std::io::Cursor::new(Vec::new());
                                                        if img
                                                            .write_to(&mut out, image::ImageFormat::Png)
                                                            .is_ok()
                                                        {
                                                            let png = out.into_inner();
                                                            let stem = name
                                                                .rsplit_once('.')
                                                                .map(|(s, _)| s)
                                                                .unwrap_or(&name);
                                                            let new_name = format!("{stem}.png");
                                                            self.image_assets
                                                                .insert(new_name.clone(), png.clone());
                                                            self.backend.store_asset(&new_name, &png);
                                                            self.graphics_name = new_name.clone();
                                                            self.status = format!(
                                                                "Converted image saved as {new_name}"
                                                            );
                                                        } else {
                                                            self.status = "PNG encoding failed".to_string();
                                                        }
                                                    }
                                                    Err(e) => {
                                                        self.status =
                                                            format!("Could not decode image: {e}");
                                                    }
                                                },
                                                None => {
                                                    self.status =
                                                        "Image bytes are not available to convert".to_string();
                                                }
                                            }
                                        }
                                    }
                                });
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.graphics_name)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("path relative to the document, e.g. images/plot.png"),
                                );
                                ui.add_space(4.0);
                                egui::Grid::new("graphics_size_grid")
                                    .num_columns(3)
                                    .spacing([8.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Scale (%):");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_scale)
                                                .desired_width(110.0),
                                        );
                                        ui.label("100 = natural size");
                                        ui.end_row();
                                        ui.label("Width:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_width)
                                                .desired_width(110.0)
                                                .hint_text("auto"),
                                        );
                                        ui.label("e.g. 50col%, 100col%, 4cm");
                                        ui.end_row();
                                        ui.label("Height:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_height)
                                                .desired_width(110.0)
                                                .hint_text("auto"),
                                        );
                                        ui.label("e.g. 5cm, 50col%");
                                        ui.end_row();
                                    });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.graphics_keep_aspect, "Maintain aspect ratio")
                                        .on_hover_text("Scale down to fit within both width and height without distortion");
                                    ui.checkbox(
                                        &mut self.graphics_scale_before_rotation,
                                        "Rotate after scaling",
                                    )
                                    .on_hover_text("Scale first, then rotate (scaleBeforeRotation)");
                                });
                                ui.add_space(4.0);
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("Rotation angle:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.graphics_rotate)
                                            .desired_width(70.0),
                                    );
                                    ui.label("° (counter-clockwise)");
                                    ui.label("Origin:");
                                    egui::ComboBox::from_id_salt("graphics_origin_combo")
                                        .selected_text(crate::graphics::rotate_origin_ui_label(
                                            &self.graphics_origin,
                                        ))
                                        .show_ui(ui, |ui| {
                                            for (value, label) in crate::graphics::rotate_origins() {
                                                if ui
                                                    .selectable_label(
                                                        self.graphics_origin == *value,
                                                        *label,
                                                    )
                                                    .clicked()
                                                {
                                                    self.graphics_origin = (*value).to_string();
                                                }
                                            }
                                        });
                                });
                            }
                            1 => {
                                ui.label("Image coordinates (Bounding box in LaTeX big points, bp):");
                                egui::Grid::new("graphics_bbox_grid")
                                    .num_columns(4)
                                    .spacing([8.0, 6.0])
                                    .show(ui, |ui| {
                                        ui.label("Lower left x:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_bbox[0])
                                                .desired_width(70.0),
                                        );
                                        ui.label("Lower left y:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_bbox[1])
                                                .desired_width(70.0),
                                        );
                                        ui.end_row();
                                        ui.label("Upper right x:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_bbox[2])
                                                .desired_width(70.0),
                                        );
                                        ui.label("Upper right y:");
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.graphics_bbox[3])
                                                .desired_width(70.0),
                                        );
                                        ui.end_row();
                                    });
                                ui.horizontal(|ui| {
                                    if ui.button("Get from File").clicked() {
                                        let dims = if name.is_empty() {
                                            None
                                        } else {
                                            crate::graphics::image_dimensions(&name)
                                        };
                                        if let Some(bb) = crate::graphics::bbox_from_dimensions(dims) {
                                            self.graphics_bbox = crate::graphics::parse_bbox(&bb);
                                            self.status = "Bounding box read from image size".to_string();
                                        } else {
                                            self.status = "Cannot read a bounding box for this format; enter it manually or use LaTeX/PDF preview tools".to_string();
                                        }
                                    }
                                    ui.label(
                                        RichText::new("Get from File fills the box from the raster size.")
                                            .small()
                                            .color(self.palette.muted),
                                    );
                                });
                                ui.checkbox(&mut self.graphics_clip, "Clip to bounding box")
                                    .on_hover_text("Print only the image region inside these coordinates");
                                ui.label(
                                    RichText::new("Normally you can leave the box at 0 and let LaTeX use the file's natural bounding box.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            _ => {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.graphics_draft, "Draft mode")
                                        .on_hover_text("Show only a frame of the image size in the output");
                                    ui.checkbox(
                                        &mut self.graphics_dark_mode_sensitive,
                                        "Invert colors in dark mode",
                                    )
                                    .on_hover_text("Invert the preview when the dark editor theme is active");
                                });
                                ui.add_space(4.0);
                                ui.label("LaTeX options:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.graphics_special)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("extra key=value options, e.g. trim=1cm 0 0 0, height=2.5in"),
                                );
                                ui.add_space(4.0);
                                ui.label("Assigned to group:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.graphics_group)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("optional group name (groupId)"),
                                )
                                .on_hover_text("Images in one group share their settings");
                                if !existing_groups.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.label("Existing groups:");
                                        egui::ComboBox::from_id_salt("graphics_group_combo")
                                            .selected_text(if self.graphics_group.is_empty() {
                                                "(none)".to_string()
                                            } else {
                                                self.graphics_group.clone()
                                            })
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(
                                                        self.graphics_group.is_empty(),
                                                        "(none)",
                                                    )
                                                    .clicked()
                                                {
                                                    self.graphics_group.clear();
                                                }
                                                for group in &existing_groups {
                                                    if ui
                                                        .selectable_label(
                                                            self.graphics_group == *group,
                                                            group,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.graphics_group = group.clone();
                                                    }
                                                }
                                            });
                                    });
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("Screen display scale (%):");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.graphics_lyxscale)
                                            .desired_width(70.0),
                                    )
                                    .on_hover_text("Only affects the preview inside the editor; the LaTeX output is unchanged");
                                });
                            }
                        }
                        ui.add_space(8.0);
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
                        if self.label_target.is_some() {
                            ui.label("Edit existing label:");
                        } else {
                            ui.label("Label name:");
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.label_name)
                                .desired_width(260.0)
                                .hint_text("sec:intro"),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                        ui.separator();
                        ui.label("Labels in this document:");
                        let labels = self.document_labels();
                        let mut goto: Option<String> = None;
                        let mut copy_ref: Option<String> = None;
                        let mut edit: Option<(String, Vec<usize>, usize)> = None;
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            if labels.is_empty() {
                                ui.label(
                                    RichText::new("No labels yet.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            for label in &labels {
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(self.label_name == *label, label).clicked() {
                                        self.label_name = label.clone();
                                    }
                                    if ui.small_button("Go to").clicked() {
                                        goto = Some(label.clone());
                                    }
                                    if ui.small_button("Copy as Reference").clicked() {
                                        copy_ref = Some(label.clone());
                                    }
                                    if ui.small_button("Edit name").clicked() {
                                        if let Some(path) = self.find_label_path(label) {
                                            let idx = self
                                                .block(&path)
                                                .and_then(|b| {
                                                    b.runs.iter().position(|r| matches!(r, Inline::Command(c) if c.kind == "label" && c.unquoted("name").as_deref() == Some(label.as_str())))
                                                })
                                                .unwrap_or(0);
                                            edit = Some((label.clone(), path, idx));
                                        }
                                    }
                                });
                            }
                        });
                        if let Some(label) = goto {
                            if let Some(path) = self.find_label_path(&label) {
                                self.selected = Some(path.clone());
                                self.scroll_to = Some(path);
                                self.selected_cell = None;
                                self.dialog = None;
                                self.status = format!("Jumped to label {label}");
                            }
                        }
                        if let Some(label) = copy_ref {
                            self.ref_name = label;
                            self.ref_format = "ref".to_string();
                            self.ref_filter.clear();
                            self.label_target = None;
                            self.dialog = Some(DialogKind::Reference);
                        }
                        if let Some((label, path, idx)) = edit {
                            self.label_name = label;
                            self.label_target = Some((path, idx));
                        }
                    }
                    DialogKind::Reference => {
                        ui.label("Reference target:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ref_name)
                                .desired_width(f32::INFINITY)
                                .hint_text("label name"),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Format:");
                            egui::ComboBox::from_id_salt("ref_format_combo")
                                .selected_text(match self.ref_format.as_str() {
                                    "ref" => "reference",
                                    "eqref" => "(reference) — equation",
                                    "pageref" => "page",
                                    "vpageref" => "on page <page>",
                                    "vref" => "reference on page <page>",
                                    "formatted" => "Formatted reference",
                                    "nameref" => "Textual reference",
                                    "labelonly" => "Label only",
                                    "prettyref" => "prettyref",
                                    _ => "reference",
                                })
                                .show_ui(ui, |ui| {
                                    for (value, label) in [
                                        ("ref", "reference"),
                                        ("eqref", "(reference) — equation"),
                                        ("pageref", "page"),
                                        ("vpageref", "on page <page>"),
                                        ("vref", "reference on page <page>"),
                                        ("formatted", "Formatted reference"),
                                        ("nameref", "Textual reference"),
                                        ("labelonly", "Label only"),
                                        ("prettyref", "prettyref"),
                                    ] {
                                        if ui
                                            .selectable_label(self.ref_format == value, label)
                                            .clicked()
                                        {
                                            self.ref_format = value.to_string();
                                        }
                                    }
                                });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.ref_plural, "Plural");
                            ui.checkbox(&mut self.ref_caps, "Capitalized");
                            ui.checkbox(&mut self.ref_noprefix, "No Prefix")
                                .on_hover_text("Do not output the part of the label before ':'");
                            ui.checkbox(&mut self.ref_nolink, "No Hyperlink");
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Sort:");
                            for (value, label) in [("none", "Document order"), ("alpha", "Alphabetical")] {
                                if ui
                                    .selectable_label(self.ref_sort == value, label)
                                    .clicked()
                                {
                                    self.ref_sort = value.to_string();
                                }
                            }
                            ui.checkbox(&mut self.ref_group, "Group by prefix");
                            ui.checkbox(&mut self.ref_in_buffer, "In buffer only");
                        });
                        ui.horizontal(|ui| {
                            ui.label("Filter:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ref_filter)
                                    .desired_width(150.0)
                                    .hint_text("filter labels"),
                            );
                            if ui.button("Go to Label").clicked() {
                                let name = self.ref_name.trim().to_string();
                                if let Some(path) = self.find_label_path(&name) {
                                    self.selected = Some(path.clone());
                                    self.scroll_to = Some(path);
                                    self.selected_cell = None;
                                    self.status = format!("Jumped to label {name}");
                                } else {
                                    self.status = format!("Label {name} not found");
                                }
                            }
                        });
                        let labels = self.document_labels();
                        let filter = self.ref_filter.trim().to_lowercase();
                        let mut filtered: Vec<String> = labels
                            .into_iter()
                            .filter(|l| filter.is_empty() || l.to_lowercase().contains(&filter))
                            .collect();
                        if self.ref_sort == "alpha" {
                            filtered.sort_by_key(|l| l.to_lowercase());
                        }
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No matching labels. Insert a Label first or clear the filter.")
                                    .small()
                                    .color(self.palette.muted),
                            );
                        } else if self.ref_group {
                            let mut groups: Vec<(String, Vec<String>)> = Vec::new();
                            for name in filtered {
                                let prefix = name
                                    .split_once(':')
                                    .map(|(p, _)| p.to_string())
                                    .unwrap_or_default();
                                if let Some((_, list)) = groups.iter_mut().find(|(g, _)| *g == prefix) {
                                    list.push(name);
                                } else {
                                    groups.push((prefix, vec![name]));
                                }
                            }
                            ui.label(format!(
                                "Available Labels by prefix ({len}):",
                                len = groups.iter().map(|(_, l)| l.len()).sum::<usize>()
                            ));
                            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                for (prefix, list) in groups {
                                    let title = if prefix.is_empty() {
                                        "(no prefix)".to_string()
                                    } else {
                                        format!("{prefix}:")
                                    };
                                    ui.label(RichText::new(title).strong().small());
                                    for name in list {
                                        if ui
                                            .selectable_label(self.ref_name == name, &name)
                                            .clicked()
                                        {
                                            self.ref_name = name;
                                        }
                                    }
                                }
                            });
                        } else {
                            ui.label(format!("Available Labels ({}):", filtered.len()));
                            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                for name in filtered {
                                    if ui
                                        .selectable_label(self.ref_name == name, &name)
                                        .clicked()
                                    {
                                        self.ref_name = name;
                                    }
                                }
                            });
                        }
                        ui.add_space(4.0);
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
                        ui.label("Citation key(s) (comma separated for multiple):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.cite_key)
                                .desired_width(f32::INFINITY)
                                .hint_text("key1, key2"),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Citation command:");
                            egui::ComboBox::from_id_salt("citation_cmd_combo")
                                .selected_text(self.citation_command.clone())
                                .show_ui(ui, |ui| {
                                    for value in [
                                        "cite",
                                        "citep",
                                        "citet",
                                        "citealt",
                                        "citealp",
                                        "citeauthor",
                                        "citeyear",
                                        "citeyearpar",
                                        "autocite",
                                        "textcite",
                                        "parencite",
                                    ] {
                                        if ui
                                            .selectable_label(
                                                self.citation_command == value,
                                                value,
                                            )
                                            .clicked()
                                        {
                                            self.citation_command = value.to_string();
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Text before:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.citation_before)
                                    .desired_width(120.0)
                                    .hint_text("e.g. see"),
                            );
                            ui.label("Text after:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.citation_after)
                                    .desired_width(120.0)
                                    .hint_text("e.g. p. 42"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Pre-text list:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.citation_pretextlist)
                                    .desired_width(110.0)
                                    .hint_text("key1:text, key2:text"),
                            );
                            ui.label("Post-text list:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.citation_posttextlist)
                                    .desired_width(110.0)
                                    .hint_text("key1:text, key2:text"),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.citation_literal, "Literal");
                            ui.checkbox(&mut self.citation_force_upper, "Force upper case")
                                .on_hover_text("Force upper case in names (\"Del Piero\", not \"del Piero\")");
                            ui.checkbox(&mut self.citation_all_authors, "All authors")
                                .on_hover_text("Always list all authors rather than using \"et al.\"");
                        });
                        let selected: Vec<String> = self
                            .cite_key
                            .split(',')
                            .map(|k| k.trim().to_string())
                            .filter(|k| !k.is_empty())
                            .collect();
                        if !selected.is_empty() {
                            ui.label(format!("Selected Citations ({}):", selected.len()));
                            let mut current = selected.clone();
                            let mut changed = false;
                            for idx in 0..selected.len() {
                                ui.horizontal(|ui| {
                                    ui.label(&selected[idx]);
                                    if ui
                                        .add_enabled(idx > 0, egui::Button::new("↑").small())
                                        .on_hover_text("Move up")
                                        .clicked()
                                    {
                                        current.swap(idx, idx - 1);
                                        changed = true;
                                    }
                                    if ui
                                        .add_enabled(
                                            idx + 1 < selected.len(),
                                            egui::Button::new("↓").small(),
                                        )
                                        .on_hover_text("Move down")
                                        .clicked()
                                    {
                                        current.swap(idx, idx + 1);
                                        changed = true;
                                    }
                                    if ui.small_button("Remove").clicked() {
                                        current.remove(idx);
                                        changed = true;
                                    }
                                });
                            }
                            if changed {
                                self.cite_key = current.join(", ");
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label("Filter:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.citation_filter)
                                    .desired_width(150.0)
                                    .hint_text("filter keys"),
                            );
                        });
                        let keys = self.citation_keys();
                        let filter = self.citation_filter.trim().to_lowercase();
                        let filtered: Vec<String> = keys
                            .into_iter()
                            .filter(|k| filter.is_empty() || k.to_lowercase().contains(&filter))
                            .collect();
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No .bib keys found for the referenced bibliography files.")
                                    .small()
                                    .color(self.palette.muted),
                            );
                        } else {
                            ui.label(format!("Available Citations ({}):", filtered.len()));
                            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                                for key in filtered {
                                    let active = self
                                        .cite_key
                                        .split(',')
                                        .any(|k| k.trim() == key);
                                    if ui.selectable_label(active, &key).clicked() {
                                        let mut current: Vec<String> = self
                                            .cite_key
                                            .split(',')
                                            .map(|k| k.trim().to_string())
                                            .filter(|k| !k.is_empty())
                                            .collect();
                                        if let Some(pos) = current.iter().position(|k| *k == key) {
                                            current.remove(pos);
                                        } else {
                                            current.push(key);
                                        }
                                        self.cite_key = current.join(", ");
                                    }
                                }
                            });
                        }
                        ui.add_space(4.0);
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
                        ui.label("Include type:");
                        ui.horizontal_wrapped(|ui| {
                            for (value, label, tip) in [
                                ("include", "Include", "\\include{file} — starts a new page"),
                                ("input", "Input", "\\input{file} — plain input at the current position"),
                                ("verbatiminput", "Verbatim", "\\verbatiminput{file} — verbatim file contents"),
                                ("verbatiminput*", "Verbatim*", "\\verbatiminput*{file} — verbatim, spaces shown"),
                                ("lstinputlisting", "Program Listing", "\\lstinputlisting{file} — syntax-highlighted listing"),
                            ] {
                                if ui
                                    .selectable_label(self.include_kind == value, label)
                                    .on_hover_text(tip)
                                    .clicked()
                                {
                                    self.include_kind = value.to_string();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Filename to include (relative to the document):");
                            if ui.button("Browse…").clicked() {
                                self.backend.request_include_file(ctx);
                            }
                            if ui.button("Edit Externally").clicked() {
                                let name = self.include_name.trim().to_string();
                                if name.is_empty() {
                                    self.status = "No include file selected".to_string();
                                } else {
                                    let path = self
                                        .path
                                        .as_deref()
                                        .and_then(std::path::Path::parent)
                                        .map(|dir| dir.join(&name))
                                        .unwrap_or_else(|| std::path::PathBuf::from(&name));
                                    let path_str = path.to_string_lossy().to_string();
                                    self.backend.open_external_path(&path_str);
                                    self.status = format!("Opened {path_str} externally");
                                }
                            }
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.include_name)
                                .desired_width(f32::INFINITY)
                                .hint_text("chapter1.tex"),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .checkbox(&mut self.include_bypass_validation, "Bypass validation")
                                .changed()
                            {}
                            ui.checkbox(&mut self.include_mark_spaces, "Mark spaces in output")
                                .on_hover_text("Use verbatiminput* for verbatim input");
                        });
                        if self.include_kind == "lstinputlisting" {
                            ui.label("Listing parameters (optional):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.include_listparams)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("language=Python, caption={Example}, label=lst:example"),
                            );
                        }
                        ui.checkbox(&mut self.include_preview, "Show preview")
                            .on_hover_text("Show the beginning of the file as plain text");
                        if self.include_preview {
                            let filename = self.include_name.trim().to_string();
                            let preview = if filename.is_empty() {
                                None
                            } else {
                                self.read_asset_bytes(&filename)
                            };
                            match preview {
                                Some(bytes) => {
                                    let text = String::from_utf8_lossy(&bytes);
                                    let excerpt: String = text.chars().take(2000).collect();
                                    ui.add_space(4.0);
                                    egui::Frame::new()
                                        .fill(self.palette.sunken)
                                        .stroke(egui::Stroke::new(1.0, self.palette.border))
                                        .inner_margin(egui::Margin::same(4))
                                        .show(ui, |ui| {
                                            egui::ScrollArea::vertical()
                                                .max_height(140.0)
                                                .show(ui, |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(excerpt)
                                                                .monospace()
                                                                .size(11.0),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                        });
                                }
                                None if !filename.is_empty() => {
                                    ui.label(
                                        RichText::new("Preview unavailable: file not found in the document folder.")
                                            .small()
                                            .color(self.palette.warn),
                                    );
                                }
                                None => {}
                            }
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Index => {
                        ui.label("Index entry term:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.index_term)
                                .desired_width(f32::INFINITY)
                                .hint_text("e.g. Graphics"),
                        );
                        egui::Grid::new("index_advanced_grid")
                            .num_columns(2)
                            .spacing([10.0, 5.0])
                            .show(ui, |ui| {
                                ui.label("Sort key (as):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.index_sortkey)
                                        .desired_width(220.0)
                                        .hint_text("alternative spelling"),
                                );
                                ui.end_row();
                                ui.label("Subentries (separate with ;):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.index_subentry)
                                        .desired_width(260.0),
                                );
                                ui.end_row();
                                ui.label("See:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.index_see)
                                        .desired_width(220.0),
                                );
                                ui.end_row();
                                ui.label("See also (separate with ;):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.index_seealso)
                                        .desired_width(260.0),
                                );
                                ui.end_row();
                                ui.label("Index list name:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.index_name)
                                        .desired_width(100.0)
                                        .hint_text("idx"),
                                );
                                ui.end_row();
                                ui.label("Page range:");
                                egui::ComboBox::from_id_salt("index_range_combo")
                                    .selected_text(match self.index_range.as_str() {
                                        "start" => "Start page",
                                        "end" => "End page",
                                        _ => "None",
                                    })
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("none", "None"),
                                            ("start", "Start page"),
                                            ("end", "End page"),
                                        ] {
                                            if ui
                                                .selectable_label(self.index_range == v, label)
                                                .clicked()
                                            {
                                                self.index_range = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Page format:");
                                egui::ComboBox::from_id_salt("index_pagefmt_combo")
                                    .selected_text(self.index_pageformat.clone())
                                    .show_ui(ui, |ui| {
                                        for v in [
                                            "default", "textbf", "textit", "emph",
                                        ] {
                                            if ui
                                                .selectable_label(
                                                    self.index_pageformat == v,
                                                    v,
                                                )
                                                .clicked()
                                            {
                                                self.index_pageformat = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                            });
                        ui.label(
                            RichText::new("Subentries create nested index entries; See/See also use the makeidx command syntax (|see{...}, |seealso{...}).")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::IndexPrint { nomenclature } => {
                        if *nomenclature {
                            ui.label("Nomenclature list width:");
                            egui::ComboBox::from_id_salt("nomencl_width_combo")
                                .selected_text(match self.nomencl_print_width_mode.as_str() {
                                    "custom" => "Custom width",
                                    "auto" => "Auto (widest label)",
                                    _ => "Default",
                                })
                                .show_ui(ui, |ui| {
                                    for (v, label) in [
                                        ("default", "Default"),
                                        ("auto", "Auto (widest label)"),
                                        ("custom", "Custom width"),
                                    ] {
                                        if ui
                                            .selectable_label(
                                                self.nomencl_print_width_mode == v,
                                                label,
                                            )
                                            .clicked()
                                        {
                                            self.nomencl_print_width_mode = v.to_string();
                                        }
                                    }
                                });
                            if self.nomencl_print_width_mode == "custom" {
                                ui.horizontal(|ui| {
                                    ui.label("Width:");
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.nomencl_print_width,
                                        )
                                        .desired_width(100.0)
                                        .hint_text("3cm"),
                                    );
                                });
                            }
                        } else {
                            ui.label("Index list name (idx = default index):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.index_print_name)
                                    .desired_width(140.0),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Nomenclature => {
                        ui.label("Symbol:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.nomencl_symbol)
                                .desired_width(f32::INFINITY)
                                .hint_text(r"e.g. $\alpha$"),
                        );
                        ui.label("Description:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.nomencl_description)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Sort key (prefix):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.nomencl_prefix)
                                    .desired_width(140.0),
                            );
                            ui.checkbox(&mut self.nomencl_literal, "Literal symbol (no LaTeX processing)");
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
                    DialogKind::Space => {
                        ui.label("Space type:");
                        egui::ComboBox::from_id_salt("space_kind_combo")
                            .width(260.0)
                            .selected_text(space_label(&self.space_kind))
                            .show_ui(ui, |ui| {
                                for (value, label) in SPACE_KINDS {
                                    if ui
                                        .selectable_label(self.space_kind == *value, *label)
                                        .clicked()
                                    {
                                        self.space_kind = (*value).to_string();
                                    }
                                }
                            });
                        if self.space_kind.contains("hspace") {
                            ui.horizontal(|ui| {
                                ui.label("Length:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.space_length)
                                        .desired_width(100.0)
                                        .hint_text("1em, 2cm, \\fill"),
                                );
                            });
                        }
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Box => {
                        ui.label("Box type:");
                        ui.horizontal(|ui| {
                            for (value, label) in [
                                ("Frameless", "Frameless"),
                                ("Boxed", "Simple frame"),
                                ("Framed", "Simple frame, page breaks"),
                                ("ovalbox", "Oval, thin"),
                                ("Ovalbox", "Oval, thick"),
                                ("Shadowbox", "Drop shadow"),
                                ("Shaded", "Shaded background"),
                                ("Doublebox", "Double frame"),
                            ] {
                                if ui
                                    .selectable_label(self.box_kind == value, label)
                                    .clicked()
                                {
                                    self.box_kind = value.to_string();
                                }
                            }
                        });
                        egui::Grid::new("box_size_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Width:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_width)
                                        .desired_width(120.0)
                                        .hint_text("100col%, 5cm"),
                                );
                                ui.end_row();
                                ui.label("Height:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_height)
                                        .desired_width(120.0)
                                        .hint_text("1in, auto"),
                                );
                                ui.end_row();
                                ui.label("Inner box:");
                                egui::ComboBox::from_id_salt("box_inner_combo")
                                    .selected_text(match self.box_inner.as_str() {
                                        "parbox" => "Parbox",
                                        "minipage" => "Minipage",
                                        _ => "None",
                                    })
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("none", "None"),
                                            ("parbox", "Parbox"),
                                            ("minipage", "Minipage"),
                                        ] {
                                            if ui
                                                .selectable_label(self.box_inner == v, label)
                                                .clicked()
                                            {
                                                self.box_inner = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Horizontal alignment:");
                                egui::ComboBox::from_id_salt("box_align_combo")
                                    .selected_text(match self.box_align.as_str() {
                                        "l" => "Left",
                                        "r" => "Right",
                                        _ => "Center",
                                    })
                                    .show_ui(ui, |ui| {
                                        for (v, label) in
                                            [("l", "Left"), ("c", "Center"), ("r", "Right")]
                                        {
                                            if ui
                                                .selectable_label(self.box_align == v, label)
                                                .clicked()
                                            {
                                                self.box_align = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Vertical alignment:");
                                egui::ComboBox::from_id_salt("box_valign_combo")
                                    .selected_text(match self.box_valign.as_str() {
                                        "t" => "Top",
                                        "b" => "Bottom",
                                        "s" => "Stretch",
                                        _ => "Middle",
                                    })
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("t", "Top"),
                                            ("c", "Middle"),
                                            ("b", "Bottom"),
                                            ("s", "Stretch"),
                                        ] {
                                            if ui
                                                .selectable_label(self.box_valign == v, label)
                                                .clicked()
                                            {
                                                self.box_valign = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Line thickness:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_thickness)
                                        .desired_width(80.0),
                                );
                                ui.end_row();
                                ui.label("Separation:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_separation)
                                        .desired_width(80.0),
                                );
                                ui.end_row();
                                ui.label("Shadow size:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_shadowsize)
                                        .desired_width(80.0),
                                );
                                ui.end_row();
                                ui.label("Frame color:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_framecolor)
                                        .desired_width(100.0),
                                );
                                ui.end_row();
                                ui.label("Background:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.box_backgroundcolor)
                                        .desired_width(100.0)
                                        .hint_text("none, white, blue…"),
                                );
                                ui.end_row();
                            });
                        if self.box_kind == "Boxed" {
                            ui.checkbox(
                                &mut self.box_allow_page_breaks,
                                "Allow page breaks (simple frame, page breaks)",
                            );
                        }
                        ui.label("Content:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.box_content)
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label(
                            RichText::new("Inserts a box with optional size, alignment and decoration.")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::Float => {
                        ui.horizontal(|ui| {
                            ui.label("Float type:");
                            for (value, label) in [("figure", "Figure"), ("table", "Table")] {
                                if ui
                                    .selectable_label(self.float_kind == value, label)
                                    .clicked()
                                {
                                    self.float_kind = value.to_string();
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Placement:");
                            egui::ComboBox::from_id_salt("float_placement_combo")
                                .selected_text(self.float_placement_mode.clone())
                                .show_ui(ui, |ui| {
                                    for v in [
                                        "document", "top", "bottom", "here",
                                        "here_definitely", "page",
                                    ] {
                                        if ui
                                            .selectable_label(
                                                self.float_placement_mode == v,
                                                v,
                                            )
                                            .clicked()
                                        {
                                            self.float_placement_mode = v.to_string();
                                        }
                                    }
                                });
                            ui.label("Alignment:");
                            egui::ComboBox::from_id_salt("float_alignment_combo")
                                .selected_text(self.float_alignment_mode.clone())
                                .show_ui(ui, |ui| {
                                    for v in ["document", "left", "center", "right"] {
                                        if ui
                                            .selectable_label(
                                                self.float_alignment_mode == v,
                                                v,
                                            )
                                            .clicked()
                                        {
                                            self.float_alignment_mode = v.to_string();
                                        }
                                    }
                                });
                            ui.checkbox(&mut self.float_wide, "Span columns");
                            ui.checkbox(&mut self.float_sideways, "Rotate sideways");
                        });
                        ui.label("Content (placed above the caption):");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.float_content)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("e.g. a graphic or table description"),
                        );
                        ui.label("Caption:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.float_caption)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("Figure caption text"),
                        );
                        ui.label(
                            RichText::new("Inserts a float with an optional caption.")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::Note { kind } => {
                        let label = match kind.as_str() {
                            "Foot" => "Footnote text:",
                            "Marginal" => "Marginal note text:",
                            "Note Comment" => "Comment text:",
                            "Note Greyedout" => "Greyed out note text:",
                            _ => "Note text:",
                        };
                        ui.label(label);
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
                    DialogKind::VSpace => {
                        ui.label("Spacing:");
                        egui::ComboBox::from_id_salt("vspace_kind_combo")
                            .width(240.0)
                            .selected_text(match self.vspace_kind.as_str() {
                                "defskip" => "Default skip",
                                "smallskip" => "Small skip",
                                "medskip" => "Medium skip",
                                "bigskip" => "Big skip",
                                "halfline" => "Half line height",
                                "fullline" => "Line height",
                                "vfill" => "Vertical fill",
                                _ => "Custom",
                            })
                            .show_ui(ui, |ui| {
                                for (value, label) in [
                                    ("defskip", "Default skip"),
                                    ("smallskip", "Small skip"),
                                    ("medskip", "Medium skip"),
                                    ("bigskip", "Big skip"),
                                    ("halfline", "Half line height"),
                                    ("fullline", "Line height"),
                                    ("vfill", "Vertical fill"),
                                    ("custom", "Custom"),
                                ] {
                                    if ui
                                        .selectable_label(self.vspace_kind == value, label)
                                        .clicked()
                                    {
                                        self.vspace_kind = value.to_string();
                                    }
                                }
                            });
                        if self.vspace_kind == "custom" {
                            ui.horizontal(|ui| {
                                ui.label("Value:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.vspace_length)
                                        .desired_width(100.0)
                                        .hint_text("1em, 2cm"),
                                );
                            });
                        }
                        ui.checkbox(&mut self.vspace_keep, "Protect")
                            .on_hover_text("Insert the spacing even after a page break");
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Phantom => {
                        ui.label("Phantom type:");
                        ui.horizontal(|ui| {
                            for (value, label) in [
                                ("Phantom", "Phantom"),
                                ("HPhantom", "Horizontal phantom"),
                                ("VPhantom", "Vertical phantom"),
                            ] {
                                if ui
                                    .selectable_label(self.phantom_kind == value, label)
                                    .clicked()
                                {
                                    self.phantom_kind = value.to_string();
                                }
                            }
                        });
                        ui.label("Content:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.phantom_content)
                                .desired_rows(3)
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
                    DialogKind::Line => {
                        egui::Grid::new("line_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Width:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.line_width)
                                        .desired_width(140.0)
                                        .hint_text("100line%, 3cm"),
                                );
                                ui.end_row();
                                ui.label("Height (thickness):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.line_height)
                                        .desired_width(140.0)
                                        .hint_text("1pt"),
                                );
                                ui.end_row();
                                ui.label("Vertical offset:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.line_offset)
                                        .desired_width(140.0)
                                        .hint_text("0.5ex, 0pt"),
                                );
                                ui.end_row();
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
                    DialogKind::TextProperties => {
                        let mut changed = false;
                        ui.label("Apply to the selected text, or the word at the caret:");
                        ui.separator();
                        egui::Grid::new("text_props_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Family");
                                egui::ComboBox::from_id_salt("tp_family")
                                    .selected_text(self.text_family.clone())
                                    .show_ui(ui, |ui| {
                                        for v in ["default", "roman", "sans", "typewriter"] {
                                            if ui
                                                .selectable_label(self.text_family == v, v)
                                                .clicked()
                                            {
                                                self.text_family = v.to_string();
                                                changed = true;
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Series");
                                egui::ComboBox::from_id_salt("tp_series")
                                    .selected_text(self.text_series.clone())
                                    .show_ui(ui, |ui| {
                                        for v in ["default", "bold"] {
                                            if ui
                                                .selectable_label(self.text_series == v, v)
                                                .clicked()
                                            {
                                                self.text_series = v.to_string();
                                                changed = true;
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Shape");
                                egui::ComboBox::from_id_salt("tp_shape")
                                    .selected_text(self.text_shape.clone())
                                    .show_ui(ui, |ui| {
                                        for v in ["default", "up", "italic", "slanted", "smallcaps"] {
                                            if ui
                                                .selectable_label(self.text_shape == v, v)
                                                .clicked()
                                            {
                                                self.text_shape = v.to_string();
                                                changed = true;
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Size");
                                egui::ComboBox::from_id_salt("tp_size")
                                    .selected_text(self.text_size.clone())
                                    .show_ui(ui, |ui| {
                                        for v in [
                                            "default", "tiny", "scriptsize", "footnotesize",
                                            "small", "normal", "large", "larger", "largest",
                                            "huge", "giant",
                                        ] {
                                            if ui
                                                .selectable_label(self.text_size == v, v)
                                                .clicked()
                                            {
                                                self.text_size = v.to_string();
                                                changed = true;
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Color");
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.text_color)
                                            .desired_width(140.0)
                                            .hint_text("red, blue, #008000"),
                                    )
                                    .changed();
                                ui.end_row();
                                ui.label("Language");
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.text_language)
                                            .desired_width(140.0)
                                            .hint_text("default, english, italian…"),
                                    )
                                    .changed();
                                ui.end_row();
                            });
                        ui.horizontal_wrapped(|ui| {
                            changed |= ui.checkbox(&mut self.text_emph, "Emphasis").changed();
                            changed |= ui.checkbox(&mut self.text_noun, "Noun").changed();
                            changed |= ui.checkbox(&mut self.text_underline, "Underline").changed();
                            changed |= ui.checkbox(&mut self.text_strikeout, "Strikeout").changed();
                            changed |= ui
                                .checkbox(&mut self.text_nospellcheck, "Exclude from Spellchecking")
                                .changed();
                        });
                        ui.checkbox(
                            &mut self.text_apply_immediate,
                            "Apply changes immediately",
                        );
                        if self.text_apply_immediate && changed {
                            let fmt = self.text_properties_from_fields();
                            self.apply_char_fmt(&fmt);
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Paragraph => {
                        ui.label("Paragraph alignment and spacing:");
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Alignment:");
                            egui::ComboBox::from_id_salt("para_align_combo")
                                .selected_text(match self.para_align.as_str() {
                                    "left" => "Left",
                                    "center" => "Center",
                                    "right" => "Right",
                                    "justify" => "Justified",
                                    _ => "Paragraph's Default",
                                })
                                .show_ui(ui, |ui| {
                                    for (value, label) in [
                                        ("default", "Paragraph's Default"),
                                        ("justify", "Justified"),
                                        ("left", "Left"),
                                        ("center", "Center"),
                                        ("right", "Right"),
                                    ] {
                                        if ui
                                            .selectable_label(self.para_align == value, label)
                                            .clicked()
                                        {
                                            self.para_align = value.to_string();
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Line spacing:");
                            egui::ComboBox::from_id_salt("para_spacing_combo")
                                .selected_text(match self.para_line_spacing.as_str() {
                                    "single" => "Single",
                                    "onehalf" => "1.5",
                                    "double" => "Double",
                                    "custom" => "Custom",
                                    _ => "Default",
                                })
                                .show_ui(ui, |ui| {
                                    for (value, label) in [
                                        ("default", "Default"),
                                        ("single", "Single"),
                                        ("onehalf", "1.5"),
                                        ("double", "Double"),
                                        ("custom", "Custom"),
                                    ] {
                                        if ui
                                            .selectable_label(
                                                self.para_line_spacing == value,
                                                label,
                                            )
                                            .clicked()
                                        {
                                            self.para_line_spacing = value.to_string();
                                        }
                                    }
                                });
                            if self.para_line_spacing == "custom" {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.para_spacing_value)
                                        .desired_width(80.0)
                                        .hint_text("1.25"),
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Label width:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.para_label_width)
                                    .desired_width(180.0)
                                    .hint_text("empty = layout default"),
                            );
                        });
                        ui.checkbox(&mut self.para_noindent, "Do not indent paragraph");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Info => {
                        ui.label("Information type:");
                        egui::ComboBox::from_id_salt("info_type_combo")
                            .width(260.0)
                            .selected_text(match self.info_type.as_str() {
                                "date" => "Date (Current)",
                                "moddate" => "Date (Last Modification)",
                                "fixdate" => "Date (Fixed)",
                                "time" => "Time (Current)",
                                "modtime" => "Time (Last Modification)",
                                "fixtime" => "Time (Fixed)",
                                "buffer" => "File Name / Class",
                                "vcs" => "Version Control Revision",
                                _ => "Information",
                            })
                            .show_ui(ui, |ui| {
                                for (value, label) in [
                                    ("date", "Date (Current)"),
                                    ("moddate", "Date (Last Modification)"),
                                    ("fixdate", "Date (Fixed)"),
                                    ("time", "Time (Current)"),
                                    ("modtime", "Time (Last Modification)"),
                                    ("fixtime", "Time (Fixed)"),
                                    ("buffer", "File Name / Class"),
                                    ("package", "Package Availability"),
                                    ("textclass", "Text Class Availability"),
                                    ("shortcut", "Keyboard Shortcut"),
                                    ("shortcuts", "Keyboard Shortcuts"),
                                    ("menu", "Menu Location"),
                                    ("icon", "Toolbar Icon"),
                                    ("lyrc", "Preference Setting"),
                                    ("l7n", "Localized String"),
                                    ("vcs", "Version Control Revision"),
                                    ("lyxinfo", "Application Version"),
                                ] {
                                    if ui
                                        .selectable_label(self.info_type == value, label)
                                        .clicked()
                                    {
                                        self.info_type = value.to_string();
                                        self.info_arg = match value {
                                            "buffer" => "name".to_string(),
                                            "time" | "modtime" => "long".to_string(),
                                            "fixdate" | "fixtime" => "ISO".to_string(),
                                            _ => "ISO".to_string(),
                                        };
                                        self.info_format = self.info_arg.clone();
                                    }
                                }
                            });
                        match self.info_type.as_str() {
                            "date" | "moddate" => {
                                ui.label("Date format:");
                                egui::ComboBox::from_id_salt("info_date_format")
                                    .selected_text(self.info_format.clone())
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("ISO", "ISO (YYYY-MM-DD)"),
                                            ("short", "Short"),
                                            ("locshort", "Localized short"),
                                            ("locmedium", "Localized medium"),
                                            ("loclong", "Localized long"),
                                            ("long", "Long"),
                                        ] {
                                            if ui
                                                .selectable_label(self.info_format == v, label)
                                                .clicked()
                                            {
                                                self.info_format = v.to_string();
                                            }
                                        }
                                    });
                            }
                            "time" | "modtime" => {
                                ui.label("Time format:");
                                egui::ComboBox::from_id_salt("info_time_format")
                                    .selected_text(self.info_format.clone())
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("long", "Long (HH:MM:SS)"),
                                            ("short", "Short (HH:MM)"),
                                            ("ISO", "ISO"),
                                        ] {
                                            if ui
                                                .selectable_label(self.info_format == v, label)
                                                .clicked()
                                            {
                                                self.info_format = v.to_string();
                                            }
                                        }
                                    });
                            }
                            "fixdate" | "fixtime" => {
                                ui.label("Fixed value (ISO):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.info_arg)
                                        .desired_width(180.0)
                                        .hint_text("YYYY-MM-DD or HH:MM:SS"),
                                );
                            }
                            "buffer" => {
                                ui.label("Buffer property:");
                                egui::ComboBox::from_id_salt("info_buffer_arg")
                                    .selected_text(self.info_arg.clone())
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("name", "File name with extension"),
                                            ("name-noext", "File name without extension"),
                                            ("path", "File path"),
                                            ("class", "Document class"),
                                        ] {
                                            if ui
                                                .selectable_label(self.info_arg == v, label)
                                                .clicked()
                                            {
                                                self.info_arg = v.to_string();
                                            }
                                        }
                                    });
                            }
                            _ => {
                                ui.label("Argument:");
                                ui.add(egui::TextEdit::singleline(&mut self.info_arg));
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Counter => {
                        ui.horizontal(|ui| {
                            ui.label("Action:");
                            egui::ComboBox::from_id_salt("counter_action_combo")
                                .selected_text(match self.counter_action.as_str() {
                                    "addto" => "Increase by",
                                    "reset" => "Reset to 0",
                                    "save" => "Save current value",
                                    "restore" => "Restore saved value",
                                    _ => "Set to",
                                })
                                .show_ui(ui, |ui| {
                                    for (v, label) in [
                                        ("set", "Set to"),
                                        ("addto", "Increase by"),
                                        ("reset", "Reset to 0"),
                                        ("save", "Save current value"),
                                        ("restore", "Restore saved value"),
                                    ] {
                                        if ui
                                            .selectable_label(self.counter_action == v, label)
                                            .clicked()
                                        {
                                            self.counter_action = v.to_string();
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Counter:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.counter_name)
                                    .desired_width(140.0)
                                    .hint_text("section, figure, equation…"),
                            );
                        });
                        if matches!(self.counter_action.as_str(), "set" | "addto") {
                            ui.horizontal(|ui| {
                                ui.label("Value:");
                                ui.add(egui::TextEdit::singleline(&mut self.counter_value).desired_width(80.0));
                            });
                        }
                        ui.checkbox(&mut self.counter_lyxonly, "Workarea only")
                            .on_hover_text("Change the counter in the editor but do not output LaTeX");
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Branch => {
                        ui.horizontal(|ui| {
                            ui.label("Branch:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.branch_name)
                                    .desired_width(180.0)
                                    .hint_text("e.g. Question, Answer, OutDated"),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.branch_inverted, "Inverted");
                            ui.checkbox(&mut self.branch_selected, "Active in this document");
                        });
                        ui.label("Content:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.branch_content)
                                .desired_rows(4)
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
                    DialogKind::Wrap => {
                        ui.horizontal(|ui| {
                            ui.label("Float type:");
                            for (value, label) in [("figure", "Figure"), ("table", "Table")] {
                                if ui
                                    .selectable_label(self.wrap_kind == value, label)
                                    .clicked()
                                {
                                    self.wrap_kind = value.to_string();
                                }
                            }
                            ui.label("Placement:");
                            for (value, label) in [
                                ("l", "Left"),
                                ("r", "Right"),
                                ("i", "Inside"),
                                ("o", "Outside"),
                            ] {
                                if ui
                                    .selectable_label(self.wrap_placement == value, label)
                                    .clicked()
                                {
                                    self.wrap_placement = value.to_string();
                                }
                            }
                        });
                        egui::Grid::new("wrap_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Width:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wrap_width)
                                        .desired_width(110.0)
                                        .hint_text("40col%, 5cm"),
                                );
                                ui.end_row();
                                ui.label("Overhang:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wrap_overhang)
                                        .desired_width(110.0)
                                        .hint_text("0cm, 1cm"),
                                );
                                ui.end_row();
                                ui.label("Line span (0 = auto):");
                                ui.add(egui::DragValue::new(&mut self.wrap_lines).range(0..=30));
                                ui.end_row();
                            });
                        ui.label("Content:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.wrap_content)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label("Caption (optional):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.wrap_caption)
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
                    DialogKind::Script => {
                        ui.horizontal(|ui| {
                            for (value, label) in [
                                ("superscript", "Superscript"),
                                ("subscript", "Subscript"),
                            ] {
                                if ui
                                    .selectable_label(self.script_kind == value, label)
                                    .clicked()
                                {
                                    self.script_kind = value.to_string();
                                }
                            }
                        });
                        ui.label("Script content:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.script_content)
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
                    DialogKind::Preview => {
                        ui.label("Preview content:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.preview_content)
                                .desired_rows(4)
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
                    DialogKind::Listings => {
                        egui::Grid::new("listings_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Language:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.listing_language)
                                        .desired_width(140.0),
                                );
                                ui.end_row();
                                ui.label("Caption:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.listing_caption)
                                        .desired_width(240.0),
                                );
                                ui.end_row();
                                ui.label("Label:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.listing_label)
                                        .desired_width(140.0),
                                );
                                ui.end_row();
                                ui.label("More parameters:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.listing_params)
                                        .desired_width(240.0)
                                        .hint_text("numbers=left, frame=single,…"),
                                );
                                ui.end_row();
                            });
                        ui.checkbox(&mut self.listing_inline, "Inline listing");
                        ui.label("Code:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.listing_code)
                                .font(egui::FontId::monospace(12.0))
                                .desired_rows(7)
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
                    DialogKind::External => {
                        egui::Grid::new("external_grid")
                            .num_columns(2)
                            .spacing([10.0, 5.0])
                            .show(ui, |ui| {
                                ui.label("Template:");
                                egui::ComboBox::from_id_salt("external_template_combo")
                                    .selected_text(self.external_template.clone())
                                    .show_ui(ui, |ui| {
                                        for (v, desc) in [
                                            ("RasterImage", "Raster image (includegraphics)"),
                                            ("VectorGraphics", "Vector graphics / PDF / SVG"),
                                            ("PDFPages", "PDF pages (pdfpages)"),
                                            ("Inkscape", "Inkscape SVG/EPS"),
                                            ("LilyPond", "LilyPond music"),
                                            ("Graphviz", "Graphviz DOT"),
                                            ("Dia", "Dia diagram"),
                                            ("XFig", "XFig figure"),
                                            ("Chess", "Chess board"),
                                            ("FEN", "Chess FEN position"),
                                            ("Spreadsheet", "Spreadsheet (Calc/Excel)"),
                                            ("XY-Pic", "XY-Pic diagram"),
                                        ] {
                                            if ui
                                                .selectable_label(
                                                    self.external_template == v,
                                                    format!("{v} — {desc}"),
                                                )
                                                .clicked()
                                            {
                                                self.external_template = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Filename:");
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.external_filename)
                                            .desired_width(260.0)
                                            .hint_text("relative to the document"),
                                    );
                                    if ui.button("Browse…").clicked() {
                                        self.backend.request_include_file(ctx);
                                    }
                                });
                                ui.end_row();
                                ui.label("Extra LaTeX options:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.external_extra)
                                        .desired_width(300.0)
                                        .hint_text(r"e.g. pages=-, width=0.5\linewidth"),
                                );
                                ui.end_row();
                                ui.label("Rotation angle:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.external_rotate)
                                        .desired_width(70.0),
                                );
                                ui.end_row();
                                ui.label("Template options (one key=value or raw line each):");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.external_options)
                                        .font(egui::FontId::monospace(11.5))
                                        .desired_rows(4)
                                        .desired_width(300.0)
                                        .hint_text("scale=0.8\noptions=foo,bar"),
                                );
                                ui.end_row();
                            });
                        ui.horizontal(|ui| {
                            if ui.button("Run Converter").clicked() {
                                let template = self.external_template.clone();
                                let filename = self.external_filename.trim().to_string();
                                if filename.is_empty() {
                                    self.external_output = "Choose a filename first.".to_string();
                                } else {
                                    match self.backend.run_converter(&template, &filename) {
                                        Ok(out) => self.external_output = out,
                                        Err(e) => self.external_output = e,
                                    }
                                }
                            }
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                        if !self.external_output.is_empty() {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.external_output)
                                    .font(egui::FontId::monospace(11.0))
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    }
                    DialogKind::Symbols => {
                        egui::ScrollArea::horizontal().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (idx, (cat, _)) in SYMBOL_CATEGORIES.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.symbol_category == *cat, *cat)
                                        .clicked()
                                    {
                                        self.symbol_category = (*cat).to_string();
                                    }
                                    let _ = idx;
                                }
                            });
                        });
                        ui.separator();
                        let entries = SYMBOL_CATEGORIES
                            .iter()
                            .find(|(cat, _)| *cat == self.symbol_category)
                            .map(|(_, list)| *list)
                            .unwrap_or(&[]);
                        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            egui::Grid::new("symbols_grid").num_columns(6).show(ui, |ui| {
                                for (i, (ch, name)) in entries.iter().enumerate() {
                                    let button = ui
                                        .add(egui::Button::new(RichText::new(*ch).size(18.0)))
                                        .on_hover_text(*name);
                                    if button.clicked() {
                                        actions.push(Action::InsertInline(Inline::Text {
                                            text: (*ch).to_string(),
                                            fmt: CharFmt::default(),
                                        }));
                                    }
                                    if i % 6 == 5 {
                                        ui.end_row();
                                    }
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Bibtex => {
                        ui.label("Bibliography database(s) (comma separated, without .bib):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bib_files)
                                .desired_width(f32::INFINITY)
                                .hint_text("refs, other"),
                        );
                        ui.horizontal(|ui| {
                            ui.label("BibTeX style:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.bib_style)
                                    .desired_width(140.0)
                                    .hint_text("plain, alpha, unsrt…"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Print:");
                            egui::ComboBox::from_id_salt("bib_print_combo")
                                .selected_text(match self.bib_print.as_str() {
                                    "btPrintAll" => "All entries",
                                    "btPrintNotCited" => "Not cited entries",
                                    "bibbysection" => "By section (biblatex)",
                                    _ => "Cited entries",
                                })
                                .show_ui(ui, |ui| {
                                    for (value, label) in [
                                        ("btPrintCited", "Cited entries"),
                                        ("btPrintAll", "All entries"),
                                        ("btPrintNotCited", "Not cited entries"),
                                        ("bibbysection", "By section (biblatex)"),
                                    ] {
                                        if ui
                                            .selectable_label(self.bib_print == value, label)
                                            .clicked()
                                        {
                                            self.bib_print = value.to_string();
                                        }
                                    }
                                });
                        });
                        ui.label("biblatex options:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bib_options)
                                .desired_width(f32::INFINITY)
                                .hint_text("heading=bibintoc, …"),
                        );
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Discover .bib / .bst Files").clicked() {
                                let dir = self.path.as_deref().and_then(std::path::Path::parent);
                                let mut found = self.backend.discover_files(dir, "bib");
                                found.extend(self.backend.discover_files(dir, "bst"));
                                self.bib_discovered = found;
                                if self.bib_discovered.is_empty() {
                                    self.bib_preview = "No .bib or .bst files found next to the document (or file listing is unavailable in the web build).".to_string();
                                } else {
                                    self.bib_preview = format!("Found {} bibliography/style file(s).", self.bib_discovered.len());
                                }
                            }
                            if ui.button("Preview Database").clicked() {
                                let files: Vec<String> = self
                                    .bib_files
                                    .split(',')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                let mut preview = String::new();
                                for f in files {
                                    let filename = if f.ends_with(".bib") {
                                        f.clone()
                                    } else {
                                        format!("{f}.bib")
                                    };
                                    let text = self
                                        .image_assets
                                        .get(&filename)
                                        .map(|b| String::from_utf8_lossy(b).to_string())
                                        .or_else(|| self.backend.read_asset(&filename).map(|b| String::from_utf8_lossy(&b).to_string()))
                                        .or_else(|| {
                                            let path = self
                                                .path
                                                .as_deref()
                                                .and_then(std::path::Path::parent)
                                                .map(|d| d.join(&filename))
                                                .unwrap_or_else(|| std::path::PathBuf::from(&filename));
                                            self.backend.read_text_file(&path.to_string_lossy())
                                        });
                                    match text {
                                        Some(t) => {
                                            let keys = bib_keys_from_bytes(t.as_bytes());
                                            preview.push_str(&format!(
                                                "{filename}: {} entries ({})\n",
                                                keys.len(),
                                                keys.join(", ")
                                            ));
                                        }
                                        None => preview.push_str(&format!(
                                            "{filename}: not readable here\n"
                                        )),
                                    }
                                }
                                if preview.is_empty() {
                                    preview = "Enter one or more .bib database names first.".to_string();
                                }
                                self.bib_preview = preview;
                            }
                        });
                        if !self.bib_discovered.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for file in self.bib_discovered.clone() {
                                    let is_bst = file.to_ascii_lowercase().ends_with(".bst");
                                    let label = if is_bst {
                                        format!("Style: {file}")
                                    } else {
                                        file.clone()
                                    };
                                    if ui.small_button(label).clicked() {
                                        if is_bst {
                                            self.bib_style = file.trim_end_matches(".bst").to_string();
                                        } else {
                                            let stem = file.trim_end_matches(".bib");
                                            let existing: Vec<String> = self
                                                .bib_files
                                                .split(',')
                                                .map(|s| s.trim().to_string())
                                                .filter(|s| !s.is_empty())
                                                .collect();
                                            if !existing.contains(&stem.to_string()) {
                                                let mut parts = existing;
                                                parts.push(stem.to_string());
                                                self.bib_files = parts.join(", ");
                                            }
                                        }
                                    }
                                }
                            });
                        }
                        if !self.bib_preview.is_empty() {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.bib_preview)
                                    .font(egui::FontId::monospace(11.0))
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::MathMatrix => {
                        egui::Grid::new("matrix_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Environment:");
                                egui::ComboBox::from_id_salt("matrix_env_combo")
                                    .selected_text(self.matrix_env.clone())
                                    .show_ui(ui, |ui| {
                                        for (v, label) in [
                                            ("pmatrix", "pmatrix ( )"),
                                            ("bmatrix", "bmatrix [ ]"),
                                            ("Bmatrix", "Bmatrix { }"),
                                            ("vmatrix", "vmatrix | |"),
                                            ("Vmatrix", "Vmatrix ‖ ‖"),
                                            ("matrix", "matrix"),
                                            ("cases", "cases"),
                                            ("aligned", "aligned"),
                                            ("gathered", "gathered"),
                                        ] {
                                            if ui
                                                .selectable_label(self.matrix_env == v, label)
                                                .clicked()
                                            {
                                                self.matrix_env = v.to_string();
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Rows:");
                                ui.add(egui::DragValue::new(&mut self.matrix_rows).range(1..=20));
                                ui.end_row();
                                ui.label("Columns:");
                                ui.add(egui::DragValue::new(&mut self.matrix_cols).range(1..=20));
                                ui.end_row();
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
                    DialogKind::MathDelimiter => {
                        egui::Grid::new("delimiter_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Left delimiter:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.delimiter_left)
                                        .desired_width(80.0)
                                        .hint_text("(, [, \\{, |"),
                                );
                                ui.end_row();
                                ui.label("Right delimiter:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.delimiter_right)
                                        .desired_width(80.0)
                                        .hint_text("), ], \\}, |"),
                                );
                                ui.end_row();
                            });
                        ui.label("Content:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.delimiter_content)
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
                    DialogKind::MathMacro => {
                        ui.horizontal(|ui| {
                            ui.label("Macro name:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.macro_name)
                                    .desired_width(160.0)
                                    .hint_text("mycommand"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Required arguments:");
                            ui.add(egui::DragValue::new(&mut self.macro_args).range(0..=8));
                            ui.checkbox(&mut self.macro_optional, "Optional argument");
                        });
                        if self.macro_optional {
                            ui.horizontal(|ui| {
                                ui.label("Optional default:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.macro_default)
                                        .desired_width(160.0)
                                        .hint_text("default value"),
                                );
                            });
                        }
                        ui.checkbox(&mut self.macro_greedy, "Last argument is greedy (consumes following tokens)");
                        ui.label("Definition body (use #1, #2, … for arguments):");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.macro_body)
                                .font(egui::FontId::monospace(12.0))
                                .desired_rows(4)
                                .desired_width(f32::INFINITY)
                                .hint_text("#1 + #2"),
                        );
                        ui.label(
                            RichText::new("Inserts a LaTeXCraft-compatible formula macro inset; its definition is emitted to the LaTeX preamble.")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::EditNested => {
                        ui.label(format!("Inset: {}", self.nested_kind));
                        ui.add_space(4.0);
                        match self.nested_kind.split_whitespace().next().unwrap_or("") {
                            "External" | "external" => {
                                ui.label("Raw inset options (template/filename/extra/rotation):");
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.nested_raw)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY),
                                );
                            }
                            kind => {
                                if kind == "listings" {
                                    ui.label("Listing options:");
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.nested_opts)
                                            .font(egui::FontId::monospace(12.0))
                                            .desired_rows(3)
                                            .desired_width(f32::INFINITY),
                                    );
                                }
                                ui.label(if kind == "Listings" {
                                    "Code:"
                                } else {
                                    "Content:"
                                });
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.nested_content)
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY),
                                );
                                if self.nested_has_caption {
                                    ui.label("Caption:");
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.nested_caption)
                                            .desired_rows(2)
                                            .desired_width(f32::INFINITY),
                                    );
                                }
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.button("OK").clicked() {
                                actions.push(Action::ConfirmDialog);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
                    DialogKind::Spellchecker => {
                        ui.label("Check the document text with the system spellchecker (desktop).");
                        ui.horizontal(|ui| {
                            if ui.button("Run Spellcheck").clicked() {
                                actions.push(Action::RunSpellcheck);
                            }
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                        ui.label(RichText::new(&self.spell_output).small().color(self.palette.muted));
                        let mut remove_word: Option<usize> = None;
                        if !self.spell_words.is_empty() {
                            egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                                for (i, word) in self.spell_words.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.spell_selected == *word, word)
                                        .clicked()
                                    {
                                        self.spell_selected = word.clone();
                                        let suggestions = self.backend.spell_suggestions(word);
                                        self.spell_suggestion_list = suggestions.clone();
                                        self.spell_suggestions = if suggestions.is_empty() {
                                            format!("{word}: no suggestions")
                                        } else {
                                            format!("{word}: {}", suggestions.join(", "))
                                        };
                                    }
                                    let _ = i;
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(!self.spell_selected.is_empty(), egui::Button::new("Ignore"))
                                    .clicked()
                                {
                                    self.spell_ignored.push(self.spell_selected.clone());
                                    if let Some(i) = self
                                        .spell_words
                                        .iter()
                                        .position(|w| *w == self.spell_selected)
                                    {
                                        remove_word = Some(i);
                                    }
                                    self.spell_selected.clear();
                                    self.spell_suggestions.clear();
                                }
                                if ui.button("Ignore All").clicked() {
                                    for word in self.spell_words.drain(..) {
                                        self.spell_ignored.push(word);
                                    }
                                    self.spell_selected.clear();
                                    self.spell_suggestions.clear();
                                }
                            });
                            ui.label(
                                RichText::new(&self.spell_suggestions)
                                    .size(11.0)
                                    .color(self.palette.muted),
                            );
                            if !self.spell_suggestion_list.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Apply suggestion:");
                                    for suggestion in self.spell_suggestion_list.clone() {
                                        if ui.small_button(&suggestion).clicked() {
                                            actions.push(Action::ReplaceSpellWord {
                                                from: self.spell_selected.clone(),
                                                to: suggestion,
                                            });
                                        }
                                    }
                                    if ui.small_button("Replace All Occurrences").clicked() {
                                        if let Some(first) =
                                            self.spell_suggestion_list.first().cloned()
                                        {
                                            actions.push(Action::ReplaceSpellWord {
                                                from: self.spell_selected.clone(),
                                                to: first,
                                            });
                                        }
                                    }
                                });
                            }
                        }
                        if let Some(i) = remove_word {
                            self.spell_words.remove(i);
                        }
                        if self.spell_words.is_empty() {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.spell_output)
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    }
                    DialogKind::Thesaurus => {
                        ui.horizontal(|ui| {
                            ui.label("Word:");
                            ui.add(egui::TextEdit::singleline(&mut self.thesaurus_word).desired_width(180.0));
                            if ui.button("Look Up").clicked() {
                                let w = self.thesaurus_word.trim().to_lowercase();
                                if let Some(list) = self.backend.thesaurus_lookup(&w) {
                                    self.thesaurus_output = format!("{w}: {}", list.join(", "));
                                } else {
                                let synonyms: Option<&[&str]> = match w.as_str() {
                                    "good" => Some(&["excellent", "fine", "superior", "acceptable"]),
                                    "bad" => Some(&["poor", "inferior", "unfavorable", "wrong"]),
                                    "fast" => Some(&["quick", "rapid", "swift", "speedy"]),
                                    "slow" => Some(&["sluggish", "gradual", "leisurely"]),
                                    "big" => Some(&["large", "huge", "enormous", "great"]),
                                    "small" => Some(&["little", "minor", "tiny", "compact"]),
                                    "important" => Some(&["significant", "essential", "crucial", "key"]),
                                    "show" => Some(&["display", "present", "demonstrate", "reveal"]),
                                    "use" => Some(&["employ", "apply", "utilize", "operate"]),
                                    "make" => Some(&["create", "build", "produce", "construct"]),
                                    "begin" => Some(&["start", "commence", "initiate"]),
                                    "end" => Some(&["finish", "conclude", "terminate"]),
                                    "document" => Some(&["file", "text", "manuscript"]),
                                    "table" => Some(&["grid", "matrix", "chart"]),
                                    "figure" => Some(&["diagram", "illustration", "image"]),
                                    _ => None,
                                };
                                self.thesaurus_output = match synonyms {
                                    Some(list) => format!("{w}: {}", list.join(", ")),
                                    None => format!("No thesaurus entry found for '{w}'."),
                                };
                                }
                            }
                        });
                        ui.add(
                            egui::TextEdit::multiline(&mut self.thesaurus_output)
                                .desired_rows(8)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::CheckTex => {
                        ui.label("Run chktex on the exported LaTeX (desktop).");
                        ui.horizontal(|ui| {
                            if ui.button("Run Check").clicked() {
                                actions.push(Action::RunTeXCheck);
                            }
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                        ui.add(
                            egui::TextEdit::multiline(&mut self.spell_output)
                                .desired_rows(12)
                                .desired_width(f32::INFINITY),
                        );
                    }
                    DialogKind::TexInfo => {
                        ui.label("Installed TeX tools and versions:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.tex_info_text)
                                .font(egui::FontId::monospace(11.5))
                                .desired_rows(14)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Compare => {
                        ui.label("Compare this document with a text/LaTeX file:");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.compare_path)
                                    .desired_width(300.0)
                                    .hint_text("path to another file"),
                            );
                            if ui.button("Compare").clicked() {
                                actions.push(Action::RunCompare);
                            }
                        });
                        ui.add(
                            egui::TextEdit::multiline(&mut self.compare_output)
                                .font(egui::FontId::monospace(11.5))
                                .desired_rows(12)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Preferences => {
                        ui.set_min_width(480.0);
                        ui.horizontal(|ui| {
                            for (i, label) in ["Appearance", "Editing", "Converters", "Spelling"].iter().enumerate() {
                                if ui
                                    .selectable_label(self.prefs_tab == i as u8, *label)
                                    .clicked()
                                {
                                    self.prefs_tab = i as u8;
                                }
                            }
                        });
                        ui.separator();
                        match self.prefs_tab {
                            0 => {
                                if ui.checkbox(&mut self.dark, "Dark theme").changed() {
                                    self.palette = crate::theme::Palette::for_mode(self.dark);
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Interface zoom:");
                                    ui.add(egui::Slider::new(&mut self.zoom, 50.0..=200.0).suffix("%"));
                                });
                                ui.label(
                                    RichText::new("Themes affect the editor palette; documents themselves keep semantic character and layout information.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                            1 => {
                                ui.label("Visible toolbars and panes:");
                                ui.checkbox(&mut self.show_toolbar_extra, "Show extra toolbar");
                                ui.checkbox(&mut self.show_toolbar_math, "Show math toolbar");
                                ui.checkbox(&mut self.show_toolbar_table, "Show table toolbar");
                                ui.checkbox(&mut self.show_toolbar_review, "Show review toolbar");
                                ui.checkbox(&mut self.show_toolbar_vcs, "Show version control toolbar");
                                ui.separator();
                                ui.checkbox(&mut self.split_view, "Split view (side-by-side editors)");
                                ui.checkbox(&mut self.find_regex, "Use regular expressions by default in Find");
                                ui.horizontal(|ui| {
                                    ui.label("Default Find scope:");
                                    egui::ComboBox::from_id_salt("pref_find_scope")
                                        .selected_text(match self.find_scope.as_str() {
                                            "paragraph" => "Current paragraph",
                                            "selection" => "Selection",
                                            _ => "Document",
                                        })
                                        .show_ui(ui, |ui| {
                                            for (v, label) in [
                                                ("document", "Document"),
                                                ("paragraph", "Current paragraph"),
                                                ("selection", "Selection"),
                                            ] {
                                                if ui
                                                    .selectable_label(self.find_scope == v, label)
                                                    .clicked()
                                                {
                                                    self.find_scope = v.to_string();
                                                }
                                            }
                                        });
                                });
                            }
                            2 => {
                                ui.horizontal(|ui| {
                                    ui.label("Default engine:");
                                    egui::ComboBox::from_id_salt("pref_engine")
                                        .selected_text(self.engine.label())
                                        .show_ui(ui, |ui| {
                                            for e in [
                                                Engine::Auto,
                                                Engine::PdfLatex,
                                                Engine::XeLatex,
                                                Engine::LuaLatex,
                                            ] {
                                                if ui
                                                    .selectable_label(self.engine == e, e.label())
                                                    .clicked()
                                                {
                                                    self.engine = e;
                                                }
                                            }
                                        });
                                });
                                ui.label("Installed tools and versions are shown in Tools > TeX Information.");
                                if ui.button("Reconfigure (refresh TeX file database)").clicked() {
                                    actions.push(Action::RunReconfigure);
                                }
                                if !self.reconfigure_output.is_empty() {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.reconfigure_output)
                                            .font(egui::FontId::monospace(11.0))
                                            .desired_rows(5)
                                            .desired_width(f32::INFINITY),
                                    );
                                }
                            }
                            _ => {
                                ui.horizontal(|ui| {
                                    ui.label("Spellcheck language code:");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.spell_language)
                                            .desired_width(80.0)
                                            .hint_text("en, it, de"),
                                    );
                                });
                                ui.label("Ignored words:");
                                let ignored = self.spell_ignored.clone();
                                ui.horizontal_wrapped(|ui| {
                                    if ignored.is_empty() {
                                        ui.label(RichText::new("None").small().color(self.palette.muted));
                                    }
                                    for word in ignored {
                                        if ui.small_button(format!("{word} ×")).clicked() {
                                            self.spell_ignored.retain(|w| w != &word);
                                        }
                                    }
                                });
                                ui.label(
                                    RichText::new("Spellcheck uses aspell on the desktop; the web build has no system dictionary. Ignored words apply to the current session.")
                                        .small()
                                        .color(self.palette.muted),
                                );
                            }
                        }
                        ui.add_space(8.0);
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Manual(name) => {
                        ui.label(
                            RichText::new(crate::manuals::manual(name).lines().next().unwrap_or(""))
                                .strong(),
                        );
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(420.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(crate::manuals::manual(&name))
                                            .font(egui::FontId::monospace(12.0)),
                                    )
                                    .wrap(),
                                );
                            });
                        ui.add_space(6.0);
                        if ui.button("Close").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Ipa => {
                        ui.horizontal(|ui| {
                            for (value, label) in [
                                ("ipa", "IPA text"),
                                ("toptiebar", "Top tie bar"),
                                ("bottomtiebar", "Bottom tie bar"),
                            ] {
                                if ui.selectable_label(self.ipa_kind == value, label).clicked() {
                                    self.ipa_kind = value.to_string();
                                }
                            }
                        });
                        ui.label("IPA content (e.g. phonetic transcription):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ipa_content)
                                .desired_width(f32::INFINITY)
                                .hint_text("h@l'oU"),
                        );
                        ui.label(
                            RichText::new("Uses the tipa package (\\textipa, \\texttoptiebar, \\textbottomtiebar).")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::CommandBuffer => {
                        ui.label("Enter a LaTeXCraft command (for example buffer-write, layout Section, dialog-show document):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.command_text)
                                .font(egui::FontId::monospace(12.0))
                                .desired_width(f32::INFINITY),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Execute").clicked() {
                                actions.push(Action::ExecuteCommand);
                            }
                            if ui.button("Close").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                        ui.label(RichText::new(&self.command_output).small().color(self.palette.muted));
                    }
                    DialogKind::Templates => {
                        ui.label("Choose a document template:");
                        for (name, desc) in [
                            ("Article", "Article class with title, author and date"),
                            ("Report", "Report class with chapters"),
                            ("Book", "Book class"),
                            ("Letter", "Letter class"),
                            ("Beamer", "Beamer presentation"),
                        ] {
                            if ui
                                .button(format!("{name} — {desc}"))
                                .clicked()
                            {
                                actions.push(Action::NewFromTemplate(name.to_string()));
                                actions.push(Action::CloseDialog);
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Examples => {
                        ui.label("Open a bundled example document:");
                        if ui.button("Sample LaTeXCraft document").clicked() {
                            actions.push(Action::OpenExample("sample".to_string()));
                            actions.push(Action::CloseDialog);
                        }
                        if ui.button("Cancel").clicked() {
                            actions.push(Action::CloseDialog);
                        }
                    }
                    DialogKind::Quotes => {
                        ui.label("Quotation mark style:");
                        egui::Grid::new("quotes_grid").num_columns(2).show(ui, |ui| {
                            for (value, label) in [
                                ("eld", "English double left (“)"),
                                ("erd", "English double right (”)"),
                                ("els", "English single left (‘)"),
                                ("ers", "English single right (’)"),
                                ("gld", "German double left („)"),
                                ("grd", "German double right (“)"),
                                ("fld", "French double left («)"),
                                ("frd", "French double right (»)"),
                            ] {
                                if ui.selectable_label(self.quote_kind == value, label).clicked() {
                                    self.quote_kind = value.to_string();
                                }
                                ui.end_row();
                            }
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
                    DialogKind::CodeBlock => {
                        ui.label("Block type:");
                        ui.horizontal(|ui| {
                            for (value, label) in [
                                ("Verbatim", "Verbatim box"),
                                ("LyX-Code", "Code Block"),
                            ] {
                                if ui
                                    .selectable_label(self.code_layout == value, label)
                                    .clicked()
                                {
                                    self.code_layout = value.to_string();
                                }
                            }
                            ui.checkbox(&mut self.code_use_listing, "Syntax highlighting (listings)");
                        });
                        if self.code_use_listing {
                            ui.horizontal(|ui| {
                                ui.label("Language:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.code_language)
                                        .desired_width(150.0)
                                        .hint_text("Python, C++, LaTeX…"),
                                );
                            });
                        }
                        ui.label("Code:");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.code_text)
                                .font(egui::FontId::monospace(12.0))
                                .desired_rows(10)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label(
                            RichText::new("Verbatim blocks preserve whitespace and export as verbatim environments; syntax-highlighted code exports as a Program Listing inset.")
                                .small()
                                .color(self.palette.muted),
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
                    DialogKind::UnsavedChanges { action } => {
                        let what = match action {
                            crate::UnsavedAction::New => "creating a new document",
                            crate::UnsavedAction::Open => "opening another document",
                            crate::UnsavedAction::OpenPath(_) => "opening another document",
                            crate::UnsavedAction::Quit => "quitting LaTeXCraft",
                        };
                        ui.label(format!(
                            "The document {} has unsaved changes.",
                            self.file_name
                        ));
                        ui.label(format!("Do you want to save them before {what}?"));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Save").clicked() {
                                actions.push(Action::SaveAndContinue);
                            }
                            if ui.button("Don't Save").clicked() {
                                actions.push(Action::DiscardAndContinue);
                            }
                            if ui.button("Cancel").clicked() {
                                actions.push(Action::CloseDialog);
                            }
                        });
                    }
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

fn tag_attr_public(tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')?;
    Some(tag[start..start + end].to_string())
}

fn extract_math_label(source: &str) -> String {
    let Some(start) = source.find("\\label{") else {
        return String::new();
    };
    let rest = &source[start + "\\label{".len()..];
    match rest.find('}') {
        Some(end) => rest[..end].trim().to_string(),
        None => String::new(),
    }
}

fn apply_math_label(inner: &str, label: &str) -> String {
    let mut out = inner.to_string();
    while let Some(start) = out.find("\\label{") {
        if let Some(rel_end) = out[start..].find('}') {
            out.replace_range(start..start + rel_end + 1, "");
        } else {
            break;
        }
    }
    let trimmed = out.trim().to_string();
    if label.trim().is_empty() {
        trimmed
    } else {
        format!("{trimmed} \\label{{{}}}", label.trim())
    }
}
