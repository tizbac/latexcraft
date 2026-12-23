//! Built-in user manuals shown from the Help menu.
//!
//! The text is embedded in the application so the desktop and web editions both have
//! searchable, offline documentation.

pub fn manual(name: &str) -> &'static str {
    match name {
        "Intro" => INTRO,
        "Tutorial" => TUTORIAL,
        "User Guide" => USER_GUIDE,
        "Additional" => ADDITIONAL,
        "Embedded Objects" => EMBEDDED_OBJECTS,
        "Math" => MATH,
        "Customization" => CUSTOMIZATION,
        "Shortcuts" => SHORTCUTS,
        "Commands" => COMMANDS,
        "LaTeX Configuration" => LATEX_CONFIG,
        _ => INTRO,
    }
}

const INTRO: &str = r#"LaTeXCraft — Introduction

LaTeXCraft is a document processor that stores documents in a LaTeXCraft-compatible
.lyx format and exports standard LaTeX. You write structured text (headings, lists,
boxes, tables, formulas and insets) and LaTeXCraft produces the LaTeX markup.

Main window
- Menu bar: File, Edit, View, Insert, Navigate, Document, Tools and Help.
- Toolbars: standard tools, extra layout tools, math tools, and optional Table,
  Review and Version Control toolbars (View > Toolbars).
- Document tabs along the top; use + for a new document and × to close a tab.
- Outline, Code Preview and Messages panes can be toggled from View.
- Status bar shows the current message and zoom level.

Saving and exporting
File > Save writes a .lyx document. File > Export writes LaTeX (.tex), a LaTeX
project archive (.zip), plain text, HTML/XHTML or DocBook 5 XML. On the desktop,
LaTeX can be compiled to PDF or DVI using the installed TeX distribution.

Inserting content
Use the Insert menu for headings, lists, formulas, tables, graphics, boxes, floats,
notes, citations, cross-references, program listings, symbols and special characters.
Double-click a nested inset to edit its contents and options in the inset editor.

Getting help
Every menu item has a symbolic icon or descriptive label; the Keyboard Shortcuts
manual lists the default keys. The Command Buffer accepts LaTeX-style editor commands.
"#;

const TUTORIAL: &str = r#"LaTeXCraft Tutorial

1. Create a document
Choose File > New or File > New from Template and pick Article, Report, Book,
Letter or Beamer.

2. Write a title and sections
Type the title in a Title paragraph. Use the layout combo box (or Insert > List /
Paragraph Layout) to choose Section, Subsection, Itemize or Enumerate.

3. Format text
Select text with the mouse or Shift+arrow keys, then use the toolbar or
Edit > Text Properties for bold, emphasis, typewriter, small caps, color and size.
The current character format is read back into the dialog.

4. Insert mathematics
Press Ctrl+M for inline math or Ctrl+Shift+M for display math. The formula dialog
shows a live preview, supports a label (e.g. eq:energy) and inserts \label{...};
reference it with the Cross-Reference dialog using the (reference) — equation format.
The math toolbar contains palettes for Greek letters, arrows, operators, relations,
delimiters, accents and functions plus matrix and macro dialogs.

5. Tables
Insert > Table creates a tabular inset. Click cells to edit them, insert formulas
inside cells with Ctrl+M, and use the controls under the table for rows, columns,
alignment, borders, rotation, merging and longtable headers/footers. Table
Settings provides the same controls in a tabbed dialog.

6. Documents
Type a citation key in the Citation dialog or pick one from the .bib browser.
Cross-references list every label in the document and can jump to it.
File > Export produces LaTeX, HTML, DocBook or plain text.

7. Save
Use Ctrl+S to save the .lyx document and Ctrl+R to compile the PDF (desktop).
"#;

const USER_GUIDE: &str = r#"LaTeXCraft User Guide

Document model
A document consists of paragraphs with layouts (Standard, Section, Title, lists,
Quote, Verbatim, Abstract, Bibliography, ...) and inline items (text with character
formatting, formulas, special characters, spaces, quotes, insets, graphics and tables).
The .lyx writer preserves unknown header fields, inset options and raw bodies so that
documents round-trip without losing data.

Document Settings
Document > Settings contains panels for the document class, fonts (families, base
size, encoding, font options, scaling, microtype, non-TeX fonts), text layout,
page layout (paper sizes including A0–C6 and JIS B-series, orientation, page style,
two-sided documents), page margins (default class margins or custom geometry,
inner/outer margins for two-sided documents, head height/sep, foot skip, column sep),
language (language, quotation style, Babel/Polyglossia/none, input encoding),
numbering & TOC depth, bibliography (cite engine, style, options, bibtopic),
math options (formula indentation, numbering side, per-package load mode auto/always/off),
output (default format, SyncTeX, shell escape, HTML math/CSS/strict XHTML, DocBook
table output), LaTeX preamble, child documents, modules, local layout, colors, change
tracking, indexes, PDF properties, float settings, listings, bullets and branches.

Find and Replace
The find bar supports case-sensitive, whole-word and regular-expression searching,
scopes for the whole document, the current paragraph or the selection, and Replace All
in the same scope. Patterns support ., ^, $, *, +, ?, character classes and the usual
escapes (\d, \w, \s, \b, \n, \t); alternation is written with |.

Undo and Redo
Undo snapshots up to 100 steps. Typing inside one paragraph is grouped into a single
undo step; actions on tables, text formatting and dialogs each create their own step.

Document tabs
File > New, Open and New from Template keep the previous document as a tab. Click a
tab to switch; close it with its × button. File > Close closes the current tab and
File > Close All closes every document. File > New Window opens a separate window on
the desktop.

Spelling and tools
Tools > Spellchecker lists possible misspellings, shows suggestions from aspell and
lets you ignore words or ignore all. Tools > Thesaurus uses a system command when
available and a built-in fallback list. Tools > Check TeX runs chktex, TeX Information
lists installed tools and versions, Compare shows a line diff against another file.

Context menus
Right-click a paragraph for paragraph settings and inset editing. Right-click inside
an inset or select an inline item for inset-specific edit/copy/delete actions.
"#;

const ADDITIONAL: &str = r#"LaTeXCraft Additional Features

Spaces and line breaks
Insert > Space offers all LaTeXCraft-compatible space kinds including protected spaces,
thin/medium/thick spaces, en/em quads, negative spaces, custom horizontal space,
\hspace*{\fill} and line breaks. Insert > Newline, Protected Space, Vertical Space,
Horizontal Line, Phantom and Page Break cover the remaining spacing insets.

Boxes
Insert > Box creates Frameless, Boxed, Framed, ovalbox, Ovalbox, Shadowbox, Shaded,
Doublebox and none boxes with width, height, alignment, vertical alignment, inner
box, thickness, separation, shadow size, frame color and background color. The
LaTeX export picks framebox, fcolorbox, framed, fancybox or colorbox as appropriate.

Floats and wrapped floats
Insert > Float inserts figure or table floats with Caption, placement (document,
top, bottom, here, here definitely, page), alignment, column-spanning and sideways
orientation. Wrapped floats support left/right placement, width, overhang and line
counts and export with wrapfig.

Branches and change tracking
Insert > Branch creates named branches, and Document > Settings > Branches selects
which branches are output. Branches are written to the document header and filtered
in LaTeX output. Change tracking flags are stored in the header.

Lists and indexes
Index Entry supports sort keys, subentries, See/See also, page range, page format and
multiple index lists. List of Index Entries supports split indexes. Nomenclature
entries support a sort prefix and literal symbols; the List of Nomenclatures dialog
sets automatic or custom label widths.

Languages and encodings
The Language settings choose Babel, Polyglossia or no language package, the paragraph
quotation style and the input encoding. Font settings choose the font encoding, font
options, sans/typewriter scaling and non-TeX fonts via fontspec.

External material and conversions
Insert > External Material supports RasterImage, VectorGraphics, PDFPages, Inkscape,
LilyPond, Graphviz, Dia, XFig, Chess, FEN, Spreadsheet and XY-Pic templates with
filename browsing, extra LaTeX options, template options and rotation. On the desktop,
Run Converter invokes the matching installed converter when available.

Graphics
The Graphics dialog has three tabs: file/size/rotation, bounding box/clipping/draft,
and LaTeX/group options. It shows a live preview, supports dark-mode inversion, image
groups with live group synchronization, Edit Externally and Convert to PNG.

Special characters and IPA
Special Character inserts logos, ellipsis, end-of-sentence, non-breaking hyphen,
breakable slash, menu separator, soft hyphen, hyphenation point, optional line break
and ligature break. The IPA dialog inserts IPA text, top tie bars and bottom tie bars
using the tipa package; the Symbols dialog provides categorized Unicode symbols
including an IPA category.
"#;

const EMBEDDED_OBJECTS: &str = r#"LaTeXCraft Embedded Objects

Footnotes, marginal notes and notes
Insert > Footnote, Marginal Note, Note, Comment and Greyed Out insert LaTeXCraft-compatible
note insets. Footnotes and marginal notes export to \footnote and \marginpar; comments
export to a comment environment and greyed-out notes to gray text. Double-click a note
to edit its contents in the inset editor.

Citations and references
The Citation dialog supports \cite plus natbib/biblatex variants, before/after text,
literal citations, forced uppercase, all authors, pre/post note lists and filtering.
The Cross-Reference dialog supports ref, eqref, pageref, vpageref, vref, formatted
references, nameref, label-only and prettyref formats, plural/capitalized/no-prefix/
no-link toggles, sorting, grouping and in-buffer filtering. Go to Label jumps to the
label; the Label dialog lists labels for go-to, copy-as-reference and renaming.

Include files
Insert > Include File supports Input, Include, Verbatim, Verbatim*, Program Listing and
PDF/Listings includes with listing parameters, preview, bypass validation and mark
spaces. Browse picks a file relative to the document and Edit Externally opens it.

Program listings
Insert > Program Listing inserts a listings inset with language, caption, label, extra
parameters and inline mode. The Code Block dialog can create verbatim boxes or code
blocks with optional syntax highlighting through the listings package. Document
Settings > Listings sets global listing parameters and minted.

External material
See the Additional manual for the supported external material templates and converter
execution.

Tables
Tables are full Tabular insets with per-cell paragraphs, math, graphics and formatting.
Controls support row/column insert, delete, copy and move; column alignment; vertical
alignment for column, cell and table; individual borders; booktabs; fixed widths;
variable-width X columns via tabularx; rotation of table and cells; multicolumn and
multirow merging and splitting; longtable mode with repeating header/footer rows
(endfirsthead, endhead, endfoot, endlastfoot); and a tabbed Table Settings dialog.

Figures and graphics
See the Additional manual for the Graphics dialog.
"#;

const MATH: &str = r#"LaTeXCraft Mathematics

Entering formulas
Press Ctrl+M to insert an inline math element directly into the paragraph, or
Ctrl+Shift+M for a displayed math element. No popup dialog is used: the math element
is part of the document, shows a live typeset preview with an inline LaTeX source
field, and receives focus immediately so you can type right away. Clicking a formula
activates it in place; Enter commits and returns to the text, Escape cancels. The
math remains active even if keyboard focus moves to a toolbar or palette, so math
symbol buttons (including Greek letters) insert at the caret of the active formula.

Labels and references
Enter a label in the formula dialog; LaTeXCraft appends \label{name} inside the
formula. Use Insert > Field > Cross-Reference with the (reference) — equation format
to create \eqref{name}.

Environments
Insert > Math offers Numbered Formula (equation), eqnarray, align, alignat, flalign,
gather and multline templates. The Matrix dialog builds pmatrix, bmatrix, Bmatrix,
vmatrix, Vmatrix, matrix, cases, aligned and gathered environments. The Delimiters
dialog inserts \left ... \right formulas.

Macros
Insert > Math > Macro defines a FormulaMacro inset. Required argument count, an
optional argument with default value, a greedy-argument flag, and the definition body
(using #1, #2, ...) are supported. The macro definition is emitted to the LaTeX
preamble when exporting. The macro also supports \renewcommand-style updates by
editing the definition text in the inset editor.

Font styles and limits
Insert > Math > Font Style applies mathnormal, mathcal, mathscr, mathfrak, mathrm,
mathsf, mathbf and mathit to the selected formula. Limits & Style applies \limits,
\nolimits, \displaystyle, \textstyle, \scriptstyle and \scriptscriptstyle. Spacing
inserts \, \: \; \quad \qquad and \!.

Computer algebra systems
The Computer Algebra System submenu inserts a note containing the current formula in
Maple, Mathematica, Maxima or Octave syntax for exchanging expressions with an
external CAS.

Math toolbar
The math toolbar row has quick buttons and palette menus for Greek letters, arrows,
operators, relations, delimiters, accents, functions, matrices, delimiters and macros.
Clicking any symbol first inserts into the active in-document math element (creating
one at the caret when none is active); the element keeps focus or regains it so you
can keep typing.
The package loading modes in Document Settings > Math Options control whether
amsmath, amssymb, cancel, esint, mathdots, mathtools, mhchem, stackrel, stmaryrd and
undertilde are loaded automatically, always or never.
"#;

const CUSTOMIZATION: &str = r#"LaTeXCraft Customization

Document class and preamble
Document Settings > Document Class selects article, report, book, letter, beamer or
KOMA-Script classes. The LaTeX Preamble tab edits the document preamble directly;
the Local Layout tab edits local layout definitions.

Modules
The Modules tab lists common modules (logical markup, theorem modules, enumitem,
footnote, hanging, initials, lettrine, linguistics, multicol, multilingual captions,
pdfpages, shapepar, tcolorbox, variable-width tables, varwidth, xcolor, acronym and
custom headers/footers). Click a module to add or remove it; names are stored in the
\ begin_modules block of the document header.

Branches, colors and bullets
Document Settings defines branch names and activation, custom bullet definitions,
document colors for text/notes/background/boxes, change tracking flags and index
settings. Branches are also selection-filtered when exporting.

Preferences and Reconfigure
Tools > Preferences has panels for Appearance (theme, zoom), Editing (toolbars, split
view), Converters (default TeX engine) and Spelling. Tools > Reconfigure refreshes
the TeX distribution's file database (mktexlsr/texhash) on the desktop.

Command Buffer
View > Command Buffer executes named editor commands such as buffer-write,
buffer-write-as, buffer-view, buffer-update, undo, redo, buffer-new, file-open,
layout Section/Itemize/Enumerate/Standard, dialog-show document, dialog-show character,
dialog-show graphics, dialog-show prefs and preferences. Unknown commands report an
error in the status line.

Toolbars
View > Toolbars toggles the extra toolbar, math toolbar, table toolbar, review toolbar
and version control toolbar. The Preferences dialog also toggles the extra/math rows
and split view.
"#;

const SHORTCUTS: &str = r#"LaTeXCraft Keyboard Shortcuts

File
Ctrl+N          New document
Ctrl+O          Open document
Ctrl+S          Save
Ctrl+Shift+S    Save As
Ctrl+R          View PDF (compile)
Ctrl+Shift+R    Update PDF (compile)
Ctrl+Q          Quit
F2              Save

Edit
Ctrl+Z          Undo
Ctrl+Y          Redo
Ctrl+F          Find & Replace
Ctrl+E          Emphasis
Ctrl+Alt+B      Bold
Ctrl+U          Underline
Ctrl+Shift+P    Typewriter
Ctrl+Shift+O    Strikeout
Alt+Up          Move paragraph up
Alt+Down        Move paragraph down
Alt+Shift+Right Increase list depth
Alt+Shift+Left  Decrease list depth

Insert
Ctrl+M          Math (inline)
Ctrl+Shift+M    Math (display)
Ctrl+L          TeX code
Ctrl+Return     Newline
Ctrl+Space      Protected space

View
Ctrl+Alt+O      Outline pane
Ctrl+Alt+P      Code preview pane
Ctrl+Alt+M      Messages pane
Ctrl++          Zoom in
Ctrl+-          Zoom out
Ctrl+0          Reset zoom
F11             Fullscreen
Escape          Close current dialog or find bar

The Command Buffer also accepts command names; see the Commands manual.
"#;

const COMMANDS: &str = r#"LaTeXCraft Command Reference

Command Buffer commands (View > Command Buffer)

buffer-write, save          Save the current document
buffer-write-as, save-as    Save As
buffer-view                 Compile and view PDF
buffer-update               Compile PDF without opening the viewer
buffer-new, new             New document
file-open, open             Open a document
undo, redo                  Undo / redo last edit
layout Standard             Set paragraph layout to Standard
layout Section              Set paragraph layout to Section
layout Itemize              Set paragraph layout to Itemize
layout Enumerate            Set paragraph layout to Enumerate
dialog-show document        Open Document Settings
dialog-show character       Open Text Properties
dialog-show graphics        Open the Graphics dialog
dialog-show prefs           Open Preferences
preferences                 Open Preferences

Other editor commands are available from menus and toolbars; they can be assigned
to the Command Buffer in future builds. Dialogs return to the document after OK.

TeX export
Documents export complete standalone LaTeX with \documentclass and \begin{document}.
Packages such as graphicx, amsmath, amssymb, hyperref, xcolor, listings, longtable,
tabularx, xltabular, booktabs, wrapfig, framebox/framed/fancybox, tipa, nomencl,
splitidx, setspace, microtype, fontspec, babel or polyglossia, natbib, biblatex and
bibtopic are included automatically when required by the document content.
"#;

const LATEX_CONFIG: &str = r#"LaTeXCraft LaTeX Configuration

TeX engine
Document Settings > LaTeX Preamble selects the default engine: Auto, pdfLaTeX,
XeLaTeX or LuaLaTeX. Auto chooses XeLaTeX when non-TeX fonts are enabled and
pdfLaTeX otherwise.

Required tools (desktop)
- A TeX distribution providing pdflatex/xelatex/lualatex and latex
- chktex for Check TeX (optional)
- aspell and a dictionary for spellchecking (optional)
- thesaurus or WordNet wn for thesaurus lookup (optional)
- Inkscape, LilyPond, dia, fig2dev, graphviz (dot) or ssconvert for external
  material converters (optional)

Packages loaded automatically
graphicx, pdfpages, xcolor, ulem, multirow, array, splitidx, nomencl, tipa, rotating,
booktabs, longtable, tabularx, xltabular, fancybox, wrapfig, framed, color, listings,
comment, prettyref, varioref, hyperref, babel or polyglossia, amsmath/amssymb and
selected math packages. The LaTeX export runs two passes automatically when
references, citations, table of contents or equations are present.

Web edition
The web build saves .lyx documents and exports LaTeX/.zip, plain text, HTML and
DocBook directly in the browser. System TeX compilation, TEX tools and external
converters are desktop-only features.
"#;
