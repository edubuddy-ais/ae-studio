Target amd64-unicode
Name "Ae Studio"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Ae Studio"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Ae Studio"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "${STAGE}/*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "DisplayName" "Ae Studio"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\Ae Studio"
  CreateShortCut "$SMPROGRAMS\Ae Studio\Ae Studio.lnk" "$INSTDIR\AeStudio.exe"
  CreateShortCut "$SMPROGRAMS\Ae Studio\Ae Studio Mock Workspace.lnk" "$INSTDIR\AeStudio.exe" "--mock"
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Ae Studio\Ae Studio.lnk"
  Delete "$SMPROGRAMS\Ae Studio\Ae Studio Mock Workspace.lnk"
  RMDir "$SMPROGRAMS\Ae Studio"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ae Studio"
  Delete "$INSTDIR\AeStudio.exe"
  Delete "$INSTDIR\ae-studio.exe"
  Delete "$INSTDIR\nexus-backend.exe"
  Delete "$INSTDIR\START-HERE.txt"
  RMDir /r "$INSTDIR\runtime"
  RMDir /r "$INSTDIR\tools"
  RMDir /r "$INSTDIR\knowledge"
  RMDir /r "$INSTDIR\config"
  RMDir /r "$INSTDIR\templates"
  RMDir /r "$INSTDIR\licenses"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
