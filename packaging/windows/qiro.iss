; Qiro's Windows installer (Inno Setup 6): a per-user install, no
; administrator rights, into the same folder the one-line installer uses
; (%LOCALAPPDATA%\Programs\Qiro), with a Start menu shortcut and a Settings >
; Apps entry. The Chocolatey package installs this file. docs/decisions/distribution-channels.md
;
;   iscc /DVersion=2026.1103.4940 /DPackage=dist\windows\qiro-windows-x86_64 ^
;        /DOutputDir=dist\windows packaging\windows\qiro.iss

#ifndef Version
  #error Pass /DVersion=YEAR.MONTHDAY.COMMITS
#endif
#ifndef Package
  #error Pass /DPackage=<the unpacked qiro-windows-x86_64 folder>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
; Inno keeps its uninstall entry under "Qiro_is1". The one-line installer's
; own "Qiro" entry is removed below, so Settings > Apps lists Qiro once.
AppId=Qiro
AppName=Qiro
AppVersion={#Version}
AppVerName=Qiro {#Version}
AppPublisher=Qiro (open source)
AppPublisherURL=https://github.com/kotikdetka/Qiro
AppSupportURL=https://github.com/kotikdetka/Qiro/issues
AppUpdatesURL=https://github.com/kotikdetka/Qiro/releases
AppCopyright=Copyright (c) 2026 kotikdetka
VersionInfoVersion={#Version}
VersionInfoProductName=Qiro
VersionInfoDescription=Qiro installer
PrivilegesRequired=lowest
DefaultDirName={userpf}\Qiro
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\..\assets\icons\Qiro.ico
UninstallDisplayIcon={app}\qiro.exe
UninstallDisplayName=Qiro
; Qiro updates itself in place file by file, which leaves unins000.exe alone.
CloseApplications=force
RestartApplications=no
Compression=lzma2/ultra64
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=qiro-windows-x86_64-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Package}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The AppUserModelID matches the one Qiro's notifications use (src/main.rs).
Name: "{userprograms}\Qiro"; Filename: "{app}\qiro.exe"; WorkingDir: "{app}"; AppUserModelID: "org.kotikdetka.qiro"; Comment: "Qiro, a Telegram client"
Name: "{userdesktop}\Qiro"; Filename: "{app}\qiro.exe"; WorkingDir: "{app}"; AppUserModelID: "org.kotikdetka.qiro"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\Qiro"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\org.kotikdetka.qiro"; ValueType: none; Flags: uninsdeletekey

[Run]
Filename: "{app}\qiro.exe"; Description: "{cm:LaunchProgram,Qiro}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\qiro.exe"; Parameters: "--quit"; Flags: runhidden waituntilterminated; RunOnceId: "QuitQiro"

[UninstallDelete]
; Files Qiro's own updates leave behind (*.old, the update staging folder).
Type: filesandordirs; Name: "{app}"

[Code]
// Qiro writes the tg: link handler and the start-at-login entry itself
// (Settings); remove them only when they still point at this install.
procedure RemoveIfOurs(const Key, Name: String);
var
  Value: String;
begin
  if RegQueryStringValue(HKCU, Key, Name, Value) and
     (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Value)) > 0) then
  begin
    if Name = '' then
      RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\tg')
    else
      RegDeleteValue(HKCU, Key, Name);
  end;
end;

// The entry in Windows' "Default apps" (src/link_handler.rs).
procedure RemoveDefaultAppIfOurs;
var
  Value: String;
begin
  if RegQueryStringValue(HKCU, 'Software\Classes\qiro.tg\shell\open\command', '', Value) and
     (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Value)) > 0) then
  begin
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'Qiro');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Qiro\Capabilities');
    RegDeleteKeyIfEmpty(HKCU, 'Software\Qiro');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\qiro.tg');
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveIfOurs('Software\Classes\tg\shell\open\command', '');
    RemoveDefaultAppIfOurs;
    RemoveIfOurs('Software\Microsoft\Windows\CurrentVersion\Run', 'Qiro');
  end;
end;
