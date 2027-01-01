#define MyAppName "Multi Backup Agent Preview"
#ifdef MB_RC3_SIGN
#define MyAppVersion "0.1.0-rc3-r654"
#else
#define MyAppVersion "0.1.0-r658"
#endif

[Setup]
#ifdef MB_RC3_SIGN
SignTool=mb
SignedUninstaller=yes
#endif
AppId={{7E07640E-5CA1-4C14-A185-EC702EE65CC7}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=Multi Backup project
DefaultDirName={autopf}\Multi Backup Agent Preview
DefaultGroupName={#MyAppName}
OutputDir=..\..\installers
OutputBaseFilename=multi-backup-agent-preview-windows-x64
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
LicenseFile=..\..\LICENSE
InfoBeforeFile=..\..\packaging\windows\privacy.txt
VersionInfoProductName=Multi Backup
#ifdef MB_RC3_SIGN
VersionInfoVersion=0.1.0.654
#else
VersionInfoVersion=0.1.0.658
VersionInfoProductVersion=0.1.0.658
VersionInfoProductTextVersion=0.1.0.658
#endif
#ifdef MB_EXTERNAL
SignedUninstaller=yes
SignedUninstallerDir={#MB_EXTERNAL}
#endif

[Files]
Source: "..\..\dist-agent-windows\LICENSE.age"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\Pillow-13.0.0.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\multi-backup-agent.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\age.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\age-keygen.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist-agent-windows\AGENT-README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Multi Backup Agent"; Filename: "{cmd}"; Parameters: "/k ""{app}\multi-backup-agent.exe"" --version"

[Run]
; Never auto-start unregistered agents.
