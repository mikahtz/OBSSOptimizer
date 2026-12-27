#define MyAppName "OBSSOptimizer"
#define MyAppVersion "0.1"
#define MyAppPublisher "mikahtz · SSuite"
#define MyAppURL "https://github.com/mikahtz/OBSSOptimizer"

[Setup]
AppId={{C3A7E912-4F58-4B19-9D2A-7E6B1C40F832}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL=https://github.com/mikahtz/OBSSOptimizer/issues
DefaultDirName={localappdata}\Programs\OBSSOptimizer
DefaultGroupName=SSuite\OBSSOptimizer
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=OBSSOptimizer-setup-v{#MyAppVersion}
SetupIconFile=..\assets\obss.ico
UninstallDisplayIcon={app}\OBSSOptimizer.exe
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
CloseApplications=yes
WizardStyle=modern

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\OBSSOptimizer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OBSSOptimizer"; Filename: "{app}\OBSSOptimizer.exe"
Name: "{autodesktop}\OBSSOptimizer"; Filename: "{app}\OBSSOptimizer.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\OBSSOptimizer.exe"; Description: "{cm:LaunchProgram,OBSSOptimizer}"; Flags: nowait postinstall skipifsilent

[Messages]
spanish.FinishedLabel=OBSSOptimizer v{#MyAppVersion} se ha instalado correctamente.%n%nPuedes abrirlo desde el menú Inicio o el Escritorio para escanear y optimizar OBS Studio y los ajustes de Windows.
english.FinishedLabel=OBSSOptimizer v{#MyAppVersion} has been installed successfully.%n%nLaunch it from the Start Menu or Desktop to scan and optimize OBS Studio and Windows settings.
