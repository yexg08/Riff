; instalador de Riff (Inno Setup 6) sin permisos de administrador
; basado en el de Spotifast (MIT) y el flujo de GitHub lo compila asi
;   iscc /DVersion=numero /DBinary=ejecutable /DOutputDir=carpeta riff-iss

#ifndef Version
  #error falta Version
#endif
#ifndef Binary
  #error falta Binary
#endif
#ifndef OutputDir
  #error falta OutputDir
#endif

[Setup]
; no cambiar nunca (asi Windows sabe que es una actualizacion)
AppId={{81D6292A-A312-4267-A4AC-FA0FD7CA2875}
AppName=Riff
AppVersion={#Version}
AppVerName=Riff {#Version}
AppPublisher=yexg08
AppPublisherURL=https://github.com/yexg08/Riff
AppSupportURL=https://github.com/yexg08/Riff/issues
AppUpdatesURL=https://github.com/yexg08/Riff/releases
DefaultDirName={localappdata}\Programs\Riff
DefaultGroupName=Riff
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile=..\..\LICENSE
OutputDir={#OutputDir}
; el actualizador de la app busca justo este nombre
OutputBaseFilename=riff-v{#Version}-x86_64-pc-windows-msvc-setup
SetupIconFile=..\..\assets\app\riff.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
UninstallDisplayIcon={app}\riff.exe
VersionInfoVersion={#Version}.0

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Binary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
; con esta marca la app sabe que puede actualizarse sola
Source: "riff-installer.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Riff"; Filename: "{app}\riff.exe"
Name: "{autodesktop}\Riff"; Filename: "{app}\riff.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\riff.exe"; Description: "{cm:LaunchProgram,Riff}"; Flags: nowait postinstall skipifsilent
