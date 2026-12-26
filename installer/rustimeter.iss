#ifndef AppVersion
  #error AppVersion is required
#endif
#ifndef SourceRoot
  #define SourceRoot "..\dist\Rustimeter-v" + AppVersion
#endif
#ifndef OutputRoot
  #define OutputRoot "..\dist"
#endif

[Setup]
AppId={{BA52E18A-78FD-47D8-A1BA-E52F3E153F65}
AppName=Rustimeter
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
AppPublisher=Nigiriidesalmon
AppPublisherURL=https://github.com/Nigiriidesalmon/Rustimeter
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DefaultDirName={localappdata}\Programs\Rustimeter
DisableProgramGroupPage=yes
SetupIconFile=..\assets\rustimeter.ico
UninstallDisplayIcon={app}\rustimeter.exe
OutputDir={#OutputRoot}
OutputBaseFilename=Rustimeter-Setup-v{#AppVersion}-win64
CloseApplications=yes
RestartApplications=yes
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "startmenu"; Description: "{cm:StartShortcut}"

[CustomMessages]
english.StartShortcut=Create a Start menu shortcut
spanish.StartShortcut=Crear un acceso directo en el menú Inicio

[Files]
Source: "{#SourceRoot}\rustimeter.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\README.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\LEEME.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\PAWNIO-MODULES-LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceRoot}\RUST-LIBRARY.html"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Rustimeter"; Filename: "{app}\rustimeter.exe"; Tasks: startmenu

[Run]
; A self-update exits before Restart Manager can register the running process.
Filename: "{app}\rustimeter.exe"; Flags: nowait; Check: IsSelfUpdate

[Code]
function IsSelfUpdate: Boolean;
begin
  Result := ExpandConstant('{param:RUSTIMETERUPDATE|0}') = '1';
end;
