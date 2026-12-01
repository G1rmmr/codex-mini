[Setup]
SetupIconFile=..\assets\codex-mini.ico
AppId=io.github.G1rmmr.codex-mini
AppName=Codex Mini
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Codex Mini
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\codex-mini.exe
Compression=lzma2
SolidCompression=yes

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Codex Mini"; Filename: "{app}\codex-mini.exe"; WorkingDir: "{userdocs}"
