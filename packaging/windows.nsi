Target amd64-unicode
Name "DRZ Collective"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\DRZ Collective"
RequestExecutionLevel user
Icon "${STAGE}/DRZCollective.ico"
UninstallIcon "${STAGE}/DRZCollective.ico"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "DRZ Collective"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "${STAGE}/*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "DisplayName" "DRZ Collective"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\DRZ Collective"
  CreateShortCut "$SMPROGRAMS\DRZ Collective\DRZ Collective.lnk" "$INSTDIR\AeStudio.exe"
  CreateShortCut "$SMPROGRAMS\DRZ Collective\DRZ Collective Mock Workspace.lnk" "$INSTDIR\AeStudio.exe" "--mock"
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\DRZ Collective\DRZ Collective.lnk"
  Delete "$SMPROGRAMS\DRZ Collective\DRZ Collective Mock Workspace.lnk"
  RMDir "$SMPROGRAMS\DRZ Collective"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective"
  Delete "$INSTDIR\AeStudio.exe"
  Delete "$INSTDIR\ae-studio.exe"
  Delete "$INSTDIR\nexus-backend.exe"
  Delete "$INSTDIR\START-HERE.txt"
  Delete "$INSTDIR\DRZCollective.ico"
  RMDir /r "$INSTDIR\runtime"
  RMDir /r "$INSTDIR\tools"
  RMDir /r "$INSTDIR\knowledge"
  RMDir /r "$INSTDIR\config"
  RMDir /r "$INSTDIR\templates"
  RMDir /r "$INSTDIR\licenses"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
