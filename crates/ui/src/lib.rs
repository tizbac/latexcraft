//! LaTeXCraft's shared LyX-style editor UI.
//!
//! The same [`LatexApp`] runs in the native desktop app and in the browser (WebAssembly).
//! Platform file dialogs, downloads, and system-LaTeX compilation sit behind [`Platform`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use egui::{FontId, Key, Modifiers, RichText};
use latexcraft_core::{
    Align, Block, CharFmt, CommandInset, CompileResult, Document, Engine, GraphicsInset, Inline,
    NestedInset, Table,
};

pub mod dialogs;
pub mod editor;
mod findregex;
pub mod graphics;
pub mod icons;
pub mod manuals;
pub mod math_render;
pub mod theme;

use theme::Palette;

/// Formats the app can save or export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    Lyx,
    Tex,
    Zip,
    Pdf,
    Text,
    Html,
    Docbook,
    Dvi,
}

impl SaveFormat {
    pub fn extension(self) -> &'static str {
        match self {
            SaveFormat::Lyx => "lyx",
            SaveFormat::Tex => "tex",
            SaveFormat::Zip => "zip",
            SaveFormat::Pdf => "pdf",
            SaveFormat::Text => "txt",
            SaveFormat::Html => "html",
            SaveFormat::Docbook => "xml",
            SaveFormat::Dvi => "dvi",
        }
    }
}

/// A file returned by the platform's Open action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedFile {
    pub name: String,
    pub bytes: Vec<u8>,
    pub path: Option<PathBuf>,
}

/// The platform-specific operations the editor needs.
pub trait Platform {
    /// Ask the user for a file; the result arrives through [`Platform::poll_open`].
    fn request_open(&mut self, ctx: &egui::Context);
    /// Take a file that finished opening.
    fn poll_open(&mut self) -> Option<OpenedFile>;
    /// Show a Save As dialog (native) or download (web).
    fn save_as(
        &mut self,
        format: SaveFormat,
        suggested_name: &str,
        bytes: &[u8],
    ) -> Result<Option<PathBuf>, String>;
    /// Write to an already known path (native) or download under its file name (web).
    fn save_path(&mut self, format: SaveFormat, path: &Path, bytes: &[u8]) -> Result<(), String>;
    /// Compile to PDF with the system's LaTeX (desktop only).
    fn compile_pdf(
        &mut self,
        doc: &Document,
        source_dir: Option<&Path>,
        engine: Engine,
    ) -> Result<CompileResult, String>;
    /// Compile to DVI with the system LaTeX (desktop only).
    fn compile_dvi(
        &mut self,
        _doc: &Document,
        _source_dir: Option<&Path>,
    ) -> Result<Vec<u8>, String> {
        Err(
            "DVI export uses the system's LaTeX installation and is available in the desktop app."
                .to_string(),
        )
    }
    /// Open a compiled PDF for viewing.
    fn view_pdf(&mut self, pdf: &[u8], name: &str);
    /// Pair the app's name with its window.
    fn set_window_title(&mut self, title: &str);
    fn is_web(&self) -> bool;
    /// Whether the hosting page asked for a save since the last frame.
    fn take_save_request(&mut self) -> bool {
        false
    }
    /// Tell the hosting page whether the document has unsaved changes.
    fn set_unsaved(&mut self, _unsaved: bool) {}
    /// Ask the platform to fetch files referenced by the document (web: WebDAV).
    fn prefetch_assets(&mut self, _paths: &[String]) {}
    /// Return prefetched bytes for a referenced file, when available.
    fn read_asset(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
    /// Store bytes for a referenced asset (web: picked image kept for preview/zip export).
    fn store_asset(&mut self, _path: &str, _bytes: &[u8]) {}
    /// Ask the user for an image file; the result arrives through [`Platform::poll_image`].
    fn request_image(&mut self, _ctx: &egui::Context) {}
    /// Take an image file chosen for the graphics dialog.
    fn poll_image(&mut self) -> Option<OpenedFile> {
        None
    }
    /// Ask the user for a file to include; arrives through [`Platform::poll_include_file`].
    fn request_include_file(&mut self, _ctx: &egui::Context) {}
    /// Take an include file chosen for the include dialog.
    fn poll_include_file(&mut self) -> Option<OpenedFile> {
        None
    }
    /// Open a document asset in an external application (desktop only).
    fn open_external_path(&mut self, _path: &str) {}
    fn spellcheck(&mut self, _text: &str) -> Result<Vec<String>, String> {
        Err("Spell checking is not available in this build.".to_string())
    }
    fn spell_suggestions(&mut self, _word: &str) -> Vec<String> {
        Vec::new()
    }
    fn thesaurus_lookup(&mut self, _word: &str) -> Option<Vec<String>> {
        None
    }
    fn check_tex(&mut self, _doc: &Document, _source_dir: Option<&Path>) -> Result<String, String> {
        Err("TeX checking is available in the desktop app.".to_string())
    }
    fn tex_info(&mut self) -> String {
        "TeX information is available in the desktop app.".to_string()
    }
    fn read_text_file(&self, _path: &str) -> Option<String> {
        None
    }
    fn read_binary_file(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
    /// List files with an extension in a directory (desktop only; used for .bib/.bst discovery).
    fn discover_files(&self, _dir: Option<&Path>, _extension: &str) -> Vec<String> {
        Vec::new()
    }
    fn new_window(&mut self) -> bool {
        false
    }
    /// Run an external-material converter (desktop only).
    fn run_converter(&mut self, _template: &str, _filename: &str) -> Result<String, String> {
        Err("External converters require the desktop app.".to_string())
    }
    /// Refresh the TeX distribution's file database (desktop only).
    fn reconfigure(&mut self) -> Result<String, String> {
        Err("Reconfigure requires the desktop app.".to_string())
    }
}

/// The action waiting for the user to save/discard unsaved changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnsavedAction {
    New,
    Open,
    OpenPath(PathBuf),
    Quit,
}

/// Which dialog is currently open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogKind {
    About,
    Shortcuts,
    Statistics,
    DocumentSettings,
    Formula {
        display: bool,
    },
    EditFormula {
        path: Vec<usize>,
        index: usize,
        display: bool,
    },
    Table,
    TableSettings,
    Graphics,
    Link,
    Label,
    Reference,
    Citation,
    Include,
    Url,
    Note {
        kind: String,
    },
    TexCode,
    Find,
    Index,
    Nomenclature,
    IndexPrint {
        nomenclature: bool,
    },
    Space,
    Box,
    Float,
    VSpace,
    Phantom,
    Line,
    TextProperties,
    Paragraph,
    Info,
    Counter,
    Branch,
    Wrap,
    Script,
    Preview,
    Listings,
    External,
    Symbols,
    Bibtex,
    MathMatrix,
    MathDelimiter,
    MathMacro,
    EditNested,
    Spellchecker,
    Thesaurus,
    CheckTex,
    TexInfo,
    Compare,
    Preferences,
    Manual(String),
    Ipa,
    CommandBuffer,
    Templates,
    Examples,
    Quotes,
    CodeBlock,
    UnsavedChanges {
        action: UnsavedAction,
    },
}

/// Character formatting the toolbar toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtToggle {
    Bold,
    Emph,
    Underline,
    Typewriter,
    Strikeout,
    Noun,
    SmallCaps,
    Sans,
    Roman,
    Reset,
}

/// Things a user action can ask the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    New,
    Open,
    OpenPath(PathBuf),
    Save,
    SaveAs,
    ExportTex,
    ExportZip,
    ExportFormat(SaveFormat),
    Compile {
        view: bool,
    },
    Quit,
    Undo,
    Redo,
    ToggleFind,
    FindNext,
    ReplaceAll,
    SetLayout(String),
    InsertLayout(String),
    InsertParagraph,
    DeleteParagraph,
    MoveUp,
    MoveDown,
    Indent,
    Outdent,
    ToggleFmt(FmtToggle),
    Align(Align),
    OpenDialog(DialogKind),
    CloseDialog,
    ConfirmDialog,
    InsertCommand(CommandInset),
    InsertInline(Inline),
    InsertBlock(Block),
    ToggleOutline,
    ToggleSource,
    ToggleLog,
    ToggleDark,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Fullscreen,
    OpenLoaded(OpenedFile),
    Status(String),
    SetDirty,
    SaveAndContinue,
    DiscardAndContinue,
    InsertGraphic(GraphicsInset),
    InsertTable(Table),
    InsertNote {
        kind: String,
        text: String,
    },
    InsertTexCode(String),
    InsertFormula {
        source: String,
        display: bool,
    },
    MathFontStyle(String),
    MathAppend(String),
    MathCas(String),
    RunSpellcheck,
    ReplaceSpellWord {
        from: String,
        to: String,
    },
    RunTeXCheck,
    RunCompare,
    RunReconfigure,
    NewWindow,
    DeleteInline {
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    },
    EditInlineFormula {
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    },
    GoToLabel(String),
    EditGraphics {
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    },
    EditCommandInset {
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    },
    OpenNestedEditor {
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    },
    ExecuteCommand,
    ToggleSplit,
    CloseDocument,
    CloseAllDocuments,
    NewFromTemplate(String),
    OpenExample(String),
    CopyParagraph,
    CutParagraph,
    PasteParagraph,
    PasteBlock(Block),
    PasteSpecial(String),
    ApplyDocumentSettings {
        textclass: String,
        language: String,
        papersize: String,
        fontsize: String,
        preamble: String,
        engine: Engine,
    },
}

/// Which graphics inset a dialog is editing, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsTarget {
    pub path: Vec<usize>,
    /// When editing a graphic inside a table cell: (row, column, cell block index).
    pub cell: Option<(usize, usize, usize)>,
    pub index: usize,
}

/// Location of a nested inset being edited in the shared inset editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NestedTarget {
    pub path: Vec<usize>,
    pub cell: Option<(usize, usize, usize)>,
    pub index: usize,
}

/// An equation being edited directly in the document (no dialog).
#[derive(Clone, Debug)]
pub struct InlineFormulaEdit {
    pub path: Vec<usize>,
    /// When editing a formula inside a table cell: (row, column, cell block index).
    pub cell: Option<(usize, usize, usize)>,
    pub index: usize,
    pub text: String,
    pub original: String,
    pub display: bool,
    pub focus_requested: bool,
    pub had_focus: bool,
    /// Caret byte offset inside `text` (updated while the inline editor is visible).
    pub cursor: Option<usize>,
}

/// A background document kept in a tab.
#[derive(Clone)]
pub struct DocTab {
    pub doc: Document,
    pub path: Option<PathBuf>,
    pub file_name: String,
    pub dirty: bool,
    pub undo: Vec<Document>,
    pub redo: Vec<Document>,
    pub selected: Option<Vec<usize>>,
    pub selected_cell: Option<(usize, usize, usize)>,
}

/// The LaTeXCraft application.
pub struct LatexApp {
    pub doc: Document,
    pub path: Option<PathBuf>,
    pub file_name: String,
    pub dirty: bool,
    pub backend: Box<dyn Platform>,
    pub host: Arc<craft_host::Host>,
    host_installed: bool,
    pub palette: Palette,
    pub dark: bool,
    pub zoom: f32,
    pub show_outline: bool,
    pub show_source: bool,
    pub show_log: bool,
    pub selected: Option<Vec<usize>>,
    pub selection_range: Option<(usize, usize)>,
    pub edit_buf: HashMap<Vec<usize>, String>,
    pub focus_prev: Option<Vec<usize>>,
    pub scroll_to: Option<Vec<usize>>,
    pub undo: Vec<Document>,
    pub redo: Vec<Document>,
    pub status: String,
    pub find_open: bool,
    pub find_query: String,
    pub replace_query: String,
    pub find_index: usize,
    pub dialog: Option<DialogKind>,
    pub formula_text: String,
    pub math_label: String,
    pub graphics_name: String,
    pub graphics_scale: String,
    pub graphics_width: String,
    pub graphics_height: String,
    pub graphics_keep_aspect: bool,
    pub graphics_scale_before_rotation: bool,
    pub graphics_dark_mode_sensitive: bool,
    pub graphics_rotate: String,
    pub graphics_origin: String,
    pub graphics_clip: bool,
    pub graphics_draft: bool,
    pub graphics_bbox: [String; 4],
    pub graphics_special: String,
    pub graphics_group: String,
    pub graphics_lyxscale: String,
    pub graphics_tab: u8,
    pub graphics_target: Option<GraphicsTarget>,
    pub(crate) image_assets: HashMap<String, Vec<u8>>,
    pub(crate) image_textures: HashMap<String, graphics::ImageEntry>,
    pub link_url: String,
    pub link_text: String,
    pub label_name: String,
    pub label_target: Option<(Vec<usize>, usize)>,
    pub ref_name: String,
    pub ref_format: String,
    pub ref_plural: bool,
    pub ref_caps: bool,
    pub ref_noprefix: bool,
    pub ref_nolink: bool,
    pub ref_filter: String,
    pub ref_sort: String,
    pub ref_group: bool,
    pub ref_in_buffer: bool,
    pub cite_key: String,
    pub citation_command: String,
    pub citation_before: String,
    pub citation_after: String,
    pub citation_literal: bool,
    pub citation_force_upper: bool,
    pub citation_all_authors: bool,
    pub citation_filter: String,
    pub citation_style: String,
    pub citation_pretextlist: String,
    pub citation_posttextlist: String,
    pub include_name: String,
    pub include_kind: String,
    pub include_listparams: String,
    pub include_preview: bool,
    pub include_bypass_validation: bool,
    pub include_mark_spaces: bool,
    pub bib_files: String,
    pub bib_style: String,
    pub bib_print: String,
    pub bib_options: String,
    pub bib_discovered: Vec<String>,
    pub bib_preview: String,
    pub index_term: String,
    pub index_name: String,
    pub index_sortkey: String,
    pub index_subentry: String,
    pub index_see: String,
    pub index_seealso: String,
    pub index_range: String,
    pub index_pageformat: String,
    pub nomencl_symbol: String,
    pub nomencl_description: String,
    pub nomencl_prefix: String,
    pub nomencl_literal: bool,
    pub nomencl_print_width_mode: String,
    pub nomencl_print_width: String,
    pub index_print_name: String,
    pub space_kind: String,
    pub space_length: String,
    pub box_kind: String,
    pub box_content: String,
    pub box_width: String,
    pub box_height: String,
    pub box_align: String,
    pub box_valign: String,
    pub box_inner: String,
    pub box_thickness: String,
    pub box_separation: String,
    pub box_shadowsize: String,
    pub box_framecolor: String,
    pub box_backgroundcolor: String,
    pub box_allow_page_breaks: bool,
    pub float_kind: String,
    pub float_caption: String,
    pub float_content: String,
    pub float_placement_mode: String,
    pub float_alignment_mode: String,
    pub float_wide: bool,
    pub float_sideways: bool,
    pub vspace_kind: String,
    pub vspace_length: String,
    pub vspace_keep: bool,
    pub phantom_kind: String,
    pub phantom_content: String,
    pub line_width: String,
    pub line_height: String,
    pub line_offset: String,
    pub text_family: String,
    pub text_series: String,
    pub text_shape: String,
    pub text_size: String,
    pub text_color: String,
    pub text_emph: bool,
    pub text_noun: bool,
    pub text_underline: bool,
    pub text_strikeout: bool,
    pub text_language: String,
    pub text_nospellcheck: bool,
    pub text_apply_immediate: bool,
    pub para_align: String,
    pub para_line_spacing: String,
    pub para_spacing_value: String,
    pub para_label_width: String,
    pub para_noindent: bool,
    pub info_type: String,
    pub info_arg: String,
    pub info_format: String,
    pub counter_action: String,
    pub counter_name: String,
    pub counter_value: String,
    pub counter_lyxonly: bool,
    pub branch_name: String,
    pub branch_inverted: bool,
    pub branch_selected: bool,
    pub branch_content: String,
    pub wrap_kind: String,
    pub wrap_placement: String,
    pub wrap_width: String,
    pub wrap_overhang: String,
    pub wrap_lines: i32,
    pub wrap_content: String,
    pub wrap_caption: String,
    pub script_kind: String,
    pub script_content: String,
    pub preview_content: String,
    pub listing_code: String,
    pub listing_language: String,
    pub listing_caption: String,
    pub listing_label: String,
    pub listing_params: String,
    pub listing_inline: bool,
    pub external_template: String,
    pub external_filename: String,
    pub external_extra: String,
    pub external_rotate: String,
    pub external_options: String,
    pub external_output: String,
    pub symbol_category: String,
    pub matrix_env: String,
    pub matrix_rows: usize,
    pub matrix_cols: usize,
    pub delimiter_left: String,
    pub delimiter_right: String,
    pub delimiter_content: String,
    pub macro_name: String,
    pub macro_args: usize,
    pub macro_body: String,
    pub macro_optional: bool,
    pub macro_default: String,
    pub macro_greedy: bool,
    pub nested_target: Option<NestedTarget>,
    pub nested_kind: String,
    pub nested_content: String,
    pub nested_caption: String,
    pub nested_opts: String,
    pub nested_raw: String,
    pub nested_has_caption: bool,
    pub tex_code: String,
    pub note_text: String,
    pub table_rows: usize,
    pub table_cols: usize,
    pub table_align: String,
    pub table_col_width: String,
    pub table_settings_tab: u8,
    pub table_settings_valign: String,
    pub table_settings_rotate: String,
    pub table_settings_booktabs: bool,
    pub table_settings_longtable: bool,
    pub table_settings_col_width: String,
    pub table_settings_varwidth: bool,
    pub table_settings_cell_valign: String,
    pub table_settings_cell_align: String,
    pub table_settings_cell_rotate: String,
    pub table_settings_header_row: bool,
    pub table_settings_first_header: bool,
    pub table_settings_footer_row: bool,
    pub table_settings_last_footer: bool,
    pub settings_class: String,
    pub settings_language: String,
    pub settings_paper: String,
    pub settings_font: String,
    pub settings_preamble: String,
    pub settings_tab: u8,
    pub settings_orientation: String,
    pub settings_spacing: String,
    pub settings_use_geometry: bool,
    pub settings_margin_left: String,
    pub settings_margin_top: String,
    pub settings_margin_right: String,
    pub settings_margin_bottom: String,
    pub settings_font_default: String,
    pub settings_roman: String,
    pub settings_sans: String,
    pub settings_typewriter: String,
    pub settings_math: String,
    pub settings_non_tex_fonts: bool,
    pub settings_font_sc: bool,
    pub settings_font_osf: bool,
    pub settings_microtype: bool,
    pub settings_dash_ligatures: bool,
    pub settings_paragraph_sep: String,
    pub settings_paragraph_indent: String,
    pub settings_defskip: String,
    pub settings_tablestyle: String,
    pub settings_paper_width: String,
    pub settings_paper_height: String,
    pub settings_sides: String,
    pub settings_pagestyle: String,
    pub settings_suppress_date: bool,
    pub settings_justification: bool,
    pub settings_headheight: String,
    pub settings_headsep: String,
    pub settings_footskip: String,
    pub settings_columnsep: String,
    pub settings_quotes_style: String,
    pub settings_secnumdepth: i32,
    pub settings_tocdepth: i32,
    pub settings_cite_engine: String,
    pub settings_cite_engine_type: String,
    pub settings_biblio_style: String,
    pub settings_biblio_opts: String,
    pub settings_use_bibtopic: bool,
    pub settings_math_indent: bool,
    pub settings_math_indent_value: String,
    pub settings_math_numbering_side: String,
    pub settings_default_output_format: String,
    pub settings_output_sync: bool,
    pub settings_modules: String,
    pub settings_local_layout: String,
    pub settings_includeonly: String,
    pub settings_tracking_changes: bool,
    pub settings_output_changes: bool,
    pub settings_use_indices: bool,
    pub settings_hyperref: bool,
    pub settings_refstyle: bool,
    pub settings_formatted_ref: bool,
    pub settings_float_placement: String,
    pub settings_float_alignment: String,
    pub settings_listings_params: String,
    pub settings_use_minted: bool,
    pub settings_bullets: String,
    pub settings_branches: Vec<(String, bool)>,
    pub settings_new_branch: String,
    pub settings_encoding: String,
    pub settings_fontencoding: String,
    pub settings_font_options: String,
    pub settings_font_scale_sf: String,
    pub settings_font_scale_tt: String,
    pub settings_language_package: String,
    pub settings_shell_escape: bool,
    pub settings_html_math_output: String,
    pub settings_html_css_as_file: bool,
    pub settings_html_be_strict: bool,
    pub settings_docbook_table_output: String,
    pub settings_math_packages: Vec<(String, u8)>,
    pub settings_color_font: String,
    pub settings_color_note: String,
    pub settings_color_background: String,
    pub settings_color_box: String,
    pub engine: Engine,
    pub compile_log: Option<String>,
    pub pdf: Option<Vec<u8>>,
    pub pdf_name: String,
    pub recent: Vec<PathBuf>,
    pub show_about_first_run: bool,
    last_title: String,
    fonts_installed: bool,
    pub inline_formula: Option<InlineFormulaEdit>,
    pub focus_request: Option<Vec<usize>>,
    pub selected_cell: Option<(usize, usize, usize)>,
    pub find_case_sensitive: bool,
    pub find_whole_words: bool,
    pub show_toolbar_extra: bool,
    pub show_toolbar_math: bool,
    pub split_view: bool,
    pub spell_output: String,
    pub thesaurus_word: String,
    pub thesaurus_output: String,
    pub tex_info_text: String,
    pub compare_path: String,
    pub compare_output: String,
    pub ipa_kind: String,
    pub ipa_content: String,
    pub command_text: String,
    pub command_output: String,
    pub spell_words: Vec<String>,
    pub spell_selected: String,
    pub spell_suggestions: String,
    pub spell_suggestion_list: Vec<String>,
    pub spell_ignored: Vec<String>,
    pub show_toolbar_table: bool,
    pub show_toolbar_review: bool,
    pub show_toolbar_vcs: bool,
    pub prefs_tab: u8,
    pub spell_language: String,
    pub reconfigure_output: String,
    pub block_clipboard: Option<Block>,
    pub block_clipboard_history: Vec<Block>,
    pub quote_kind: String,
    pub code_text: String,
    pub code_layout: String,
    pub code_use_listing: bool,
    pub code_language: String,
    pub undo_key: Option<String>,
    pub find_scope: String,
    pub find_regex: bool,
    pub inactive_docs: Vec<DocTab>,
    allow_close: bool,
}

impl LatexApp {
    pub fn new(backend: Box<dyn Platform>) -> Self {
        let host = Arc::new(
            craft_host::Host::builder(craft_host::AppInfo {
                id: "latexcraft",
                name: "LaTeXCraft",
                version: env!("CARGO_PKG_VERSION"),
            })
            .build(),
        );
        let palette = Palette::for_mode(false);
        let mut app = Self {
            doc: Document::new(),
            path: None,
            file_name: "Untitled.lyx".to_string(),
            dirty: false,
            backend,
            host,
            host_installed: false,
            palette,
            dark: false,
            zoom: 100.0,
            show_outline: false,
            show_source: false,
            show_log: false,
            selected: Some(vec![0]),
            selection_range: None,
            edit_buf: HashMap::new(),
            focus_prev: None,
            scroll_to: None,
            undo: Vec::new(),
            redo: Vec::new(),
            status: "Untitled LaTeXCraft document".to_string(),
            find_open: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_index: 0,
            dialog: None,
            formula_text: String::new(),
            math_label: String::new(),
            graphics_name: String::new(),
            graphics_scale: "100".to_string(),
            graphics_width: String::new(),
            graphics_height: String::new(),
            graphics_keep_aspect: false,
            graphics_scale_before_rotation: false,
            graphics_dark_mode_sensitive: false,
            graphics_rotate: "0".to_string(),
            graphics_origin: "center".to_string(),
            graphics_clip: false,
            graphics_draft: false,
            graphics_bbox: [
                "0bp".to_string(),
                "0bp".to_string(),
                "0bp".to_string(),
                "0bp".to_string(),
            ],
            graphics_special: String::new(),
            graphics_group: String::new(),
            graphics_lyxscale: "100".to_string(),
            graphics_tab: 0,
            graphics_target: None,
            image_assets: HashMap::new(),
            image_textures: HashMap::new(),
            link_url: String::new(),
            link_text: String::new(),
            label_name: String::new(),
            label_target: None,
            ref_name: String::new(),
            ref_format: "ref".to_string(),
            ref_plural: false,
            ref_caps: false,
            ref_noprefix: false,
            ref_nolink: false,
            ref_filter: String::new(),
            ref_sort: "none".to_string(),
            ref_group: false,
            ref_in_buffer: true,
            cite_key: String::new(),
            citation_command: "cite".to_string(),
            citation_before: String::new(),
            citation_after: String::new(),
            citation_literal: false,
            citation_force_upper: false,
            citation_all_authors: false,
            citation_filter: String::new(),
            citation_style: "basic".to_string(),
            citation_pretextlist: String::new(),
            citation_posttextlist: String::new(),
            include_name: String::new(),
            include_kind: "include".to_string(),
            include_listparams: String::new(),
            include_preview: false,
            include_bypass_validation: false,
            include_mark_spaces: false,
            bib_files: String::new(),
            bib_style: "plain".to_string(),
            bib_print: "btPrintCited".to_string(),
            bib_options: String::new(),
            bib_discovered: Vec::new(),
            bib_preview: String::new(),
            index_term: String::new(),
            index_name: "idx".to_string(),
            index_sortkey: String::new(),
            index_subentry: String::new(),
            index_see: String::new(),
            index_seealso: String::new(),
            index_range: "none".to_string(),
            index_pageformat: "default".to_string(),
            nomencl_symbol: String::new(),
            nomencl_description: String::new(),
            nomencl_prefix: String::new(),
            nomencl_literal: false,
            nomencl_print_width_mode: "auto".to_string(),
            nomencl_print_width: "3cm".to_string(),
            index_print_name: "idx".to_string(),
            space_kind: "~".to_string(),
            space_length: "1em".to_string(),
            box_kind: "Frameless".to_string(),
            box_content: String::new(),
            box_width: String::new(),
            box_height: String::new(),
            box_align: "c".to_string(),
            box_valign: "c".to_string(),
            box_inner: "none".to_string(),
            box_thickness: "0.4pt".to_string(),
            box_separation: "3pt".to_string(),
            box_shadowsize: "4pt".to_string(),
            box_framecolor: "black".to_string(),
            box_backgroundcolor: "none".to_string(),
            box_allow_page_breaks: false,
            float_kind: "figure".to_string(),
            float_caption: String::new(),
            float_content: String::new(),
            float_placement_mode: "document".to_string(),
            float_alignment_mode: "document".to_string(),
            float_wide: false,
            float_sideways: false,
            vspace_kind: "medskip".to_string(),
            vspace_length: "1em".to_string(),
            vspace_keep: false,
            phantom_kind: "Phantom".to_string(),
            phantom_content: String::new(),
            line_width: "100line%".to_string(),
            line_height: "1pt".to_string(),
            line_offset: "0.5ex".to_string(),
            text_family: "default".to_string(),
            text_series: "default".to_string(),
            text_shape: "default".to_string(),
            text_size: "default".to_string(),
            text_color: String::new(),
            text_emph: false,
            text_noun: false,
            text_underline: false,
            text_strikeout: false,
            text_language: String::new(),
            text_nospellcheck: false,
            text_apply_immediate: false,
            para_align: "default".to_string(),
            para_line_spacing: "default".to_string(),
            para_spacing_value: String::new(),
            para_label_width: String::new(),
            para_noindent: false,
            info_type: "date".to_string(),
            info_arg: "ISO".to_string(),
            info_format: "ISO".to_string(),
            counter_action: "set".to_string(),
            counter_name: "section".to_string(),
            counter_value: "1".to_string(),
            counter_lyxonly: false,
            branch_name: String::new(),
            branch_inverted: false,
            branch_selected: true,
            branch_content: String::new(),
            wrap_kind: "figure".to_string(),
            wrap_placement: "l".to_string(),
            wrap_width: "40col%".to_string(),
            wrap_overhang: "0cm".to_string(),
            wrap_lines: 0,
            wrap_content: String::new(),
            wrap_caption: String::new(),
            script_kind: "superscript".to_string(),
            script_content: String::new(),
            preview_content: String::new(),
            listing_code: String::new(),
            listing_language: "Python".to_string(),
            listing_caption: String::new(),
            listing_label: String::new(),
            listing_params: String::new(),
            listing_inline: false,
            external_template: "RasterImage".to_string(),
            external_filename: String::new(),
            external_extra: String::new(),
            external_rotate: "0".to_string(),
            external_options: String::new(),
            external_output: String::new(),
            symbol_category: "Greek".to_string(),
            matrix_env: "pmatrix".to_string(),
            matrix_rows: 2,
            matrix_cols: 2,
            delimiter_left: "(".to_string(),
            delimiter_right: ")".to_string(),
            delimiter_content: "x".to_string(),
            macro_name: "mycommand".to_string(),
            macro_args: 1,
            macro_body: String::new(),
            macro_optional: false,
            macro_default: String::new(),
            macro_greedy: false,
            nested_target: None,
            nested_kind: String::new(),
            nested_content: String::new(),
            nested_caption: String::new(),
            nested_opts: String::new(),
            nested_raw: String::new(),
            nested_has_caption: false,
            tex_code: String::new(),
            note_text: String::new(),
            table_rows: 3,
            table_cols: 3,
            table_align: "center".to_string(),
            table_col_width: "2cm".to_string(),
            table_settings_tab: 0,
            table_settings_valign: "middle".to_string(),
            table_settings_rotate: "0".to_string(),
            table_settings_booktabs: false,
            table_settings_longtable: false,
            table_settings_col_width: "2cm".to_string(),
            table_settings_varwidth: false,
            table_settings_cell_valign: "top".to_string(),
            table_settings_cell_align: "center".to_string(),
            table_settings_cell_rotate: "0".to_string(),
            table_settings_header_row: false,
            table_settings_first_header: false,
            table_settings_footer_row: false,
            table_settings_last_footer: false,
            settings_class: "article".to_string(),
            settings_language: "english".to_string(),
            settings_paper: "default".to_string(),
            settings_font: "default".to_string(),
            settings_preamble: String::new(),
            settings_tab: 0,
            settings_orientation: "portrait".to_string(),
            settings_spacing: "single".to_string(),
            settings_use_geometry: false,
            settings_margin_left: "2.5cm".to_string(),
            settings_margin_top: "2cm".to_string(),
            settings_margin_right: "3cm".to_string(),
            settings_margin_bottom: "2.5cm".to_string(),
            settings_font_default: "default".to_string(),
            settings_roman: "default".to_string(),
            settings_sans: "default".to_string(),
            settings_typewriter: "default".to_string(),
            settings_math: "auto".to_string(),
            settings_non_tex_fonts: false,
            settings_font_sc: false,
            settings_font_osf: false,
            settings_microtype: false,
            settings_dash_ligatures: true,
            settings_paragraph_sep: "indent".to_string(),
            settings_paragraph_indent: "default".to_string(),
            settings_defskip: "medskip".to_string(),
            settings_tablestyle: "default".to_string(),
            settings_paper_width: String::new(),
            settings_paper_height: String::new(),
            settings_sides: "1".to_string(),
            settings_pagestyle: "default".to_string(),
            settings_suppress_date: false,
            settings_justification: true,
            settings_headheight: String::new(),
            settings_headsep: String::new(),
            settings_footskip: String::new(),
            settings_columnsep: String::new(),
            settings_quotes_style: "english".to_string(),
            settings_secnumdepth: 3,
            settings_tocdepth: 3,
            settings_cite_engine: "basic".to_string(),
            settings_cite_engine_type: "default".to_string(),
            settings_biblio_style: "plain".to_string(),
            settings_biblio_opts: String::new(),
            settings_use_bibtopic: false,
            settings_math_indent: false,
            settings_math_indent_value: String::new(),
            settings_math_numbering_side: "default".to_string(),
            settings_default_output_format: "default".to_string(),
            settings_output_sync: false,
            settings_modules: String::new(),
            settings_local_layout: String::new(),
            settings_includeonly: String::new(),
            settings_tracking_changes: false,
            settings_output_changes: false,
            settings_use_indices: false,
            settings_hyperref: false,
            settings_refstyle: false,
            settings_formatted_ref: false,
            settings_float_placement: String::new(),
            settings_float_alignment: String::new(),
            settings_listings_params: String::new(),
            settings_use_minted: false,
            settings_bullets: String::new(),
            settings_branches: Vec::new(),
            settings_new_branch: String::new(),
            settings_encoding: "utf8".to_string(),
            settings_fontencoding: "auto".to_string(),
            settings_font_options: String::new(),
            settings_font_scale_sf: "100".to_string(),
            settings_font_scale_tt: "100".to_string(),
            settings_language_package: "default".to_string(),
            settings_shell_escape: false,
            settings_html_math_output: "0".to_string(),
            settings_html_css_as_file: false,
            settings_html_be_strict: false,
            settings_docbook_table_output: "0".to_string(),
            settings_math_packages: Vec::new(),
            settings_color_font: String::new(),
            settings_color_note: String::new(),
            settings_color_background: String::new(),
            settings_color_box: String::new(),
            engine: Engine::Auto,
            compile_log: None,
            pdf: None,
            pdf_name: String::new(),
            recent: Vec::new(),
            show_about_first_run: false,
            last_title: String::new(),
            fonts_installed: false,
            inline_formula: None,
            focus_request: None,
            selected_cell: None,
            find_case_sensitive: false,
            find_whole_words: false,
            show_toolbar_extra: true,
            show_toolbar_math: true,
            split_view: false,
            spell_output: String::new(),
            thesaurus_word: String::new(),
            thesaurus_output: String::new(),
            tex_info_text: String::new(),
            compare_path: String::new(),
            compare_output: String::new(),
            ipa_kind: "ipa".to_string(),
            ipa_content: String::new(),
            command_text: String::new(),
            command_output: String::new(),
            spell_words: Vec::new(),
            spell_selected: String::new(),
            spell_suggestions: String::new(),
            spell_suggestion_list: Vec::new(),
            spell_ignored: Vec::new(),
            show_toolbar_table: false,
            show_toolbar_review: false,
            show_toolbar_vcs: false,
            prefs_tab: 0,
            spell_language: "en".to_string(),
            reconfigure_output: String::new(),
            block_clipboard: None,
            block_clipboard_history: Vec::new(),
            quote_kind: "eld".to_string(),
            code_text: String::new(),
            code_layout: "Verbatim".to_string(),
            code_use_listing: false,
            code_language: "Python".to_string(),
            undo_key: None,
            find_scope: "document".to_string(),
            find_regex: false,
            inactive_docs: Vec::new(),
            allow_close: false,
        };
        app.rebuild_cache();
        app
    }

    pub fn open_file_at_start(&mut self, path: PathBuf) {
        if let Ok(bytes) = std::fs::read(&path) {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("document.lyx")
                .to_string();
            self.load_opened(OpenedFile {
                name,
                bytes,
                path: Some(path),
            });
        }
    }

    pub fn rebuild_cache(&mut self) {
        fn walk(blocks: &[Block], prefix: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, String)>) {
            for (i, b) in blocks.iter().enumerate() {
                prefix.push(i);
                out.push((prefix.clone(), crate::editor::ui_text(b)));
                walk(&b.deeper, prefix, out);
                prefix.pop();
            }
        }
        let mut entries = Vec::new();
        walk(&self.doc.blocks, &mut Vec::new(), &mut entries);
        self.edit_buf.clear();
        for (path, text) in entries {
            self.edit_buf.insert(path, text);
        }
    }

    pub fn block(&self, path: &[usize]) -> Option<&Block> {
        let (last, rest) = path.split_last()?;
        let mut blocks = &self.doc.blocks;
        for idx in rest {
            let b = blocks.get(*idx)?;
            blocks = &b.deeper;
        }
        blocks.get(*last)
    }

    pub fn block_mut(&mut self, path: &[usize]) -> Option<&mut Block> {
        let (last, rest) = path.split_last()?;
        let mut blocks = &mut self.doc.blocks;
        for idx in rest {
            let b = blocks.get_mut(*idx)?;
            blocks = &mut b.deeper;
        }
        blocks.get_mut(*last)
    }

    /// The paragraph block a formula edit targets (top-level block or a table cell block).
    pub fn formula_block(
        &self,
        path: &[usize],
        cell: Option<(usize, usize, usize)>,
    ) -> Option<&Block> {
        match cell {
            Some((r, c, bi)) => {
                let block = self.block(path)?;
                for run in &block.runs {
                    if let Inline::Tabular { table } = run {
                        return table
                            .rows
                            .get(r)
                            .and_then(|row| row.get(c))
                            .and_then(|cell| cell.blocks.get(bi));
                    }
                }
                None
            }
            None => self.block(path),
        }
    }

    /// Mutable form of [`Self::formula_block`], creating a missing cell block if needed.
    pub fn formula_block_mut(
        &mut self,
        path: &[usize],
        cell: Option<(usize, usize, usize)>,
    ) -> Option<&mut Block> {
        match cell {
            Some((r, c, bi)) => {
                let block = self.block_mut(path)?;
                for run in &mut block.runs {
                    if let Inline::Tabular { table } = run {
                        let tc = table.rows.get_mut(r)?.get_mut(c)?;
                        while tc.blocks.len() <= bi {
                            tc.blocks.push(Block::new("Plain Layout"));
                        }
                        return tc.blocks.get_mut(bi);
                    }
                }
                None
            }
            None => self.block_mut(path),
        }
    }

    pub fn selected_block(&self) -> Option<&Block> {
        self.selected.as_deref().and_then(|p| self.block(p))
    }

    /// Write the source currently being edited in an inline math element back into the
    /// document model so previews, saving and export always see the latest text.
    pub(crate) fn apply_inline_formula_text(&mut self, edit: &InlineFormulaEdit) {
        let inner = crate::math_render::clean_source(&edit.text);
        let source = if edit.display {
            if inner.trim().is_empty() {
                "\\[\n\n\\]".to_string()
            } else {
                format!("\\[\n{}\n\\]", inner.trim())
            }
        } else if inner.trim().is_empty() {
            "$ $".to_string()
        } else {
            format!("${}$", inner.trim())
        };
        if let Some(b) = self.formula_block_mut(&edit.path, edit.cell)
            && let Some(Inline::Formula { source: slot }) = b.runs.get_mut(edit.index)
        {
            *slot = source;
        }
        if let Some(top) = self.block(&edit.path).cloned() {
            let t = crate::editor::ui_text(&top);
            self.edit_buf.insert(edit.path.clone(), t);
        }
        self.selected = Some(edit.path.clone());
        self.selected_cell = edit.cell;
        self.dirty = true;
    }

    /// Discard or clean up the active inline math element (called after Enter/click-away
    /// or when an action wants to finish math mode).
    pub(crate) fn finish_active_math(&mut self, remove_if_empty: bool) {
        let Some(edit) = self.inline_formula.take() else {
            return;
        };
        let inner = crate::math_render::clean_source(&edit.text);
        if inner.trim().is_empty() && remove_if_empty {
            self.push_undo();
            if let Some(b) = self.formula_block_mut(&edit.path, edit.cell)
                && edit.index < b.runs.len()
            {
                b.runs.remove(edit.index);
            }
            if let Some(top) = self.block(&edit.path).cloned() {
                let t = crate::editor::ui_text(&top);
                self.edit_buf.insert(edit.path.clone(), t);
            }
            self.dirty = true;
        } else {
            self.apply_inline_formula_text(&edit);
        }
    }

    /// Transform the active inline formula text (used by math styles/spacing/CAS) and
    /// keep its editor focused.
    pub(crate) fn transform_active_math(&mut self, f: impl FnOnce(&str) -> String) -> bool {
        let Some(mut edit) = self.inline_formula.clone() else {
            return false;
        };
        let inner = crate::math_render::clean_source(&edit.text);
        edit.text = f(&inner);
        edit.cursor = Some(edit.text.len());
        edit.focus_requested = true;
        self.apply_inline_formula_text(&edit);
        self.inline_formula = Some(edit);
        true
    }

    /// Insert a math snippet at the caret of the active inline formula. If no formula is
    /// active, a new inline math element is created at the document caret and receives the
    /// snippet. This is what the math palette buttons use, so symbols are always usable
    /// without any popup dialog.
    pub(crate) fn insert_math_snippet(&mut self, raw_snippet: &str) -> bool {
        let mut snippet = raw_snippet.trim().to_string();
        if snippet.starts_with("$$") && snippet.ends_with("$$") && snippet.len() >= 4 {
            snippet = snippet[2..snippet.len() - 2].to_string();
        } else if snippet.starts_with('$') && snippet.ends_with('$') && snippet.len() >= 2 {
            snippet = snippet[1..snippet.len() - 1].to_string();
        } else if snippet.starts_with("\\[") && snippet.ends_with("\\]") {
            snippet = snippet[2..snippet.len() - 2].trim().to_string();
        }
        if self.inline_formula.is_none() {
            self.start_inline_formula(false);
        }
        let Some(mut edit) = self.inline_formula.clone() else {
            return false;
        };
        let mut pos = edit.cursor.unwrap_or(edit.text.len()).min(edit.text.len());
        while pos > 0 && !edit.text.is_char_boundary(pos) {
            pos -= 1;
        }
        edit.text.insert_str(pos, &snippet);
        edit.cursor = Some(pos + snippet.len());
        edit.focus_requested = true;
        self.apply_inline_formula_text(&edit);
        self.inline_formula = Some(edit);
        true
    }

    pub fn find_label_path_pub(&self, label: &str) -> Option<Vec<usize>> {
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

    pub fn selected_table(&self) -> Option<&Table> {
        self.selected_block().and_then(|b| {
            b.runs.iter().find_map(|r| match r {
                Inline::Tabular { table } => Some(table),
                _ => None,
            })
        })
    }

    pub fn selected_table_mut(&mut self) -> Option<&mut Table> {
        let path = self.selected.clone()?;
        self.block_mut(&path)?
            .runs
            .iter_mut()
            .find_map(|r| match r {
                Inline::Tabular { table } => Some(table),
                _ => None,
            })
    }

    pub fn push_undo(&mut self) {
        self.undo_key = None;
        if self.undo.last() != Some(&self.doc) {
            self.undo.push(self.doc.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    /// Like [`Self::push_undo`], but coalesces consecutive edits that share `key` so typing
    /// and repeated edits in one paragraph undo as a single step.
    pub fn push_undo_grouped(&mut self, key: impl Into<String>) {
        let key = key.into();
        if self.undo_key.as_deref() == Some(key.as_str()) {
            self.redo.clear();
            return;
        }
        self.undo_key = Some(key);
        if self.undo.last() != Some(&self.doc) {
            self.undo.push(self.doc.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    pub fn undo_action(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, prev));
            self.dirty = true;
            self.selected = Some(vec![0]);
            self.focus_prev = None;
            self.rebuild_cache();
            self.status = "Undo".to_string();
        }
    }

    pub fn redo_action(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, next));
            self.dirty = true;
            self.rebuild_cache();
            self.status = "Redo".to_string();
        }
    }

    pub fn load_opened(&mut self, file: OpenedFile) {
        let is_tex = file.name.to_ascii_lowercase().ends_with(".tex");
        let result = if is_tex {
            latexcraft_core::import_tex(&file.bytes)
        } else {
            let text = String::from_utf8_lossy(&file.bytes);
            latexcraft_core::parse_lyx(&text).map_err(|e| e.to_string())
        };
        match result {
            Ok(doc) => {
                self.stash_current();
                self.doc = doc;
                self.path = if is_tex { None } else { file.path.clone() };
                self.file_name = if is_tex {
                    let stem = file.name.trim_end_matches(".tex").trim_end_matches(".TEX");
                    format!("{stem}.lyx")
                } else {
                    file.name.clone()
                };
                self.dirty = false;
                self.undo.clear();
                self.redo.clear();
                self.selected = Some(vec![0]);
                self.focus_prev = None;
                self.inline_formula = None;
                self.focus_request = None;
                self.selected_cell = None;
                self.rebuild_cache();
                if let Some(p) = file.path {
                    self.recent.retain(|r| r != &p);
                    self.recent.insert(0, p);
                    self.recent.truncate(10);
                }
                self.status = format!("Document {} is open.", self.file_name);
            }
            Err(e) => {
                self.status = format!("Could not open {}: {e}", file.name);
            }
        }
    }

    fn document_bytes(&self, format: SaveFormat) -> Result<Vec<u8>, String> {
        match format {
            SaveFormat::Lyx => Ok(latexcraft_core::write_lyx(&self.doc).into_bytes()),
            SaveFormat::Tex => Ok(latexcraft_core::export_latex(&self.doc).into_bytes()),
            SaveFormat::Zip => {
                let stem = self.file_stem();
                if self.backend.is_web() {
                    let backend = &self.backend;
                    latexcraft_core::export_zip_with_assets(&self.doc, &stem, &|path| {
                        backend.read_asset(path)
                    })
                } else {
                    latexcraft_core::export_zip(
                        &self.doc,
                        &stem,
                        self.path.as_deref().and_then(Path::parent),
                    )
                }
            }
            SaveFormat::Pdf => self
                .pdf
                .clone()
                .ok_or_else(|| "No compiled PDF is available.".to_string()),
            SaveFormat::Text => Ok(latexcraft_core::export_text(&self.doc).into_bytes()),
            SaveFormat::Html => Ok(latexcraft_core::export_html(&self.doc).into_bytes()),
            SaveFormat::Docbook => Ok(latexcraft_core::export_docbook(&self.doc).into_bytes()),
            SaveFormat::Dvi => Err("Compile to DVI first.".to_string()),
        }
    }

    pub fn file_stem(&self) -> String {
        let s = self
            .file_name
            .trim_end_matches(".lyx")
            .trim_end_matches(".tex");
        if s.is_empty() {
            "document".to_string()
        } else {
            s.to_string()
        }
    }

    fn save_current(&mut self) -> bool {
        let format = if self
            .path
            .as_ref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("tex"))
        {
            SaveFormat::Tex
        } else {
            SaveFormat::Lyx
        };
        let bytes = match self.document_bytes(format) {
            Ok(b) => b,
            Err(e) => {
                self.status = e;
                return false;
            }
        };
        if let Some(path) = self.path.clone() {
            match self.backend.save_path(format, &path, &bytes) {
                Ok(()) => {
                    self.dirty = false;
                    self.status = format!("Saved {}", path.display());
                    true
                }
                Err(e) => {
                    self.status = format!("Save failed: {e}");
                    false
                }
            }
        } else {
            self.save_as(format);
            !self.dirty
        }
    }

    fn current_is_meaningful(&self) -> bool {
        self.path.is_some()
            || self.dirty
            || self
                .doc
                .blocks
                .iter()
                .any(|b| !b.plain_text().trim().is_empty())
    }

    fn stash_current(&mut self) {
        if !self.current_is_meaningful() {
            return;
        }
        let tab = DocTab {
            doc: self.doc.clone(),
            path: self.path.clone(),
            file_name: self.file_name.clone(),
            dirty: self.dirty,
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            selected: self.selected.clone(),
            selected_cell: self.selected_cell,
        };
        self.inactive_docs.push(tab);
    }

    fn switch_to_tab(&mut self, index: usize) {
        if index >= self.inactive_docs.len() {
            return;
        }
        let tab = self.inactive_docs[index].clone();
        let old = DocTab {
            doc: std::mem::replace(&mut self.doc, tab.doc),
            path: std::mem::replace(&mut self.path, tab.path),
            file_name: std::mem::replace(&mut self.file_name, tab.file_name),
            dirty: std::mem::replace(&mut self.dirty, tab.dirty),
            undo: std::mem::replace(&mut self.undo, tab.undo),
            redo: std::mem::replace(&mut self.redo, tab.redo),
            selected: std::mem::replace(&mut self.selected, tab.selected),
            selected_cell: std::mem::replace(&mut self.selected_cell, tab.selected_cell),
        };
        self.inactive_docs[index] = old;
        self.focus_prev = None;
        self.focus_request = None;
        self.inline_formula = None;
        self.graphics_target = None;
        self.rebuild_cache();
        self.status = format!("Switched to {}", self.file_name);
    }

    fn close_document(&mut self) {
        if !self.inactive_docs.is_empty() {
            self.switch_to_tab(0);
            self.inactive_docs.remove(0);
            return;
        }
        self.doc = Document::new();
        self.path = None;
        self.file_name = "Untitled.lyx".to_string();
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.selected = Some(vec![0]);
        self.focus_prev = None;
        self.inline_formula = None;
        self.focus_request = None;
        self.selected_cell = None;
        self.graphics_target = None;
        self.rebuild_cache();
        self.status = "Document closed".to_string();
    }

    fn reset_document(&mut self) {
        self.stash_current();
        self.doc = Document::new();
        self.path = None;
        self.file_name = "Untitled.lyx".to_string();
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.selected = Some(vec![0]);
        self.focus_prev = None;
        self.compile_log = None;
        self.pdf = None;
        self.inline_formula = None;
        self.focus_request = None;
        self.selected_cell = None;
        self.graphics_target = None;
        self.image_textures.clear();
        graphics::clear_dimensions();
        self.rebuild_cache();
        self.status = "New document created.".to_string();
    }

    fn open_path(&mut self, path: PathBuf) {
        if let Ok(bytes) = std::fs::read(&path) {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("document.lyx")
                .to_string();
            self.load_opened(OpenedFile {
                name,
                bytes,
                path: Some(path),
            });
        }
    }

    fn request_open_checked(&mut self, ctx: &egui::Context) {
        if self.dirty {
            self.dialog = Some(DialogKind::UnsavedChanges {
                action: UnsavedAction::Open,
            });
        } else {
            self.backend.request_open(ctx);
            self.status = "Choose a .lyx or .tex file…".to_string();
        }
    }

    fn open_path_checked(&mut self, path: PathBuf) {
        if self.dirty {
            self.dialog = Some(DialogKind::UnsavedChanges {
                action: UnsavedAction::OpenPath(path),
            });
        } else {
            self.open_path(path);
        }
    }

    fn quit_checked(&mut self, ctx: &egui::Context) {
        if self.dirty {
            self.dialog = Some(DialogKind::UnsavedChanges {
                action: UnsavedAction::Quit,
            });
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(crate) fn finish_unsaved(&mut self, ctx: &egui::Context, save: bool) {
        let Some(DialogKind::UnsavedChanges { action }) = self.dialog.clone() else {
            return;
        };
        if save && !self.save_current() {
            self.dialog = Some(DialogKind::UnsavedChanges { action });
            return;
        }
        self.dialog = None;
        match action {
            UnsavedAction::New => self.reset_document(),
            UnsavedAction::Open => {
                self.backend.request_open(ctx);
                self.status = "Choose a .lyx or .tex file…".to_string();
            }
            UnsavedAction::OpenPath(path) => self.open_path(path),
            UnsavedAction::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn save_as(&mut self, format: SaveFormat) {
        let bytes = match self.document_bytes(format) {
            Ok(b) => b,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let suggested = format!("{}.{}", self.file_stem(), format.extension());
        match self.backend.save_as(format, &suggested, &bytes) {
            Ok(path) => {
                if let Some(path) = path {
                    if format == SaveFormat::Lyx {
                        self.path = Some(path.clone());
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            self.file_name = name.to_string();
                        }
                        self.dirty = false;
                        self.recent.retain(|r| r != &path);
                        self.recent.insert(0, path.clone());
                        self.status = format!("Saved {}", path.display());
                    } else {
                        self.status = format!("Exported {}", path.display());
                    }
                } else {
                    if format == SaveFormat::Lyx {
                        self.dirty = false;
                    }
                    self.status = format!("Downloaded {suggested}");
                }
            }
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }

    fn compile(&mut self, view: bool) {
        let options_source = self.path.as_deref().and_then(Path::parent);
        match self
            .backend
            .compile_pdf(&self.doc, options_source, self.engine)
        {
            Ok(result) => {
                self.compile_log = Some(result.log.clone());
                if result.success {
                    if let Some(pdf) = result.pdf {
                        let name = format!("{}.pdf", self.file_stem());
                        self.pdf_name = name.clone();
                        if let Some(path) = self.path.as_ref() {
                            let pdf_path = path.with_extension("pdf");
                            let _ = self.backend.save_path(SaveFormat::Pdf, &pdf_path, &pdf);
                        }
                        if view {
                            self.backend.view_pdf(&pdf, &name);
                        }
                        self.pdf = Some(pdf);
                        self.status = format!("{} compiled with {}.", name, result.engine.label());
                    } else {
                        self.show_log = true;
                        self.status = "LaTeX finished without producing a PDF.".to_string();
                    }
                } else {
                    self.show_log = true;
                    self.status = "LaTeX compilation failed — see the messages pane.".to_string();
                }
            }
            Err(e) => {
                self.compile_log = Some(e.clone());
                self.show_log = true;
                self.status = e;
            }
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        let cmd = Modifiers::COMMAND;
        let cmd_shift = Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        let cmd_alt = Modifiers {
            command: true,
            alt: true,
            ..Default::default()
        };
        let alt_shift = Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        };
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        ctx.input_mut(|i| {
            if i.consume_key(cmd, Key::N) {
                actions.push(Action::New);
            }
            if i.consume_key(cmd, Key::O) {
                actions.push(Action::Open);
            }
            if i.consume_key(cmd, Key::S) {
                actions.push(Action::Save);
            }
            if i.consume_key(cmd_shift, Key::S) {
                actions.push(Action::SaveAs);
            }
            if i.consume_key(cmd, Key::R) {
                actions.push(Action::Compile { view: true });
            }
            if i.consume_key(cmd_shift, Key::R) {
                actions.push(Action::Compile { view: false });
            }
            if i.consume_key(cmd, Key::Q) {
                actions.push(Action::Quit);
            }
            if i.consume_key(cmd, Key::F) {
                actions.push(Action::ToggleFind);
            }
            if i.consume_key(cmd, Key::Z) {
                actions.push(Action::Undo);
            }
            if i.consume_key(cmd, Key::Y) || i.consume_key(cmd_shift, Key::Z) {
                actions.push(Action::Redo);
            }
            if i.consume_key(cmd, Key::E) {
                actions.push(Action::ToggleFmt(FmtToggle::Emph));
            }
            if i.consume_key(cmd, Key::B) {
                actions.push(Action::ToggleFmt(FmtToggle::Bold));
            }
            if i.consume_key(cmd, Key::I) {
                actions.push(Action::ToggleFmt(FmtToggle::Emph));
            }
            if i.consume_key(cmd_alt, Key::B) {
                actions.push(Action::ToggleFmt(FmtToggle::Bold));
            }
            if i.consume_key(cmd, Key::W) {
                actions.push(Action::CloseDocument);
            }
            if i.consume_key(cmd_shift, Key::N) {
                actions.push(Action::NewWindow);
            }
            if i.consume_key(cmd_shift, Key::L) {
                actions.push(Action::OpenDialog(DialogKind::Label));
            }
            if i.consume_key(cmd_shift, Key::C) {
                actions.push(Action::OpenDialog(DialogKind::Citation));
            }
            if i.consume_key(Modifiers::NONE, Key::F3) {
                actions.push(Action::FindNext);
            }
            if i.consume_key(cmd_shift, Key::F) {
                actions.push(Action::ToggleFind);
            }
            if i.consume_key(cmd, Key::U) {
                actions.push(Action::ToggleFmt(FmtToggle::Underline));
            }
            if i.consume_key(cmd_shift, Key::P) {
                actions.push(Action::ToggleFmt(FmtToggle::Typewriter));
            }
            if i.consume_key(cmd_shift, Key::O) {
                actions.push(Action::ToggleFmt(FmtToggle::Strikeout));
            }
            if i.consume_key(cmd, Key::M) {
                actions.push(Action::OpenDialog(DialogKind::Formula { display: false }));
            }
            if i.consume_key(cmd_shift, Key::M) {
                actions.push(Action::OpenDialog(DialogKind::Formula { display: true }));
            }
            if i.consume_key(cmd, Key::L) {
                actions.push(Action::OpenDialog(DialogKind::TexCode));
            }
            if i.consume_key(Modifiers::NONE, Key::F2) {
                actions.push(Action::Save);
            }
            if i.consume_key(alt_shift, Key::ArrowRight) {
                actions.push(Action::Indent);
            }
            if i.consume_key(alt_shift, Key::ArrowLeft) {
                actions.push(Action::Outdent);
            }
            if i.consume_key(alt, Key::ArrowUp) {
                actions.push(Action::MoveUp);
            }
            if i.consume_key(alt, Key::ArrowDown) {
                actions.push(Action::MoveDown);
            }
            if i.consume_key(cmd, Key::Equals) || i.consume_key(cmd, Key::Plus) {
                actions.push(Action::ZoomIn);
            }
            if i.consume_key(cmd, Key::Minus) {
                actions.push(Action::ZoomOut);
            }
            if i.consume_key(cmd, Key::Num0) {
                actions.push(Action::ZoomReset);
            }
            if i.consume_key(cmd_alt, Key::O) {
                actions.push(Action::ToggleOutline);
            }
            if i.consume_key(cmd_alt, Key::P) {
                actions.push(Action::ToggleSource);
            }
            if i.consume_key(cmd_alt, Key::M) {
                actions.push(Action::ToggleLog);
            }
            if i.consume_key(Modifiers::NONE, Key::F11) {
                actions.push(Action::Fullscreen);
            }
            if self.dialog.is_some() || self.find_open {
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    if self.dialog.is_some() {
                        actions.push(Action::CloseDialog);
                    } else if self.find_open {
                        actions.push(Action::ToggleFind);
                    }
                }
            }
        });
        self.handle_actions(ctx, actions);
    }

    pub fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::New => {
                    if self.dirty {
                        self.dialog = Some(DialogKind::UnsavedChanges {
                            action: UnsavedAction::New,
                        });
                    } else {
                        self.reset_document();
                    }
                }
                Action::Open => self.request_open_checked(ctx),
                Action::OpenPath(path) => self.open_path_checked(path),
                Action::OpenLoaded(file) => self.load_opened(file),
                Action::Save => {
                    let _ = self.save_current();
                }
                Action::SaveAs => self.save_as(SaveFormat::Lyx),
                Action::ExportTex => self.save_as(SaveFormat::Tex),
                Action::ExportZip => self.save_as(SaveFormat::Zip),
                Action::ExportFormat(format) => {
                    if format == SaveFormat::Dvi {
                        if self.backend.is_web() {
                            self.status = "DVI export uses the system's LaTeX installation and is available in the desktop app.".to_string();
                        } else {
                            match self
                                .backend
                                .compile_dvi(&self.doc, self.path.as_deref().and_then(Path::parent))
                            {
                                Ok(bytes) => {
                                    let name = format!("{}.dvi", self.file_stem());
                                    match self.backend.save_as(SaveFormat::Dvi, &name, &bytes) {
                                        Ok(Some(p)) => {
                                            self.status = format!("Exported {}", p.display())
                                        }
                                        Ok(None) => {}
                                        Err(e) => self.status = e,
                                    }
                                }
                                Err(e) => self.status = e,
                            }
                        }
                    } else {
                        self.save_as(format);
                    }
                }
                Action::Compile { view } => {
                    if self.backend.is_web() {
                        self.status = "PDF compilation is desktop-only. On the web, save the .lyx document or export .tex / .zip.".to_string();
                    } else {
                        self.compile(view);
                    }
                }
                Action::Quit => self.quit_checked(ctx),
                Action::Undo => self.undo_action(),
                Action::Redo => self.redo_action(),
                Action::ToggleFind => {
                    self.find_open = !self.find_open;
                    if self.find_open {
                        self.dialog = None;
                    }
                }
                Action::FindNext => self.find_next(),
                Action::ReplaceAll => self.replace_all(),
                Action::SetLayout(layout) => {
                    if let Some(path) = self.selected.clone() {
                        self.push_undo();
                        if let Some(b) = self.block_mut(&path) {
                            b.layout = layout.clone();
                        }
                        self.dirty = true;
                        self.status = format!(
                            "Paragraph layout: {}",
                            latexcraft_core::layout_menu_label(&layout)
                        );
                    }
                }
                Action::InsertLayout(layout) => {
                    let pos = self
                        .selected
                        .clone()
                        .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                    self.push_undo();
                    let mut b = Block::new(layout.clone());
                    b.runs.clear();
                    insert_block_after(&mut self.doc.blocks, &pos, b);
                    self.selected = Some(next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = format!(
                        "Inserted {} paragraph",
                        latexcraft_core::layout_menu_label(&layout)
                    );
                }
                Action::InsertParagraph => {
                    let pos = self
                        .selected
                        .clone()
                        .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                    self.push_undo();
                    insert_block_after(&mut self.doc.blocks, &pos, Block::new("Standard"));
                    self.selected = Some(next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = "New paragraph".to_string();
                }
                Action::DeleteParagraph => {
                    if let Some(path) = self.selected.clone() {
                        if self.doc.blocks.len() + count_nested(&self.doc.blocks) > 1 {
                            self.push_undo();
                            remove_block(&mut self.doc.blocks, &path);
                            if self.doc.blocks.is_empty() {
                                self.doc.blocks.push(Block::new("Standard"));
                            }
                            self.selected = Some(vec![0]);
                            self.dirty = true;
                            self.rebuild_cache();
                            self.status = "Paragraph deleted".to_string();
                        }
                    }
                }
                Action::MoveUp => self.move_selected(-1),
                Action::MoveDown => self.move_selected(1),
                Action::Indent => self.indent_selected(),
                Action::Outdent => self.outdent_selected(),
                Action::ToggleFmt(kind) => self.toggle_format(kind),
                Action::Align(align) => {
                    if let Some(path) = self.selected.clone() {
                        self.push_undo();
                        if let Some(b) = self.block_mut(&path) {
                            b.align = align;
                            b.props.retain(|p| !p.trim_start().starts_with("\\align"));
                            if let Some(v) = align.as_lyx() {
                                b.props.push(format!("\\align {v}"));
                            }
                        }
                        self.dirty = true;
                    }
                }
                Action::OpenDialog(kind) => self.open_dialog(kind),
                Action::CloseDialog => self.dialog = None,
                Action::ConfirmDialog => self.confirm_dialog(),
                Action::InsertCommand(cmd) => self.append_inline(Inline::Command(cmd)),
                Action::InsertInline(inline) => self.append_inline(inline),
                Action::InsertBlock(block) => {
                    let pos = self
                        .selected
                        .clone()
                        .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                    self.push_undo();
                    insert_block_after(&mut self.doc.blocks, &pos, block);
                    self.selected = Some(next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                }
                Action::InsertGraphic(g) => self.append_inline(Inline::Graphics(g)),
                Action::InsertTable(t) => {
                    let pos = self
                        .selected
                        .clone()
                        .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                    self.push_undo();
                    let mut b = Block::new("Standard");
                    b.runs.push(Inline::Tabular { table: t });
                    crate::insert_block_after(&mut self.doc.blocks, &pos, b);
                    self.selected = Some(crate::next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = "Table inserted".to_string();
                }
                Action::InsertNote { kind, text } => {
                    let mut b = Block::new("Plain Layout");
                    if !text.is_empty() {
                        b.set_plain_text(&text);
                    }
                    self.append_inline(Inline::Nested(NestedInset {
                        kind,
                        opts: vec!["status collapsed".to_string()],
                        blocks: vec![b],
                        raw_body: Vec::new(),
                    }));
                }
                Action::InsertTexCode(code) => {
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
                        kind: "ERT".to_string(),
                        opts: vec!["status collapsed".to_string()],
                        blocks,
                        raw_body: Vec::new(),
                    }));
                }
                Action::InsertFormula { source, display } => {
                    if !display {
                        // Palette/symbol buttons insert directly into the active inline
                        // math element (creating one when needed), never into a popup.
                        self.insert_math_snippet(&source);
                        self.status = "Inserted into math element".to_string();
                    } else {
                        if self.inline_formula.is_some() {
                            self.finish_active_math(true);
                        }
                        let source = if source.trim_start().starts_with("\\[")
                            || source.trim_start().starts_with("\\begin")
                        {
                            source
                        } else {
                            format!("\\[\n{}\n\\]", source.trim())
                        };
                        let mut b = Block::new("Standard");
                        b.runs.push(Inline::Formula { source });
                        let pos = self
                            .selected
                            .clone()
                            .unwrap_or_else(|| vec![self.doc.blocks.len().saturating_sub(1)]);
                        self.push_undo();
                        insert_block_after(&mut self.doc.blocks, &pos, b);
                        self.selected = Some(next_path(&pos, &self.doc.blocks));
                        self.dirty = true;
                        self.rebuild_cache();
                    }
                }
                Action::MathFontStyle(cmd) => {
                    let active_cmd = cmd.clone();
                    if self.transform_active_math(|inner| match active_cmd.as_str() {
                        "limits" | "nolimits" => {
                            let mut out = inner.to_string();
                            for op in [
                                "\\sum", "\\prod", "\\int", "\\oint", "\\bigcup", "\\bigcap",
                                "\\lim", "\\max", "\\min", "\\sup", "\\inf",
                            ] {
                                if let Some(pos) = out.find(op) {
                                    let after = pos + op.len();
                                    out.insert_str(after, &format!("\\{active_cmd}"));
                                    break;
                                }
                            }
                            if out == inner {
                                out.push_str(&format!("\\{active_cmd}"));
                            }
                            out
                        }
                        "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => {
                            format!("{{\\{active_cmd} {inner}}}")
                        }
                        _ => format!("\\{active_cmd}{{{inner}}}"),
                    }) {
                        self.status = format!("Applied math style \\{cmd}");
                        continue;
                    }
                    let path = self.selected.clone().unwrap_or_else(|| vec![0]);
                    let mut mutated = false;
                    if let Some(b) = self.block_mut(&path) {
                        if let Some(Inline::Formula { source }) = b
                            .runs
                            .iter_mut()
                            .find(|r| matches!(r, Inline::Formula { .. }))
                        {
                            let inner = crate::math_render::clean_source(source);
                            let display = crate::math_render::is_display_source(source);
                            let wrapped = match cmd.as_str() {
                                "limits" | "nolimits" => {
                                    let mut out = inner.clone();
                                    for op in [
                                        "\\sum", "\\prod", "\\int", "\\oint", "\\bigcup",
                                        "\\bigcap", "\\lim", "\\max", "\\min", "\\sup", "\\inf",
                                    ] {
                                        if let Some(pos) = out.find(op) {
                                            let after = pos + op.len();
                                            out.insert_str(after, &format!("\\{cmd}"));
                                            break;
                                        }
                                    }
                                    if out == inner {
                                        out.push_str(&format!("\\{cmd}"));
                                    }
                                    out
                                }
                                "displaystyle" | "textstyle" | "scriptstyle"
                                | "scriptscriptstyle" => {
                                    format!("{{\\{cmd} {inner}}}")
                                }
                                _ => format!("\\{cmd}{{{inner}}}"),
                            };
                            *source = if display {
                                format!("\\[\n{wrapped}\n\\]")
                            } else {
                                format!("${wrapped}$")
                            };
                            mutated = true;
                        }
                    }
                    if mutated {
                        if let Some(top) = self.block(&path).cloned() {
                            let t = crate::editor::ui_text(&top);
                            self.edit_buf.insert(path, t);
                        }
                        self.dirty = true;
                        self.status = format!("Applied math style \\{cmd}");
                    } else {
                        self.append_inline(Inline::Formula {
                            source: format!("$\\{cmd}{{x}}$"),
                        });
                        self.status = format!("Inserted \\{cmd}{{x}}");
                    }
                }
                Action::MathAppend(snippet) => {
                    if self.inline_formula.is_some() {
                        self.insert_math_snippet(&snippet);
                        self.status = format!("Inserted math snippet {snippet}");
                        continue;
                    }
                    let path = self.selected.clone().unwrap_or_else(|| vec![0]);
                    let mut mutated = false;
                    if let Some(b) = self.block_mut(&path)
                        && let Some(Inline::Formula { source }) = b
                            .runs
                            .iter_mut()
                            .find(|r| matches!(r, Inline::Formula { .. }))
                    {
                        let inner = crate::math_render::clean_source(source);
                        let display = crate::math_render::is_display_source(source);
                        let out = format!("{inner}{snippet}");
                        *source = if display {
                            format!("\\[\n{out}\n\\]")
                        } else {
                            format!("${out}$")
                        };
                        mutated = true;
                    }
                    if mutated {
                        if let Some(top) = self.block(&path).cloned() {
                            let t = crate::editor::ui_text(&top);
                            self.edit_buf.insert(path, t);
                        }
                        self.dirty = true;
                        self.status = format!("Inserted math snippet {snippet}");
                    } else {
                        self.append_inline(Inline::Formula {
                            source: format!("${snippet}$"),
                        });
                        self.status = format!("Inserted math snippet {snippet}");
                    }
                }
                Action::MathCas(provider) => {
                    let path = self.selected.clone().unwrap_or_else(|| vec![0]);
                    let expr = self
                        .inline_formula
                        .as_ref()
                        .map(|edit| crate::math_render::clean_source(&edit.text))
                        .or_else(|| {
                            self.block(&path).and_then(|b| {
                                b.runs.iter().find_map(|r| match r {
                                    Inline::Formula { source } => {
                                        Some(crate::math_render::clean_source(source))
                                    }
                                    _ => None,
                                })
                            })
                        })
                        .unwrap_or_else(|| "expr".to_string());
                    let command = match provider.as_str() {
                        "Maple" => format!("simplify({expr});"),
                        "Mathematica" => format!("Simplify[{expr}]"),
                        "Maxima" => format!("simplify({expr});"),
                        _ => format!("symbolic: {expr}"),
                    };
                    let note_text = format!(
                        "Computer algebra ({provider}):\n{command}\nPaste into the external CAS and return the result to the formula."
                    );
                    let mut content = Block::new("Plain Layout");
                    content.set_plain_text(&note_text);
                    self.append_inline(Inline::Nested(NestedInset {
                        kind: "Note Note".into(),
                        opts: vec!["status open".into()],
                        blocks: vec![content],
                        raw_body: Vec::new(),
                    }));
                    self.status = format!("{provider} expression inserted");
                }
                Action::ApplyDocumentSettings {
                    textclass,
                    language,
                    papersize,
                    fontsize,
                    preamble,
                    engine,
                } => {
                    self.push_undo();
                    self.doc.header.set("textclass", &textclass);
                    self.doc.header.set("language", &language);
                    self.doc.header.set("papersize", &papersize);
                    self.doc.header.set("paperfontsize", &fontsize);
                    self.doc.header.set_preamble(&preamble);
                    self.engine = engine;
                    self.dirty = true;
                    self.dialog = None;
                    self.status = "Document settings updated".to_string();
                }
                Action::OpenNestedEditor { path, cell, index } => {
                    self.open_nested_editor(path, cell, index);
                }
                Action::ExecuteCommand => {
                    let cmd = self.command_text.trim().to_string();
                    let action = match cmd.as_str() {
                        "buffer-write" | "save" => Action::Save,
                        "buffer-write-as" | "save-as" => Action::SaveAs,
                        "buffer-view" => Action::Compile { view: true },
                        "buffer-update" => Action::Compile { view: false },
                        "buffer-export tex" | "export-tex" => Action::ExportTex,
                        "buffer-export zip" | "export-zip" => Action::ExportZip,
                        "buffer-export html" | "export-html" => {
                            Action::ExportFormat(SaveFormat::Html)
                        }
                        "buffer-export text" | "export-text" => {
                            Action::ExportFormat(SaveFormat::Text)
                        }
                        "buffer-export docbook" | "export-docbook" => {
                            Action::ExportFormat(SaveFormat::Docbook)
                        }
                        "buffer-export dvi" | "export-dvi" => Action::ExportFormat(SaveFormat::Dvi),
                        "buffer-close" | "close" => Action::CloseDocument,
                        "undo" => Action::Undo,
                        "redo" => Action::Redo,
                        "buffer-new" | "new" => Action::New,
                        "file-open" | "open" => Action::Open,
                        "new-window" => Action::NewWindow,
                        "cut" => Action::CutParagraph,
                        "copy" => Action::CopyParagraph,
                        "paste" => Action::PasteParagraph,
                        "layout Standard" | "layout" => Action::SetLayout("Standard".into()),
                        "layout Section" => Action::SetLayout("Section".into()),
                        "layout Subsection" => Action::SetLayout("Subsection".into()),
                        "layout Subsubsection" => Action::SetLayout("Subsubsection".into()),
                        "layout Itemize" => Action::SetLayout("Itemize".into()),
                        "layout Enumerate" => Action::SetLayout("Enumerate".into()),
                        "layout Quote" => Action::SetLayout("Quote".into()),
                        "layout Verbatim" => Action::SetLayout("Verbatim".into()),
                        "layout LyX-Code" | "layout Code" => Action::SetLayout("LyX-Code".into()),
                        "layout Abstract" => Action::SetLayout("Abstract".into()),
                        "layout Bibliography" => Action::SetLayout("Bibliography".into()),
                        "dialog-show document" | "dialog-show document_settings" => {
                            Action::OpenDialog(DialogKind::DocumentSettings)
                        }
                        "dialog-show character" | "dialog-show textproperties" => {
                            Action::OpenDialog(DialogKind::TextProperties)
                        }
                        "dialog-show paragraph" => Action::OpenDialog(DialogKind::Paragraph),
                        "dialog-show graphics" => Action::OpenDialog(DialogKind::Graphics),
                        "dialog-show table" => Action::OpenDialog(DialogKind::Table),
                        "dialog-show table_settings" => {
                            Action::OpenDialog(DialogKind::TableSettings)
                        }
                        "dialog-show label" => Action::OpenDialog(DialogKind::Label),
                        "dialog-show ref" | "dialog-show reference" => {
                            Action::OpenDialog(DialogKind::Reference)
                        }
                        "dialog-show citation" | "dialog-show cite" => {
                            Action::OpenDialog(DialogKind::Citation)
                        }
                        "dialog-show include" => Action::OpenDialog(DialogKind::Include),
                        "dialog-show index" => Action::OpenDialog(DialogKind::Index),
                        "dialog-show nomenclature" => Action::OpenDialog(DialogKind::Nomenclature),
                        "dialog-show box" => Action::OpenDialog(DialogKind::Box),
                        "dialog-show float" => Action::OpenDialog(DialogKind::Float),
                        "dialog-show wrap" | "dialog-show wrap_float" => {
                            Action::OpenDialog(DialogKind::Wrap)
                        }
                        "dialog-show listings" | "dialog-show listing" => {
                            Action::OpenDialog(DialogKind::Listings)
                        }
                        "dialog-show external" | "dialog-show external_material" => {
                            Action::OpenDialog(DialogKind::External)
                        }
                        "dialog-show symbols" => Action::OpenDialog(DialogKind::Symbols),
                        "dialog-show ipa" => Action::OpenDialog(DialogKind::Ipa),
                        "dialog-show find" | "dialog-show findreplace" => Action::ToggleFind,
                        "dialog-show spellchecker" => Action::OpenDialog(DialogKind::Spellchecker),
                        "dialog-show thesaurus" => Action::OpenDialog(DialogKind::Thesaurus),
                        "dialog-show checktex" => Action::OpenDialog(DialogKind::CheckTex),
                        "dialog-show texinfo" => Action::OpenDialog(DialogKind::TexInfo),
                        "dialog-show compare" => Action::OpenDialog(DialogKind::Compare),
                        "dialog-show prefs" | "dialog-show preferences" | "preferences" => {
                            Action::OpenDialog(DialogKind::Preferences)
                        }
                        "dialog-show shortcuts" => Action::OpenDialog(DialogKind::Shortcuts),
                        "dialog-show about" => Action::OpenDialog(DialogKind::About),
                        "math-matrix" | "dialog-show mathmatrix" => {
                            Action::OpenDialog(DialogKind::MathMatrix)
                        }
                        "math-delimiter" | "dialog-show mathdelimiter" => {
                            Action::OpenDialog(DialogKind::MathDelimiter)
                        }
                        "math-macro" | "dialog-show mathmacro" => {
                            Action::OpenDialog(DialogKind::MathMacro)
                        }
                        "textstyle-bold" => Action::ToggleFmt(FmtToggle::Bold),
                        "textstyle-emph" => Action::ToggleFmt(FmtToggle::Emph),
                        "textstyle-typewriter" => Action::ToggleFmt(FmtToggle::Typewriter),
                        other => {
                            self.status = format!("Unknown command: {other}");
                            Action::Status(self.status.clone())
                        }
                    };
                    self.command_output = format!("Executed: {cmd}");
                    self.handle_actions(ctx, vec![action]);
                }

                Action::CloseDocument => self.close_document(),
                Action::CloseAllDocuments => {
                    self.inactive_docs.clear();
                    self.close_document();
                    self.status = "All documents closed".to_string();
                }
                Action::NewFromTemplate(name) => {
                    self.stash_current();
                    self.doc = Document::new();
                    self.path = None;
                    self.file_name = format!("{}.lyx", name.to_lowercase().replace(' ', "-"));
                    self.dirty = true;
                    self.doc.header.set("textclass", &name.to_lowercase());
                    if name == "Beamer" {
                        self.doc.blocks.clear();
                        let mut b = Block::new("Title");
                        b.set_plain_text("Presentation Title");
                        self.doc.blocks.push(b);
                    } else {
                        self.doc.blocks.clear();
                        let mut title = Block::new("Title");
                        title.set_plain_text("Untitled");
                        let mut author = Block::new("Author");
                        author.set_plain_text("Author");
                        let mut date = Block::new("Date");
                        date.set_plain_text("\today");
                        self.doc.blocks.push(title);
                        self.doc.blocks.push(author);
                        self.doc.blocks.push(date);
                        self.doc.blocks.push(Block::new("Standard"));
                    }
                    self.undo.clear();
                    self.redo.clear();
                    self.selected = Some(vec![0]);
                    self.rebuild_cache();
                    self.status = format!("New document from template {name}");
                }
                Action::OpenExample(name) => {
                    if name == "sample" {
                        let text = include_str!("../../../examples/sample.lyx");
                        self.load_opened(OpenedFile {
                            name: "sample.lyx".to_string(),
                            bytes: text.as_bytes().to_vec(),
                            path: None,
                        });
                    }
                }
                Action::CopyParagraph => {
                    if let Some(b) = self.selected_block() {
                        let b = b.clone();
                        self.block_clipboard_history.retain(|old| old != &b);
                        self.block_clipboard_history.insert(0, b.clone());
                        self.block_clipboard_history.truncate(20);
                        self.block_clipboard = Some(b);
                        self.status = "Paragraph copied".to_string();
                    }
                }
                Action::CutParagraph => {
                    if let Some(b) = self.selected_block() {
                        let b = b.clone();
                        self.block_clipboard_history.retain(|old| old != &b);
                        self.block_clipboard_history.insert(0, b.clone());
                        self.block_clipboard_history.truncate(20);
                        self.block_clipboard = Some(b);
                        if self.doc.blocks.len() + count_nested(&self.doc.blocks) > 1 {
                            if let Some(path) = self.selected.clone() {
                                self.push_undo();
                                remove_block(&mut self.doc.blocks, &path);
                                if self.doc.blocks.is_empty() {
                                    self.doc.blocks.push(Block::new("Standard"));
                                }
                                self.selected = Some(vec![0]);
                                self.dirty = true;
                                self.rebuild_cache();
                                self.status = "Paragraph cut".to_string();
                            }
                        }
                    }
                }
                Action::PasteParagraph => {
                    if let Some(block) = self.block_clipboard.clone() {
                        let pos = self.selected.clone().unwrap_or_else(|| vec![0]);
                        self.push_undo();
                        insert_block_after(&mut self.doc.blocks, &pos, block);
                        self.selected = Some(next_path(&pos, &self.doc.blocks));
                        self.dirty = true;
                        self.rebuild_cache();
                        self.status = "Paragraph pasted".to_string();
                    }
                }
                Action::PasteBlock(block) => {
                    let pos = self.selected.clone().unwrap_or_else(|| vec![0]);
                    self.push_undo();
                    self.block_clipboard = Some(block.clone());
                    insert_block_after(&mut self.doc.blocks, &pos, block);
                    self.selected = Some(next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = "Paragraph pasted from recent clipboard".to_string();
                }
                Action::PasteSpecial(mode) => {
                    let Some(block) = self.block_clipboard.clone() else {
                        self.status = "Clipboard is empty".to_string();
                        return;
                    };
                    let pos = self.selected.clone().unwrap_or_else(|| vec![0]);
                    let mut pasted = match mode.as_str() {
                        "plain" => {
                            let mut b = Block::new("Standard");
                            b.set_plain_text(block.plain_text().trim());
                            b
                        }
                        _ => {
                            let mut b = Block::new("Standard");
                            let text = block.plain_text();
                            let mut ert = Block::new("Plain Layout");
                            ert.set_plain_text(&text);
                            b.runs.push(Inline::Nested(NestedInset {
                                kind: "ERT".into(),
                                opts: vec!["status collapsed".into()],
                                blocks: vec![ert],
                                raw_body: Vec::new(),
                            }));
                            b
                        }
                    };
                    if mode == "plain" {
                        pasted.layout = "Standard".into();
                    }
                    self.push_undo();
                    insert_block_after(&mut self.doc.blocks, &pos, pasted);
                    self.selected = Some(next_path(&pos, &self.doc.blocks));
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = "Special paste completed".to_string();
                }
                Action::ToggleSplit => {
                    self.split_view = !self.split_view;
                    self.status = if self.split_view {
                        "Split view enabled".to_string()
                    } else {
                        "Split view disabled".to_string()
                    };
                }
                Action::NewWindow => {
                    if !self.backend.new_window() {
                        self.status = "New window is not available in this build".to_string();
                    }
                }
                Action::RunSpellcheck => match self.backend.spellcheck(&self.doc.plain_text()) {
                    Ok(words) => {
                        self.spell_words = words
                            .into_iter()
                            .filter(|w| {
                                !self.spell_ignored.iter().any(|i| i.eq_ignore_ascii_case(w))
                            })
                            .collect();
                        if self.spell_words.is_empty() {
                            self.spell_output = "No spelling mistakes found.".to_string();
                        } else {
                            self.spell_output =
                                format!("{} word(s) to review", self.spell_words.len());
                        }
                    }
                    Err(e) => self.spell_output = e,
                },
                Action::ReplaceSpellWord { from, to } => {
                    fn walk(blocks: &mut [Block], from: &str, to: &str) -> usize {
                        let mut n = 0;
                        for b in blocks {
                            for run in &mut b.runs {
                                if let Inline::Text { text, .. } = run {
                                    if text.contains(from) {
                                        *text = text.replace(from, to);
                                        n += 1;
                                    }
                                }
                            }
                            n += walk(&mut b.deeper, from, to);
                        }
                        n
                    }
                    self.push_undo();
                    let n = walk(&mut self.doc.blocks, &from, &to);
                    self.spell_words.retain(|w| w != &from);
                    self.spell_selected.clear();
                    self.spell_suggestions.clear();
                    self.spell_suggestion_list.clear();
                    self.dirty = true;
                    self.rebuild_cache();
                    self.status = format!("Replaced {from} with {to} in {n} text run(s)");
                }
                Action::RunTeXCheck => {
                    let dir = self.path.as_deref().and_then(Path::parent);
                    match self.backend.check_tex(&self.doc, dir) {
                        Ok(out) => {
                            self.spell_output = if out.trim().is_empty() {
                                "No TeX issues reported.".to_string()
                            } else {
                                out
                            };
                        }
                        Err(e) => self.spell_output = e,
                    }
                }
                Action::RunReconfigure => match self.backend.reconfigure() {
                    Ok(out) => {
                        self.reconfigure_output = out.clone();
                        self.status = "Reconfigured TeX file database".to_string();
                        if !out.trim().is_empty() {
                            self.tex_info_text = out;
                        }
                    }
                    Err(e) => {
                        self.reconfigure_output = e.clone();
                        self.status = e;
                    }
                },
                Action::DeleteInline { path, cell, index } => {
                    self.push_undo();
                    if let Some(b) = self.formula_block_mut(&path, cell)
                        && index < b.runs.len()
                    {
                        b.runs.remove(index);
                    }
                    if let Some(top) = self.block(&path).cloned() {
                        let t = crate::editor::ui_text(&top);
                        self.edit_buf.insert(path, t);
                    }
                    self.dirty = true;
                    self.status = "Inset deleted".to_string();
                }
                Action::EditInlineFormula { path, cell, index } => {
                    let source = self
                        .formula_block(&path, cell)
                        .and_then(|b| b.runs.get(index))
                        .and_then(|r| match r {
                            Inline::Formula { source } => Some(source.clone()),
                            _ => None,
                        });
                    if let Some(source) = source {
                        if self.inline_formula.is_none() {
                            self.push_undo();
                        }
                        let display = crate::math_render::is_display_source(&source);
                        self.inline_formula = Some(InlineFormulaEdit {
                            path: path.clone(),
                            cell,
                            index,
                            text: crate::math_render::clean_source(&source),
                            original: source,
                            display,
                            focus_requested: true,
                            had_focus: false,
                            cursor: None,
                        });
                        self.selected = Some(path);
                        self.selected_cell = cell;
                        self.dialog = None;
                        self.status = "Editing math element".to_string();
                    }
                }
                Action::EditGraphics { path, cell, index } => {
                    self.open_graphics_edit(path, cell, index);
                }
                Action::EditCommandInset { path, cell, index } => {
                    let Some(cmd) = self
                        .formula_block(&path, cell)
                        .and_then(|b| b.runs.get(index))
                        .and_then(|r| match r {
                            Inline::Command(c) => Some(c.clone()),
                            _ => None,
                        })
                    else {
                        return;
                    };
                    self.selected = Some(path.clone());
                    self.selected_cell = cell;
                    match cmd.kind.as_str() {
                        "label" => {
                            self.label_name = cmd.unquoted("name").unwrap_or_default();
                            self.label_target = Some((path, index));
                            self.dialog = Some(DialogKind::Label);
                        }
                        "ref" => {
                            self.ref_name = cmd.unquoted("reference").unwrap_or_default();
                            self.ref_format =
                                cmd.unquoted("LatexCommand").unwrap_or_else(|| "ref".into());
                            self.dialog = Some(DialogKind::Reference);
                        }
                        "citation" => {
                            self.cite_key = cmd.unquoted("key").unwrap_or_default();
                            self.citation_command = cmd
                                .unquoted("LatexCommand")
                                .unwrap_or_else(|| "cite".into());
                            self.dialog = Some(DialogKind::Citation);
                        }
                        "nomenclature" => {
                            self.nomencl_symbol = cmd.unquoted("symbol").unwrap_or_default();
                            self.nomencl_description =
                                cmd.unquoted("description").unwrap_or_default();
                            self.nomencl_prefix = cmd.unquoted("prefix").unwrap_or_default();
                            self.nomencl_literal =
                                cmd.unquoted("literal").as_deref() == Some("true");
                            self.dialog = Some(DialogKind::Nomenclature);
                        }
                        "include" | "input" => {
                            self.include_name = cmd.unquoted("filename").unwrap_or_default();
                            self.include_kind = cmd
                                .unquoted("LatexCommand")
                                .unwrap_or_else(|| "include".into());
                            self.dialog = Some(DialogKind::Include);
                        }
                        "counter" => {
                            self.counter_action =
                                cmd.unquoted("LatexCommand").unwrap_or_else(|| "set".into());
                            self.counter_name = cmd.unquoted("counter").unwrap_or_default();
                            self.counter_value = cmd.unquoted("value").unwrap_or_default();
                            self.dialog = Some(DialogKind::Counter);
                        }
                        "info" => {
                            self.info_type = cmd.unquoted("type").unwrap_or_else(|| "date".into());
                            self.info_arg = cmd.unquoted("arg").unwrap_or_default();
                            self.dialog = Some(DialogKind::Info);
                        }
                        "index_print" => {
                            self.index_print_name =
                                cmd.unquoted("type").unwrap_or_else(|| "idx".into());
                            self.dialog = Some(DialogKind::IndexPrint {
                                nomenclature: false,
                            });
                        }
                        "nomencl_print" => {
                            self.nomencl_print_width_mode =
                                cmd.unquoted("set_width").unwrap_or_else(|| "auto".into());
                            self.nomencl_print_width =
                                cmd.unquoted("width").unwrap_or_else(|| "3cm".into());
                            self.dialog = Some(DialogKind::IndexPrint { nomenclature: true });
                        }
                        other => {
                            self.status = format!("No editor for {other} inset");
                        }
                    }
                }
                Action::GoToLabel(name) => {
                    if let Some(path) = self.find_label_path_pub(&name) {
                        self.selected = Some(path.clone());
                        self.scroll_to = Some(path);
                        self.selected_cell = None;
                        self.status = format!("Jumped to label {name}");
                    } else {
                        self.status = format!("Label {name} not found");
                    }
                }
                Action::RunCompare => {
                    let path = self.compare_path.trim().to_string();
                    let current = self.doc.plain_text();
                    match self.backend.read_text_file(&path) {
                        Some(other) => {
                            let a: Vec<&str> = other.lines().collect();
                            let b: Vec<&str> = current.lines().collect();
                            let mut out = String::new();
                            let max = a.len().max(b.len());
                            let mut diff = 0;
                            for i in 0..max {
                                let la = a.get(i).copied().unwrap_or("");
                                let lb = b.get(i).copied().unwrap_or("");
                                if la != lb {
                                    diff += 1;
                                    if diff <= 40 {
                                        out.push_str(&format!(
                                            "Line {}:\n  file: {}\n  doc:  {}\n",
                                            i + 1,
                                            la,
                                            lb
                                        ));
                                    }
                                }
                            }
                            self.compare_output = if diff == 0 {
                                "Documents have identical text.".to_string()
                            } else {
                                format!("{diff} differing line(s):\n{out}")
                            };
                        }
                        None => self.compare_output = format!("Cannot read {path}"),
                    }
                }
                Action::ToggleOutline => self.show_outline = !self.show_outline,
                Action::ToggleSource => self.show_source = !self.show_source,
                Action::ToggleLog => self.show_log = !self.show_log,
                Action::ToggleDark => {
                    self.dark = !self.dark;
                    self.palette = Palette::for_mode(self.dark);
                }
                Action::ZoomIn => self.zoom = (self.zoom + 10.0).min(200.0),
                Action::ZoomOut => self.zoom = (self.zoom - 10.0).max(50.0),
                Action::ZoomReset => self.zoom = 100.0,
                Action::Fullscreen => {
                    let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                }
                Action::Status(msg) => self.status = msg,
                Action::SetDirty => self.dirty = true,
                Action::SaveAndContinue => self.finish_unsaved(ctx, true),
                Action::DiscardAndContinue => self.finish_unsaved(ctx, false),
            }
        }
        self.refresh_title(ctx);
    }

    fn refresh_title(&mut self, ctx: &egui::Context) {
        let mark = if self.dirty { "*" } else { "" };
        let title = format!("{}{} - LaTeXCraft", self.file_name, mark);
        if title != self.last_title {
            self.last_title = title.clone();
            self.backend.set_window_title(&title);
            if !self.backend.is_web() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            }
        }
        self.backend.set_unsaved(self.dirty);
    }

    pub fn append_inline(&mut self, inline: Inline) {
        let path = self.selected.clone().unwrap_or_else(|| vec![0]);
        self.push_undo();
        if self.block(&path).is_none() {
            self.selected = Some(vec![0]);
        }
        let path = self.selected.clone().unwrap_or_else(|| vec![0]);
        if let Some(b) = self.block_mut(&path) {
            b.runs.push(inline);
            let text = crate::editor::ui_text(b);
            self.edit_buf.insert(path, text);
        }
        self.dirty = true;
    }

    fn move_selected(&mut self, delta: isize) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let Some(&idx) = path.last() else { return };
        let len = block_list_len(&self.doc.blocks, &path[..path.len() - 1]);
        let target = idx as isize + delta;
        if target < 0 || target as usize >= len {
            return;
        }
        let target = target as usize;
        self.push_undo();
        let blocks = block_list_mut(&mut self.doc.blocks, &path[..path.len() - 1]);
        if let Some(blocks) = blocks {
            blocks.swap(idx, target);
        }
        let mut new_path = path.clone();
        *new_path.last_mut().unwrap() = target;
        self.selected = Some(new_path);
        self.dirty = true;
        self.rebuild_cache();
        self.status = if delta < 0 {
            "Paragraph moved up".to_string()
        } else {
            "Paragraph moved down".to_string()
        };
    }

    fn indent_selected(&mut self) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let Some(&idx) = path.last() else { return };
        if idx == 0 {
            self.status = "Nothing to indent under".to_string();
            return;
        }
        self.push_undo();
        let parent_path = path[..path.len() - 1].to_vec();
        let Some(blocks) = block_list_mut(&mut self.doc.blocks, &parent_path) else {
            return;
        };
        let b = blocks.remove(idx);
        blocks[idx - 1].deeper.push(b);
        let mut new_path = path.clone();
        *new_path.last_mut().unwrap() = idx - 1;
        new_path.push(
            blocks
                .get(idx - 1)
                .map(|b| b.deeper.len().saturating_sub(1))
                .unwrap_or(0),
        );
        self.selected = Some(new_path);
        self.dirty = true;
        self.rebuild_cache();
        self.status = "Increased list depth".to_string();
    }

    fn outdent_selected(&mut self) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        if path.len() < 2 {
            self.status = "Already at outermost depth".to_string();
            return;
        }
        self.push_undo();
        let parent_path = path[..path.len() - 1].to_vec();
        let Some(&idx) = path.last() else { return };
        let Some(grand_idx) = parent_path.last().copied() else {
            return;
        };
        let grand_path = path[..path.len() - 2].to_vec();
        let Some(parent_blocks) = block_list_mut(&mut self.doc.blocks, &parent_path) else {
            return;
        };
        if idx >= parent_blocks.len() {
            return;
        }
        let b = parent_blocks.remove(idx);
        if let Some(grand) = block_list_mut(&mut self.doc.blocks, &grand_path) {
            let insert_at = (grand_idx + 1).min(grand.len());
            grand.insert(insert_at, b);
            let mut new_path = grand_path.clone();
            new_path.push(insert_at);
            self.selected = Some(new_path);
            self.dirty = true;
            self.rebuild_cache();
            self.status = "Decreased list depth".to_string();
        }
    }

    fn find_hits(&self) -> Vec<latexcraft_core::FindHit> {
        let query = self.find_query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let mut hits = if self.find_regex {
            let mut out = Vec::new();
            fn walk(
                blocks: &[Block],
                prefix: &mut Vec<usize>,
                pattern: &str,
                case_sensitive: bool,
                out: &mut Vec<latexcraft_core::FindHit>,
            ) {
                for (i, b) in blocks.iter().enumerate() {
                    prefix.push(i);
                    let text = b.plain_text();
                    for (start, end) in findregex::find_all(&text, pattern, case_sensitive) {
                        out.push(latexcraft_core::FindHit {
                            path: prefix.clone(),
                            start,
                            end,
                        });
                    }
                    walk(&b.deeper, prefix, pattern, case_sensitive, out);
                    prefix.pop();
                }
            }
            walk(
                &self.doc.blocks,
                &mut Vec::new(),
                query,
                self.find_case_sensitive,
                &mut out,
            );
            out
        } else {
            self.doc
                .find_all_options(query, self.find_case_sensitive, self.find_whole_words)
        };
        match self.find_scope.as_str() {
            "paragraph" => {
                if let Some(path) = &self.selected {
                    hits.retain(|h| &h.path == path);
                }
            }
            "selection" => {
                if let Some(path) = &self.selected {
                    let sel = self.selection_range;
                    hits.retain(|h| {
                        &h.path == path && sel.is_none_or(|(s, e)| h.start >= s && h.end <= e)
                    });
                }
            }
            _ => {}
        }
        hits
    }

    fn find_next(&mut self) {
        let hits = self.find_hits();
        if hits.is_empty() {
            self.status = format!("No matches for '{}'", self.find_query);
            return;
        }
        self.find_index = (self.find_index + 1) % hits.len();
        let hit = &hits[self.find_index];
        self.selected = Some(hit.path.clone());
        self.scroll_to = Some(hit.path.clone());
        self.status = format!("Match {} of {}", self.find_index + 1, hits.len());
    }

    fn replace_all(&mut self) {
        if self.find_query.is_empty() {
            return;
        }
        let q = self.find_query.clone();
        let r = self.replace_query.clone();
        let case_sensitive = self.find_case_sensitive;
        let whole_word = self.find_whole_words;
        let regex = self.find_regex;
        let scope = self.find_scope.clone();
        let selected = self.selected.clone();
        let selection = self.selection_range;
        self.push_undo();
        fn walk(
            blocks: &mut [Block],
            q: &str,
            r: &str,
            case_sensitive: bool,
            whole_word: bool,
            regex: bool,
            restrict: &Option<Vec<usize>>,
            prefix: &mut Vec<usize>,
        ) -> usize {
            let mut n = 0;
            for (i, b) in blocks.iter_mut().enumerate() {
                prefix.push(i);
                if restrict.as_ref().is_none_or(|p| *p == *prefix) {
                    for inline in &mut b.runs {
                        if let Inline::Text { text, .. } = inline {
                            let replaced = if regex {
                                findregex::replace_all(text, q, r, case_sensitive)
                            } else {
                                replace_opts(text, q, r, case_sensitive, whole_word)
                            };
                            if replaced != *text {
                                n += 1;
                                *text = replaced;
                            }
                        }
                    }
                }
                n += walk(
                    &mut b.deeper,
                    q,
                    r,
                    case_sensitive,
                    whole_word,
                    regex,
                    restrict,
                    prefix,
                );
                prefix.pop();
            }
            n
        }
        let _ = selection;
        let restrict = if scope == "document" { None } else { selected };
        let count = walk(
            &mut self.doc.blocks,
            &q,
            &r,
            case_sensitive,
            whole_word,
            regex,
            &restrict,
            &mut Vec::new(),
        );
        self.dirty = true;
        self.rebuild_cache();
        self.status = format!("Replaced matches in {count} text run(s)");
    }
}

fn replace_opts(
    text: &str,
    needle: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let hay = if case_sensitive {
        text.to_string()
    } else {
        text.to_lowercase()
    };
    let n = if case_sensitive {
        needle.to_string()
    } else {
        needle.to_lowercase()
    };
    let mut out = String::new();
    let mut from = 0usize;
    let mut matched = false;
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
            out.push_str(&text[from..start]);
            out.push_str(replacement);
            from = end;
            matched = true;
        } else {
            out.push_str(&text[from..end.max(from)]);
            from = end.max(from);
        }
        if from >= text.len() {
            break;
        }
    }
    if !matched {
        return text.to_string();
    }
    out.push_str(&text[from..]);
    out
}

fn count_nested(blocks: &[Block]) -> usize {
    blocks.iter().map(|b| 1 + count_nested(&b.deeper)).sum()
}

fn block_list_len(blocks: &[Block], parent: &[usize]) -> usize {
    let mut cur = blocks;
    for &i in parent {
        let Some(b) = cur.get(i) else { return 0 };
        cur = &b.deeper;
    }
    cur.len()
}

fn block_list_mut<'a>(blocks: &'a mut Vec<Block>, parent: &[usize]) -> Option<&'a mut Vec<Block>> {
    let mut cur = blocks;
    for &i in parent {
        let b = cur.get_mut(i)?;
        cur = &mut b.deeper;
    }
    Some(cur)
}

pub(crate) fn insert_block_after(blocks: &mut Vec<Block>, pos: &[usize], block: Block) {
    if pos.is_empty() {
        blocks.push(block);
        return;
    }
    if pos.len() == 1 {
        let idx = pos[0].min(blocks.len().saturating_sub(1));
        blocks.insert((idx + 1).min(blocks.len()), block);
        return;
    }
    let parent = &pos[..pos.len() - 1];
    if let Some(list) = block_list_mut(blocks, parent) {
        let idx = pos
            .last()
            .copied()
            .unwrap_or(0)
            .min(list.len().saturating_sub(1));
        list.insert((idx + 1).min(list.len()), block);
    } else {
        blocks.push(block);
    }
}

pub(crate) fn next_path(pos: &[usize], blocks: &[Block]) -> Vec<usize> {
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

fn remove_block(blocks: &mut Vec<Block>, path: &[usize]) {
    if path.len() == 1 {
        if path[0] < blocks.len() {
            blocks.remove(path[0]);
        }
        return;
    }
    if let Some(list) = block_list_mut(blocks, &path[..path.len() - 1]) {
        let idx = path.last().copied().unwrap_or(0);
        if idx < list.len() {
            list.remove(idx);
        }
    }
}

impl eframe::App for LatexApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !matches!(self.dialog, Some(DialogKind::UnsavedChanges { .. })) {
                self.dialog = Some(DialogKind::UnsavedChanges {
                    action: UnsavedAction::Quit,
                });
            }
        }
        if !self.fonts_installed {
            math_render::install_fonts(ctx);
            self.fonts_installed = true;
        }
        if !self.host_installed {
            self.host.as_ref().clone().install(ctx);
            self.host_installed = true;
        }
        if let Some(file) = self.backend.poll_open() {
            self.load_opened(file);
        }
        if let Some(file) = self.backend.poll_image() {
            self.apply_picked_image(ctx, file);
        }
        if let Some(file) = self.backend.poll_include_file() {
            self.apply_picked_include(file);
        }
        if self.backend.take_save_request() {
            let _ = self.save_current();
        }
        self.backend
            .prefetch_assets(&latexcraft_core::referenced_files(&self.doc));
        self.prepare_graphics(ctx);
        self.handle_shortcuts(ctx);
        self.refresh_title(ctx);
        theme::apply(ctx, &self.palette);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut actions: Vec<Action> = Vec::new();
        self.menu_bar(ui, &mut actions);
        self.toolbar(ui, &mut actions);
        self.tab_bar(ui, &mut actions);
        if self.find_open {
            self.find_bar(ui, &mut actions);
        }
        self.status_bar(ui, &mut actions);
        if self.show_outline {
            self.outline_panel(ui, &mut actions);
        }
        if self.show_source {
            self.source_panel(ui, &mut actions);
        }
        if self.show_log {
            self.log_panel(ui, &mut actions);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.palette.canvas)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ui, |ui| {
                if self.split_view {
                    ui.columns(2, |cols| {
                        self.editor(&mut cols[0], &mut actions);
                        self.editor(&mut cols[1], &mut actions);
                    });
                } else {
                    self.editor(ui, &mut actions);
                }
            });
        self.dialogs(&ctx, &mut actions);
        self.handle_actions(&ctx, actions);
    }
}

// =============================================================================================
// Menu bar, toolbars, tabs, find bar, panels, status bar

impl LatexApp {
    fn menu_item(
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        label: &str,
        shortcut: &str,
        action: Action,
    ) -> bool {
        let text = if shortcut.is_empty() {
            label.to_string()
        } else {
            format!("{label}\t{shortcut}")
        };
        let clicked = ui.button(text).clicked();
        if clicked {
            actions.push(action);
            ui.close();
        }
        clicked
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::top("menu_bar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.chrome)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        Self::menu_item(ui, actions, "New", "Ctrl+N", Action::New);
                        Self::menu_item(
                            ui,
                            actions,
                            "New from Template…",
                            "",
                            Action::OpenDialog(DialogKind::Templates),
                        );
                        Self::menu_item(ui, actions, "Open…", "Ctrl+O", Action::Open);
                        Self::menu_item(
                            ui,
                            actions,
                            "Open Example…",
                            "",
                            Action::OpenDialog(DialogKind::Examples),
                        );
                        Self::menu_item(ui, actions, "Close", "", Action::CloseDocument);
                        Self::menu_item(ui, actions, "Close All", "", Action::CloseAllDocuments);
                        if !self.recent.is_empty() {
                            ui.menu_button("Open Recent", |ui| {
                                let recent = self.recent.clone();
                                for path in recent {
                                    let label = path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("?")
                                        .to_string();
                                    if ui
                                        .button(label)
                                        .on_hover_text(path.display().to_string())
                                        .clicked()
                                    {
                                        actions.push(Action::OpenPath(path));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        ui.separator();
                        Self::menu_item(ui, actions, "Save", "Ctrl+S", Action::Save);
                        Self::menu_item(ui, actions, "Save As…", "Ctrl+Shift+S", Action::SaveAs);
                        ui.separator();
                        ui.menu_button("Export", |ui| {
                            Self::menu_item(ui, actions, "LaTeX (.tex)", "", Action::ExportTex);
                            Self::menu_item(
                                ui,
                                actions,
                                "LaTeX project (.zip)",
                                "",
                                Action::ExportZip,
                            );
                            ui.separator();
                            Self::menu_item(
                                ui,
                                actions,
                                "Plain text (.txt)",
                                "",
                                Action::ExportFormat(SaveFormat::Text),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "HTML / XHTML (.html)",
                                "",
                                Action::ExportFormat(SaveFormat::Html),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "DocBook 5 (.xml)",
                                "",
                                Action::ExportFormat(SaveFormat::Docbook),
                            );
                            if !self.backend.is_web() {
                                Self::menu_item(
                                    ui,
                                    actions,
                                    "DVI (.dvi)…",
                                    "",
                                    Action::ExportFormat(SaveFormat::Dvi),
                                );
                            }
                        });
                        if self.backend.is_web() {
                            ui.add_enabled(
                                false,
                                egui::Button::new("PDF export / compile (desktop only)"),
                            );
                        } else {
                            Self::menu_item(
                                ui,
                                actions,
                                "Export PDF (compile)…",
                                "Ctrl+Shift+R",
                                Action::Compile { view: false },
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "View PDF (compile)…",
                                "Ctrl+R",
                                Action::Compile { view: true },
                            );
                        }
                        ui.separator();
                        Self::menu_item(ui, actions, "New Window", "", Action::NewWindow);
                        Self::menu_item(ui, actions, "Quit", "Ctrl+Q", Action::Quit);
                    });
                    ui.menu_button("Edit", |ui| {
                        Self::menu_item(ui, actions, "Undo", "Ctrl+Z", Action::Undo);
                        Self::menu_item(ui, actions, "Redo", "Ctrl+Y", Action::Redo);
                        ui.separator();
                        Self::menu_item(ui, actions, "Cut Paragraph", "", Action::CutParagraph);
                        Self::menu_item(ui, actions, "Copy Paragraph", "", Action::CopyParagraph);
                        Self::menu_item(ui, actions, "Paste Paragraph", "", Action::PasteParagraph);
                        if !self.block_clipboard_history.is_empty() {
                            ui.menu_button("Paste Recent", |ui| {
                                let recent = self.block_clipboard_history.clone();
                                for (i, block) in recent.iter().enumerate() {
                                    let preview: String =
                                        block.plain_text().chars().take(42).collect();
                                    if ui
                                        .button(format!("{}. {}", i + 1, preview.trim()))
                                        .clicked()
                                    {
                                        actions.push(Action::PasteBlock(block.clone()));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        ui.menu_button("Paste Special", |ui| {
                            if ui.button("Paste as Plain Text").clicked() {
                                actions.push(Action::PasteSpecial("plain".into()));
                                ui.close();
                            }
                            if ui.button("Paste as LaTeX Source").clicked() {
                                actions.push(Action::PasteSpecial("latex".into()));
                                ui.close();
                            }
                        });
                        ui.separator();
                        Self::menu_item(
                            ui,
                            actions,
                            "Find & Replace…",
                            "Ctrl+F",
                            Action::ToggleFind,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Find & Replace (Advanced)…",
                            "",
                            Action::ToggleFind,
                        );
                        Self::menu_item(ui, actions, "Move Paragraph Up", "Alt+Up", Action::MoveUp);
                        Self::menu_item(
                            ui,
                            actions,
                            "Move Paragraph Down",
                            "Alt+Down",
                            Action::MoveDown,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Increase List Depth",
                            "Alt+Shift+Right",
                            Action::Indent,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Decrease List Depth",
                            "Alt+Shift+Left",
                            Action::Outdent,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Delete Paragraph",
                            "",
                            Action::DeleteParagraph,
                        );
                        ui.separator();
                        ui.menu_button("Paragraph Alignment", |ui| {
                            Self::menu_item(ui, actions, "Left", "", Action::Align(Align::Left));
                            Self::menu_item(
                                ui,
                                actions,
                                "Center",
                                "",
                                Action::Align(Align::Center),
                            );
                            Self::menu_item(ui, actions, "Right", "", Action::Align(Align::Right));
                            Self::menu_item(
                                ui,
                                actions,
                                "Default",
                                "",
                                Action::Align(Align::Default),
                            );
                        });
                        ui.menu_button("Text Properties", |ui| {
                            Self::menu_item(
                                ui,
                                actions,
                                "Emphasis",
                                "Ctrl+E",
                                Action::ToggleFmt(FmtToggle::Emph),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Bold",
                                "Ctrl+Alt+B",
                                Action::ToggleFmt(FmtToggle::Bold),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Underline",
                                "Ctrl+U",
                                Action::ToggleFmt(FmtToggle::Underline),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Typewriter",
                                "Ctrl+Shift+P",
                                Action::ToggleFmt(FmtToggle::Typewriter),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Sans Serif",
                                "",
                                Action::ToggleFmt(FmtToggle::Sans),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Roman",
                                "",
                                Action::ToggleFmt(FmtToggle::Roman),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Noun / Small Caps",
                                "",
                                Action::ToggleFmt(FmtToggle::Noun),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Small Caps",
                                "",
                                Action::ToggleFmt(FmtToggle::SmallCaps),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Strikeout",
                                "Ctrl+Shift+O",
                                Action::ToggleFmt(FmtToggle::Strikeout),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Reset Properties",
                                "",
                                Action::ToggleFmt(FmtToggle::Reset),
                            );
                        });
                        Self::menu_item(
                            ui,
                            actions,
                            "Text Properties…",
                            "",
                            Action::OpenDialog(DialogKind::TextProperties),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Paragraph Settings…",
                            "",
                            Action::OpenDialog(DialogKind::Paragraph),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Counter Value…",
                            "",
                            Action::OpenDialog(DialogKind::Counter),
                        );
                    });
                    ui.menu_button("View", |ui| {
                        let outline_label = if self.show_outline {
                            "✓ Outline Pane"
                        } else {
                            "Outline Pane"
                        };
                        if ui.button(format!("{outline_label}\tCtrl+Alt+O")).clicked() {
                            actions.push(Action::ToggleOutline);
                            ui.close();
                        }
                        let source_label = if self.show_source {
                            "✓ Code Preview Pane"
                        } else {
                            "Code Preview Pane"
                        };
                        if ui.button(format!("{source_label}\tCtrl+Alt+P")).clicked() {
                            actions.push(Action::ToggleSource);
                            ui.close();
                        }
                        let log_label = if self.show_log {
                            "✓ Messages Pane"
                        } else {
                            "Messages Pane"
                        };
                        if ui.button(format!("{log_label}\tCtrl+Alt+M")).clicked() {
                            actions.push(Action::ToggleLog);
                            ui.close();
                        }
                        ui.separator();
                        let theme_label = if self.dark {
                            "Use Light Theme"
                        } else {
                            "Use Dark Theme"
                        };
                        if ui.button(theme_label).clicked() {
                            actions.push(Action::ToggleDark);
                            ui.close();
                        }
                        ui.menu_button("Toolbars", |ui| {
                            if ui
                                .button(format!(
                                    "{} Extra Toolbar",
                                    if self.show_toolbar_extra { "✓" } else { " " }
                                ))
                                .clicked()
                            {
                                self.show_toolbar_extra = !self.show_toolbar_extra;
                                ui.close();
                            }
                            if ui
                                .button(format!(
                                    "{} Math Toolbar",
                                    if self.show_toolbar_math { "✓" } else { " " }
                                ))
                                .clicked()
                            {
                                self.show_toolbar_math = !self.show_toolbar_math;
                                ui.close();
                            }
                            for (label, flag) in [
                                ("Table Toolbar", &mut self.show_toolbar_table),
                                ("Review Toolbar", &mut self.show_toolbar_review),
                                ("Version Control Toolbar", &mut self.show_toolbar_vcs),
                            ] {
                                if ui
                                    .button(format!("{} {label}", if *flag { "✓" } else { " " }))
                                    .clicked()
                                {
                                    *flag = !*flag;
                                    ui.close();
                                }
                            }
                        });
                        Self::menu_item(
                            ui,
                            actions,
                            if self.split_view {
                                "Close Split View"
                            } else {
                                "Split View"
                            },
                            "",
                            Action::ToggleSplit,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Command Buffer…",
                            "",
                            Action::OpenDialog(DialogKind::CommandBuffer),
                        );
                        ui.separator();
                        Self::menu_item(ui, actions, "Fullscreen", "F11", Action::Fullscreen);
                        Self::menu_item(ui, actions, "Zoom In", "Ctrl++", Action::ZoomIn);
                        Self::menu_item(ui, actions, "Zoom Out", "Ctrl+-", Action::ZoomOut);
                        Self::menu_item(ui, actions, "Reset Zoom", "Ctrl+0", Action::ZoomReset);
                    });
                    ui.menu_button("Insert", |ui| {
                        Self::menu_item(
                            ui,
                            actions,
                            "Math (inline)",
                            "Ctrl+M",
                            Action::OpenDialog(DialogKind::Formula { display: false }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Math (display)",
                            "Ctrl+Shift+M",
                            Action::OpenDialog(DialogKind::Formula { display: true }),
                        );
                        ui.menu_button("Math", |ui| {
                            for (label, source, display) in [
                                (
                                    "Numbered Formula",
                                    "\\begin{equation}\n\n\\end{equation}",
                                    true,
                                ),
                                (
                                    "Eqnarray Environment",
                                    "\\begin{eqnarray}\n\n\\end{eqnarray}",
                                    true,
                                ),
                                (
                                    "AMS align Environment",
                                    "\\begin{align}\n\n\\end{align}",
                                    true,
                                ),
                                (
                                    "AMS alignat Environment",
                                    "\\begin{alignat}{2}\n\n\\end{alignat}",
                                    true,
                                ),
                                (
                                    "AMS flalign Environment",
                                    "\\begin{flalign}\n\n\\end{flalign}",
                                    true,
                                ),
                                (
                                    "AMS gather Environment",
                                    "\\begin{gather}\n\n\\end{gather}",
                                    true,
                                ),
                                (
                                    "AMS multline Environment",
                                    "\\begin{multline}\n\n\\end{multline}",
                                    true,
                                ),
                            ] {
                                if ui.button(label).clicked() {
                                    actions.push(Action::InsertFormula {
                                        source: source.to_string(),
                                        display,
                                    });
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Matrix…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::MathMatrix));
                                ui.close();
                            }
                            if ui.button("Delimiters…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::MathDelimiter));
                                ui.close();
                            }
                            if ui.button("Macro…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::MathMacro));
                                ui.close();
                            }
                            ui.separator();
                            ui.menu_button("Font Style", |ui| {
                                for (label, cmd) in [
                                    ("Normal", "mathnormal"),
                                    ("Calligraphic", "mathcal"),
                                    ("Formal Script", "mathscr"),
                                    ("Fraktur", "mathfrak"),
                                    ("Roman", "mathrm"),
                                    ("Sans Serif", "mathsf"),
                                    ("Bold", "mathbf"),
                                    ("Italic", "mathit"),
                                ] {
                                    if ui.button(label).clicked() {
                                        actions.push(Action::MathFontStyle(cmd.to_string()));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                ui.menu_button("Limits & Style", |ui| {
                                    for (label, cmd) in [
                                        ("Limits above/below", "limits"),
                                        ("No limits", "nolimits"),
                                        ("Display style", "displaystyle"),
                                        ("Text style", "textstyle"),
                                        ("Script style", "scriptstyle"),
                                        ("Scriptscript style", "scriptscriptstyle"),
                                    ] {
                                        if ui.button(label).clicked() {
                                            actions.push(Action::MathFontStyle(cmd.to_string()));
                                            ui.close();
                                        }
                                    }
                                });
                                ui.menu_button("Spacing", |ui| {
                                    for (label, snippet) in [
                                        ("Thin space", "\\,"),
                                        ("Medium space", "\\:"),
                                        ("Thick space", "\\;"),
                                        ("Quad", "\\quad"),
                                        ("Double quad", "\\qquad"),
                                        ("Negative thin space", "\\!"),
                                    ] {
                                        if ui.button(label).clicked() {
                                            actions.push(Action::MathAppend(snippet.to_string()));
                                            ui.close();
                                        }
                                    }
                                });
                            });
                            ui.menu_button("Computer Algebra System", |ui| {
                                for provider in ["Maple", "Mathematica", "Maxima", "Octave"] {
                                    if ui.button(provider).clicked() {
                                        actions.push(Action::MathCas(provider.to_string()));
                                        ui.close();
                                    }
                                }
                            });
                        });
                        ui.separator();
                        ui.menu_button("Formatting", |ui| {
                            Self::menu_item(
                                ui,
                                actions,
                                "Emphasis",
                                "Ctrl+E",
                                Action::ToggleFmt(FmtToggle::Emph),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Bold",
                                "Ctrl+Alt+B",
                                Action::ToggleFmt(FmtToggle::Bold),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Underline",
                                "Ctrl+U",
                                Action::ToggleFmt(FmtToggle::Underline),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Typewriter",
                                "Ctrl+Shift+P",
                                Action::ToggleFmt(FmtToggle::Typewriter),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Noun",
                                "",
                                Action::ToggleFmt(FmtToggle::Noun),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Small Caps",
                                "",
                                Action::ToggleFmt(FmtToggle::SmallCaps),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Strikeout",
                                "Ctrl+Shift+O",
                                Action::ToggleFmt(FmtToggle::Strikeout),
                            );
                            ui.separator();
                            Self::menu_item(
                                ui,
                                actions,
                                "Superscript…",
                                "",
                                Action::OpenDialog(DialogKind::Script),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Subscript…",
                                "",
                                Action::OpenDialog(DialogKind::Script),
                            );
                        });
                        ui.menu_button("Special Character", |ui| {
                            for (label, name) in [
                                ("LaTeXCraft Logo", "LyX"),
                                ("TeX Logo", "TeX"),
                                ("LaTeX Logo", "LaTeX"),
                                ("LaTeX2e Logo", "LaTeX2e"),
                                ("Ellipsis", "ldots"),
                                ("End of Sentence", "endofsentence"),
                                ("Non-Breaking Hyphen", "nobreakdash"),
                                ("Breakable Slash", "breakableslash"),
                                ("Menu Separator", "menuseparator"),
                                ("Soft Hyphen", "softhyphen"),
                                ("Hyphenation Point", "hyphenation"),
                                ("Optional Line Break", "allowbreak"),
                                ("Ligature Break", "ligaturebreak"),
                            ] {
                                if ui.button(label).clicked() {
                                    actions.push(Action::InsertInline(Inline::SpecialChar {
                                        name: name.to_string(),
                                        fmt: CharFmt::default(),
                                    }));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Quotation Marks…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::Quotes));
                                ui.close();
                            }
                            if ui.button("IPA…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::Ipa));
                                ui.close();
                            }
                            if ui.button("Symbols…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::Symbols));
                                ui.close();
                            }
                        });
                        ui.menu_button("Field", |ui| {
                            Self::menu_item(
                                ui,
                                actions,
                                "Label…",
                                "",
                                Action::OpenDialog(DialogKind::Label),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Cross-Reference…",
                                "",
                                Action::OpenDialog(DialogKind::Reference),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Citation…",
                                "",
                                Action::OpenDialog(DialogKind::Citation),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Table of Contents",
                                "",
                                Action::InsertCommand(CommandInset {
                                    kind: "toc".into(),
                                    props: vec![("LatexCommand".into(), "tableofcontents".into())],
                                }),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Include File…",
                                "",
                                Action::OpenDialog(DialogKind::Include),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "External Material…",
                                "",
                                Action::OpenDialog(DialogKind::External),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Bibliography (BibTeX/biblatex)…",
                                "",
                                Action::OpenDialog(DialogKind::Bibtex),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Info Field…",
                                "",
                                Action::OpenDialog(DialogKind::Info),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Index Entry…",
                                "",
                                Action::OpenDialog(DialogKind::Index),
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Nomenclature Entry…",
                                "",
                                Action::OpenDialog(DialogKind::Nomenclature),
                            );
                            if ui.button("List of Index Entries…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::IndexPrint {
                                    nomenclature: false,
                                }));
                                ui.close();
                            }
                            if ui.button("List of Nomenclatures…").clicked() {
                                actions.push(Action::OpenDialog(DialogKind::IndexPrint {
                                    nomenclature: true,
                                }));
                                ui.close();
                            }
                            ui.separator();
                            ui.menu_button("Float Lists", |ui| {
                                for (label, variant) in [
                                    ("List of Figures", "figure"),
                                    ("List of Tables", "table"),
                                    ("List of Listings", "listing"),
                                ] {
                                    if ui.button(label).clicked() {
                                        actions.push(Action::InsertInline(Inline::Nested(
                                            NestedInset {
                                                kind: format!("FloatList {variant}"),
                                                opts: vec!["status open".into()],
                                                blocks: Vec::new(),
                                                raw_body: Vec::new(),
                                            },
                                        )));
                                        ui.close();
                                    }
                                }
                            });
                        });
                        Self::menu_item(
                            ui,
                            actions,
                            "Branch…",
                            "",
                            Action::OpenDialog(DialogKind::Branch),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Table…",
                            "",
                            Action::OpenDialog(DialogKind::Table),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Table Settings…",
                            "",
                            Action::OpenDialog(DialogKind::TableSettings),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Graphics…",
                            "",
                            Action::OpenDialog(DialogKind::Graphics),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Box…",
                            "",
                            Action::OpenDialog(DialogKind::Box),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Float…",
                            "",
                            Action::OpenDialog(DialogKind::Float),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Wrapped Float…",
                            "",
                            Action::OpenDialog(DialogKind::Wrap),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "URL…",
                            "",
                            Action::OpenDialog(DialogKind::Url),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Hyperlink…",
                            "",
                            Action::OpenDialog(DialogKind::Link),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Footnote…",
                            "",
                            Action::OpenDialog(DialogKind::Note {
                                kind: "Foot".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Marginal Note…",
                            "",
                            Action::OpenDialog(DialogKind::Note {
                                kind: "Marginal".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Note…",
                            "",
                            Action::OpenDialog(DialogKind::Note {
                                kind: "Note Note".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Comment…",
                            "",
                            Action::OpenDialog(DialogKind::Note {
                                kind: "Note Comment".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Greyed Out…",
                            "",
                            Action::OpenDialog(DialogKind::Note {
                                kind: "Note Greyedout".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Program Listing…",
                            "",
                            Action::OpenDialog(DialogKind::Listings),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Preview…",
                            "",
                            Action::OpenDialog(DialogKind::Preview),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "TeX Code…",
                            "Ctrl+L",
                            Action::OpenDialog(DialogKind::TexCode),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Code Block…",
                            "",
                            Action::OpenDialog(DialogKind::CodeBlock),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Newline",
                            "Ctrl+Return",
                            Action::InsertInline(Inline::Newline {
                                kind: "newline".into(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Protected Space",
                            "Ctrl+Space",
                            Action::InsertInline(Inline::Space {
                                kind: "~".into(),
                                length: None,
                                fmt: CharFmt::default(),
                            }),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Space…",
                            "",
                            Action::OpenDialog(DialogKind::Space),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Vertical Space…",
                            "",
                            Action::OpenDialog(DialogKind::VSpace),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Horizontal Line…",
                            "",
                            Action::OpenDialog(DialogKind::Line),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Phantom…",
                            "",
                            Action::OpenDialog(DialogKind::Phantom),
                        );
                        ui.menu_button("Page Break", |ui| {
                            for (label, kind) in [
                                ("New Page", "newpage"),
                                ("Page Break", "pagebreak"),
                                ("Prevent Page Break", "nopagebreak"),
                                ("Clear Page", "clearpage"),
                                ("Clear Double Page", "cleardoublepage"),
                            ] {
                                if ui.button(label).clicked() {
                                    actions.push(Action::InsertInline(Inline::Newline {
                                        kind: kind.to_string(),
                                    }));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        ui.menu_button("List / Paragraph Layout", |ui| {
                            for layout in latexcraft_core::LAYOUTS {
                                let label = latexcraft_core::layout_menu_label(layout);
                                if ui.button(label).clicked() {
                                    actions.push(Action::InsertLayout(layout.to_string()));
                                    ui.close();
                                }
                            }
                        });
                        Self::menu_item(ui, actions, "New Paragraph", "", Action::InsertParagraph);
                    });
                    ui.menu_button("Navigate", |ui| {
                        Self::menu_item(
                            ui,
                            actions,
                            "Find & Replace…",
                            "Ctrl+F",
                            Action::ToggleFind,
                        );
                        if !self.recent.is_empty() {
                            ui.separator();
                            let recent = self.recent.clone();
                            for path in recent {
                                let label = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("?")
                                    .to_string();
                                if ui.button(label).clicked() {
                                    actions.push(Action::OpenPath(path));
                                    ui.close();
                                }
                            }
                        }
                    });
                    ui.menu_button("Document", |ui| {
                        if self.backend.is_web() {
                            ui.add_enabled(
                                false,
                                egui::Button::new("View / Update PDF (desktop only)"),
                            );
                        } else {
                            Self::menu_item(
                                ui,
                                actions,
                                "View (compile to PDF)",
                                "Ctrl+R",
                                Action::Compile { view: true },
                            );
                            Self::menu_item(
                                ui,
                                actions,
                                "Update (compile to PDF)",
                                "Ctrl+Shift+R",
                                Action::Compile { view: false },
                            );
                        }
                        Self::menu_item(
                            ui,
                            actions,
                            "LaTeX Log / Messages",
                            "Ctrl+Alt+M",
                            Action::ToggleLog,
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Settings…",
                            "",
                            Action::OpenDialog(DialogKind::DocumentSettings),
                        );
                        let tracking = self
                            .doc
                            .header
                            .get("tracking_changes")
                            .is_some_and(|v| !matches!(v.trim(), "0" | "false"));
                        if ui
                            .button(format!(
                                "{} Track Changes",
                                if tracking { "✓" } else { " " }
                            ))
                            .clicked()
                        {
                            self.doc
                                .header
                                .set("tracking_changes", if tracking { "false" } else { "true" });
                            self.dirty = true;
                            self.status = if tracking {
                                "Change tracking disabled".to_string()
                            } else {
                                "Change tracking enabled".to_string()
                            };
                            ui.close();
                        }
                    });
                    ui.menu_button("Tools", |ui| {
                        Self::menu_item(
                            ui,
                            actions,
                            "Spellchecker…",
                            "",
                            Action::OpenDialog(DialogKind::Spellchecker),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Thesaurus…",
                            "",
                            Action::OpenDialog(DialogKind::Thesaurus),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Check TeX…",
                            "",
                            Action::OpenDialog(DialogKind::CheckTex),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "TeX Information…",
                            "",
                            Action::OpenDialog(DialogKind::TexInfo),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Compare…",
                            "",
                            Action::OpenDialog(DialogKind::Compare),
                        );
                        ui.separator();
                        Self::menu_item(
                            ui,
                            actions,
                            "Statistics…",
                            "",
                            Action::OpenDialog(DialogKind::Statistics),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Preferences…",
                            "",
                            Action::OpenDialog(DialogKind::Preferences),
                        );
                        if !self.backend.is_web() {
                            Self::menu_item(ui, actions, "Reconfigure", "", Action::RunReconfigure);
                        }
                        ui.separator();
                        Self::menu_item(
                            ui,
                            actions,
                            "Keyboard Shortcuts…",
                            "",
                            Action::OpenDialog(DialogKind::Shortcuts),
                        );
                    });
                    ui.menu_button("Help", |ui| {
                        ui.menu_button("Manuals", |ui| {
                            for title in [
                                "Intro",
                                "Tutorial",
                                "User Guide",
                                "Additional",
                                "Embedded Objects",
                                "Math",
                                "Customization",
                                "Shortcuts",
                                "Commands",
                                "LaTeX Configuration",
                            ] {
                                if ui.button(title).clicked() {
                                    actions.push(Action::OpenDialog(DialogKind::Manual(
                                        title.to_string(),
                                    )));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        Self::menu_item(
                            ui,
                            actions,
                            "About LaTeXCraft",
                            "",
                            Action::OpenDialog(DialogKind::About),
                        );
                        Self::menu_item(
                            ui,
                            actions,
                            "Keyboard Shortcuts",
                            "",
                            Action::OpenDialog(DialogKind::Shortcuts),
                        );
                    });
                });
            });
    }

    fn icon_tool(
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        palette: &theme::Palette,
        icon: icons::Icon,
        label: &str,
        tip: &str,
        action: Action,
        active: bool,
        enabled: bool,
    ) {
        if icons::icon_button(ui, icon, label, tip, active, enabled, palette) {
            actions.push(action);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let palette = self.palette.clone();
        let align = self
            .selected_block()
            .map(|b| b.align)
            .unwrap_or(Align::Default);
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(palette.panel)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(2.0, 1.0);
                    let current = self
                        .selected_block()
                        .map(|b| b.layout.clone())
                        .unwrap_or_else(|| "Standard".into());
                    egui::ComboBox::from_id_salt("layout_combo")
                        .selected_text(latexcraft_core::layout_menu_label(&current))
                        .width(196.0)
                        .show_ui(ui, |ui| {
                            for layout in latexcraft_core::LAYOUTS {
                                let label = latexcraft_core::layout_menu_label(layout);
                                if ui.selectable_label(current == *layout, label).clicked() {
                                    actions.push(Action::SetLayout(layout.to_string()));
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Paragraph environment (layout)");
                    ui.separator();
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::New,
                        "New",
                        "New document (Ctrl+N)",
                        Action::New,
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Open,
                        "Open",
                        "Open document (Ctrl+O)",
                        Action::Open,
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Save,
                        "Save",
                        "Save document (Ctrl+S)",
                        Action::Save,
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Pdf,
                        "View PDF",
                        if self.backend.is_web() {
                            "PDF compilation is desktop-only"
                        } else {
                            "Compile and view PDF (Ctrl+R)"
                        },
                        Action::Compile { view: true },
                        false,
                        !self.backend.is_web(),
                    );
                    ui.separator();
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Undo,
                        "Undo",
                        "Undo (Ctrl+Z)",
                        Action::Undo,
                        false,
                        !self.undo.is_empty(),
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Redo,
                        "Redo",
                        "Redo (Ctrl+Y)",
                        Action::Redo,
                        false,
                        !self.redo.is_empty(),
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Find,
                        "Find",
                        "Find and replace (Ctrl+F)",
                        Action::ToggleFind,
                        self.find_open,
                        true,
                    );
                    ui.separator();
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Emph,
                        "Emphasis",
                        "Toggle emphasis (Ctrl+E)",
                        Action::ToggleFmt(FmtToggle::Emph),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Bold,
                        "Bold",
                        "Toggle bold (Ctrl+Alt+B)",
                        Action::ToggleFmt(FmtToggle::Bold),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Noun,
                        "Noun",
                        "Toggle noun / small caps",
                        Action::ToggleFmt(FmtToggle::Noun),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Code,
                        "Typewriter",
                        "Typewriter (Ctrl+Shift+P)",
                        Action::ToggleFmt(FmtToggle::Typewriter),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Underline,
                        "Underline",
                        "Underline (Ctrl+U)",
                        Action::ToggleFmt(FmtToggle::Underline),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Strike,
                        "Strikeout",
                        "Strikeout (Ctrl+Shift+O)",
                        Action::ToggleFmt(FmtToggle::Strikeout),
                        false,
                        true,
                    );
                    ui.separator();
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Math,
                        "Math",
                        "Insert inline math (Ctrl+M)",
                        Action::OpenDialog(DialogKind::Formula { display: false }),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::DisplayMath,
                        "Display math",
                        "Insert display math (Ctrl+Shift+M)",
                        Action::OpenDialog(DialogKind::Formula { display: true }),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Table,
                        "Table",
                        "Insert table",
                        Action::OpenDialog(DialogKind::Table),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Graphics,
                        "Graphics",
                        "Insert graphics",
                        Action::OpenDialog(DialogKind::Graphics),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Link,
                        "Hyperlink",
                        "Insert hyperlink",
                        Action::OpenDialog(DialogKind::Link),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Footnote,
                        "Footnote",
                        "Insert footnote",
                        Action::OpenDialog(DialogKind::Note {
                            kind: "Foot".into(),
                        }),
                        false,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Tex,
                        "TeX code",
                        "Insert TeX code (Ctrl+L)",
                        Action::OpenDialog(DialogKind::TexCode),
                        false,
                        true,
                    );
                    ui.separator();
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Outline,
                        "Outline",
                        "Toggle outline pane (Ctrl+Alt+O)",
                        Action::ToggleOutline,
                        self.show_outline,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Source,
                        "LaTeX source",
                        "Toggle LaTeX code preview (Ctrl+Alt+P)",
                        Action::ToggleSource,
                        self.show_source,
                        true,
                    );
                    Self::icon_tool(
                        ui,
                        actions,
                        &palette,
                        icons::Icon::Messages,
                        "Messages",
                        "Toggle messages / LaTeX log (Ctrl+Alt+M)",
                        Action::ToggleLog,
                        self.show_log,
                        true,
                    );
                });
                if self.show_toolbar_extra {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(2.0, 1.0);
                        // Second toolbar row.
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Bullets,
                            "Itemize",
                            "Set itemized list layout",
                            Action::SetLayout("Itemize".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Numbers,
                            "Enumerate",
                            "Set numbered list layout",
                            Action::SetLayout("Enumerate".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Section,
                            "Section",
                            "Set Section layout",
                            Action::SetLayout("Section".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Subsection,
                            "Subsection",
                            "Set Subsection layout",
                            Action::SetLayout("Subsection".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Paragraph,
                            "Paragraph",
                            "Set Paragraph layout",
                            Action::SetLayout("Paragraph".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Quote,
                            "Quote",
                            "Set Quote layout",
                            Action::SetLayout("Quote".into()),
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::NewParagraph,
                            "New paragraph",
                            "Insert a new Standard paragraph",
                            Action::InsertParagraph,
                            false,
                            true,
                        );
                        ui.separator();
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::AlignLeft,
                            "Align left",
                            "Align paragraph left",
                            Action::Align(Align::Left),
                            align == Align::Left,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::AlignCenter,
                            "Align center",
                            "Align paragraph center",
                            Action::Align(Align::Center),
                            align == Align::Center,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::AlignRight,
                            "Align right",
                            "Align paragraph right",
                            Action::Align(Align::Right),
                            align == Align::Right,
                            true,
                        );
                        ui.separator();
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Indent,
                            "Increase depth",
                            "Increase list depth (Alt+Shift+Right)",
                            Action::Indent,
                            false,
                            true,
                        );
                        Self::icon_tool(
                            ui,
                            actions,
                            &palette,
                            icons::Icon::Outdent,
                            "Decrease depth",
                            "Decrease list depth (Alt+Shift+Left)",
                            Action::Outdent,
                            false,
                            true,
                        );
                    });
                }
                if self.show_toolbar_math {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Math:").small().color(palette.muted));
                        for (label, tip, source) in [
                            ("∑", "Insert sum", "\\sum_{i=1}^{n}"),
                            ("∫", "Insert integral", "\\int_{a}^{b}"),
                            ("√", "Insert square root", "\\sqrt{}"),
                            ("a/b", "Insert fraction", "\\frac{}{}"),
                            ("x²", "Insert superscript", "x^{}"),
                            ("xₙ", "Insert subscript", "x_{}"),
                            ("( )", "Insert delimiters", "\\left( \\right)"),
                            ("α", "Insert alpha", "\\alpha"),
                            ("≤", "Insert less or equal", "\\leq"),
                        ] {
                            if ui.small_button(label).on_hover_text(tip).clicked() {
                                actions.push(Action::InsertFormula {
                                    source: source.to_string(),
                                    display: false,
                                });
                            }
                        }
                        if ui.small_button("Matrix…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::MathMatrix));
                        }
                        if ui.small_button("Delimiters…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::MathDelimiter));
                        }
                        if ui.small_button("Macro…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::MathMacro));
                        }
                        ui.separator();
                        for (menu, items) in [
                            (
                                "Greek",
                                vec![
                                    ("α", "alpha"),
                                    ("β", "beta"),
                                    ("γ", "gamma"),
                                    ("δ", "delta"),
                                    ("ε", "epsilon"),
                                    ("ζ", "zeta"),
                                    ("η", "eta"),
                                    ("θ", "theta"),
                                    ("λ", "lambda"),
                                    ("μ", "mu"),
                                    ("π", "pi"),
                                    ("ρ", "rho"),
                                    ("σ", "sigma"),
                                    ("τ", "tau"),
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
                                vec![
                                    ("→", "to"),
                                    ("←", "leftarrow"),
                                    ("↔", "leftrightarrow"),
                                    ("⇒", "Rightarrow"),
                                    ("⇐", "Leftarrow"),
                                    ("⇔", "Leftrightarrow"),
                                    ("↦", "mapsto"),
                                    ("↑", "uparrow"),
                                    ("↓", "downarrow"),
                                    ("↗", "nearrow"),
                                    ("↘", "searrow"),
                                    ("⟶", "longrightarrow"),
                                    ("⟵", "longleftarrow"),
                                ],
                            ),
                            (
                                "Operators",
                                vec![
                                    ("∑", "sum"),
                                    ("∏", "prod"),
                                    ("∐", "coprod"),
                                    ("∫", "int"),
                                    ("∬", "iint"),
                                    ("∭", "iiint"),
                                    ("∮", "oint"),
                                    ("∂", "partial"),
                                    ("∇", "nabla"),
                                    ("∞", "infty"),
                                    ("±", "pm"),
                                    ("∓", "mp"),
                                    ("×", "times"),
                                    ("÷", "div"),
                                    ("·", "cdot"),
                                    ("∘", "circ"),
                                    ("⊕", "oplus"),
                                    ("⊗", "otimes"),
                                    ("⋃", "bigcup"),
                                    ("⋂", "bigcap"),
                                    ("⋁", "bigvee"),
                                    ("⋀", "bigwedge"),
                                    ("∅", "emptyset"),
                                    ("∀", "forall"),
                                    ("∃", "exists"),
                                ],
                            ),
                            (
                                "Relations",
                                vec![
                                    ("≤", "leq"),
                                    ("≥", "geq"),
                                    ("≠", "neq"),
                                    ("≈", "approx"),
                                    ("≡", "equiv"),
                                    ("∼", "sim"),
                                    ("≅", "cong"),
                                    ("∝", "propto"),
                                    ("∈", "in"),
                                    ("∉", "notin"),
                                    ("⊂", "subset"),
                                    ("⊆", "subseteq"),
                                    ("⊃", "supset"),
                                    ("⊇", "supseteq"),
                                    ("⊥", "perp"),
                                    ("∥", "parallel"),
                                    ("≪", "ll"),
                                    ("≫", "gg"),
                                    ("≺", "prec"),
                                    ("≻", "succ"),
                                    ("⊢", "vdash"),
                                    ("⊨", "models"),
                                    ("∴", "therefore"),
                                ],
                            ),
                            (
                                "Delimiters",
                                vec![
                                    ("( )", "left( right)"),
                                    ("[ ]", "left[ right]"),
                                    ("{ }", "left\\{ right\\}"),
                                    ("| |", "left| right|"),
                                    ("‖ ‖", "left\\| right\\|"),
                                    ("⟨ ⟩", "langle rangle"),
                                    ("⌊ ⌋", "lfloor rfloor"),
                                    ("⌈ ⌉", "lceil rceil"),
                                ],
                            ),
                            (
                                "Accents",
                                vec![
                                    ("x̂", "hat"),
                                    ("x̄", "bar"),
                                    ("x̃", "tilde"),
                                    ("x⃗", "vec"),
                                    ("ẋ", "dot"),
                                    ("ẍ", "ddot"),
                                    ("x́", "acute"),
                                    ("x̀", "grave"),
                                    ("x̆", "breve"),
                                    ("x̌", "check"),
                                    ("x⃛", "dddot"),
                                    ("ŷ", "widehat"),
                                ],
                            ),
                            (
                                "Functions",
                                vec![
                                    ("sin", "sin"),
                                    ("cos", "cos"),
                                    ("tan", "tan"),
                                    ("log", "log"),
                                    ("ln", "ln"),
                                    ("exp", "exp"),
                                    ("lim", "lim"),
                                    ("max", "max"),
                                    ("min", "min"),
                                    ("sup", "sup"),
                                    ("inf", "inf"),
                                    ("det", "det"),
                                    ("dim", "dim"),
                                    ("ker", "ker"),
                                    ("gcd", "gcd"),
                                    ("sinh", "sinh"),
                                    ("cosh", "cosh"),
                                    ("tanh", "tanh"),
                                ],
                            ),
                        ] {
                            ui.menu_button(menu, |ui| {
                                egui::Grid::new(("math_palette", menu)).num_columns(6).show(
                                    ui,
                                    |ui| {
                                        let mut count = 0usize;
                                        for (label, cmd) in items {
                                            let source = if matches!(menu, "Delimiters" | "Accents")
                                            {
                                                match cmd {
                                                    "left( right)" => {
                                                        "\\left( \\right)".to_string()
                                                    }
                                                    "left[ right]" => {
                                                        "\\left[ \\right]".to_string()
                                                    }
                                                    "left\\{ right\\}" => {
                                                        "\\left\\{ \\right\\}".to_string()
                                                    }
                                                    "left| right|" => {
                                                        "\\left| \\right|".to_string()
                                                    }
                                                    "left\\| right\\|" => {
                                                        "\\left\\| \\right\\|".to_string()
                                                    }
                                                    "langle rangle" => {
                                                        "\\langle \\rangle".to_string()
                                                    }
                                                    "lfloor rfloor" => {
                                                        "\\lfloor \\rfloor".to_string()
                                                    }
                                                    "lceil rceil" => "\\lceil \\rceil".to_string(),
                                                    other => format!("\\{other}{{x}}"),
                                                }
                                            } else if matches!(menu, "Functions") {
                                                format!("\\{cmd}()")
                                            } else {
                                                format!("\\{cmd}")
                                            };
                                            if ui.small_button(label).clicked() {
                                                actions.push(Action::InsertFormula {
                                                    source,
                                                    display: false,
                                                });
                                                ui.close();
                                            }
                                            count += 1;
                                            if count % 6 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    },
                                );
                            });
                        }
                    });
                }
                if self.show_toolbar_table {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Table:").small().color(palette.muted));
                        if ui.small_button("Insert Table…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::Table));
                        }
                        if ui.small_button("Table Settings…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::TableSettings));
                        }
                    });
                }
                if self.show_toolbar_review {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Review:").small().color(palette.muted));
                        let tracking = self
                            .doc
                            .header
                            .get("tracking_changes")
                            .is_some_and(|v| !matches!(v.trim(), "0" | "false"));
                        if ui.selectable_label(tracking, "Track Changes").clicked() {
                            self.doc
                                .header
                                .set("tracking_changes", if tracking { "false" } else { "true" });
                            self.dirty = true;
                        }
                        let output = self
                            .doc
                            .header
                            .get("output_changes")
                            .is_some_and(|v| !matches!(v.trim(), "0" | "false"));
                        if ui
                            .selectable_label(output, "Show Changes in Output")
                            .clicked()
                        {
                            self.doc
                                .header
                                .set("output_changes", if output { "false" } else { "true" });
                            self.dirty = true;
                        }
                    });
                }
                if self.show_toolbar_vcs {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Version Control:")
                                .small()
                                .color(palette.muted),
                        );
                        if ui.small_button("Save").clicked() {
                            actions.push(Action::Save);
                        }
                        if ui.small_button("Compare…").clicked() {
                            actions.push(Action::OpenDialog(DialogKind::Compare));
                        }
                    });
                }
            });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::top("tabs")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mark = if self.dirty { " •" } else { "" };
                    let text = format!("{}{}", self.file_name, mark);
                    let frame = egui::Frame::new()
                        .fill(self.palette.page)
                        .stroke(egui::Stroke::new(1.0, self.palette.border))
                        .inner_margin(egui::Margin::symmetric(12, 3));
                    frame.show(ui, |ui| {
                        ui.label(RichText::new(text).size(12.5));
                    });
                    let mut switch_idx: Option<usize> = None;
                    let mut close_idx: Option<usize> = None;
                    for (i, tab) in self.inactive_docs.iter().enumerate() {
                        let mark = if tab.dirty { " •" } else { "" };
                        let label = format!("{}{}", tab.file_name, mark);
                        if ui
                            .selectable_label(false, RichText::new(label).size(12.0))
                            .on_hover_text("Switch to this document")
                            .clicked()
                        {
                            switch_idx = Some(i);
                        }
                        if ui.small_button("×").on_hover_text("Close tab").clicked() {
                            close_idx = Some(i);
                        }
                    }
                    if let Some(i) = close_idx {
                        self.inactive_docs.remove(i);
                    }
                    if let Some(i) = switch_idx {
                        self.switch_to_tab(i);
                    }
                    if ui.small_button("+").on_hover_text("New document").clicked() {
                        actions.push(Action::New);
                    }
                });
            });
    }

    fn find_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::top("find_bar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Find:");
                    ui.add(egui::TextEdit::singleline(&mut self.find_query).desired_width(180.0));
                    ui.checkbox(&mut self.find_case_sensitive, "Case sensitive");
                    ui.checkbox(&mut self.find_whole_words, "Whole words");
                    ui.checkbox(&mut self.find_regex, "Regex");
                    egui::ComboBox::from_id_salt("find_scope_combo")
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
                                if ui.selectable_label(self.find_scope == v, label).clicked() {
                                    self.find_scope = v.to_string();
                                }
                            }
                        });
                    if ui.button("Find Next").clicked() {
                        actions.push(Action::FindNext);
                    }
                    ui.separator();
                    ui.label("Replace:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.replace_query).desired_width(200.0),
                    );
                    if ui.button("Replace All").clicked() {
                        actions.push(Action::ReplaceAll);
                    }
                    if ui.button("Close").clicked() {
                        actions.push(Action::ToggleFind);
                    }
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, _actions: &mut Vec<Action>) {
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.status)
                            .size(11.5)
                            .color(self.palette.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let old_zoom = self.zoom;
                        ui.add(
                            egui::Slider::new(&mut self.zoom, 50.0..=200.0)
                                .suffix("%")
                                .show_value(true),
                        );
                        if (self.zoom - old_zoom).abs() > 0.01 {
                            // direct zoom updates are fine
                        }
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "{} words, {} characters",
                                self.doc.word_count(),
                                self.doc.char_count()
                            ))
                            .size(11.0),
                        );
                        if self.backend.is_web() {
                            ui.separator();
                            ui.label(
                                RichText::new("Web: save .lyx / export .tex or .zip")
                                    .size(11.0)
                                    .color(self.palette.accent),
                            );
                        }
                    });
                });
            });
    }

    fn outline_panel(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::left("outline_panel")
            .resizable(true)
            .default_size(240.0)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Outline").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            actions.push(Action::ToggleOutline);
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let entries = self.doc.outline();
                    if entries.is_empty() {
                        ui.label(
                            RichText::new("No section headings in this document.")
                                .color(self.palette.faint),
                        );
                    }
                    for entry in entries {
                        let indent = (entry.depth.saturating_sub(1) as f32) * 12.0;
                        ui.horizontal(|ui| {
                            ui.add_space(indent);
                            let selected = self.selected.as_ref() == Some(&entry.path);
                            if ui.selectable_label(selected, &entry.title).clicked() {
                                self.selected = Some(entry.path.clone());
                                self.scroll_to = Some(entry.path);
                                self.status = format!("Jumped to {}", entry.title);
                            }
                        });
                    }
                });
            });
    }

    fn source_panel(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::right("source_panel")
            .resizable(true)
            .default_size(420.0)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.panel)
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LaTeX Code Preview").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            actions.push(Action::ToggleSource);
                        }
                    });
                });
                ui.separator();
                let tex = latexcraft_core::export_latex(&self.doc);
                let mut tex_text = tex.as_str();
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut tex_text)
                            .font(FontId::monospace(11.5))
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
            });
    }

    fn log_panel(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::bottom("log_panel")
            .resizable(true)
            .default_size(180.0)
            .frame(egui::Frame::new().fill(self.palette.panel).inner_margin(egui::Margin::same(8)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Messages / LaTeX Log").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            actions.push(Action::ToggleLog);
                        }
                    });
                });
                ui.separator();
                let text = self.compile_log.clone().unwrap_or_else(|| {
                    if self.backend.is_web() {
                        "PDF compilation is desktop-only. On the web use File ▸ Export LaTeX (.tex) or Export LaTeX project (.zip), or Save the .lyx document.".to_string()
                    } else {
                        "No messages yet. Use Document ▸ View or Update to compile with the system LaTeX.".to_string()
                    }
                });
                let mut msg_text = text.as_str();
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut msg_text)
                            .font(FontId::monospace(11.0))
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
            });
    }
}
