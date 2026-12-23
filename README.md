# LaTeXCraft

LaTeXCraft is a LyX-style document processor written in Rust with the StoryTold **craft** libraries. It reads and writes LyX `.lyx` documents, imports and exports LaTeX `.tex` files, and on Linux compiles documents to PDF with the system LaTeX (`pdflatex`, `xelatex`, or `lualatex`). The same editor is also built for the browser as WebAssembly; on the web it saves `.lyx` documents and exports `.tex` or a `.zip` LaTeX project (PDF compilation is desktop-only).

![LaTeXCraft editing a LyX document](docs/screenshot.png)

## Workspace

```text
crates/core/            LyX (.lyx) parser/writer, LaTeX importer/exporter, system-LaTeX compiler, zip export
crates/math/            RaTeX LaTeX equation layout (glyphs, rules, vector paths)
crates/ui/              Shared LyX-style egui editor used by desktop and web
crates/cli/              latexcraft-cli: inspect, convert, export, export-zip, compile, new, commands
apps/latexcraft/         Desktop app (eframe + wgpu, native file dialogs, system LaTeX)
apps/latexcraft-web/     Web app (WebAssembly, browser download/upload, no LaTeX compiler)
web/build-wasm.sh        Builds target/web with wasm-bindgen
examples/sample.lyx      A LyX-compatible sample document
```

The document and UI layers use StoryTold craft libraries, pinned as path dependencies to the checked-out `storytold/craft-libs` workspace in `/tmp/opencode/craft-libs`:

- `craft-flow`, `craft-wordmodel`, `craft-latex`, `craft-math` — text/flow model and LaTeX import/export (`craft-latex::import`, `linear_to_latex`, `craft_flow::from_doc_with`)
- `craft-theme` — semantic color tokens used to style the editor (Adwaita / light and dark)
- `craft-host` — the app host installed on the egui context
- `ratex-parser`, `ratex-layout`, `ratex-types`, `ratex-font` — LaTeX math layout, adapted from StoryTold GridCraft's `gridcraft-math` (MIT/Apache-2.0). The MathJax math faces bundled in `crates/ui/assets/fonts/` are OFL-1.1 (license text included).

If you clone this repository on another machine, point those path dependencies at your local `storytold/craft-libs` checkout or replace them with one pinned `rev` of `https://github.com/storytold/craft-libs` (all craft crates at the same revision) and keep the workspace `[patch.crates-io]` entries for the StoryTold egui/winit forks.

## Building and running

### Desktop (Linux)

```bash
cargo build --release -p latexcraft
./target/release/latexcraft examples/sample.lyx
```

Options:

```text
latexcraft [--engine auto|pdflatex|xelatex|lualatex] [file.lyx|file.tex]
```

On Linux the PDF is produced by invoking the system's LaTeX installation. If `pdflatex` is not installed, install TeX Live (or choose an engine you have). The generated PDF is written next to the `.lyx` file and opened with the desktop's PDF viewer when you use View (`Ctrl+R`).

### Release packages

Every GitHub release publishes, with a combined `SHA256SUMS.txt`:

- **Windows**: `latexcraft-<ver>-windows-x86_64-setup.exe` (NSIS per-user installer with shortcuts, `.lyx` association and uninstaller) and `latexcraft-<ver>-windows-x86_64-portable.zip`.
- **Linux**: `latexcraft_<ver>_amd64.deb`, `latexcraft-<ver>-1.x86_64.rpm` and `latexcraft-<ver>-linux-x86_64-portable.tar.gz`, containing `latexcraft`, `latexcraft-cli`, desktop entry, icons, examples and license. PDF compilation still uses the system TeX installation (`texlive-latex-base` recommended).
- **Web**: `latexcraft-web-<ver>.zip`.

Local packaging: `scripts/package-linux.sh` (requires `dpkg-deb` and `rpmbuild`) and `scripts/package-windows.ps1` (Windows + NSIS). CI builds and publishes all artifacts on `v*` tags via `.github/workflows/release.yml`.

### Command line

```bash
cargo build --release -p latexcraft-cli

latexcraft-cli inspect examples/sample.lyx
latexcraft-cli export examples/sample.lyx -o sample.tex
latexcraft-cli import article.tex -o article.lyx
latexcraft-cli convert document.lyx document.tex
latexcraft-cli compile examples/sample.lyx -o sample.pdf --engine auto
latexcraft-cli compile examples/sample.lyx --keep-tex
latexcraft-cli export-zip examples/sample.lyx -o sample.zip
latexcraft-cli new -o untitled.lyx --title "My document" --author "Me"
latexcraft-cli commands
```

`compile` runs the system engine in nonstop mode, runs a second pass when references, citations or a table of contents are present, and reports the TeX log on failure. `export-zip` writes the `.tex`, the `.lyx` source, and referenced graphics/bibliography files with safe archive paths.

### Web (WebAssembly)

```bash
rustup target add wasm32-unknown-unknown
./web/build-wasm.sh
python3 -m http.server --directory target/web 8080
# open http://localhost:8080
```

`build-wasm.sh` builds `latexcraft-web` for `wasm32-unknown-unknown` and runs `wasm-bindgen --target web`. It installs `wasm-bindgen-cli` matching `Cargo.lock` if it is missing. The page uses eframe's web runner (WebGPU, with WebGL2 where available). Use `?webgl` to force WebGL2.

Web behavior (as requested):

- **Open** picks a `.lyx` or `.tex` file with the browser file picker.
- **Save** downloads the current document as `.lyx`.
- **Export LaTeX (.tex)** downloads a standalone `.tex` file.
- **Export LaTeX project (.zip)** downloads a zip with the `.tex`, the `.lyx`, and any referenced assets.
- **Hosted in linchange** (`?host=parent`): Open, Save and Save As use linchange's Craft host bridge against the document in Files. linchange sends a short-lived read-only WebDAV capability scoped to the document's folder; LaTeXCraft fetches referenced graphics, bibliography and include/input files with it so the `.zip` project export includes them. Outside linchange the browser build cannot read sibling files.
- PDF compilation is disabled with a clear message; it is available in the desktop app using the system LaTeX.

## Features

### Editing

- LyX-compatible `.lyx` formats (`\lyxformat` 568–620), header preservation, layouts, deeper paragraphs, character formatting, special characters, spaces, quotes, newlines, formulas (inline and display), footnotes, margin notes, notes, TeX code (ERT) insets, hyperlinks, URLs, labels, cross-references, citations, includes, table of contents, graphics insets, tabular insets (rows, cells, alignment/lines), floats, boxes, flex insets and unknown insets preserved.
- WYSIWYM page editor with LyX-like chrome: text menus, two icon toolbar rows drawn in the style of LyX's classic toolbars (with tooltips and accessibility labels), layout combo, document tab, optional Outline pane, LaTeX Code Preview pane, Messages/LaTeX Log pane, and status bar with word/character counts and zoom.
- Proper LaTeX math rendering in the page editor: inline and displayed equations are laid out by RaTeX into real TeX glyphs, fraction bars, radicals, stretchy delimiters and vector paths using bundled MathJax math fonts. Shortcut `Ctrl+M` (and `Ctrl+Shift+M`) opens a small inline math box directly in the document, showing the typeset mathematics live as you type — no dialog. Clicking an existing equation opens the same inline box for editing it in place. Enter applies, Escape cancels, and clicking outside applies. Formula insertion dialogs also preview live when opened from menus.
- Enter creates a new paragraph block (Standard for prose, same list layout for list items) so applying a layout such as Section affects only the new paragraph. Bold and other text formatting use a real bold font face (`DejaVu Sans Bold`, license included) and apply to the selected text or the word under the caret.
- Editing: format selection/paragraphs (emphasis, bold, underline, typewriter, sans, small caps/noun, strikeout), layout changes, insert/delete/move paragraphs, increase/decrease list depth, find & replace, undo/redo (100 steps), zoom, light/dark theme.
- Numbered and unnumbered headings are both offered for each level — Chapter/Chapter*, Section/Section*, Subsection/Subsection*, Subsubsection/Subsubsection*, Paragraph/Paragraph*, Subparagraph/Subparagraph* — in the layout selector, Insert menu and toolbar (with Subsubsection included).
- Tables are inserted as their own block and rendered as real bordered grids: cells are directly editable in place, including inline/display math rendered in place and preserved through editing; controls add/remove rows and columns or delete the table; they export to proper LaTeX `tabular` environments and round-trip through `.lyx`.
- Insert dialogs: inline/display math, table (rows/columns/alignment), graphics (three-tab dialog with live preview, Browse, scale/width/height/aspect ratio, rotation/origin, dark-mode inversion, groups, bounding box/clip, draft, LaTeX options), box (all eight variants), float with caption, hyperlink, URL, label, cross-reference (label filter, all reference formats and style toggles, Go to Label), citation (`.bib` keys, reorder/remove/filter, before/after notes, literal/upper-case/all-authors), include/input/verbatim/program listing with preview, index and nomenclature entries, footnote, marginal note, notes/comments/greyed-out notes, TeX code, all 23 space kinds, vertical space, horizontal line, phantom variants, page-break insets, special characters, protected space, newline, list/paragraph layouts.
- Document settings: tabbed Class, Fonts & Language, Page Layout (paper size, orientation, line spacing, geometry margins) and LaTeX & Output (engine, preamble) panels; geometry margins export with `geometry`/`\geometry` like LyX. Text Properties dialog for family, series, shape, size, color, emphasis, noun, underline and strikeout.
- Unsaved-changes prompts (Save / Don't Save / Cancel) on New, Open, recent files, Quit and window close.
- Statistics dialog (paragraphs, words, characters, headings, formulas, tables, graphics, notes).

### LaTeX export

The exporter mirrors LyX's standalone article/book output for the modelled constructs:

- `\documentclass` with class options, paper size, orientation and font size; `babel` language; header preamble included verbatim.
- `\title`, `\author`, `\date`, `\maketitle`; starred and unstarred sectioning; `article`/`book` chapter mapping.
- `itemize`, `enumerate`, `description` (LyX's first-word label convention) and `list`; `quote`, `verse`, `verbatim`, `abstract`.
- Inline formatting, color (including hex via `[HTML]`), underline/strikeout (`ulem`), symbols/logos (`\LyX`, `\lyxarrow`), typographic Unicode mapped to safe LaTeX, quotes, spaces, newlines.
- Formulas preserved as `$…$`, `\[…\]` or environments; tables as `tabular` with rules and line breaks; graphics with `scale`/`width`/`height`/`angle`; `\label`, `\ref`, `\pageref`/`\eqref`, `\href`/`\url`, `\tableofcontents`, `\include`/`\input`, `\cite`, `\bibitem`, `\bibliography`, `\footnote`, `\marginpar`, ERT raw LaTeX, index/phantom/caption/float/box/flex mapping.
- `\includegraphics` assets are resolved relative to the document's folder; zip exports rewrite asset paths to stay inside the archive.

### LaTeX import

`import_tex` uses StoryTold `craft-latex` to parse everyday LaTeX into the craft flow model, maps headings, lists, quotes, code, equations, images, notes, anchors and formatting into the LyX-compatible document model. Saving writes a `.lyx` file that current LyX opens (verified against LyX 2.4.3).

## LyX-compatible shortcuts

The editor follows LyX's default CUA bindings (`/usr/share/lyx/bind/cua.bind`) for the implemented commands:

| Shortcut | LyX command | Action |
|---|---|---|
| Ctrl+N | buffer-new | New document |
| Ctrl+O | file-open | Open document |
| Ctrl+S / F2 | buffer-write | Save |
| Ctrl+Shift+S | buffer-write-as | Save As |
| Ctrl+R | buffer-view | Compile and view PDF |
| Ctrl+Shift+R | buffer-update | Compile / update PDF |
| Ctrl+Q | lyx-quit | Quit |
| Ctrl+Z | undo | Undo |
| Ctrl+Y / Ctrl+Shift+Z | redo | Redo |
| Ctrl+F | dialog-show findreplace | Find & Replace |
| Ctrl+E | font-emph | Toggle emphasis |
| Ctrl+Alt+B | font-bold | Toggle bold |
| Ctrl+U | font-underline | Toggle underline |
| Ctrl+Shift+P | font-typewriter | Toggle typewriter |
| Ctrl+Shift+O | font-strikeout | Toggle strikeout |
| Ctrl+M | math-mode | Insert inline math |
| Ctrl+Shift+M | math-display | Insert display math |
| Ctrl+L | ert-insert | Insert TeX code |
| Alt+Up / Alt+Down | paragraph-move-up/down | Move paragraph |
| Alt+Shift+Right / Left | depth-increment/decrement | List depth |
| Ctrl+Alt+O | dialog-toggle toc | Toggle Outline pane |
| Ctrl+Alt+P | dialog-toggle view-source | Toggle Code Preview pane |
| Ctrl+Alt+M | dialog-toggle progress | Toggle Messages pane |
| Ctrl++ / Ctrl+- / Ctrl+0 | buffer-zoom-in/out/zoom | Zoom |
| F11 | ui-toggle fullscreen | Fullscreen |

## Format and compatibility notes

- The `.lyx` reader/writer is implemented from the public LyX file format as observed in LyX 2.4 documents and verified by opening generated files with LyX 2.4.3 and exporting them with LyX; it is not a port of LyX code. Unknown header fields, unknown insets and unknown directives are preserved where possible.
- `craft-latex` is not a TeX engine; PDF compilation always uses the system's LaTeX on Linux as requested. LaTeX import is the everyday subset implemented by `craft-latex` (macros are not expanded).
- Arbitrary Unicode outside Latin-1 is mapped for common typographic and mathematical symbols for pdfLaTeX; for full Unicode text use XeLaTeX/LuaLaTeX or `\usepackage{fontspec}` in the preamble and select that engine in Document Settings.

## Checks

```bash
cargo test -p latexcraft-core
cargo build -p latexcraft -p latexcraft-web
cargo check --target wasm32-unknown-unknown -p latexcraft-web
./web/build-wasm.sh
```


## Credits and LyX compatibility

LaTeXCraft is an independent Rust implementation of a LyX-compatible document
processor. Its `.lyx` model, layout names, insets, dialog concepts and export
behaviour are modelled on the **LyX** project (https://www.lyx.org/), which is
licensed under GPL-2.0-or-later and is compatible with LaTeXCraft's
GPL-3.0-or-later license. We give explicit credit to LyX and its contributors
in [CONTRIBUTORS](CONTRIBUTORS). LyX 2.4.3 is used as the compatibility oracle
for `.lyx` round-tripping and LaTeX export comparisons.

See [docs/LYX_PARITY.md](docs/LYX_PARITY.md) for the tracked LyX feature parity
matrix and step-by-step update log. Graphics insets follow LyX's three-tab
dialog, sizing units (`col%` → `\\columnwidth`), rotation origins, bounding
box/clip, draft mode, LaTeX options and live preview behaviour.

## License

LaTeXCraft is licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later). See [LICENSE](LICENSE).

The bundled MathJax math fonts are licensed under OFL-1.1 (see `crates/ui/assets/fonts/MathJax-LICENSE.txt`), and the bundled DejaVu Sans Bold face is under the DejaVu/Bitstream Vera license (see `crates/ui/assets/fonts/DejaVuSans-LICENSE.txt`). The LaTeX equation layout is adapted from StoryTold GridCraft's `gridcraft-math`, originally MIT OR Apache-2.0.
