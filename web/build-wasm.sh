#!/usr/bin/env bash
# Build the LaTeXCraft WebAssembly app and lay out a static page in target/web.
# Requires: rustup target add wasm32-unknown-unknown, wasm-bindgen-cli matching
# the wasm-bindgen version in Cargo.lock (installed automatically if missing).
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
OUT="$ROOT/target/web"
mkdir -p "$OUT"
cargo build --release --target wasm32-unknown-unknown -p latexcraft-web
WB_VERSION="$(python3 - <<'PY'
import re
s=open('Cargo.lock').read()
m=re.search(r'name = "wasm-bindgen"\nversion = "([^"]+)"', s)
print(m.group(1) if m else '0.2.130')
PY
)"
if ! command -v wasm-bindgen >/dev/null 2>&1 || ! wasm-bindgen --version | grep -q "$WB_VERSION"; then
  echo "installing wasm-bindgen-cli $WB_VERSION (matching Cargo.lock)"
  cargo install wasm-bindgen-cli --version "$WB_VERSION" --locked
fi
wasm-bindgen --target web --no-typescript --out-dir "$OUT" --out-name latexcraft-web \
  "$ROOT/target/wasm32-unknown-unknown/release/latexcraft-web.wasm"
cp "$ROOT/web/index.html" "$OUT/index.html"
rm -f "$OUT/latexcraft-web_bg.wasm.d.ts" "$OUT/latexcraft-web.d.ts" 2>/dev/null || true
echo "Built web app in $OUT"
echo "Serve it with: python3 -m http.server --directory $OUT 8080"
