; Parget Inno Setup 6 installer (unsigned per-user setup EXE).
; Build with:
;   ISCC.exe /DAppVersion=0.3.0 /DBinDir=..\..\target\x86_64-pc-windows-msvc\release /DRepoRoot=..\.. /DArchMode=x64compatible /DOutputBase=Parget-Setup-x64 packaging\inno\Parget.iss

#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif
#ifndef RepoRoot
  #define RepoRoot "..\.."
#endif
#ifndef ArchMode
  #define ArchMode "x64compatible"
#endif
#ifndef OutputBase
  #define OutputBase "Parget-Setup-x64"
#endif

[Setup]
AppId={{6F1B4A8E-2D9C-4E7A-8B3F-1C5E9A2D4F60}
AppName=Parget
AppVersion={#AppVersion}
AppPublisher=GerStudio
AppPublisherURL=https://github.com/dcryptoniun/parget
AppSupportURL=https://github.com/dcryptoniun/parget/issues
AppUpdatesURL=https://github.com/dcryptoniun/parget/releases
DefaultDirName={localappdata}\mayank.parget
DefaultGroupName=Parget
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#RepoRoot}\dist
OutputBaseFilename={#OutputBase}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed={#ArchMode}
ArchitecturesInstallIn64BitMode={#ArchMode}
ChangesAssociations=yes
UninstallDisplayName=Parget (com.mayank.parget)
UninstallDisplayIcon={app}\parget-hub.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Shortcuts:"
Name: "startup"; Description: "Start Parget automatically when &Windows starts"; GroupDescription: "Startup:"
Name: "fileassoc"; Description: "Register .pgskin, .pgwall, .pgtheme, .pgplug, and .pgpack &file associations"; GroupDescription: "System integration:"

[Files]
Source: "{#BinDir}\parget-hub.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\parget.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\worker-wallpaper.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\parget-saver.exe"; DestDir: "{app}"; DestName: "parget-saver.scr"; Flags: ignoreversion
Source: "{#RepoRoot}\assets\parget.svg"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\locales\*"; DestDir: "{app}\locales"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Parget\Parget"; Filename: "{app}\parget-hub.exe"; WorkingDir: "{app}"
Name: "{autoprograms}\Parget\Uninstall Parget"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Parget"; Filename: "{app}\parget-hub.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
; Auto-start on user login
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Parget"; ValueData: """{app}\parget-hub.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

; .pg* native Parget bundle associations (ProgID: mayank.parget.*)
Root: HKCU; Subkey: "Software\Classes\.pgskin"; ValueType: string; ValueName: ""; ValueData: "mayank.parget.pgskin"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgskin"; ValueType: string; ValueName: ""; ValueData: "Parget Widget Skin Pack"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgskin\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\parget-hub.exe"" --install ""%1"""; Tasks: fileassoc

Root: HKCU; Subkey: "Software\Classes\.pgwall"; ValueType: string; ValueName: ""; ValueData: "mayank.parget.pgwall"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgwall"; ValueType: string; ValueName: ""; ValueData: "Parget Live Wallpaper Bundle"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgwall\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\parget-hub.exe"" --install ""%1"""; Tasks: fileassoc

Root: HKCU; Subkey: "Software\Classes\.pgtheme"; ValueType: string; ValueName: ""; ValueData: "mayank.parget.pgtheme"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgtheme"; ValueType: string; ValueName: ""; ValueData: "Parget Theme"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgtheme\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\parget-hub.exe"" --install ""%1"""; Tasks: fileassoc

Root: HKCU; Subkey: "Software\Classes\.pgplug"; ValueType: string; ValueName: ""; ValueData: "mayank.parget.pgplug"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgplug"; ValueType: string; ValueName: ""; ValueData: "Parget Sandboxed Plugin"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgplug\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\parget-hub.exe"" --install ""%1"""; Tasks: fileassoc

Root: HKCU; Subkey: "Software\Classes\.pgpack"; ValueType: string; ValueName: ""; ValueData: "mayank.parget.pgpack"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgpack"; ValueType: string; ValueName: ""; ValueData: "Parget All-in-One Suite Pack"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKCU; Subkey: "Software\Classes\mayank.parget.pgpack\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\parget-hub.exe"" --install ""%1"""; Tasks: fileassoc

[Run]
Filename: "{app}\parget-hub.exe"; Description: "Launch Parget now"; Flags: nowait postinstall skipifsilent
