#define AppVersion "0.1.1"
#define Exe "netspeed.exe"

[Setup]
AppId={{9BC69C02-3BC2-442E-B309-D818A5E66EBB}
AppName=NetSpeed
AppVersion={#AppVersion}
AppPublisher=NetSpeed
AppPublisherURL=https://github.com/ahmadhss9/NetSpeed
DefaultDirName={localappdata}\Programs\NetSpeed
DefaultGroupName=NetSpeed
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.14393
SetupIconFile=..\assets\netspeed.ico
UninstallDisplayIcon={app}\netspeed.ico
OutputDir=..\dist
OutputBaseFilename=NetSpeed-Setup-{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
AppMutex=NetSpeed.9BC69C02-3BC2-442E-B309-D818A5E66EBB

[Tasks]
Name: "autostart"; Description: "Start NetSpeed when I sign in"; GroupDescription: "Startup"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\netspeed.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\NetSpeed"; Filename: "{app}\{#Exe}"; IconFilename: "{app}\netspeed.ico"
Name: "{autoprograms}\NetSpeed Settings"; Filename: "{app}\{#Exe}"; Parameters: "--settings"; IconFilename: "{app}\netspeed.ico"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "NetSpeed"; ValueData: """{app}\{#Exe}"" --startup"; Tasks: autostart; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "NetSpeed"; Tasks: not autostart; Flags: deletevalue

[Run]
Filename: "{app}\{#Exe}"; Description: "Launch NetSpeed"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{localappdata}\NetSpeed\settings.json"
Type: files; Name: "{localappdata}\NetSpeed\position"
Type: files; Name: "{localappdata}\NetSpeed\position.json"
Type: files; Name: "{localappdata}\NetSpeed\session.json"
Type: files; Name: "{localappdata}\NetSpeed\previous-session.json"
Type: files; Name: "{localappdata}\NetSpeed\settings.tmp"
Type: files; Name: "{localappdata}\NetSpeed\position.tmp"
Type: files; Name: "{localappdata}\NetSpeed\session.tmp"
Type: files; Name: "{localappdata}\NetSpeed\previous-session.tmp"
Type: dirifempty; Name: "{localappdata}\NetSpeed"

[Code]
procedure InitializeWizard();
begin
  if RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{9BC69C02-3BC2-442E-B309-D818A5E66EBB}_is1') then
  begin
    if RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'NetSpeed') then
      WizardSelectTasks('autostart')
    else
      WizardSelectTasks('!autostart');
  end;
end;

