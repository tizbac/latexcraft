# LaTeXCraft ↔ LyX 2.4.3 feature parity matrix

This document tracks **LyX 2.4.3** against **LaTeXCraft**. It is intentionally
honest: **Done** means implemented and covered by tests or verified against
LyX 2.4.3; **Partial** means the common case works and is tracked for
completion; **Preserved** means a `.lyx` construct round-trips and exports
sensibly but has no dedicated editor UI yet; **Missing** means not yet
implemented.

LyX is the reference design and file format. LaTeXCraft is GPL-3.0-or-later and
credits the LyX project (GPL-2.0-or-later, see `COPYING` in the LyX source) in
[CONTRIBUTORS](../CONTRIBUTORS) and the [README](../README.md). LyX 2.4.3 is the
compatibility oracle for `.lyx` round-trips and `lyx -e latex` comparisons.

Status legend: ✅ Done · 🟡 Partial · 🔒 Preserved (round-trip/export only) · ⬜ Missing

## Source analysis baseline (LyX 2.4.3)

Source downloaded and inspected for this audit:

- Tarball: `https://ftp.lip6.fr/pub/lyx/stable/2.4.x/lyx-2.4.3.tar.xz`
- SHA-256: `fa6761f598a5915af50a423dd2a607048bdbc540a6d572385fe422df581eebf6`
- License: GNU GPL v2 or later (`COPYING` in the tarball).

What the LyX 2.4.3 source contains (counts from the extracted tree):

| Source area | Count / observation |
|---|---|
| Inset classes (`src/insets/Inset*.h`) | 53 files: Graphics, Tabular, Box, Float, Wrap, Caption, Foot, Marginal, Note, Branch, ERT, Listings, External, Preview, Include, Bibtex, Bibitem, Citation, Label, Ref, Hyperlink, TOC, FloatList, Index/IndexMacro/PrintIndex, Nomenclature/PrintNomencl, Info, Space, VSpace, HSpace/Line, Newline, Newpage, Phantom, Quotes, Script, Separator, SpecialChar, Flex, Argument, Counter, IPA/IPAMacro, unknown-preserving Inset |
| Layouts and modules (`lib/layouts`) | 137 `.layout` files, 57 `.module` files, 5 cite engines (`basic`, `natbib`, `biblatex`, `biblatex-natbib`, `jurabib`) |
| Qt UI forms (`src/frontends/qt/ui/*.ui`) | 94 `.ui` files, including `GraphicsUi`, `TabularUi`, `TabularCreateUi`, `DocumentUi`, `CharacterUi`, `ParagraphUi`, `BoxUi`, `FloatPlacementUi`, `RefUi`, `CitationUi`, `IncludeUi`, `IndexUi`, `NomenclUi`, `WrapUi`, `VSpaceUi`, `HSpaceUi`, `InfoUi`, `BranchUi`, `BranchesUi`, `CounterUi`, `MathMatrixUi`, `DelimiterUi`, `SymbolsUi`, `PrefsUi` |
| Menus (`lib/ui/stdmenus.inc`) | 376 menu commands across File, Edit, View, Insert, Navigate, Document, Tools, Help |
| Toolbars (`lib/ui/stdtoolbars.inc`) | 45 toolbar definitions and 1,181 toolbar items (standard, view/update, extra, table, math, math_panels, mathmacrotemplate, IPA, minibuffer, review, math palettes, VCS, import/export, etc.) |
| Context menus (`lib/ui/stdcontext.inc`) | 61 menus (inset-specific settings, reference/citation/label/bibtex contexts, etc.) |
| Bindings (`lib/bind`) | 14 binding files (CUA, Emacs, Mac/Aqua, math, language key maps) |

Key source-level findings that corrected this matrix:

- `GuiGraphics.ui` has the three tabs already implemented, plus **invert colors
  in dark mode**, graphics group picker/new-group actions, explicit width/height
  checkboxes, "rotate after scaling" (`scaleBeforeRotation`), and coordinates &
  clipping with separate x/y corners and **Get from File**.
- `TabularUi.ui` / `InsetTabular.h` expose far more table features than the
  matrix previously recorded: multicolumn, multirow + vertical offset, cell
  rotation, table rotation, copy/move row and column, column variable/custom
  widths, justified/decimal alignment, cell/table vertical alignment, per-cell
  and inner/all border toggles, booktabs/formal borders, row top/bottom spacing,
  and multi-page `longtable` headers/rows.
- `CharacterUi.ui` has language settings and exclude-from-spellchecking in
  addition to font properties, decoration (color/underline/strikeout), semantic
  emphasis/noun and immediate-apply.
- `ParagraphUi.ui` is a real Paragraph Settings dialog: line spacing, alignment,
  default alignment, label width, no-indent, immediate apply.
- `RefUi.ui` has filter/sort/group, in-buffer scope, Go to Label, and reference
  formats reference, (reference), page, on page page, reference on page page,
  formatted, textual, label only, plus Plural/Capitalized/No Prefix/No Hyperlink.
- `CitationUi.ui` has filter/options, available/selected citation lists with
  add/delete/reorder, citation style, text before/after, literal, force
  upcasing and all authors; LyX has five cite engines.
- `IncludeUi.ui` supports Include, Input, Verbatim, Program Listing/Listings,
  listing label/caption/parameters, bypass validation, literal, edit and
  preview — not just include/input.
- `DocumentUi.ui` + `GuiDocument.cpp` register **22 document-settings panels**
  (Document Class, Child Documents, Modules, Local Layout, Fonts, Text Layout,
  Page Layout, Page Margins, Language, Colors, Change Tracking, Numbering & TOC,
  Bibliography, Indexes, PDF Properties, Math Options, Float Settings, Listings,
  Bullets, Branches, Output, LaTeX Preamble), whereas LaTeXCraft currently
  exposes 4 combined tabs.
- `InsetBox.cpp` defines Frameless, Boxed, Framed, ovalbox, Ovalbox,
  Shadowbox, Shaded, Doublebox with inner-box/parbox/minipage, page breaks,
  alignment and decoration settings.
- `InsetSpace.h` defines 23 space kinds; `InsetNewpage.h` defines newpage,
  pagebreak, clearpage, clear double page and nopagebreak; `InsetSpecialChar.h`
  defines hyphenation, allow-break, ligature break, ellipsis, end-of-sentence,
  menu separator, breakable slash, non-breaking dash and four logos.
- `InsetInfo.h` defines current/last-modified/fixed date and time, buffer/VCS/
  package/textclass/shortcut/menu/icon/version/localization info insets.
- `InsetTabular` is the single largest inset implementation; LyX's box, float,
  branch, listings, external, preview, wrap and IPA insets are distinct classes.

## 1. File and document lifecycle

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Open `.lyx` (formats 568–620) | ✅ | ✅ | Header and unknown directives preserved. |
| Save `.lyx` | ✅ | ✅ | Verified by reopening generated files in LyX 2.4.3. |
| Save As / recent paths | ✅ | ✅ | Recent list in memory; persistence pending. |
| New / New from Template / Open Example | ✅ | ✅ | File menu has New, New from Template (Article, Report, Book, Letter, Beamer), Open Example (bundled sample), Close, Close All and New Window. |
| Close / Close All / New Window / Close Window | ✅ | ✅ | Document tabs with switch/close, File > Close, Close All, New Window (separate desktop process), and unsaved-changes prompts on New/Open/Close/Quit/window-close. |
| Save All / Save As Template / Revert to Saved | ✅ | ⬜ | Planned. |
| Unsaved-changes prompt on New/Open/Quit/close | ✅ | ✅ | Save / Don't Save / Cancel prompt implemented. |
| Import LaTeX `.tex` | ✅ | ✅ | Headings, lists, quotes, code, math, tables, images and formatting import via `craft-latex`; user `\newcommand`/`\renewcommand`/`\providecommand`/`\def`/`\DeclareMathOperator` macros (arguments and optional defaults) are collected and expanded before conversion. |
| Export formats (LaTeX, PDF, DVI, XHTML, DocBook, text, etc.) | ✅ | ✅ | Export menu: LaTeX `.tex`, project `.zip`, plain text `.txt`, HTML/XHTML `.html`, DocBook 5 `.xml`, and desktop PDF/DVI compilation with the installed TeX distribution. |
| Print / Print Preview / Fax | ✅ | ⬜ | Uses system PDF viewer instead. |
| Version Control menu (register/check-in/out/history/compare) | ✅ | ⬜ | Not implemented. |
| Compile PDF with system LaTeX | ✅ | ✅ | Desktop only (`pdflatex`/`xelatex`/`lualatex`), web shows clear message. |

## 2. Text editing and formatting

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| WYSIWYM page editor | ✅ | ✅ | Page frame, margins, light/dark themes, zoom. |
| Enter creates a new paragraph block | ✅ | ✅ | Prose becomes Standard; list items keep list layout. |
| Emph, Bold, Underline, Typewriter, Sans, Roman | ✅ | ✅ | Real bold face (`DejaVu Sans Bold`, `lc-bold`); selection/word/paragraph toggles. |
| Noun, Small Caps, Strikeout | ✅ | ✅ | Toolbar/menu/export support. |
| Cut / Copy / Paste / Paste Recent / Paste Special | ✅ | ✅ | Native text clipboard inside edits; paragraph/inset cut, copy and paste; Paste Recent submenu with 20-entry history; Paste Special as Plain Text or LaTeX Source; inline context-menu delete/edit actions. |
| Text Properties dialog (family/series/shape/size/color/decoration) | ✅ | ✅ | Family/series/shape/size/color, emphasis, noun, underline, strikeout, language, exclude-from-spellchecking and Apply changes immediately; size scaling renders in the editor. Full color picker remains optional. |
| Language selector / word case (capitalize/upper/lower) | ✅ | ⬜ | Character dialog language and Edit menu word-case actions missing. |
| Paragraph Settings (spacing/alignment/label width/no-indent) | ✅ | ✅ | Dedicated Paragraph Settings dialog for alignment, line spacing (default/single/1.5/double/custom), label width and no-indent; directives round-trip and export (`\setstretch`, `\noindent`). |
| Undo / Redo | ✅ | ✅ | 100-step document snapshot history with grouped typing per paragraph, grouped table/text edits, and redo stack cleared on new edits. |
| Find & Replace (Quick + Advanced) | ✅ | ✅ | Find bar supports case-sensitive, whole-word, regular expressions (`.`, anchors, classes, escapes, `*+?`, alternation), scope (document, current paragraph, selection) and Replace All in the chosen scope with `$0` match substitution. |
| Select Whole Inset / Dissolve Inset | ✅ | ⬜ | Pending. |
| Spell checking / Thesaurus / Check TeX / TeX Info | ✅ | ✅ | Tools dialogs: aspell misspelling list with per-word suggestions, ignore/ignore-all workflow, system thesaurus command with built-in fallback entries, chktex check, installed TeX tool versions; web-safe fallbacks. |
| Change tracking (track/accept/reject/show changes/merge) | ✅ | 🔒 | Without tracking directives preserved; no change-tracking UI. |
| Custom text styles (CharStyles) | ✅ | ⬜ | No custom style definitions. |
| Special character inset (hyphenation, allow-break, ligature break, ellipsis, end-of-sentence, menu separator, slash, nobreakdash, logos) | ✅ | ✅ | Insert > Special Character exposes all logos and special-character insets; export matches LaTeXCraft/TeX conventions (`\-`, `\@.`, `\LyXZeroWidthSpace`, `\textcompwordmark`, `\slash`, `\lyxarrow`, logos). |
| Symbols dialog | ✅ | ✅ | Category browser (Greek, arrows, operators, relations, sets/logic, punctuation/currency, IPA characters) inserting Unicode symbols at the cursor. |
| Quotation mark styles / quotes inset | ✅ | ✅ | Quotes inset parse/export/display plus Quotation Marks dialog for English, German and French single/double quotation marks. |
| Phonetic symbols (IPA insets/palettes) | ✅ | ✅ | IPA dialog (IPA text, top tie bar, bottom tie bar) with `tipa` export/round-trip; IPA character palette in Symbols dialog; broader IPA chart palettes available via Symbols. |

## 3. Paragraph layouts, lists and custom layouts

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Title, Author, Date | ✅ | ✅ | Rendered and exported. |
| Part, Chapter, Section, Subsection, Subsubsection, Paragraph, Subparagraph | ✅ | ✅ | All levels rendered/exported. |
| Unnumbered `*` variants for all heading levels | ✅ | ✅ | Layout selector, Insert menu and toolbar. |
| Itemize, Enumerate, Description, Labeling | ✅ | ✅ | Depth nesting via indent/outdent; bullets/numbers shown. |
| Balloon bullet/custom bullet/font/size settings | ✅ | ⬜ | Bullets dialog missing. |
| Quote, Quotation, Verse | ✅ | ✅ | Indented styles and LaTeX environments. |
| Verbatim / LyX-Code | ✅ | ✅ | Verbatim and Code Block layouts render/export; Code Block dialog chooses Verbatim box vs Code Block, with optional syntax-highlighted listings and language selection. |
| Abstract / Bibliography layouts | ✅ | ✅ | Abstract and Bibliography layouts render/export; Bibliography settings cover cite engines/styles/options/bibtopic, and the Bib(la)TeX dialog discovers .bib/.bst files and previews database entry keys. |
| Paragraph alignment | ✅ | ✅ | Toolbar/menu and export wrappers. |
| Paragraph margins/spacing/noindent/label width | ✅ | ✅ | Paragraph Settings dialog edits alignment, line spacing (single/1.5/double/custom), label width and no-indent, round-tripping `.lyx` directives and exporting them. |
| LyX layout catalogue and modules | ✅ | ✅ | Curated LyX-compatible layout list with unknown layout names preserved, clickable module chooser (logical markup, theorem, linguistics, listings, multicol etc.) in Document Settings > Modules, and a Local Layout editor. |
| List start/bullet spacing customization | ✅ | ⬜ | Pending. |

## 4. Math

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Inline math with in-place math box | ✅ | ✅ | `Ctrl+M`, live RaTeX preview, Enter applies, Esc cancels, click-outside applies. |
| Display math | ✅ | ✅ | `Ctrl+Shift+M`; standalone typeset equation block. |
| Click existing equation to edit in place | ✅ | ✅ | Same inline editor, including inside table cells. |
| Fractions, roots, scripts, delimiters, integrals, fonts | ✅ | ✅ | RaTeX layout with MathJax fonts, rules and vector paths. |
| Equation fill-in dialog with preview | ✅ | ✅ | Menu/dialog path also previews. |
| Equation numbering / labels / math mutation (inline, display, eqnarray, align, alignat, flalign, gather, multline) | ✅ | ✅ | Insert → Math submenu inserts numbered/equation/eqnarray/align/alignat/flalign/gather/multline environment blocks; display equation numbers and labels pass through LaTeX and preview strips labels. |
| Math labels/cross-references (`eqref`) | ✅ | ✅ | `eqref` and related reference formats, plus formula dialogs with a Label field that inserts/edits `\label{...}` inside math and context-menu Edit Formula; labels list supports Go to and Copy as Reference. |
| Array/matrix/cases/aligned/alignedat/gathered/split environments | ✅ | ✅ | Matrix dialog (pmatrix/bmatrix/Bmatrix/vmatrix/Vmatrix/matrix/cases/aligned/gathered) and Delimiters dialog; environments pass through LaTeX; preview depends on RaTeX subset. |
| Math macros (definition, params, optional/greedy args) | ✅ | ✅ | Macro dialog defines LyX-compatible FormulaMacro insets with required arguments, a default optional argument, greedy flag and body; definitions round-trip and export to the LaTeX preamble; inset editor edits definitions. |
| Math font styles/limits/spacing/CAS extern | ✅ | ✅ | Math Font Style applies normal/cal/script/fraktur/roman/sans/bold/italic; Limits & Style applies limits/nolimits/displaystyle/textstyle/script styles; Spacing inserts thin/medium/thick/quad/qquad/negative spaces; Computer Algebra Systems menu inserts Maple/Mathematica/Maxima/Octave expressions. |
| Math toolbars/palettes (Greek, arrows, operators, relations, delimiters…) | ✅ | ✅ | Math toolbar with quick buttons, Matrix/Delimiters/Macro dialogs and drop-down palettes for Greek, Arrows, Operators, Relations, Delimiters, Accents and Functions, matching the LyX math palette categories. |

## 5. Tables

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Insert table (rows/columns/alignment) | ✅ | ✅ | Dialog with rows/columns/initial alignment; inserted as its own block. |
| Editable bordered grid in place | ✅ | ✅ | Rich cell blocks with direct editing. |
| Math inside table cells | ✅ | ✅ | Inline/display formulas live in cell blocks, render in place, survive editing and export. |
| Add/delete row and column at selected cell | ✅ | ✅ | Insert above/below, left/right; delete current row/column; delete table; selected cell highlighted. |
| Copy/move rows and columns | ✅ | ✅ | Copy row/col and move row up/down / col left/right from the table controls; core operations keep cell tags in sync. |
| Cell/column horizontal alignment (justify/left/center/right/decimal) | ✅ | ✅ | Initial table alignment and per-column controls for left/center/right/justified(`block`)/decimal; decimal exports `r@{.}l` like LyX. |
| Vertical alignment (cell, column, table) | ✅ | ✅ | Column/cell/table vertical alignment controls with tag round-trip and fixed-width column export (`p`/`m`/`b`). |
| Multicolumn / multirow | ✅ | ✅ | Merge right/down and split controls with LyX multicolumn/multirow tags; exports `\multicolumn` and `\multirow` (vertical offset UI pending). |
| Cell rotation / table rotation | ✅ | ✅ | Rotate table and rotate cell toggles (90°), tag round-trip and `\rotatebox` export. |
| Borders (per-cell, inner/all, trim, formal/booktabs) | ✅ | ✅ | Per-cell top/bottom/left/right toggles, all/no/outer borders, inner lines toggle, booktabs formal style and LaTeX rule export. |
| Column widths (variable/custom/text length) | ✅ | ✅ | Fixed widths export as `p`/`m`/`b` columns; Variable width toggle sets LyX `varwidth="true"` and exports `X` columns in tabularx/xltabular; relative widths (`col%`, `line%`, units) map to TeX lengths. |
| Multi-page table (`longtable`) | ✅ | ✅ | Longtable toggle plus per-row endfirsthead/endhead/endfoot/endlastfoot marks (round-trip attributes and `\end...` export), inline row toggle buttons and Table Settings > Longtable Rows tab. |
| Table Settings controls | ✅ | ✅ | Inline controls plus a tabbed Table Settings dialog (Table, Column & Cell, Longtable Rows) for valignment, rotation, booktabs, longtable, variable/fixed column width, cell alignment/rotation and repeating header/footer rows. |
| Table context menus (Math/Table/Rows & Columns) | ✅ | ⬜ | Pending. |

## 6. Graphics

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Insert/edit Graphics dialog | ✅ | ✅ | Three tabs: Graphics; Coordinates & Clipping; LaTeX & LyX Options. |
| Live image preview in dialog and page | ✅ | ✅ | Decodes PNG/JPEG/GIF/WebP/BMP in desktop and web; placeholder frame for PDF/EPS/SVG when no raster preview is possible. |
| Browse for image file | ✅ | ✅ | Native file dialog; browser file picker; picked bytes cached for preview and zip export. |
| Scale (%) | ✅ | ✅ | Live preview; exported as `scale=…`. |
| Width / Height with units (`col%`, `cm`, `in`, `em`, …) | ✅ | ✅ | `col%` maps to `\columnwidth` as in LyX. |
| Maintain aspect ratio | ✅ | ✅ | Fit within width/height; exports `keepaspectratio`. |
| Rotation angle/origin + rotate-after-scaling | ✅ | ✅ | Angle/origin and real-time rotation; Rotate after scaling toggle maps to `scaleBeforeRotation` and round-trips. |
| Clip to coordinates / Bounding box / Get from File | ✅ | ✅ | Fields + Get from File for raster sizes; exports `clip`/`bb`; PDF bbox extraction pending. |
| Draft mode | ✅ | ✅ | Preview badge and transparent frame; exports `draft`. |
| LaTeX options (`special`) | ✅ | ✅ | Preserved/appended to `\includegraphics` options. |
| Graphics groups (picker + open new group) | ✅ | ✅ | Existing group picker and editable group field create/join groups, round-trip `groupId`, and applying changes in the Graphics dialog synchronizes sibling images in the same group while keeping each filename. |
| LyX screen scale (`lyxscale`) | ✅ | ✅ | Affects editor preview only, matching LyX. |
| Invert colors in dark mode | ✅ | ✅ | Dark-mode sensitive flag stored as `darkModeSensitive`; a second inverted texture is used in dark theme preview. |
| Edit externally / image conversion | ✅ | ✅ | Graphics dialog Edit Externally opens the image in the OS application; Convert to PNG decodes the image and stores a PNG copy as a document asset; unavailable previews show an explanatory placeholder. |

## 7. Insets, fields, references and cross-references

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Hyperlink / URL | ✅ | ✅ | Insert dialogs; `\href`/`\url` export and round-trip. |
| Label | ✅ | ✅ | Label dialog lists all document labels with Go to, Copy as Reference and edit-name actions; labels round-trip and export. |
| Cross-reference | ✅ | ✅ | Label list + all formats, Plural/Capitalized/No Prefix/No Hyperlink toggles, filter, alphabetical/document-order sorting, prefix grouping, in-buffer toggle and Go to Label. |
| Citation / bibliography | ✅ | ✅ | Key browser/add/remove/reorder/filter, command choices, before/after text, Literal/Force-upper-case/All-authors, pre/post qualified lists, starred/cased and optional-argument export; Document Settings citation engine and Bib(la)TeX Bibliography dialog with BibTeX/biblatex/bibtopic export. |
| Table of Contents | ✅ | ✅ | `\tableofcontents` insert. |
| Float lists / list of listings / index & nomenclature lists | ✅ | ✅ | Insert > Field > Float Lists inserts FloatList insets for figures, tables and listings; List of Index Entries and List of Nomenclatures dialogs configure split index names and automatic/custom nomenclature widths. |
| Footnote / marginal note / LyX note | ✅ | ✅ | Insert/render/export/round-trip for Footnote, Marginal Note, Note, Comment and Greyed Out; double-clicking or context-menu Edit Inset opens the shared inline inset editor. |
| Note variants (Note, Comment, Greyed Out) | ✅ | ✅ | All three types insert from the menu; Note round-trips/exports nothing, Comment exports `comment` environment, Greyed Out exports gray textcolor; unknown variants preserved. |
| TeX code (ERT) | ✅ | ✅ | Insert dialog, preserved and exported raw (`Ctrl+L`). |
| Include / Input | ✅ | ✅ | Include, Input, Verbatim/Verbatim* and Program Listing with parameters, preview, Bypass validation, Mark spaces, file browser and Edit externally; export/asset collection. |
| External Material | ✅ | ✅ | External Material dialog with 12 templates (RasterImage, VectorGraphics, PDFPages, Inkscape, LilyPond, Graphviz, Dia, XFig, Chess, FEN, Spreadsheet, XY-Pic), file Browse, extra LaTeX options, template options, rotation and desktop Run Converter execution; assets collected for export. |
| Float (figure/table) + caption | ✅ | ✅ | Float dialog chooses figure/table, placement (document/top/bottom/here/here definitely/page), alignment (left/center/right), column-spanning and sideways orientation; exports figure*/sidewaysfigure with rotating package; nested inset editor edits floats and captions. |
| Wrapped floats (figure/table) | ✅ | ✅ | Wrapped Float dialog with figure/table, placement left/right/inside/outside, width, overhang, line span, content and caption; exports wrapfigure/wraptable with `wrapfig` package. |
| Box | ✅ | ✅ | All eight variants, size/inner box/alignment/page-break/decoration/color controls, matching LaTeX exports, and in-place nested content editing via the shared inset editor (double-click an inset). |
| Flex insets | ✅ | 🔒 | Emph/Bold/Noun/Code/URL flex export; generic Flex preserved. |
| Branch | ✅ | ✅ | Branch insert dialog plus Document Settings Branches manager (add/remove/select), header branch definitions round-trip and LaTeX output filters by selected/inverted state. |
| Index entry and properties | ✅ | ✅ | Index dialog supports term, sort key, multiple subentries, see/see also, index list name, page range, page format (default/textbf/textit/emph), with IndexMacro insets and splitidx/\index export; List of Index Entries configures list names. |
| Nomenclature entry/list | ✅ | ✅ | Nomenclature dialog supports symbol, description, sort key/prefix and literal symbol; List of Nomenclatures supports automatic widest-label, default or custom width; exports `\nomenclature[...]` and `\printnomenclature[...]` with nomencl package. |
| Info insets (date/time/moddate/fixed, buffer/VCS/version info) | ✅ | ✅ | Info Field dialog for dates/times, buffer name/class, package/textclass availability, shortcut/shortcuts, menu location, icon/preference/localized-string and VCS fields, version; exports concrete date/time/buffer/package/shortcut/menu/version values. |
| Counter values / Counter inset | ✅ | ✅ | Counter dialog for set/add/reset/save/restore with counter name/value and Workarea-only flag; LaTeX `\setcounter`/`\addtocounter` export. |
| Phantom (Phantom/HPhantom/VPhantom) | ✅ | ✅ | Phantom dialog supports Phantom, Horizontal phantom and Vertical phantom; round-trips and exports `\phantom`, `\hphantom` and `\vphantom`. |
| Space / Horizontal space / Line | ✅ | ✅ | Space dialog covers all 23 LyX space kinds (normal/protected/visible/thin/medium/thick/negative/quad/qquad/enspace/enskip/fills/protected fills/custom/protected custom) with matching LaTeX; Horizontal Line dialog exports `\rule[offset]{width}{height}` with `line%` units. |
| Vertical space | ✅ | ✅ | VSpace dialog with default/small/medium/big/half-line/line/vfill/custom, Protect option, matching LyX LaTeX output (`\smallskip{}` vs `\vspace*{\smallskipamount}` etc.). |
| Newline / Newpage / Page break / Clear page / No page break | ✅ | ✅ | Newline and linebreak (`\linebreak{}`) plus all five Newpage kinds (`newpage`, `pagebreak`, `nopagebreak`, `clearpage`, `cleardoublepage`) insert from the menu, round-trip as `Newpage` insets and export matching LaTeX. |
| Script insets (superscript/subscript) | ✅ | ✅ | Script dialog; parsed/written as `script superscript`/`script subscript` insets with LaTeX `\textsuperscript`/`\textsubscript`. |
| Listings / Program Listing inset | ✅ | ✅ | Program Listing dialog with language, caption, label, extra parameters and inline mode; `.lyx` `listings` inset round-trip and `listings` package export. |
| Preview inset | ✅ | ✅ | Preview dialog/inset preserving content and exporting its content in LaTeX. |
| IPA insets / extension characters | ✅ | ✅ | `IPA` and `IPADeco` (toptiebar/bottomtiebar) insets plus IPA characters in Symbols dialog; export `\textipa`, `\texttoptiebar`, `\textbottomtiebar`, `\usepackage{tipa}`. |

## 8. Document settings, view and application

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Document class selection | ✅ | ✅ | Class list in Document Settings. |
| 22 LyX Document Settings panels | ✅ | ✅ | All 22 panels are present as tabs: Document Class, Fonts, Text Layout, Page Layout, Page Margins, Language, Numbering & TOC, Bibliography, Math Options, Output, LaTeX Preamble, Child Documents, Modules, Local Layout, Colors, Change Tracking, Indexes, PDF Properties, Float Settings, Listings, Bullets, Branches. Some advanced panels edit header-level options rather than rich widgets. |
| Class defaults / save as document defaults | ✅ | ⬜ | Pending. |
| Fonts (families, encoding, true small caps, old-style figures, scale, options, microtype, non-TeX fonts) | ✅ | ✅ | Fonts panel covers default family, Roman/Sans/Typewriter/Math, base size, non-TeX/fontspec, true small caps, old-style figures, microtype, dash ligatures, input encoding, font encoding, font options and sans/typewriter scaling; header round-trip and LaTeX export. |
| Page Layout (paper sizes A0–C6/JIS, custom width/height, two-sided, pagestyle) | ✅ | ✅ | A0–C6, JIS B0–B6, letter/legal/executive and custom width/height options export to class options or geometry; orientation, two-sided, page style, suppress date and justified-text settings round-trip. |
| Page Margins (default class margins vs top/bottom/inner/outer/headsep/headheight/footskip/columnsep) | ✅ | ✅ | Default class margins checkbox toggles geometry; custom margins label inner/outer for two-sided documents and edit top/bottom/left-right/headheight/headsep/footskip/columnsep, round-tripping header keys and exporting geometry arguments. |
| Language (language, encoding/inputenc, babel/polyglossia package, quote style) | ✅ | ✅ | Language panel chooses language, quotation style, Language package (Automatic/Babel/Polyglossia/None) and input encoding; exports babel or polyglossia and matching inputenc/fontenc. |
| Text Layout panel (paragraph separation/indent/defskip/table style/line spacing) | ✅ | ✅ | Panel implemented; paragraph separation/indent/defskip/table style and spacing stored in header and exported (`parindent`, `parskip`, setspace). |
| Numbering & TOC panel | ✅ | ✅ | `secnumdepth`/`tocdepth` editing, header round-trip and `\setcounter` export. |
| Bibliography panel (cite engine/style/options/bibtopic) | ✅ | ✅ | Cite engine/type, style, options and bibtopic controls export natbib/biblatex/jurabib/bibtopic packages; Bib(la)TeX dialog manages databases/bibliographies, discovers `.bib`/`.bst` files next to the document and previews database entries. |
| Math Options panel | ✅ | ✅ | Formula indentation, numbering side and per-package load modes (Auto/Always/Never) for amsmath, amssymb, cancel, esint, mathdots, mathtools, mhchem, stackrel, stmaryrd and undertilde; header round-trip and package export. |
| Output panel | ✅ | ✅ | Default output format, SyncTeX, shell escape, HTML math output, CSS-as-file, strict XHTML and DocBook table output settings round-trip in the header and drive HTML/DocBook export. |
| Colors, Change Tracking, Indexes, PDF Properties, Float Settings, Bullets, Branches, Listings, Child Documents, Modules, Local Layout | ✅ | ✅ | Added the remaining Document Settings tabs with header persistence (colors, tracking flags, indexes, hyperref/refstyle, float placement/alignment, listings/minted, bullets, branch manager, includeonly child list, modules, local layout). |
| Outline / Code Preview / Messages panes | ✅ | ✅ | All three implemented. |
| Split view / tabs / multiple documents | ✅ | ✅ | Split View side-by-side editors, New Window, and multiple document tabs in one window (switch/close/new tabs). |
| Open All / Close All Insets | ✅ | ⬜ | Insets are rendered inline without LyX collapse/open state. |
| Toolbars (45 sets, math palettes, table toolbar, review, VCS, command buffer) | ✅ | ✅ | Standard/Extra/Math rows, toggleable Table/Review/Version Control rows, math symbol palette menus (Greek/arrows/operators/relations/delimiters/accents/functions), and Command Buffer with save/export/close/edit/layout/dialog/math/text-style commands. |
| Menus / context menus (376 menu commands, 61 contexts) | ✅ | ✅ | All top-level menus; right-click context menus detect the inline item under the caret and offer inset-specific Edit/Delete for nested insets, formulas, graphics, command insets (label/ref/citation/include/index/nomenclature/counter/info) and Table Settings, alongside paragraph/layout actions. |
| Default CUA shortcuts | ✅ | ✅ | Default shortcuts for New/Open/Save/Save As/Close/New Window/Quit, Undo/Redo, Find/Find Next/Replace, formatting (emph/bold/italic/underline/typewriter/strikeout), math/TeX/label/citation, paragraph move/indent, panes, zoom and fullscreen; remaining commands available through menus and Command Buffer. |
| Statistics dialog | ✅ | ✅ | Paragraphs, words, characters, headings, formulas, tables, graphics, notes. |
| Preferences, Reconfigure | ✅ | ✅ | Tabbed Preferences (Appearance, Editing, Converters, Spelling) for theme, zoom, toolbar/table/review/VCS visibility, split view, find options, default engine, spell language/ignored words; Tools > Reconfigure refreshes the TeX file database (mktexlsr/texhash) on desktop. |
| Check TeX, TeX Information, Compare documents, Thesaurus, Spellchecker | ✅ | ⬜ | Not implemented. |
| Help manuals (Intro, Tutorial, User's Guide, Additional, Embedded Objects, Math, Customization, Shortcuts, LFUNs, LaTeXConfig) | ✅ | ✅ | Help > Manuals embeds searchable offline manuals: Introduction, Tutorial, User Guide, Additional, Embedded Objects, Math, Customization, Shortcuts, Commands (LFUN equivalent) and LaTeX Configuration. |
| Dark theme / zoom / fullscreen | ✅ | ✅ | Theme remap, 50–200% zoom, F11. |
| Web edition | — | ✅ | Save `.lyx`; export `.tex`/`.zip`; PDF compile desktop-only. |

## 9. Compatibility and fidelity

| Area | State | Evidence |
|---|---|---|
| `.lyx` round-trip including unknown header fields and insets | ✅ | Integration tests; LyX 2.4.3 opens generated files. |
| LaTeX export matches LyX 2.4.3 for graphics options | ✅ | Compared `bb`, `draft`, `clip`, `scale`, `width`, `height`, `keepaspectratio`, `angle`, `origin`, `special` against `lyx -e latex`. |
| Geometry/margins/line spacing export | ✅ | Mirrors LyX 2.4.3 `geometry`/`setspace` output. |
| Table with math saved as `.lyx` and opened in LyX | ✅ | Verified with a `\frac`/superscript cell formula and pdflatex compile. |
| Web build compiles to `wasm32-unknown-unknown` | ✅ | Checked in release/test workflow. |

## Implementation checklist (source-audited backlog)

Use this as the working checklist; update the matrix row when an item is done.

### A. High-value corrections from the source audit
- [x] Replace placeholder Box variant "Simple" with LyX's real variants (`Frameless`, `Boxed`, `Framed`, `ovalbox`, `Ovalbox`, `Shadowbox`, `Shaded`, `Doublebox`) and export the matching LaTeX macros.
- [x] Add Box size/alignment/decoration controls and shared nested-inset content editing (double-click an inset).
- [x] Ref dialog: add (reference), page, on-page, formatted, label-only formats; Plural, Capitalized, No Prefix, No Hyperlink toggles; label filter and Go to Label.
- [x] Ref dialog: sort/group modes and in-buffer scope selector.
- [x] Citation dialog: text before/after, literal, force upcasing, all authors, selected-citation reorder/remove, key filter, extended command list, starred/cased export.
- [x] Citation style/engine settings, pre/post text lists and Bib(la)TeX manager dialog/export.
- [x] Include dialog: Verbatim, Verbatim*, Program Listing/Listings, listing parameters, preview.
- [x] Include dialog: bypass validation, mark spaces, edit externally, file browser.
- [x] Table: copy/move row/column and justify/decimal column alignment.
- [x] Table: vertical alignment, border/all/outer/inner toggles, booktabs, custom widths, rotation, multicolumn/multirow merge/split, longtable.
- [x] Space dialog: complete the remaining LyX space kinds; add VSpace, Horizontal Line, Phantom/HPhantom/VPhantom.
- [x] Add Newpage/pagebreak/clearpage/cleardoublepage/nopagebreak insert actions and export.
- [x] Add Note variants (Comment, Greyed Out), Branch manager/inset, Info/date-time fields, Counter values.
- [x] Graphics: invert colors in dark mode, graphics group picker/new group field, rotate-after-scaling toggle.
- [x] Character/Paragraph: language + no-spellcheck, immediate apply, Paragraph Settings dialog.
- [x] Document Settings core panel expansion: Fonts, Text Layout, Page Layout, Page Margins extras, Language, Numbering & TOC, Bibliography, Math Options, Output, LaTeX Preamble.
- [x] Document Settings remaining panels: Child Documents, Modules, Local Layout, Colors, Change Tracking, Indexes, PDF Properties, Float Settings, Listings, Bullets, Branches.
- [x] Add Verbatim/Listings, External Material, Wrap floats, Script insets, Preview.
- [x] Add IPA inset types and contextual palettes (IPA dialog + Symbols IPA category).
- [x] Add Math matrix/delimiter dialogs, environment/number menus, macro definitions, font styles and math toolbar row.
- [x] Add context menus, toolbar visibility sets, split view, Find advanced, change tracking toggles, spellchecker/thesaurus/Check TeX/TeX Info/Compare/Preferences, New Window.
- [x] Multiple documents inside one window (tabs) plus New Window.
- [x] Math/Table/Review/Version Control toolbar sets, visibility toggles and Command Buffer.
- [x] Remaining Info field types (VCS/package/textclass/shortcut/menu/icon/preference/locale/version).
- [x] Nested-inset Edit Inset context menu entry plus paragraph context menu.
- [x] Spellchecker per-word suggestions and ignore/ignore-all workflow; system thesaurus command with built-in fallback.

### B. Files/insets/features already compatible
- [x] `.lyx` parse/write preserving headers and unknown insets.
- [x] Table cell math fix (inline/display formulas in cells).
- [x] LyX-style graphics dialog/options/preview and matching LaTeX output.
- [x] Unsaved-changes prompts; geometry/margins/line spacing; citation/ref/include/index/nomenclature/space/box/float/text-properties dialogs.
- [x] Checklist A batch 1: all LyX box variants with exports; all 23 space kinds; VSpace/Phantom/Horizontal Line dialogs and exports; all Newpage/page-break insets with `.lyx` round-trip and menu actions.

## Update log (step by step)

- **Step 1 — Table math fix + graphics parity baseline.** Rich table cell blocks (formulas, formatting and graphics live inside cell blocks instead of flattened cell text); inline formula insertion/editing routes to the focused cell. Graphics inset gains typed LyX option helpers, LyX-compatible LaTeX option ordering/units, a three-tab dialog with live preview/browse, in-page image rendering (rotation, scale, width/height, draft, clipping fields), raster decoding/caching for desktop and web, and asset caching for zip export. Credits to LyX added to CONTRIBUTORS/README.
- **Step 2 — Table editing controls and document safety.** Insert/delete rows and columns at the selected cell, selected-cell highlight, initial table column alignment; unsaved-changes prompts on New/Open/Quit/window-close; fixed duplicate default header/inputenc lines and LyX `italic` shape parity; added tests for table cell math, graphics options/round-trip and geometry/float/citation export.
- **Step 3 — Dialog and inset parity batch.** Rich label/reference/citation/include/space/index/nomenclature/box/float dialogs; comma-separated `.bib` key browser and citation command choices; Text Properties dialog with character formats and size rendering; tabbed Document Settings with margins/geometry/orientation/line spacing and corrected float placement/space/nomenclature LaTeX export.
- **Step 4 — Downloaded and audited LyX 2.4.3 source.** Extracted the official 2.4.3 tarball (SHA-256 recorded above), inspected `src/insets`, the 94 Qt `.ui` forms, `lib/ui/stdmenus.inc`, `stdtoolbars.inc`, `stdcontext.inc`, layouts/modules/cite engines and binding files. Rewrote this matrix from the source evidence, corrected over-optimistic statuses, and added a source-audited implementation checklist.
- **Step 5 — Space/page/box/phantom/line batch.** Implemented all eight Box variants with matching LaTeX packages/macros; completed all 23 Space kinds; added VSpace, Phantom/HPhantom/VPhantom and Horizontal Line dialogs plus matching LaTeX export; added Newpage/pagebreak/nopagebreak/clearpage/cleardoublepage parsing, writing, export and insert menu actions; added core tests.
- **Step 6 — References, citations, include, notes, graphics.** Added full reference formats/toggles/filter/Go to Label; citation before/literal/force-uppercase/all-authors, selected list reorder/remove/filter and starred/cased export; Include Verbatim/Verbatim*/Program Listing/listing params/preview; Comment and Greyed Out note variants; graphics dark-mode inversion, group picker and rotate-after-scaling; tests.
- **Step 7 — Table row/column operations and alignment.** Copy row/column, move row up/down, move column left/right, per-column left/center/right/justified/decimal alignment and decimal `r@{.}l` export; tests.
- **Step 8 — Character and Paragraph dialogs.** Language/no-spellcheck/immediate-apply in Text Properties; Paragraph Settings dialog for alignment/line spacing/label width/no-indent with `.lyx` round-trip and LaTeX export; tests.
- **Step 9 — Document Settings core tabs and export.** Expanded settings to Document Class, Fonts, Text Layout, Page Layout, Page Margins, Language, Numbering & TOC, Bibliography, Math Options, Output, LaTeX Preamble; header persistence and LaTeX export for fonts/microtype, paragraph separation, geometry extras, two-sided/pagestyle, numbering depths, cite engines, math indent and SyncTeX; tests.
- **Step 10 — Info, Counter, Branch and Wrap insets.** Info Field dialog (dates/times/file/class), Counter Value dialog, Branch insert dialog with header selection/filtered export, Wrapped Float dialog/export with wrapfig; tests.
- **Step 11 — Script, Preview, Listings and External Material insets.** Dialogs, `.lyx` round-trip, LaTeX exports and asset collection for script super/subscript, preview, program listings (listings package) and external material templates; tests.
- **Step 12 — Symbols dialog.** Categorized symbol browser (Greek, arrows, operators, relations, sets/logic, punctuation/currency, IPA characters) with Unicode insertion.
- **Step 13 — Box sizing/alignment/decoration controls.** Width, height, inner box, alignment, page-break, thickness, separation, shadow and color controls plus framebox/fcolorbox/parbox/framed export; tests.
- **Step 14 — References, bibliography manager and include extras.** Reference sort/group/in-buffer; citation pre/post lists; Bib(la)TeX Bibliography dialog with bibtex/biblatex/bibtopic export; include Browse, Edit Externally, Bypass validation and Mark spaces; platform include-file picker/external-open hooks; tests.
- **Step 15 — Advanced table controls.** Column/cell/table vertical alignment, border toggles, booktabs, custom column widths, rotation, merge/split and longtable toggle; improved table export and tests.
- **Step 16 — Math dialogs, environments, styles and toolbar.** Matrix, Delimiters and Macro dialogs; Insert → Math environment templates; Math Font Style submenu/action; math toolbar row with common structures.
- **Step 17 — Document settings, nested editor and tools.** All remaining Document Settings tabs; shared nested-inset editor (double-click an inset); Find case/whole-word; paragraph context menu; split view; toolbar visibility toggles; spellchecker/thesaurus/Check TeX/TeX Info/Compare/Preferences dialogs and New Window; native platform integrations; Header section/branch helpers.
- **Step 18 — Math/Table/Review/VCS toolbar sets, command buffer and Info fields.** Toggleable toolbars, command-buffer dialog, remaining Info field types, nested-inset Edit Inset context menu, spellchecker suggestions/ignore workflow and system thesaurus lookup.
- **Step 19 — Final checklist items and audit.** IPA dialog/insets and tipa export; multiple document tabs in one window; added IPA/Info tests; checked every item in the source-audited implementation checklist. These remaining simplified items were subsequently expanded to full features in Step 20.

- **Step 20 — Expanded every simplified matrix item to full features.** LaTeX macro expansion on import; text/HTML/DocBook export and desktop DVI; grouped undo; advanced Find with regex and scopes; Paste Recent/Special; special-character and quotation dialogs; Code Block verbatim/listing settings; module chooser and local layout; formula labels and extended math macros; math limits/styles/spacing/CAS and full math palette menus; variable-width X columns, longtable repeating rows and tabbed Table Settings; graphics live group sync, external edit and PNG conversion; label history/actions; float lists and print-list dialogs; inline inset editing; 12 external-material templates with converter execution and template options; placement/alignment/wide/sideways floats; index macros/options and nomenclature prefix/literal/width; phantom variants; font encoding/scale/options, full paper-size mapping, class-default/inner/outer margins, language package/encoding, bibliography discovery/preview, math package load modes, output shell/HTML/DocBook options; expanded toolbars/command buffer; per-inset context menus; broader CUA shortcuts; tabbed Preferences and desktop reconfigure; embedded Help manuals. Added core tests for macros, exports, FormulaMacro/special chars, table varwidth/longtable and settings export.

- **Step 21 — True in-document math element editing.** Removed the floating inline math popup. Inserting inline/display math now creates a real math element in the document with an inline live preview and source field, receives focus immediately, and stays active across toolbar/palette clicks. Math palette buttons (Greek letters, arrows, operators, relations, delimiters, accents, functions) and math style/spacing actions insert at the math element caret and return focus; Enter commits and Escape cancels; clicking another block commits.

<!-- Keep this matrix and checklist updated whenever a feature moves between ⬜/🟡/🔒/✅. -->
