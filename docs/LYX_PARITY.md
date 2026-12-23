# LaTeXCraft ↔ LyX feature parity matrix

This document tracks the feature surface of **LyX 2.4** against **LaTeXCraft**.
It is intentionally honest: **Done** means implemented and covered by tests or
verified against LyX 2.4.3; **Partial** means the common case works and is
tracked for completion; **Preserved** means a `.lyx` construct round-trips and
exports sensibly but has no dedicated editor UI yet; **Missing** means not yet
implemented.

LyX is the reference design and file format. LaTeXCraft is GPL-3.0-or-later and
credits the LyX project (GPL-2.0-or-later) in [CONTRIBUTORS](../CONTRIBUTORS) and
the [README](../README.md). LyX 2.4.3 is used as the round-trip/export oracle.

Status legend: ✅ Done · 🟡 Partial · 🔒 Preserved (round-trip/export only) · ⬜ Missing

## 1. File and document lifecycle

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Open `.lyx` (formats 568–620) | ✅ | ✅ | Header and unknown directives preserved. |
| Save `.lyx` | ✅ | ✅ | Verified by reopening generated files in LyX 2.4.3. |
| Save As / recent paths | ✅ | ✅ | Recent list is in-memory; persistence pending. |
| Import LaTeX `.tex` | ✅ | 🟡 | Everyday headings, lists, quotes, code, math, tables, images, formatting via `craft-latex`; macros not expanded. |
| Export LaTeX `.tex` | ✅ | 🟡 | Broad construct export; math/tables/graphics/floats/ERT mapped. |
| Export project `.zip` | ✅ | ✅ | Includes `.tex`, `.lyx`, referenced graphics/bibliography/includes with safe paths. |
| Compile PDF with system LaTeX | ✅ | ✅ | Desktop only (`pdflatex`/`xelatex`/`lualatex`), web shows clear message. |
| Unsaved-changes prompt on New/Open/Quit | ✅ | ✅ | Prompts Save / Don't Save / Cancel for New, Open, recent paths, Quit and window close. |
| Print / print preview | ✅ | ⬜ | Uses system PDF workflow instead. |
| Document tabs for multiple open files | ✅ | 🟡 | Tab bar shows the current document and a New tab; one active document. |

## 2. Text editing and formatting

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| WYSIWYM page editor | ✅ | ✅ | Page frame, margins, light/dark themes, zoom. |
| Enter creates a new paragraph block | ✅ | ✅ | Prose becomes Standard; list items keep list layout. |
| Emph, Bold, Underline, Typewriter, Sans, Roman | ✅ | ✅ | Real bold face (`DejaVu Sans Bold`, `lc-bold`); selection/word/paragraph toggles. |
| Noun, Small Caps, Strikeout | ✅ | ✅ | Toolbar/menu/export support. |
| Text color / font size / family dialog | ✅ | ✅ | Edit → Text Properties dialog: family, series, shape, LyX size scale, color, emphasis, noun, underline, strikeout. |
| Undo / Redo (100 steps) | ✅ | 🟡 | Whole-block/action snapshots; LyX-style per-character grouping is pending. |
| Find & Replace | ✅ | ✅ | Find next and replace all with case-insensitive matching. |
| Cut / Copy / Paste | ✅ | 🟡 | Native text widget clipboard inside edits; inset-level cut/copy/paste pending. |
| Spell checking | ✅ | ⬜ | Not implemented. |
| Change tracking | ✅ | 🔒 | Header/directives preserved; no tracking UI. |
| Special characters dialog / symbols | ✅ | 🟡 | Common logos, ellipsis, dashes in menu; full symbol browser pending. |

## 3. Paragraph layouts and lists

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Title, Author, Date | ✅ | ✅ | Rendered and exported. |
| Part, Chapter, Section, Subsection, Subsubsection, Paragraph, Subparagraph | ✅ | ✅ | All levels rendered/exported. |
| Unnumbered `*` variants for all heading levels | ✅ | ✅ | Layout selector, Insert menu and toolbar. |
| Itemize, Enumerate, Description, Labeling | ✅ | ✅ | Depth nesting via indent/outdent; bullets/numbers shown. |
| Quote, Quotation, Verse | ✅ | ✅ | Indented styles and LaTeX environments. |
| Verbatim / LyX-Code | ✅ | 🟡 | Layout and export; monospace display; no verbatim box UI yet. |
| Abstract | ✅ | ✅ | Layout supported. |
| Bibliography layout | ✅ | 🟡 | Layout supported; bibliography engine/preview pending. |
| Paragraph alignment (left/center/right/default) | ✅ | ✅ | Toolbar/menu and export wrappers. |
| Paragraph margins/spacing/noindent | ✅ | 🔒 | Directives preserved; no paragraph settings dialog yet. |
| List bullet/number start customization | ✅ | ⬜ | Pending. |

## 4. Math

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Inline math with in-place math box | ✅ | ✅ | `Ctrl+M`, live RaTeX preview, Enter applies, Esc cancels, click-outside applies. |
| Display math | ✅ | ✅ | `Ctrl+Shift+M`; standalone typeset equation block. |
| Click existing equation to edit in place | ✅ | ✅ | Same inline editor, including inside table cells. |
| Fractions, roots, scripts, delimiters, integrals, fonts | ✅ | ✅ | RaTeX layout with MathJax fonts, rules and vector paths. |
| Equation insert dialog with preview | ✅ | ✅ | Menu/dialog path also previews. |
| Equation labels / numbering / cross-refs | ✅ | 🟡 | Labels in source preserved; `\label` stripped in preview; dedicated math-numbering UI pending. |
| Math macros / matrix / aligned environments | ✅ | 🟡 | Parsed and passed through to LaTeX; preview support depends on RaTeX subset. |
| Math toolbars/palettes | ✅ | ⬜ | Pending. |

## 5. Tables

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Insert table with row/column count | ✅ | ✅ | Insert dialog; inserted as its own Standard block. |
| Editable bordered grid in place | ✅ | ✅ | Direct cell editing with rich cell blocks. |
| Math inside table cells | ✅ | ✅ | **Fixed:** inline/display formulas live in cell blocks, rendered over placeholders; committed formulas survive cell editing and export. |
| Add/remove rows and columns | ✅ | ✅ | Insert row above/below and column left/right at the current cell, delete current row/column, delete table; selected cell highlighted. Cell merge/split pending. |
| Cell/column alignment and borders | ✅ | 🟡 | Preserved and partially exported; per-cell toolbar controls pending. |
| Multi-paragraph cells / rich cell content | ✅ | 🟡 | Cell block model is rich; in-cell Enter/new paragraph UI pending. |
| Table dialog (settings tabs) | ✅ | 🟡 | Rows/columns and initial column alignment; full LyX table settings tabs (borders/widths/valignment/merge) pending. |

## 6. Graphics

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Insert/edit Graphics dialog | ✅ | ✅ | Three tabs: Graphics; Coordinates & Clipping; LaTeX & LyX Options. |
| Live image preview in dialog and page | ✅ | ✅ | Decodes PNG/JPEG/GIF/WebP/BMP in desktop and web; placeholder frame for PDF/EPS/SVG when no raster preview is possible. |
| Browse for image file | ✅ | ✅ | Native file dialog; browser file picker; picked bytes cached for preview and zip export. |
| Scale (%) | ✅ | ✅ | Live preview; exported as `scale=…`. |
| Width / Height with units (`col%`, `cm`, `in`, `em`, …) | ✅ | ✅ | `col%` maps to `\columnwidth` as in LyX. |
| Maintain aspect ratio | ✅ | ✅ | Fit within width/height; exports `keepaspectratio`. |
| Rotation angle and origin | ✅ | ✅ | Counter-clockwise angle, all LyX origin choices; preview rotates; exports `angle`/`origin`. |
| Clip to bounding box / Bounding box | ✅ | ✅ | Fields + "Get from File" for raster sizes; exports `clip`/`bb=…`. PDF bounding-box extraction pending. |
| Draft mode | ✅ | ✅ | Preview badge and transparent frame; exports `draft`. |
| LaTeX options (`special`) | ✅ | ✅ | Preserved/appended to `\includegraphics` options. |
| Graphics group (`groupId`) | ✅ | 🟡 | Stored/edited, exported/preserved; live group syncing pending. |
| LyX display scale (`lyxscale`) | ✅ | ✅ | Affects editor preview only, matching LyX. |
| External editing / image conversion | ✅ | 🟡 | Not wired to editor; placeholders explain unavailable previews. |

## 7. Insets, fields and cross-references

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Hyperlink / URL | ✅ | ✅ | Insert dialogs; `\href`/`\url` export and round-trip. |
| Label | ✅ | ✅ | Insert dialog; `\label`; click-to-edit pending. |
| Cross-reference (`ref`, `pageref`, `eqref`) | ✅ | ✅ | Dialog lists document labels, offers ref/pageref/eqref/nameref/vref/prettyref; export/round-trip. Click-to-edit pending. |
| Citation / bibliography | ✅ | 🟡 | Key list parsed from referenced `.bib` files, multi-key selection and citep/citet/citealt/citealp/citeauthor/citeyear commands + optional after note; citation manager/natbib style UI pending. |
| Table of Contents | ✅ | ✅ | `\tableofcontents` insert. |
| Footnote / marginal note / LyX note | ✅ | 🟡 | Insert/render/export/round-trip; in-place editing of inset content pending. |
| TeX code (ERT) | ✅ | ✅ | Insert dialog, preserved and exported raw (`Ctrl+L`). |
| Include / input file | ✅ | 🟡 | Include vs Input selection, export/asset collection; file browser and subdocument preview pending. |
| Float (figure/table) + caption | ✅ | 🟡 | Float dialog with figure/table, content and Caption inset; correct default placement export; in-place nested editing pending. |
| Box (framed/frameless) | ✅ | 🟡 | Box dialog with Frameless/Boxed/Shaded/Simple and content; parsed/preserved/exported; in-place nested editing pending. |
| Flex insets | ✅ | 🔒 | Emph/Bold/Noun/Code/URL flex export; generic Flex preserved. |
| Index / nomenclature | ✅ | ✅ | Index entry, nomenclature entry, print-index and print-nomenclature inserts; parser/exporter support. |
| Phantom, horizontal/vertical space, newline | ✅ | 🟡 | Space dialog (protected/interword/thin/med/thick/negative/enskip/quad/qquad/hfill/custom hspace) with LyX-compatible export; VSpace/phantom UI pending. |
| Branches | ✅ | 🔒 | Unknown/branch insets preserved; management dialog pending. |

## 8. Document settings, view and application

| Feature | LyX | LaTeXCraft state | Notes / next step |
|---|---|---|---|
| Document class, language, paper, font size | ✅ | ✅ | Settings dialog; export and header updated. |
| Preamble editing | ✅ | ✅ | Inserted verbatim in `.lyx` header and `.tex`. |
| Engine selection (Auto/pdfLaTeX/XeLaTeX/LuaLaTeX) | ✖/partial | ✅ | Desktop-specific convenience; auto selects XeLaTeX for non-TeX fonts. |
| Geometry/margins, orientation, spacing | ✅ | ✅ | Tabbed Document Settings (Class, Fonts & Language, Page Layout, LaTeX & Output); custom margins → `geometry` with `\geometry{...}` matching LyX, orientation, setspace line spacing. |
| Outline pane | ✅ | ✅ | Headings with depth, click to jump. |
| Source code preview pane | ✅ | ✅ | Live exported LaTeX view. |
| Messages / LaTeX log pane | ✅ | ✅ | Compile output and errors. |
| Statistics dialog | ✅ | ✅ | Paragraphs, words, characters, headings, formulas, tables, graphics, notes. |
| Menus/toolbars/icons/shortcuts | ✅ | 🟡 | File/Edit/View/Insert/Navigate/Document/Tools/Help; two icon rows; default CUA shortcuts. Full LyX toolbar catalogue pending. |
| Dark theme / zoom / fullscreen | ✅ | ✅ | Theme remap, 50–200% zoom, F11. |
| Preferences / file formats / spellchecker settings | ✅ | ⬜ | Not implemented. |
| Web edition | — | ✅ | Save `.lyx`; export `.tex`/`.zip`; PDF compile desktop-only. |

## 9. Compatibility and fidelity

| Area | State | Evidence |
|---|---|---|
| `.lyx` round-trip including unknown header fields and insets | ✅ | Integration tests; LyX 2.4.3 opens generated files. |
| LaTeX export matches LyX 2.4.3 for graphics options | ✅ | Compared `bb`, `draft`, `clip`, `scale`, `width`, `height`, `keepaspectratio`, `angle`, `origin`, `special` against `lyx -e latex`. |
| Table with math saved as `.lyx` and opened in LyX | ✅ | Verified with a `\frac`/superscript cell formula and pdflatex compile. |
| Web build compiles to `wasm32-unknown-unknown` | ✅ | Checked in release/test workflow. |

## Update log (step by step)

- **Step 1 — Table math fix + graphics parity baseline.** Rich table cell blocks (formulas, formatting and graphics live inside cell blocks instead of flattened cell text); inline formula insertion/editing routes to the focused cell. Graphics inset gains typed LyX option helpers, LyX-compatible LaTeX option ordering/units, a three-tab dialog with live preview/browse, in-page image rendering (rotation, scale, width/height, draft, clipping fields), raster decoding/caching for desktop and web, and asset caching for zip export. Credits to LyX added to CONTRIBUTORS/README.
- **Step 2 — Table editing controls and LyX-style document safety.** Insert/delete rows and columns at the selected cell, selected-cell highlight, initial table column alignment; unsaved-changes prompts on New/Open/Quit/window-close; fixed duplicate default header/inputenc lines and LyX `italic` shape parity; added tests for table cell math, graphics options/round-trip and geometry/float/citation export.
- **Step 3 — LyX dialog and inset parity batch.** Rich label/reference/citation/include/space/index/nomenclature/box/float dialogs; comma-separated `.bib` key browser and citation command choices; Edit → Text Properties dialog with character formats and size rendering; tabbed Document Settings with margins/geometry/orientation/line spacing and corrected float placement/space/nomenclature LaTeX export. Box/Float insert content is preserved/exported; in-place editing of nested inset text is the next UI step.

<!-- Keep this matrix updated whenever a feature moves between ⬜/🟡/🔒/✅. -->
