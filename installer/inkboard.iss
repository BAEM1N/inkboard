; Inkboard 설치 스크립트 (Inno Setup 6)
; 빌드: installer\build.ps1

#define AppName "Inkboard"
#ifndef AppVersion
  #define AppVersion "1.1.0"
#endif
#define Stage "..\dist\stage"

[Setup]
AppId={{8C1D5E2A-7B4F-4E21-9A3C-DD0CA1E70001}
AppName={#AppName}
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}.0
AppVerName={#AppName} {#AppVersion}
AppPublisher=Inkboard
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; 관리자 권한 없이 사용자 계정에 설치 (필요하면 모든 사용자 설치도 선택 가능)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=Inkboard_Setup_{#AppVersion}
SetupIconFile=..\assets\inkboard.ico
UninstallDisplayIcon={app}\Inkboard.exe
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; 실행 중이면 닫고 설치/제거
CloseApplications=force
AppMutex=Local\InkboardSingleInstance

[Languages]
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "바탕화면에 바로가기 만들기"; GroupDescription: "바로가기:"
Name: "startup"; Description: "Windows 시작 시 Inkboard 자동 실행"; GroupDescription: "시작:"; Flags: unchecked

[Files]
Source: "{#Stage}\Inkboard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\Inkboard.exe"
Name: "{group}\{#AppName} 제거"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\Inkboard.exe"; Tasks: desktopicon

[Registry]
; 시작 시 자동 실행
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Inkboard"; ValueData: """{app}\Inkboard.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\Inkboard.exe"; Description: "Inkboard 실행"; Flags: nowait postinstall skipifsilent

