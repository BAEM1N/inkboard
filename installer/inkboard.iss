; Inkboard 설치 스크립트 (Inno Setup 6)
; 빌드: installer\build.ps1

#ifndef AppName
  #define AppName "Inkboard"
  #define Guid "8C1D5E2A-7B4F-4E21-9A3C-DD0CA1E70001"
  #define Mutexes "Local\InkboardSingleInstance,Local\InkboardPdfViewer"
  #define Menu "{group}"
  #define Desktop "{autodesktop}"
#endif
#ifndef AppVersion
  #error 버전은 installer\build.ps1이 Cargo.toml에서 읽어 넘긴다
#endif
#ifndef Stage
  #define Stage "..\dist\stage"
#endif

[Setup]
AppId={{{#Guid}}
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
MinVersion=10.0.19041
OutputDir=..\dist
OutputBaseFilename=Inkboard_Setup_{#AppVersion}
SetupIconFile=..\assets\inkboard.ico
UninstallDisplayIcon={app}\Inkboard.exe
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dynamic
; Windows 언어가 한국어나 영어면 묻지 않는다
ShowLanguageDialog=auto
; 켜져 있는 앱은 아래 CloseApp이 저장하게 하고 닫는다
CloseApplications=force
RestartApplications=no
SetupMutex={#AppName}Setup
; 임시 폴더를 연결 폴더로 옮겨 둔 PC에서는 이 보호가 설치를 막는다(오류 448).
; 누구나 쓸 수 있는 폴더(ProgramData 등)는 쓰지 않으므로 끈다
RedirectionGuard=no

[Languages]
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startup"; Description: "{cm:Startup}"; GroupDescription: "{cm:StartupGroup}"; Flags: unchecked

[Files]
Source: "{#Stage}\Inkboard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; 다시 설치하면서 체크를 푼 바로가기는 지운다
Type: files; Name: "{#Desktop}\{#AppName}.lnk"; Tasks: not desktopicon

[Icons]
Name: "{#Menu}\{#AppName}"; Filename: "{app}\Inkboard.exe"
Name: "{#Menu}\{cm:Remove}"; Filename: "{uninstallexe}"
; 업데이트할 때 사용자가 지운 바로가기를 되살리지 않는다
Name: "{#Desktop}\{#AppName}"; Filename: "{app}\Inkboard.exe"; Tasks: desktopicon; Check: WantIcon

[Registry]
; 시작 시 자동 실행. 다시 설치하면서 체크를 풀면 끈다
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "{#AppName}"; Flags: deletevalue; Tasks: not startup
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#AppName}"; ValueData: """{app}\Inkboard.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\Inkboard.exe"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
; 조용히 설치할 때는 켜져 있던 경우에만 다시 켠다
Filename: "{app}\Inkboard.exe"; Flags: nowait skipifnotsilent runasoriginaluser; Check: WasRunning

[CustomMessages]
korean.Update=업데이트
english.Update=Update
korean.UpdateTitle=Inkboard 업데이트
english.UpdateTitle=Update Inkboard
korean.UpdateReady=업데이트를 누르면 바로 시작합니다.
english.UpdateReady=Click Update to start.
korean.UpdateFrom=%1 버전을 %2 버전으로 업데이트합니다.
english.UpdateFrom=Version %1 will be updated to %2.
korean.Reinstall=%1 버전을 다시 설치합니다.
english.Reinstall=Version %1 will be reinstalled.
korean.Kept=설정과 PDF 판서는 그대로 남습니다.
english.Kept=Your settings and PDF notes will be kept.
korean.WillClose=Inkboard가 켜져 있어 자동으로 닫습니다.%nPDF 판서는 저장되지만 일반 화면 판서는 사라집니다.%n필요하면 먼저 캡처하세요.
english.WillClose=Inkboard is running and will be closed.%nPDF notes are saved, but ink on the normal screen is not.%nCapture it first if you need it.
korean.StillOpen=Inkboard를 닫지 못했습니다. Inkboard에 뜬 알림을 확인하고 직접 종료한 뒤 다시 설치하세요.
english.StillOpen=Inkboard could not be closed. Check the message in Inkboard, exit it yourself, and run Setup again.
korean.Startup=Windows 시작 시 Inkboard 자동 실행
english.Startup=Start Inkboard when Windows starts
korean.StartupGroup=시작:
english.StartupGroup=Startup:
korean.Remove=Inkboard 제거
english.Remove=Uninstall Inkboard
korean.Newer=더 새로운 %1 버전이 이미 설치되어 있습니다. %2 버전으로 되돌릴까요?
english.Newer=A newer version (%1) is already installed. Replace it with version %2?

[Code]
var
  Old: String; { 설치되어 있던 버전. 없으면 빈 글 }
  Newer: Integer; { 새 버전이 더 높으면 1, 같으면 0, 낮으면 -1 }
  HadIcon, Running: Boolean;

function AppOpen: Boolean;
begin
  Result := CheckForMutexes('{#Mutexes}');
end;

{ 닫으라는 신호를 보내 앱이 PDF 판서를 저장하고 스스로 끝나게 한다. 예전 버전도 알아듣는다.
  저장하지 못한 판서가 있으면 앱이 닫히지 않고 알리므로, 신호는 한 번만 보내고 기다린다 }
function CloseApp: Boolean;
var
  Wnd: HWND;
  I: Integer;
begin
  if AppOpen then begin
    Wnd := FindWindowByClassName('InkboardPdf');
    if Wnd <> 0 then PostMessage(Wnd, $0010 { WM_CLOSE }, 0, 0);
    Wnd := FindWindowByClassName('InkboardToolbar');
    if Wnd <> 0 then PostMessage(Wnd, $0010, 0, 0);
    for I := 1 to 200 do begin
      if not AppOpen then break;
      Sleep(100);
    end;
  end;
  Result := not AppOpen;
end;

function Updating: Boolean;
begin
  Result := Old <> '';
end;

function WantIcon: Boolean;
begin
  Result := HadIcon or not Updating or (Newer <= 0);
end;

function WasRunning: Boolean;
begin
  Result := Running;
end;

function InitializeSetup: Boolean;
var
  Was, Now: Int64;
begin
  Result := True;
  if not RegQueryStringValue(HKA, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#Guid}}_is1', 'DisplayVersion', Old) then Old := '';
  if not Updating then exit;
  if StrToVersion(Old, Was) and StrToVersion('{#AppVersion}', Now) then Newer := ComparePackedVersion(Now, Was) else Newer := 1;
  if Newer < 0 then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('Newer'), [Old, '{#AppVersion}']), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

{ 업데이트할 때는 지난번에 고른 대로 설치하고 다시 묻지 않는다. 같은 버전을 다시 설치하면 고칠 수 있다 }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectTasks) and Updating and (Newer > 0);
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  if Updating then begin
    if Newer = 0 then Result := FmtMessage(CustomMessage('Reinstall'), [Old])
    else Result := FmtMessage(CustomMessage('UpdateFrom'), [Old, '{#AppVersion}']);
    Result := Result + NewLine + CustomMessage('Kept');
  end else Result := MemoDirInfo;
  if AppOpen then Result := Result + NewLine + NewLine + CustomMessage('WillClose');
  if MemoTasksInfo <> '' then Result := Result + NewLine + NewLine + MemoTasksInfo;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpReady) and Updating and (Newer > 0) then begin
    WizardForm.PageNameLabel.Caption := CustomMessage('UpdateTitle');
    WizardForm.PageDescriptionLabel.Caption := Old + ' → {#AppVersion}';
    WizardForm.ReadyLabel.Caption := CustomMessage('UpdateReady');
    WizardForm.NextButton.Caption := CustomMessage('Update');
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Running := FindWindowByClassName('InkboardToolbar') <> 0;
  HadIcon := FileExists(ExpandConstant('{#Desktop}\{#AppName}.lnk'));
  if CloseApp then Result := '' else Result := CustomMessage('StillOpen');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  { 1.2.1까지는 켜져 있으면 제거를 막는 기록을 남겼다. 그 검사보다 먼저 닫는다 }
  if CurUninstallStep = usAppMutexCheck then CloseApp;
end;
