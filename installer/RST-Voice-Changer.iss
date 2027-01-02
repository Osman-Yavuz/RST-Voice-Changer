; RST Voice Changer kurulum programı. Derleme: installer\derle.ps1
; Kendisi yönetici yetkisi istemez, hizmet kurmaz, ağa bağlanmaz. Yönetici yetkisini yalnızca
; VB-CABLE'ın değiştirilmemiş kendi kurulumu ister; o da kullanıcı isterse açılır.
#ifndef Exe
  #error /DExe=<RST-Voice-Changer.exe yolu> gerekli
#endif
#ifndef Version
  #error /DVersion=<sürüm> gerekli
#endif
#ifndef Icon
  #error /DIcon=<simge yolu> gerekli
#endif
#define Name "RST Voice Changer"
#define Program "RST-Voice-Changer"
#define Id "{7C1E0C55-3B0E-4C0B-9C4C-5E0B5D7B2A96}"

[Setup]
AppId={{#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisherURL=https://github.com/Osman-Yavuz/RST-Voice-Changer
AppSupportURL=https://github.com/Osman-Yavuz/RST-Voice-Changer/issues
VersionInfoVersion={#Version}
VersionInfoDescription={#Name} kurulumu
SourceDir=..
OutputBaseFilename={#Program}-Kurulum-x64
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#Program}.exe
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DefaultDirName={localappdata}\Programs\{#Program}
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
; src/win.rs içindeki adla aynı olmalı: açık programın üstüne kurulmaz.
AppMutex=RST-Voice-Changer-TekKopya
WizardStyle=modern
WizardSizePercent=120,120
ShowLanguageDialog=yes
; Seçenekler eski kurulumdaki seçimi değil, bilgisayarın şu anki durumunu gösterir.
UsePreviousTasks=no
SolidCompression=yes

[Languages]
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
tr.Shortcuts=Kısayollar:
en.Shortcuts=Shortcuts:
tr.Desktop=Masaüstüne kısayol ekle
en.Desktop=Add a desktop shortcut
tr.StartMenu=Başlat menüsüne kısayol ekle
en.StartMenu=Add a Start menu shortcut
tr.Startup=Açılış:
en.Startup=Startup:
tr.Autostart=Windows açılınca başlat (mikrofonun da açılır)
en.Autostart=Start with Windows (your microphone turns on too)
tr.Cleanup=Temizlik:
en.Cleanup=Cleanup:
tr.OldSetups=Eski kurulum dosyalarını sil:
en.OldSetups=Delete old setup files:
tr.Settings={#Name} ayarların da silinsin mi?
en.Settings=Do you also want to delete your {#Name} settings?
tr.CableTitle=Ses kablosu: VB-CABLE
en.CableTitle=Audio cable: VB-CABLE
tr.CableSub=Değişen sesin Discord'a ve oyunlara ulaşması için gerekir.
en.CableSub=Your changed voice needs it to reach Discord and games.
tr.CableText=VB-CABLE, VB-Audio'nun ücretsiz sanal ses kablosu. Bizim programımız değil ve kaynak kodu kapalıdır. Bağışla desteklenir; beğenirsen sitesinden üreticisine destek olabilirsin.%n%nKutuyu işaretli bırakırsan kurulumun sonunda VB-CABLE'ın kendi penceresi açılır ve Windows yönetici izni ister. O pencerede "Install Driver" düğmesine bas, bitince pencereyi kapat.
en.CableText=VB-CABLE is a free virtual audio cable by VB-Audio. It is not our program and its source code is closed. VB-CABLE is a donationware, all participations are welcome.%n%nIf you leave the box ticked, VB-CABLE's own window opens at the end of the setup and Windows asks for administrator permission. Press "Install Driver" in that window, then close it.
tr.CableBox=VB-CABLE'ı da kur
en.CableBox=Install VB-CABLE too
tr.CableWait=VB-CABLE penceresi açık: "Install Driver" düğmesine bas, bitince pencereyi kapat.
en.CableWait=The VB-CABLE window is open: press "Install Driver", then close it when it is done.
tr.CableFailed=VB-CABLE kurulmadı. {#Name} açılır ama değişen sesin Discord'a ulaşmaz. Sonradan kurmak istersen bu kurulumu yeniden çalıştır.
en.CableFailed=VB-CABLE was not installed. {#Name} will open, but your changed voice will not reach Discord. Run this setup again if you want to install it later.
tr.CableDone=Discord'da ya da oyunda mikrofon olarak "CABLE Output"u seç. Listede görünmezse ya da ses gitmezse bilgisayarı yeniden başlat.
en.CableDone=In Discord or your game, choose "CABLE Output" as your microphone. If it is not listed or no sound comes through, restart the computer.
tr.CableRemove=VB-CABLE da kaldırılsın mı?%n%nBaşka programlar onu kullanıyor olabilir. "Evet" dersen VB-CABLE'ın kendi penceresi açılır; orada "Remove Driver" düğmesine bas ve bilgisayarı yeniden başlat.
en.CableRemove=Do you also want to remove VB-CABLE?%n%nOther programs may be using it. If you choose "Yes", VB-CABLE's own window opens; press "Remove Driver" there and restart the computer.

[Tasks]
; Her seçeneğin iki satırı var, yalnızca biri görünür: işaretli gelen ve "_yok" ile biten
; işaretsiz gelen. Hangisinin görüneceğini şu anki durum belirler.
Name: "masaustu"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"; Check: WantsShortcut('{userdesktop}')
Name: "masaustu_yok"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked; Check: not WantsShortcut('{userdesktop}')
Name: "menu"; Description: "{cm:StartMenu}"; GroupDescription: "{cm:Shortcuts}"; Check: WantsShortcut('{userprograms}')
Name: "menu_yok"; Description: "{cm:StartMenu}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked; Check: not WantsShortcut('{userprograms}')
Name: "acilis"; Description: "{cm:Autostart}"; GroupDescription: "{cm:Startup}"; Check: HasAutostart
Name: "acilis_yok"; Description: "{cm:Autostart}"; GroupDescription: "{cm:Startup}"; Flags: unchecked; Check: not HasAutostart
; Yalnızca bu dosyanın yanında daha eski bir kurulum dosyası varsa görünür ve işaretli gelir.
Name: "eskiler"; Description: "{cm:OldSetups} {code:OldSetups}"; GroupDescription: "{cm:Cleanup}"; Check: HasOldSetups

[Files]
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY-LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Exe}"; DestDir: "{app}"; DestName: "{#Program}.exe"; Flags: ignoreversion
#ifdef Cable
; Üreticinin paketi, içindeki bütün dosyalarla ve değiştirilmeden. Kurulum bitince
; geçici klasörle birlikte silinir.
Source: "{#Cable}\*"; DestDir: "{tmp}\VB-CABLE"; Flags: ignoreversion; Check: WantsCable
#endif

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\{#Program}.exe"; Tasks: menu or menu_yok
Name: "{userdesktop}\{#Name}"; Filename: "{app}\{#Program}.exe"; Tasks: masaustu or masaustu_yok

; İşareti kaldırılan kısayol silinir.
[InstallDelete]
Type: files; Name: "{userprograms}\{#Name}.lnk"; Tasks: not (menu or menu_yok)
Type: files; Name: "{userdesktop}\{#Name}.lnk"; Tasks: not (masaustu or masaustu_yok)

[Run]
Filename: "{app}\{#Program}.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

; Program yarıda kapanmışsa değiştirdiği ses çıkışını, silinmeden önce geri alır.
[UninstallRun]
Filename: "{app}\{#Program}.exe"; Parameters: "--ses-cikisini-geri-al"; RunOnceId: "SesCikisi"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  { Görev Yöneticisi, başlangıçta kapattıklarını buraya yazar. }
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\';
  CableKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VB:VBCABLE {87459874-1236-4469}';
  SetupName = 'rst-voice-changer-kurulum-x64';

{ İlk kurulumda işaretli. Sonrasında kısayol duruyorsa işaretli: silinen kısayol
  güncellemeyle geri gelmez. }
function WantsShortcut(Folder: String): Boolean;
begin
  Result := FileExists(ExpandConstant(Folder) + '\{#Name}.lnk') or
    not RegKeyExists(HKCU, UninstallKey + '{#Id}_is1');
end;

{ Programdaki "Windows açılınca başlat" kutusuyla aynı kural: ilk bayt tekse
  Görev Yöneticisi'nde kapatılmıştır. }
function HasAutostart: Boolean;
var
  Data: AnsiString;
begin
  Result := RegValueExists(HKCU, RunKey, '{#Program}');
  if Result and RegQueryBinaryValue(HKCU, ApprovedKey, '{#Program}', Data) and (Length(Data) > 0) then
    Result := Ord(Data[1]) mod 2 = 0;
end;

{ VB-CABLE'ın kendi kurulumunun yazdığı kayıt. }
function HasCable: Boolean;
begin
  Result := RegKeyExists(HKLM64, CableKey) or RegKeyExists(HKLM32, CableKey);
end;

{ Tarayıcının verdiği adlar: "...-x64.exe", "...-x64 (1).exe" ya da "...-x64(1).exe". }
function IsSetupName(Name: String): Boolean;
var
  Middle: String;
  I: Integer;
begin
  Name := Lowercase(Name);
  Result := (Pos(SetupName, Name) = 1) and (ExtractFileExt(Name) = '.exe');
  if not Result then
    exit;
  Middle := Trim(Copy(Name, Length(SetupName) + 1, Length(Name) - Length(SetupName) - 4));
  if Middle = '' then
    exit;
  Result := (Length(Middle) > 2) and (Middle[1] = '(') and (Middle[Length(Middle)] = ')');
  for I := 2 to Length(Middle) - 1 do
    if (Middle[I] < '0') or (Middle[I] > '9') then
      Result := False;
end;

{ Bu kurulumun yanındaki daha eski kurulum dosyaları. Başka klasöre bakılmaz; adı ya da
  sürümü uymayan dosya listeye girmez. Remove doğruysa bulunanlar silinir. }
function FindOldSetups(Remove: Boolean): String;
var
  F: TFindRec;
  Dir: String;
  Mine, Other: Int64;
begin
  Result := '';
  Dir := ExpandConstant('{src}\');
  if not StrToVersion('{#Version}', Mine) then
    exit;
  if FindFirst(Dir + SetupName + '*.exe', F) then
  try
    repeat
      if (F.Attributes and FILE_ATTRIBUTE_DIRECTORY = 0) and IsSetupName(F.Name) and
        (CompareText(Dir + F.Name, ExpandConstant('{srcexe}')) <> 0) and
        GetPackedVersion(Dir + F.Name, Other) and (ComparePackedVersion(Other, Mine) < 0) then begin
        if Result <> '' then
          Result := Result + ', ';
        Result := Result + F.Name;
        if Remove and not DeleteFile(Dir + F.Name) then
          Log('Eski kurulum dosyası silinemedi: ' + F.Name);
      end;
    until not FindNext(F);
  finally
    FindClose(F);
  end;
end;

function OldSetups(Param: String): String;
begin
  Result := FindOldSetups(False);
end;

function HasOldSetups: Boolean;
begin
  Result := FindOldSetups(False) <> '';
end;

#ifdef Cable
var
  CablePage: TWizardPage;
  CableBox: TNewCheckBox;
  CableAdded: Boolean;

{ Sessiz kurulumda pencere açılamaz; o zaman kablo da kurulmaz. }
function WantsCable: Boolean;
begin
  Result := CableBox.Checked and not WizardSilent and not HasCable;
end;

procedure OpenCableSite(Sender: TObject);
var
  Code: Integer;
begin
  ShellExec('open', 'https://www.vb-cable.com', '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure InitializeWizard;
var
  Text, Link: TNewStaticText;
begin
  CablePage := CreateCustomPage(wpSelectTasks, CustomMessage('CableTitle'), CustomMessage('CableSub'));
  Text := TNewStaticText.Create(CablePage);
  Text.Parent := CablePage.Surface;
  Text.AutoSize := False;
  Text.WordWrap := True;
  Text.Width := CablePage.SurfaceWidth;
  Text.Caption := CustomMessage('CableText');
  Text.AdjustHeight;

  Link := TNewStaticText.Create(CablePage);
  Link.Parent := CablePage.Surface;
  Link.Caption := 'www.vb-cable.com';
  Link.Cursor := crHand;
  Link.Font.Style := [fsUnderline];
  Link.Font.Color := clHotLight;
  Link.Top := Text.Top + Text.Height + ScaleY(12);
  Link.OnClick := @OpenCableSite;

  CableBox := TNewCheckBox.Create(CablePage);
  CableBox.Parent := CablePage.Surface;
  CableBox.Caption := CustomMessage('CableBox');
  CableBox.Checked := True;
  CableBox.SetBounds(0, Link.Top + Link.Height + ScaleY(20), CablePage.SurfaceWidth, ScaleY(22));
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = CablePage.ID) and HasCable;
end;

{ VB-CABLE'ın penceresi kapanana kadar beklenir. Kurulup kurulmadığına kayıttan bakılır. }
procedure InstallCable;
var
  Dir: String;
  Code: Integer;
begin
  Dir := ExpandConstant('{tmp}\VB-CABLE');
  WizardForm.StatusLabel.Caption := CustomMessage('CableWait');
  if not ShellExec('', Dir + '\VBCABLE_Setup_x64.exe', '', Dir, SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
    Log('VB-CABLE açılamadı: ' + SysErrorMessage(Code));
  CableAdded := HasCable;
  if not CableAdded then
    SuppressibleMsgBox(CustomMessage('CableFailed'), mbInformation, MB_OK, IDOK);
end;

{ VB-CABLE yeniden başlatmayı önerir ama denemelerde gerekmedi; soru yerine not yazılır. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID <> wpFinished) or not CableAdded then
    exit;
  WizardForm.FinishedLabel.Caption := WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('CableDone');
  WizardForm.RunList.Top := WizardForm.RunList.Top + WizardForm.AdjustLabelHeight(WizardForm.FinishedLabel);
end;
#endif

procedure CurStepChanged(CurStep: TSetupStep);
var
  Dir: String;
begin
  if CurStep <> ssPostInstall then
    exit;
  { Kurulumda seçilen dil programın da dili olur; var olan ayara dokunulmaz. }
  Dir := ExpandConstant('{userappdata}\{#Program}');
  if not FileExists(Dir + '\rst-voice-changer.toml') and ForceDirectories(Dir) then
    SaveStringToFile(Dir + '\rst-voice-changer.toml', 'language = "' + ActiveLanguage + '"' + #10, False);

  if WizardIsTaskSelected('acilis') or WizardIsTaskSelected('acilis_yok') then begin
    RegWriteStringValue(HKCU, RunKey, '{#Program}', ExpandConstant('"{app}\{#Program}.exe" --gizli'));
    RegDeleteValue(HKCU, ApprovedKey, '{#Program}');
  end else
    RegDeleteValue(HKCU, RunKey, '{#Program}');
  if WizardIsTaskSelected('eskiler') then
    FindOldSetups(True);
#ifdef Cable
  if WantsCable then
    InstallCable;
#endif
end;

{ Sürücüyü yalnızca VB-CABLE'ın kendi kurulum programı kaldırır. Kayıtlı yolu çalışmazsa
  Windows'un uygulamalar sayfası açılır. }
procedure RemoveCable;
var
  Path: String;
  Code: Integer;
begin
  if not RegQueryStringValue(HKLM64, CableKey, 'UninstallString', Path) then
    RegQueryStringValue(HKLM32, CableKey, 'UninstallString', Path);
  Path := RemoveQuotes(Path);
  if not FileExists(Path) or
    not ShellExec('', Path, '', ExtractFileDir(Path), SW_SHOWNORMAL, ewNoWait, Code) then
    ShellExec('', 'ms-settings:appsfeatures', '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Dir: String;
begin
  if CurUninstallStep = usUninstall then begin
    { Başka bir klasördeki taşınabilir kopyanın başlangıç kaydına dokunma. }
    if RegQueryStringValue(HKCU, RunKey, '{#Program}', Command) then
      if Pos(Lowercase(ExpandConstant('"{app}\{#Program}.exe"')), Lowercase(Command)) = 1 then begin
        RegDeleteValue(HKCU, RunKey, '{#Program}');
        RegDeleteValue(HKCU, ApprovedKey, '{#Program}');
      end;
  end else if CurUninstallStep = usPostUninstall then begin
    Dir := ExpandConstant('{userappdata}\{#Program}');
    if DirExists(Dir) then
      if SuppressibleMsgBox(CustomMessage('Settings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then begin
        DeleteFile(Dir + '\rst-voice-changer.toml');
        DeleteFile(Dir + '\rst-voice-changer.bozuk.toml');
        DeleteFile(Dir + '\rst-voice-changer.yeni.toml');
        DeleteFile(Dir + '\ses-cikisi-geri-al.txt');
        RemoveDir(Dir);
      end;
    if HasCable then
      if SuppressibleMsgBox(CustomMessage('CableRemove'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
        RemoveCable;
  end;
end;
