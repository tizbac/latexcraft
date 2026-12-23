Name:           latexcraft
Version:        %{_latexcraft_version}
Release:        1
Summary:        LyX-style document processor with LaTeX import/export
License:        GPL-3.0-or-later
URL:            https://github.com/tizbac/latexcraft
BuildArch:      x86_64
AutoReqProv:    no
Requires:       glibc
Requires:       libgcc

%description
LaTeXCraft e' un processore di documenti in stile LyX scritto in Rust, con
supporto .lyx, import/export LaTeX, compilazione PDF tramite LaTeX di sistema e
versione web.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a %{_latexcraft_root}/. %{buildroot}/

%files
/usr/bin/latexcraft
/usr/bin/latexcraft-cli
/usr/share/applications/latexcraft.desktop
/usr/share/icons/hicolor/scalable/apps/latexcraft.svg
/usr/share/icons/hicolor/256x256/apps/latexcraft.png
/usr/share/doc/latexcraft/README.md
/usr/share/doc/latexcraft/LICENSE
/usr/share/doc/latexcraft/examples
