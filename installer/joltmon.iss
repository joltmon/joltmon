; joltmon per-user installer. The test build has its own files, shortcuts and registry.
#define Repository "https://github.com/joltmon/joltmon"
#ifndef TestName
  #define Product "joltmon"
  #define Prior "LoadOwl"
  #define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#else
  #define Product TestName
  #define Prior TestName + "Prior"
  #define RunKey "Software\" + Product + "\Run"
#endif

[Setup]
AppId={#Product}
AppName={#Product}
AppVersion={#Version}
AppPublisher=Azad Shaikh
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases/latest
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoProductTextVersion={#Version}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DefaultDirName={localappdata}\Programs\{#Product}
UsePreviousAppDir=no
UsePreviousTasks=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
DisableStartupPrompt=yes
Uninstallable=not IsUpdate
UninstallDisplayIcon={app}\joltmon.exe
SetupIconFile=..\assets\joltmon\dark\joltmon.ico
WizardStyle=modern dynamic
WizardSizePercent=110,100
WizardSmallImageFile=..\assets\joltmon\dark\icons\64.png
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=joltmon
AppMutex=Local\{#Product}.SingleInstance
SetupMutex=Local\{#Product}.Setup
CloseApplications=no
RestartApplications=no

[Messages]
ButtonNext=&Install
WizardSelectTasks=Install joltmon
SelectTasksDesc=PC vitals at a glance.
SelectTasksLabel2=Track CPU, GPU and RAM usage, temperatures and network speeds.%nClick the widget for live graphs. Your readings stay on this PC.
SetupAppRunningError=Please choose Exit joltmon from the widget menu and confirm, then click OK to continue.

[Tasks]
Name: "startup"; GroupDescription: "{code:OptionsCaption}"; Description: "Start with Windows"; Check: StartByDefault
Name: "startup"; GroupDescription: "{code:OptionsCaption}"; Description: "Start with Windows"; Flags: unchecked; Check: not StartByDefault
Name: "daily"; GroupDescription: "{code:OptionsCaption}"; Description: "Check GitHub daily for updates"; Check: DailyChecksEnabled
Name: "daily"; GroupDescription: "{code:OptionsCaption}"; Description: "Check GitHub daily for updates"; Flags: unchecked; Check: not DailyChecksEnabled
Name: "desktop"; GroupDescription: "{code:OptionsCaption}"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#Payload}\joltmon.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\joltmon.exe.sha256"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[UninstallDelete]
Type: files; Name: "{app}\.update\apply.exe"
Type: files; Name: "{app}\.update\joltmon.exe"
Type: files; Name: "{app}\.update\joltmon-x64.update"
Type: dirifempty; Name: "{app}\.update"

[Icons]
Name: "{userprograms}\{#Product}"; Filename: "{app}\joltmon.exe"; WorkingDir: "{app}"; Check: not IsUpdate
Name: "{userdesktop}\{#Product}"; Filename: "{app}\joltmon.exe"; WorkingDir: "{app}"; Tasks: desktop; Check: not IsUpdate

[Registry]
Root: HKCU; Subkey: "Software\{#Product}\Updates"; ValueType: dword; ValueName: "Daily"; ValueData: "1"; Tasks: daily; Check: not IsUpdate
Root: HKCU; Subkey: "Software\{#Product}\Updates"; ValueType: dword; ValueName: "Daily"; ValueData: "0"; Tasks: not daily; Check: not IsUpdate
; Prevent the portable first-run logic from re-enabling an unchecked option.
Root: HKCU; Subkey: "Software\{#Product}"; ValueType: dword; ValueName: "StartupInitialized"; ValueData: "1"; Check: not IsUpdate
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "joltmon"; ValueData: """{app}\joltmon.exe"""; Tasks: startup; Check: not IsUpdate and StartupUnchanged
Root: HKCU; Subkey: "{#RunKey}"; ValueType: none; ValueName: "joltmon"; Flags: deletevalue; Tasks: not startup; Check: not IsUpdate and KnownStartupAndUnchanged

#ifndef TestName
[Run]
Filename: "{app}\joltmon.exe"; WorkingDir: "{app}"; Flags: nowait skipifsilent
#endif

[Code]
var
  PreviousCommand, PriorCommand: String;
  ImportProfile, PriorStartup: Boolean;
  HadStartup, KnownStartup, HadProfile, HadInstaller: Boolean;

{ Supervised updates replace only the four existing payload files.
  The supervisor updates DisplayVersion once the new app is responsive. }
function IsUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:joltmonUPDATE|0}') = '1');
end;

{ joltmon writes one quoted path with no arguments. A browser may have
  renamed the download to e.g. joltmon (2).exe. Never run the old path. }
function IsStartupCommand(Command, Base: String): Boolean;
var
  Path, Name, Number: String;
  I: Integer;
begin
  Result := False;
  Path := RemoveQuotes(Trim(Command));
  if (Pos('"', Path) <> 0) or (ExtractFileDrive(Path) = '') or
     (Pos('.exe ', Lowercase(Path)) <> 0) then Exit;
  Name := Lowercase(ExtractFileName(Path));
  if Name = Base + '.exe' then begin
    Result := True;
    Exit;
  end;
  if (Copy(Name, 1, 9) <> Base + ' (') or
     (Copy(Name, Length(Name) - 4, 5) <> ').exe') then Exit;
  Number := Copy(Name, 10, Length(Name) - 14);
  for I := 1 to Length(Number) do
    if Pos(Number[I], '0123456789') = 0 then Exit;
  Result := Length(Number) > 0;
end;

{ Copy the previous per-user profile only into a newly created key. }
function RegCreateKeyEx(Root: LongWord; Subkey: String; Reserved, ClassName, Options,
  Access, Security: LongWord; var Key, Disposition: LongWord): LongInt;
  external 'RegCreateKeyExW@advapi32.dll stdcall';
function RegCopyTree(Root: LongWord; Subkey: String; Key: LongWord): LongInt;
  external 'RegCopyTreeW@advapi32.dll stdcall';
function RegCloseKey(Key: LongWord): LongInt;
  external 'RegCloseKey@advapi32.dll stdcall';

procedure CurStepChanged(Step: TSetupStep);
var
  Key, Disposition, Status: LongWord;
  Current: String;
begin
  if not ImportProfile then Exit;
  if Step = ssInstall then begin
    if RegCreateKeyEx(HKCU, 'Software\{#Product}', 0, 0, 0, $F003F, 0, Key, Disposition) <> 0 then
      RaiseException('Cannot open the joltmon profile.');
    try
      if Disposition <> 1 then RaiseException('Profile changed. Restart setup.');
      Status := RegCopyTree(HKCU, 'Software\{#Prior}', Key);
      if Status <> 0 then
        RaiseException('Could not copy preferences. The original profile is unchanged. ' + SysErrorMessage(Status));
    finally
      RegCloseKey(Key);
    end;
  end;
  if (Step = ssPostInstall) and PriorStartup and
      RegQueryStringValue(HKCU, '{#RunKey}', '{#Prior}', Current) and
      (Current = PriorCommand) and
      RegQueryStringValue(HKCU, '{#RunKey}', 'joltmon', Current) and
      (Current = '"' + ExpandConstant('{app}\joltmon.exe') + '"') then
    RegDeleteValue(HKCU, '{#RunKey}', '{#Prior}');
end;

function InitializeSetup: Boolean;
begin
  ImportProfile := not IsUpdate and not RegKeyExists(HKCU, 'Software\{#Product}') and
    RegKeyExists(HKCU, 'Software\{#Prior}');
  PriorStartup := ImportProfile and RegQueryStringValue(HKCU, '{#RunKey}', '{#Prior}', PriorCommand)
    and IsStartupCommand(PriorCommand, 'loadowl');
  HadProfile := ImportProfile or RegValueExists(HKCU, 'Software\{#Product}', 'StartupInitialized') or
    RegKeyExists(HKCU, 'Software\{#Product}\Widget');
  HadInstaller := RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Product}_is1');
  HadStartup := RegValueExists(HKCU, '{#RunKey}', 'joltmon');
  KnownStartup := RegQueryStringValue(HKCU, '{#RunKey}', 'joltmon', PreviousCommand) and
    IsStartupCommand(PreviousCommand, 'joltmon');
  Result := True;
end;

function OptionsCaption(Param: String): String;
begin
  if ImportProfile then
    Result := 'Copy previous settings. Enable startup to move sign-in to joltmon.'
  else if HadStartup and not KnownStartup then
    Result := 'Custom startup command found. Check startup to replace it.'
  else if KnownStartup and
    (CompareText(RemoveQuotes(Trim(PreviousCommand)), ExpandConstant('{app}\joltmon.exe')) <> 0) then
    Result := 'Portable copy found. Choose whether to start this copy at sign-in.'
  else if HadProfile and not HadInstaller then
    Result := 'Your existing joltmon settings will carry over.'
  else
    Result := 'Installation options';
end;

function DailyChecksEnabled: Boolean;
var
  Daily: Cardinal;
begin
  if ImportProfile then
    Result := RegQueryDWordValue(HKCU, 'Software\{#Prior}\Updates', 'Daily', Daily) and (Daily = 1)
  else
    Result := RegQueryDWordValue(HKCU, 'Software\{#Product}\Updates', 'Daily', Daily) and (Daily = 1);
end;

function StartByDefault: Boolean;
begin
  Result := (PriorStartup and not HadStartup) or KnownStartup or (not HadStartup and not HadProfile and not HadInstaller);
end;

{ A change made while the wizard was open takes precedence. }
function StartupUnchanged: Boolean;
var
  Current: String;
begin
  if HadStartup then
    Result := RegQueryStringValue(HKCU, '{#RunKey}', 'joltmon', Current) and
      (Current = PreviousCommand)
  else
    Result := not RegValueExists(HKCU, '{#RunKey}', 'joltmon');
end;

function KnownStartupAndUnchanged: Boolean;
begin
  Result := KnownStartup and StartupUnchanged;
end;
procedure OpenRepository(Sender: TObject; const Link: string; LinkType: TSysLinkType);
var
  ErrorCode: Integer;
begin
  if (LinkType = sltURL) and (Link = '{#Repository}') then
    if not ShellExecAsOriginalUser('open', Link, '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode) then
      MsgBox('Open {#Repository} in your browser.', mbInformation, MB_OK);
end;

procedure InitializeWizard;
var
  Credit: TNewLinkLabel;
  Margin, IconSize: Integer;
begin
  { Keep the bolt inside the header with equal vertical padding at any DPI. }
  WizardForm.ClientHeight := WizardForm.ClientHeight - ScaleY(52);
  Margin := WizardForm.PageDescriptionLabel.Left;
  IconSize := WizardForm.MainPanel.ClientHeight - 2 * ScaleY(12);
  with WizardForm.WizardSmallBitmapImage do
  begin
    Width := IconSize;
    Height := IconSize;
    Top := ScaleY(12);
    Left := WizardForm.MainPanel.ClientWidth - Margin - Width;
  end;

  with WizardForm.PageNameLabel do
  begin
    Left := Margin;
    Width := WizardForm.WizardSmallBitmapImage.Left - Left - ScaleX(12);
    Font.Size := Font.Size + 3;
    AdjustHeight;
  end;
  WizardForm.PageDescriptionLabel.Width := WizardForm.PageNameLabel.Width;
  WizardForm.PageDescriptionLabel.Top :=
    WizardForm.PageNameLabel.Top + WizardForm.PageNameLabel.Height + ScaleY(2);

  Credit := TNewLinkLabel.Create(WizardForm);
  Credit.AutoSize := False;
  Credit.Parent := WizardForm.SelectTasksPage;
  Credit.UseVisualStyle := HighContrastActive;
  Credit.Caption := 'Created by Azad Shaikh    |    <a href="{#Repository}">Explore joltmon on GitHub</a>';
  Credit.OnLinkClick := @OpenRepository;
  Credit.TabStop := True;
  Credit.Left := WizardForm.SelectTasksLabel.Left;
  Credit.Width := WizardForm.SelectTasksLabel.Width;
  Credit.AdjustHeight;
  Credit.Top := WizardForm.SelectTasksPage.ClientHeight - Credit.Height - ScaleY(6);
  WizardForm.TasksList.Height := Credit.Top - WizardForm.TasksList.Top - ScaleY(10);
end;

procedure RemoveOwnedStartup;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, '{#RunKey}', 'joltmon', Command) and
     (CompareText(RemoveQuotes(Trim(Command)), ExpandConstant('{app}\joltmon.exe')) = 0) then
    RegDeleteValue(HKCU, '{#RunKey}', 'joltmon');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemoveOwnedStartup;
end;
