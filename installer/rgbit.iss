; RGBit Windows x64 Installer (Inno Setup 6)
; Standalone RGB, peripheral, and cooling controller

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

#ifndef StageDir
  #define StageDir "..\target\stage\RGBit"
#endif

#ifndef OutputDirPath
  #define OutputDirPath "..\dist"
#endif

[Setup]
AppId={{4E2B71C8-9A6D-4F12-8C35-2F7D6E1B9A04}
AppName=RGBit
AppVersion={#AppVersion}
AppVerName=RGBit {#AppVersion}
AppPublisher=jokwa135
AppPublisherURL=https://github.com/jokwa135/RGBit
AppSupportURL=https://github.com/jokwa135/RGBit/issues
AppUpdatesURL=https://github.com/jokwa135/RGBit/releases
DefaultDirName={autopf}\RGBit
DefaultGroupName=RGBit
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDirPath}
OutputBaseFilename=RGBit-{#AppVersion}-windows-x64-setup
SetupIconFile=..\assets\rgbit.ico
UninstallDisplayIcon={app}\rgbit.exe
LicenseFile=..\LICENSE
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
CloseApplicationsFilter=rgbit.exe,rgbit-ir.exe
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked
Name: "autostart"; Description: "Start RGBit automatically with Windows"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\RGBit"; Filename: "{app}\rgbit.exe"; IconFilename: "{app}\rgbit.ico"
Name: "{group}\RGBit Remote"; Filename: "{app}\rgbit-ir.exe"; IconFilename: "{app}\rgbit.ico"
Name: "{autodesktop}\RGBit"; Filename: "{app}\rgbit.exe"; IconFilename: "{app}\rgbit.ico"; Tasks: desktopicon

[Run]
Filename: "schtasks.exe"; Parameters: "/Create /TN ""RGBit"" /SC ONLOGON /RL HIGHEST /F /TR ""\""{app}\rgbit.exe\"" --tray"""; Flags: runhidden; Tasks: autostart
Filename: "{app}\rgbit.exe"; Description: "Launch RGBit"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/IM rgbit.exe /F"; Flags: runhidden; RunOnceId: "StopRGBit"
Filename: "taskkill.exe"; Parameters: "/IM rgbit-ir.exe /F"; Flags: runhidden; RunOnceId: "StopRGBitRemote"
Filename: "schtasks.exe"; Parameters: "/Delete /TN ""RGBit"" /F"; Flags: runhidden; RunOnceId: "RemoveRGBitTask"
