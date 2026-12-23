#!/usr/bin/env bash
# Build Linux release packages: .deb, .rpm and portable .tar.gz.
# Usage: scripts/package-linux.sh [--skip-build]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${LATEXCRAFT_VERSION:-$(awk '
  /^\[/ { in_pkg = ($0 == "[workspace.package]"); next }
  in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
' Cargo.toml)}"
[[ -n "$VERSION" ]] || { echo "error: could not read workspace version" >&2; exit 1; }

if [[ "${1:-}" != "--skip-build" ]]; then
  cargo build --release --locked -p latexcraft -p latexcraft-cli
fi

BIN_DIR="${LATEXCRAFT_BIN_DIR:-$ROOT/target/release}"
[[ -x "$BIN_DIR/latexcraft" ]] || { echo "error: $BIN_DIR/latexcraft not found" >&2; exit 1; }
[[ -x "$BIN_DIR/latexcraft-cli" ]] || { echo "error: $BIN_DIR/latexcraft-cli not found" >&2; exit 1; }

DIST="$ROOT/dist/release"
WORK="$ROOT/target/linux-package"
STAGE="$WORK/root"
rm -rf "$WORK"
mkdir -p "$DIST" "$STAGE"

install -Dm755 "$BIN_DIR/latexcraft" "$STAGE/usr/bin/latexcraft"
install -Dm755 "$BIN_DIR/latexcraft-cli" "$STAGE/usr/bin/latexcraft-cli"
install -Dm644 packaging/linux/latexcraft.desktop "$STAGE/usr/share/applications/latexcraft.desktop"
install -Dm644 assets/latexcraft.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/latexcraft.svg"
install -Dm644 assets/latexcraft.png "$STAGE/usr/share/icons/hicolor/256x256/apps/latexcraft.png"
install -Dm644 README.md "$STAGE/usr/share/doc/latexcraft/README.md"
install -Dm644 LICENSE "$STAGE/usr/share/doc/latexcraft/LICENSE"
mkdir -p "$STAGE/usr/share/doc/latexcraft/examples"
cp examples/*.lyx "$STAGE/usr/share/doc/latexcraft/examples/"

TAR_NAME="latexcraft-${VERSION}-linux-x86_64-portable"
TAR_DIR="$WORK/$TAR_NAME"
mkdir -p "$TAR_DIR/examples"
cp "$BIN_DIR/latexcraft" "$BIN_DIR/latexcraft-cli" "$TAR_DIR/"
chmod 755 "$TAR_DIR/latexcraft" "$TAR_DIR/latexcraft-cli"
cp README.md LICENSE "$TAR_DIR/"
cp examples/*.lyx "$TAR_DIR/examples/"
cp packaging/linux/latexcraft.desktop assets/latexcraft.svg assets/latexcraft.png "$TAR_DIR/"
tar -C "$WORK" -czf "$DIST/$TAR_NAME.tar.gz" "$TAR_NAME"
echo "wrote $DIST/$TAR_NAME.tar.gz"

DEB_ARCH="$(dpkg --print-architecture)"
DEBIAN="$STAGE/DEBIAN"
mkdir -p "$DEBIAN"
INSTALLED_SIZE="$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)"
cat > "$DEBIAN/control" <<CONTROL
Package: latexcraft
Version: ${VERSION}
Section: editors
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Tiziano Bacocco <tizbac2@gmail.com>
Homepage: https://github.com/tizbac/latexcraft
Depends: libc6, libgcc-s1
Recommends: texlive-latex-base
Installed-Size: ${INSTALLED_SIZE}
Description: LyX-style document processor with LaTeX import/export
 LaTeXCraft e' un processore di documenti in stile LyX scritto in Rust, con
 supporto .lyx, import/export LaTeX, compilazione PDF tramite LaTeX di sistema
 e versione web.
CONTROL
cat > "$DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTINST
cat > "$DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTRM
chmod 755 "$DEBIAN/postinst" "$DEBIAN/postrm"
DEB="$DIST/latexcraft_${VERSION}_${DEB_ARCH}.deb"
rm -f "$DEB"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB"
echo "wrote $DEB"

if [[ "${LATEXCRAFT_SKIP_RPM:-0}" != "1" ]]; then
  command -v rpmbuild >/dev/null || { echo "error: rpmbuild not found (install rpm)" >&2; exit 1; }
  rm -rf "$DEBIAN"
  RPMBUILD="$WORK/rpmbuild"
  mkdir -p "$RPMBUILD/RPMS" "$RPMBUILD/RPMS/x86_64"
  rpmbuild -bb \
    --define "_topdir $RPMBUILD" \
    --define "_latexcraft_version $VERSION" \
    --define "_latexcraft_root $STAGE" \
    --define "_rpmdir $WORK/rpms" \
    packaging/linux/latexcraft.spec
  RPM="$(find "$WORK/rpms" -name 'latexcraft-*.rpm' -print -quit)"
  [[ -n "$RPM" ]] || { echo "error: rpmbuild produced no rpm" >&2; exit 1; }
  rm -f "$DIST"/latexcraft-*.x86_64.rpm
  cp "$RPM" "$DIST/"
  echo "wrote $DIST/$(basename "$RPM")"
else
  echo "skipping rpm build (LATEXCRAFT_SKIP_RPM=1)"
fi

ls -lh "$DIST"
