#define Product "DRZ Collective"
#define AppId "DRZCollective"
#define LegacyKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective"
#define AppKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZCollective_is1"

[Setup]
AppId={#AppId}
AppName={#Product}
AppVersion={#Version}
AppPublisher=DRZ Collective
DefaultDirName={code:InitialDirectory}
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
DirExistsWarning=no
PrivilegesRequired=lowest
SetupArchitecture=x64
MinVersion=10.0
SetupMutex=DRZCollectiveSetup
AppMutex=DRZCollectiveRunning
CloseApplications=yes
RestartApplications=no
SetupLogging=yes
UninstallLogging=yes
UninstallDisplayName={#Product}
UninstallDisplayIcon={app}\DRZCollective.ico
SetupIconFile={#Stage}\DRZCollective.ico
WizardStyle=modern dark hidebevels
WizardBackColor=#232225
WizardImageBackColor=#312830
WizardSmallImageBackColor=#232225
WizardImageFile={#Branding}\wizard-logo-128.png
WizardImageStretch=no
WizardSmallImageFile={#Branding}\wizard-logo-48.png
OutputDir={#Output}
OutputBaseFilename=DRZCollective-Setup
Compression=lzma2
SolidCompression=yes

[Messages]
WelcomeLabel1=Install DRZ Collective
WelcomeLabel2=Set up the desktop app, local backend, and bundled Python runtime for your Windows account.%n%nSetup keeps your existing projects, connection settings, and vaults.
SelectDirLabel3=Choose where to install DRZ Collective.
FinishedHeadingLabel=DRZ Collective is ready
FinishedLabel=Open DRZ Collective now or find it later in the Start menu.
FinishedLabelNoIcons=Open DRZ Collective now or find it later in the Start menu.
ClickNext=
ClickFinish=

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"

[Files]
Source: "{#Assets}\PlusJakartaSans-Regular.ttf"; Flags: dontcopy noencryption
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs; BeforeInstall: PreservePayload

[Icons]
Name: "{userprograms}\DRZ Collective\DRZ Collective"; Filename: "{app}\AeStudio.exe"; WorkingDir: "{app}"; IconFilename: "{app}\DRZCollective.ico"; BeforeInstall: PreserveFile(ExpandConstant('{userprograms}\DRZ Collective\DRZ Collective.lnk'))
Name: "{userprograms}\DRZ Collective\DRZ Collective Mock Workspace"; Filename: "{app}\AeStudio.exe"; Parameters: "--mock"; WorkingDir: "{app}"; IconFilename: "{app}\DRZCollective.ico"; BeforeInstall: PreserveFile(ExpandConstant('{userprograms}\DRZ Collective\DRZ Collective Mock Workspace.lnk'))
Name: "{userdesktop}\DRZ Collective"; Filename: "{app}\AeStudio.exe"; WorkingDir: "{app}"; IconFilename: "{app}\DRZCollective.ico"; Tasks: desktopicon; BeforeInstall: PreserveFile(ExpandConstant('{userdesktop}\DRZ Collective.lnk'))

[Code]
const
  LegacyRegistryKey = '{#LegacyKey}';
  AppRegistryKey = '{#AppKey}';
  FontFamily = 'Plus Jakarta Sans';
  FR_PRIVATE = $10;
  SPI_GETCLIENTAREAANIMATION = $1042;
  AW_SLIDE_FROM_LEFT = $40001;
  Lavender = $DDC7D6;

var
  ExistingDirectory, LegacyDirectory, FontPath: String;
  DesktopShortcut: TNewCheckBox;
  DependencyPage: TWizardPage;
  BlenderStatus, StudioStatus, ProgressText: TNewStaticText;
  LaunchButton: TNewButton;
  BackupSources, BackupCopies: TStringList;
  InstallCommitted: Boolean;

function AddFontResourceEx(FileName: String; Flags: DWORD; Reserved: NativeUInt): Integer;
  external 'AddFontResourceExW@gdi32.dll stdcall';
function RemoveFontResourceEx(FileName: String; Flags: DWORD; Reserved: NativeUInt): Boolean;
  external 'RemoveFontResourceExW@gdi32.dll stdcall';
function SystemParametersInfo(Action, Param: UINT; var Value: Integer; Update: UINT): Boolean;
  external 'SystemParametersInfoW@user32.dll stdcall';
function AnimateWindow(Window: HWND; Time, Flags: DWORD): Boolean;
  external 'AnimateWindow@user32.dll stdcall';

function ReadInstallDirectory(Key, Uninstaller: String): String;
var
  Directory: String;
begin
  Result := '';
  if RegQueryStringValue(HKCU64, Key, 'InstallLocation', Directory) and
     (Directory <> '') and FileExists(AddBackslash(Directory) + Uninstaller) then
    Result := RemoveBackslashUnlessRoot(ExpandFileName(Directory));
end;

function InitializeSetup: Boolean;
begin
  LegacyDirectory := ReadInstallDirectory(LegacyRegistryKey, 'Uninstall.exe');
  if not RegQueryStringValue(HKCU64, AppRegistryKey, 'InstallLocation', ExistingDirectory) then
    ExistingDirectory := LegacyDirectory;
  if ExistingDirectory <> '' then
    ExistingDirectory := RemoveBackslashUnlessRoot(ExpandFileName(ExistingDirectory));
  BackupSources := TStringList.Create;
  BackupCopies := TStringList.Create;
  Result := True;
end;

function InitialDirectory(Param: String): String;
begin
  Result := ExistingDirectory;
  if Result = '' then
    Result := ExpandConstant('{localappdata}\Programs\DRZ Collective');
end;

procedure PreserveFile(Path: String);
var
  Backup: String;
begin
  if not FileExists(Path) or (BackupSources.IndexOf(Path) >= 0) then
    Exit;
  Backup := ExpandConstant('{tmp}\rollback-') + IntToStr(BackupSources.Count);
  if not FileCopy(Path, Backup, True) then
    RaiseException('Could not back up ' + Path + '. Close DRZ Collective and retry.');
  BackupSources.Add(Path);
  BackupCopies.Add(Backup);
end;

procedure PreservePayload;
begin
  if ExistingDirectory <> '' then
    PreserveFile(ExpandConstant(CurrentFileName));
end;

procedure DeinitializeSetup;
var
  I: Integer;
begin
  if BackupSources <> nil then begin
    if not InstallCommitted then
      for I := BackupSources.Count - 1 downto 0 do begin
        if FileCopy(BackupCopies[I], BackupSources[I], False) then
          Log('Restored ' + BackupSources[I])
        else
          Log('Could not restore ' + BackupSources[I]);
      end;
    BackupSources.Free;
    BackupCopies.Free;
  end;
  if FontPath <> '' then
    RemoveFontResourceEx(FontPath, FR_PRIVATE, 0);
end;

function NewText(Parent: TWinControl; Top: Integer; Caption: String): TNewStaticText;
begin
  Result := TNewStaticText.Create(WizardForm);
  Result.Parent := Parent;
  Result.Top := ScaleY(Top);
  Result.Width := Parent.ClientWidth;
  Result.AutoSize := False;
  Result.WordWrap := True;
  Result.Caption := Caption;
  Result.Font.Name := WizardForm.Font.Name;
  WizardForm.AdjustLabelHeight(Result);
end;

procedure LaunchApplication(Sender: TObject);
var
  ResultCode: Integer;
begin
  if Exec(ExpandConstant('{app}\AeStudio.exe'), '', ExpandConstant('{app}'),
          SW_SHOWNORMAL, ewNoWait, ResultCode) then
    WizardForm.NextButton.OnClick(WizardForm.NextButton)
  else begin
    Log('Launch failed: ' + SysErrorMessage(ResultCode));
    MsgBox('DRZ Collective could not open. ' + SysErrorMessage(ResultCode),
      mbError, MB_OK);
  end;
end;

procedure InitializeWizard;
begin
  if not WizardSilent then begin
    ExtractTemporaryFile('PlusJakartaSans-Regular.ttf');
    FontPath := ExpandConstant('{tmp}\PlusJakartaSans-Regular.ttf');
    if AddFontResourceEx(FontPath, FR_PRIVATE, 0) > 0 then
      WizardForm.Font.Name := FontFamily;
  end;

  WizardForm.WelcomeLabel1.Font.Name := WizardForm.Font.Name;
  WizardForm.WelcomeLabel2.Font.Name := WizardForm.Font.Name;
  WizardForm.PageNameLabel.Font.Name := WizardForm.Font.Name;
  WizardForm.PageDescriptionLabel.Font.Name := WizardForm.Font.Name;
  WizardForm.PageNameLabel.Height := ScaleY(22);
  WizardForm.PageDescriptionLabel.Top := WizardForm.PageNameLabel.Top + ScaleY(22);
  WizardForm.PageDescriptionLabel.Height := ScaleY(26);
  WizardForm.FinishedHeadingLabel.Font.Name := WizardForm.Font.Name;
  WizardForm.FinishedLabel.Font.Name := WizardForm.Font.Name;
  WizardForm.WelcomeLabel1.Height := ScaleY(36);
  WizardForm.WelcomeLabel2.Top := WizardForm.WelcomeLabel1.Top + ScaleY(44);
  WizardForm.FinishedHeadingLabel.Height := ScaleY(36);
  WizardForm.FinishedLabel.Top := WizardForm.FinishedHeadingLabel.Top + ScaleY(44);
  WizardForm.DirEdit.Font.Name := WizardForm.Font.Name;
  WizardForm.DirBrowseButton.Font.Name := WizardForm.Font.Name;
  WizardForm.NextButton.Font.Name := WizardForm.Font.Name;
  WizardForm.BackButton.Font.Name := WizardForm.Font.Name;
  WizardForm.CancelButton.Font.Name := WizardForm.Font.Name;
  WizardForm.WizardBitmapImage.Center := True;
  WizardForm.WizardBitmapImage2.Center := True;
  WizardForm.WizardSmallBitmapImage.Center := True;
  if IsDarkInstallMode then begin
    WizardForm.PageNameLabel.StyleElements := [seClient, seBorder];
    WizardForm.PageNameLabel.Font.Color := Lavender;
    WizardForm.WelcomeLabel1.StyleElements := [seClient, seBorder];
    WizardForm.WelcomeLabel1.Font.Color := Lavender;
    WizardForm.FinishedHeadingLabel.StyleElements := [seClient, seBorder];
    WizardForm.FinishedHeadingLabel.Font.Color := Lavender;
  end;

  WizardForm.SelectDirBitmapImage.Visible := False;
  WizardForm.SelectDirBrowseLabel.Visible := False;
  WizardForm.SelectDirLabel.Left := WizardForm.DirEdit.Left;
  WizardForm.SelectDirLabel.Top := ScaleY(12);
  WizardForm.SelectDirLabel.Width := WizardForm.DirEdit.Width;
  WizardForm.SelectDirLabel.Height := ScaleY(24);
  WizardForm.SelectDirLabel.Font.Name := WizardForm.Font.Name;
  WizardForm.DirEdit.Top := ScaleY(48);
  WizardForm.DirBrowseButton.Top := WizardForm.DirEdit.Top;
  WizardForm.DiskSpaceLabel.Height := ScaleY(20);
  WizardForm.DiskSpaceLabel.Top := WizardForm.SelectDirPage.ClientHeight - ScaleY(28);

  DesktopShortcut := TNewCheckBox.Create(WizardForm);
  DesktopShortcut.Parent := WizardForm.SelectDirPage;
  DesktopShortcut.SetBounds(WizardForm.DirEdit.Left, WizardForm.DirEdit.Top +
    WizardForm.DirEdit.Height + ScaleY(16), WizardForm.DirEdit.Width, ScaleY(24));
  DesktopShortcut.Caption := '&Create a desktop shortcut';
  DesktopShortcut.Checked := GetPreviousData('DesktopShortcut', 'yes') = 'yes';
  DesktopShortcut.Font.Name := WizardForm.Font.Name;

  DependencyPage := CreateCustomPage(wpSelectTasks, 'Dependency check',
    'Review the bundled runtime and optional integrations.');
  NewText(DependencyPage.Surface, 8, 'Python runtime    Included with setup');
  BlenderStatus := NewText(DependencyPage.Surface, 44, '');
  StudioStatus := NewText(DependencyPage.Surface, 80, '');
  NewText(DependencyPage.Surface, 124,
    'Blender and Roblox Studio are optional. You can configure their paths in the app after setup.');

  ProgressText := NewText(WizardForm.InstallingPage, 0, '0%');
  ProgressText.Top := WizardForm.ProgressGauge.Top + WizardForm.ProgressGauge.Height + ScaleY(10);
  ProgressText.Left := WizardForm.ProgressGauge.Left;
  ProgressText.Width := WizardForm.ProgressGauge.Width;

  LaunchButton := TNewButton.Create(WizardForm);
  LaunchButton.Parent := WizardForm;
  LaunchButton.Caption := '&Launch DRZ Collective';
  LaunchButton.Font.Name := WizardForm.Font.Name;
  LaunchButton.SetBounds(WizardForm.NextButton.Left - ScaleX(150), WizardForm.NextButton.Top,
    ScaleX(142), WizardForm.NextButton.Height);
  LaunchButton.Anchors := [akRight, akBottom];
  LaunchButton.OnClick := @LaunchApplication;
  LaunchButton.Visible := False;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := PageID = wpSelectTasks;
end;

function HasBlender: Boolean;
var
  Directory, Candidate: String;
  FindRec: TFindRec;
begin
  Candidate := GetEnv('AE_BLENDER_EXE');
  Result := (Candidate <> '') and FileExists(Candidate);
  Directory := ExpandConstant('{commonpf64}\Blender Foundation');
  if not Result and FindFirst(Directory + '\Blender *', FindRec) then
    try
      repeat
        Result := FileExists(Directory + '\' + FindRec.Name + '\blender.exe');
      until Result or not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
end;

function HasRobloxStudio: Boolean;
var
  Directory: String;
  FindRec: TFindRec;
begin
  Result := False;
  Directory := ExpandConstant('{localappdata}\Roblox\Versions');
  if FindFirst(Directory + '\version-*', FindRec) then
    try
      repeat
        Result := FileExists(Directory + '\' + FindRec.Name + '\RobloxStudioBeta.exe');
      until Result or not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
end;

function OptionalStatus(Found: Boolean): String;
begin
  if Found then Result := 'Detected'
  else Result := 'Not detected (optional)';
end;

procedure CurPageChanged(PageID: Integer);
var
  AnimationEnabled: Integer;
begin
  LaunchButton.Visible := (PageID = wpFinished) and not WizardSilent;
  if PageID = DependencyPage.ID then begin
    BlenderStatus.Caption := 'Blender    ' + OptionalStatus(HasBlender);
    StudioStatus.Caption := 'Roblox Studio    ' + OptionalStatus(HasRobloxStudio);
    WizardForm.NextButton.Caption := '&Install';
  end;
  if ((PageID = wpSelectDir) or (PageID = DependencyPage.ID) or (PageID = wpInstalling)) and
     not WizardSilent and not HighContrastActive and
     SystemParametersInfo(SPI_GETCLIENTAREAANIMATION, 0, AnimationEnabled, 0) and
     (AnimationEnabled <> 0) then begin
    WizardForm.PageNameLabel.Hide;
    AnimateWindow(WizardForm.PageNameLabel.Handle, 120, AW_SLIDE_FROM_LEFT);
    WizardForm.PageNameLabel.Show;
  end;
  if (PageID = wpSelectDir) and (ExistingDirectory <> '') then begin
    WizardForm.DirEdit.ReadOnly := True;
    WizardForm.DirBrowseButton.Enabled := False;
  end;
end;

function NextButtonClick(PageID: Integer): Boolean;
begin
  Result := True;
  if (PageID = DependencyPage.ID) and not WizardSilent then begin
    if DesktopShortcut.Checked then WizardSelectTasks('desktopicon')
    else WizardSelectTasks('!desktopicon');
  end;
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  if WizardIsTaskSelected('desktopicon') then
    SetPreviousData(PreviousDataKey, 'DesktopShortcut', 'yes')
  else
    SetPreviousData(PreviousDataKey, 'DesktopShortcut', 'no');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Directory: String;
  FindRec: TFindRec;
begin
  Result := '';
  Directory := RemoveBackslashUnlessRoot(ExpandFileName(WizardDirValue));
  if ExistingDirectory <> '' then begin
    if CompareText(Directory, ExistingDirectory) <> 0 then
      Result := 'Updates must use the existing installation folder. Uninstall the program first to change its location.';
  end else if FindFirst(AddBackslash(Directory) + '*', FindRec) then
    try
      repeat
        if (FindRec.Name <> '.') and (FindRec.Name <> '..') then begin
          Result := 'Choose a new or empty folder for DRZ Collective.';
          Break;
        end;
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
  if MaxProgress > 0 then
    ProgressText.Caption := IntToStr(Round(100.0 * CurProgress / MaxProgress)) + '%';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    Exit;
  InstallCommitted := True;
  if (ExistingDirectory <> '') and not WizardIsTaskSelected('desktopicon') then
    if not DeleteFile(ExpandConstant('{userdesktop}\DRZ Collective.lnk')) then
      Log('No desktop shortcut was removed.');
  if (LegacyDirectory <> '') and (CompareText(LegacyDirectory, WizardDirValue) = 0) then
    if RegDeleteKeyIncludingSubkeys(HKCU64, LegacyRegistryKey) then begin
      if not DeleteFile(AddBackslash(LegacyDirectory) + 'Uninstall.exe') then
        Log('Could not remove the old NSIS uninstaller from ' + LegacyDirectory);
    end else
      Log('Could not remove the old NSIS uninstall registration.');
end;
