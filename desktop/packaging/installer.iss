; Windows installer for Offload (Inno Setup 6).
;   iscc packaging\installer.iss          -> dist\Offload-Setup.exe
; build.bat runs this when Inno Setup's iscc.exe is installed; otherwise it
; only makes dist\Offload-windows.zip.

#define AppName "Offload"
#define AppExe "Offload.exe"
#define AppVersion Trim(FileRead(FileOpen("..\VERSION")))

[Setup]
AppId={{6F1E2D74-0FB1-4C51-9A57-0FF10ADDE5C1}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Offload
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename={#AppName}-Setup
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
