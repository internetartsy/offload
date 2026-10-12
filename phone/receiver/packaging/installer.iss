; Windows installer for Offload Receiver (Inno Setup 6).
;   iscc packaging\installer.iss          -> dist\Offload-Receiver-Setup.exe
; build.bat runs this when Inno Setup's iscc.exe is installed; otherwise it
; only makes dist\Offload-Receiver-windows.zip.

#define AppName "Offload Receiver"
#define AppExe "Offload Receiver.exe"
#define AppVersion Trim(FileRead(FileOpen("..\VERSION")))

[Setup]
AppId={{B2C9A0E3-55D4-4E1B-8C7A-2A3D9E61F0B7}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Offload
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=Offload-Receiver-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#AppExe}

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"

[Files]
Source: "..\dist\{#AppName}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Open {#AppName}"; Flags: nowait postinstall skipifsilent
