# LaTeXCraft repository agent instructions

- In the UI, never refer to **LyX**; always refer to **LaTeXCraft**. This covers
  menus, dialogs, window titles, tooltips, status messages, help/about text,
  file filters and CLI help. Internal `.lyx` format names and layout IDs such as
  `LyX-Code` stay unchanged for compatibility, but their UI labels must be
  LaTeXCraft-friendly (for example "Code Block", "Keyboard Shortcuts").
- Keep explicit credit to LyX only in `README.md`, `CONTRIBUTORS` and developer
  documentation (`docs/LYX_PARITY.md`).
- Keep `docs/LYX_PARITY.md` updated after each checklist batch: update the
  matrix rows, tick checklist items, and add a short update-log step.
- Build/check before committing: `cargo test -p latexcraft-core -p latexcraft-math
  -p latexcraft-ui`, `cargo check -p latexcraft -p latexcraft-web`, and
  `./web/build-wasm.sh` when web-visible code changes. Run `cargo fmt` on the
  workspace packages (avoid formatting external path dependencies).
