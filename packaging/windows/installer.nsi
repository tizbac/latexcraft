; LaTeXCraft Windows installer (NSIS, per-user install)
Unicode true
!include "MUI2.nsh"

!ifndef VERSION
!define VERSION "0.0.0"
!endif
!ifndef SRCDIR
!define SRCDIR "."
!endif
!ifndef OUTFILE
!define OUTFILE "latexcraft-setup.exe"
!endif
!ifdef ICON
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!endif

Name "LaTeXCraft ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\LaTeXCraft"
InstallDirRegKey HKCU "Software\LaTeXCraft" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "English"

Section "LaTeXCraft" SEC_APP
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${SRCDIR}\latexcraft.exe"
  File "${SRCDIR}\latexcraft-cli.exe"
  File "${SRCDIR}\README.md"
  File "${SRCDIR}\LICENSE"
  SetOutPath "$INSTDIR\examples"
  File /r "${SRCDIR}\examples\*.lyx"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\LaTeXCraft" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "DisplayName" "LaTeXCraft ${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "Publisher" "Tiziano Bacocco"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "DisplayIcon" "$INSTDIR\latexcraft.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\LaTeXCraft"
  CreateShortcut "$SMPROGRAMS\LaTeXCraft\LaTeXCraft.lnk" "$INSTDIR\latexcraft.exe"
  CreateShortcut "$SMPROGRAMS\LaTeXCraft\Disinstalla LaTeXCraft.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\LaTeXCraft.lnk" "$INSTDIR\latexcraft.exe"

  WriteRegStr HKCU "Software\Classes\.lyx" "" "LaTeXCraft.Document"
  WriteRegStr HKCU "Software\Classes\LaTeXCraft.Document" "" "Documento LaTeXCraft"
  WriteRegStr HKCU "Software\Classes\LaTeXCraft.Document\DefaultIcon" "" "$INSTDIR\latexcraft.exe,0"
  WriteRegStr HKCU "Software\Classes\LaTeXCraft.Document\shell\open\command" "" '"$INSTDIR\latexcraft.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\latexcraft.exe\SupportedTypes" ".lyx" ""
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\LaTeXCraft.lnk"
  Delete "$SMPROGRAMS\LaTeXCraft\LaTeXCraft.lnk"
  Delete "$SMPROGRAMS\LaTeXCraft\Disinstalla LaTeXCraft.lnk"
  RMDir "$SMPROGRAMS\LaTeXCraft"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaTeXCraft"
  DeleteRegKey HKCU "Software\LaTeXCraft"
  DeleteRegKey HKCU "Software\Classes\LaTeXCraft.Document"
  DeleteRegKey HKCU "Software\Classes\Applications\latexcraft.exe"
  ReadRegStr $0 HKCU "Software\Classes\.lyx" ""
  StrCmp $0 "LaTeXCraft.Document" 0 +2
    DeleteRegKey HKCU "Software\Classes\.lyx"
SectionEnd
