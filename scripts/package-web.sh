#!/usr/bin/env bash
# Package the browser app as dist/release/latexcraft-web-<version>.zip together
# with SHA256SUMS.txt for reproducible release downloads.
# Usage: scripts/package-web.sh [--skip-build]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${LATEXCRAFT_VERSION:-$(awk '
  /^\[/ { in_pkg = ($0 == "[workspace.package]"); next }
  in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
' Cargo.toml)}"
[[ -n "$VERSION" ]] || { echo "error: could not read workspace version" >&2; exit 1; }

if [[ "${1:-}" != "--skip-build" ]]; then
  bash web/build-wasm.sh
fi
SITE="$ROOT/target/web"
[[ -f "$SITE/index.html" && -f "$SITE/latexcraft-web.js" ]] || {
  echo "error: $SITE is missing; run web/build-wasm.sh" >&2
  exit 1
}
if grep -Eq '(src|href)="/[^/]' "$SITE/index.html"; then
  echo "error: $SITE/index.html has root-absolute URLs; it would break under /craft/latexcraft/" >&2
  exit 1
fi

DIST="$ROOT/dist/release"
NAME="latexcraft-web-$VERSION"
WORK="$ROOT/target/web-package"
rm -rf "$WORK"
mkdir -p "$WORK/$NAME" "$DIST"
cp -R "$SITE/." "$WORK/$NAME/"
for f in README.md LICENSE; do
  [[ -f "$ROOT/$f" ]] && cp "$ROOT/$f" "$WORK/$NAME/"
done
rm -f "$DIST/$NAME.zip" "$DIST/SHA256SUMS.txt"
(cd "$WORK" && zip -qr9 "$DIST/$NAME.zip" "$NAME")
(cd "$DIST" && sha256sum "$NAME.zip" > SHA256SUMS.txt)
echo "wrote $DIST/$NAME.zip"
ls -lh "$DIST/$NAME.zip"
