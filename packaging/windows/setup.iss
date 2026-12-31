; The setup program of Letter, for Inno Setup 7 (https://jrsoftware.org/isinfo.php).
; packaging/windows/setup.sh calls the compiler with these values.
#ifndef Version
  #error "give the version with /DVersion=0.0.0"
#endif
#ifndef Programs
  #error "give the folder with letter.exe, letter-cli.exe, letter-translator.exe and licences with /DPrograms="
#endif
#define Site "https://github.com/redstone-md/letter"
#define MailKey "Software\Clients\Mail\Letter"

[Setup]
; Never change it: an update finds the installed Letter by it.
AppId=md.redstone.letter
AppName=Letter
AppVersion={#Version}
AppVerName=Letter {#Version}
AppPublisher=redstone-md
AppPublisherURL={#Site}
AppSupportURL={#Site}/issues
AppUpdatesURL={#Site}/releases
AppCopyright=2026 redstone-md. Free software under the GNU GPL 3.
VersionInfoVersion={#Version}
VersionInfoDescription=Letter Setup
OutputBaseFilename=letter-{#Version}-windows-x64-setup
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
MinVersion=10.0.18362
Compression=lzma2/max
SolidCompression=yes

; For this user and without a password of an administrator, unless somebody
; chooses all users in the first question.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Letter
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=no
ShowLanguageDialog=auto
SetupMutex=LetterSetup
; Letter would inherit the guard when setup starts it, and could then not
; follow a data folder that its user moved to another disk with a junction.
RedirectionGuard=no

; Letter itself is asked in running.iss. This is for what else holds its files,
; such as `letter mcp`, which only reads.
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes
ChangesEnvironment=yes

UninstallDisplayName=Letter
UninstallDisplayIcon={app}\letter.exe
SetupIconFile=..\..\crates\letter-app\windows\letter.ico
WizardStyle=modern dynamic
WizardImageFile=art\side-light-*.png
WizardImageFileDynamicDark=art\side-dark-*.png
WizardSmallImageFile=art\corner-*.png
WizardSmallImageFileDynamicDark=art\corner-*.png

#include "messages.iss"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "terminal"; Description: "{cm:Terminal}"; Flags: unchecked

[InstallDelete]
; An older version may have had other files there.
Type: filesandordirs; Name: "{app}\licences"

[Files]
; First, because running.iss takes it out before the others.
Source: "{#Programs}\letter-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\letter.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\letter-translator.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\licences\*"; DestDir: "{app}\licences"; Flags: ignoreversion

[Icons]
; The same id as in presence/mod.rs, so that the taskbar and the notifications
; know that it is one program.
Name: "{autoprograms}\Letter"; Filename: "{app}\letter.exe"; Comment: "{cm:About}"; AppUserModelID: "md.redstone.letter"
Name: "{autodesktop}\Letter"; Filename: "{app}\letter.exe"; Comment: "{cm:About}"; AppUserModelID: "md.redstone.letter"; Tasks: desktopicon

[Registry]
; Offers Letter in the settings of Windows as a program for mail. Only the user
; can choose it there.
Root: HKA; Subkey: "Software\Classes\Letter.mailto"; ValueType: string; ValueData: "URL:mailto"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Letter.mailto"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Letter.mailto\DefaultIcon"; ValueType: string; ValueData: "{app}\letter.exe,0"
; What a page puts behind "--" is a link and never an option.
Root: HKA; Subkey: "Software\Classes\Letter.mailto\shell\open\command"; ValueType: string; ValueData: """{app}\letter.exe"" -- ""%1"""
Root: HKA; Subkey: "{#MailKey}"; ValueType: string; ValueData: "Letter"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#MailKey}\DefaultIcon"; ValueType: string; ValueData: "{app}\letter.exe,0"
Root: HKA; Subkey: "{#MailKey}\shell\open\command"; ValueType: string; ValueData: """{app}\letter.exe"""
Root: HKA; Subkey: "{#MailKey}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Letter"
Root: HKA; Subkey: "{#MailKey}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:About}"
Root: HKA; Subkey: "{#MailKey}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\letter.exe,0"
Root: HKA; Subkey: "{#MailKey}\Capabilities\URLAssociations"; ValueType: string; ValueName: "mailto"; ValueData: "Letter.mailto"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Letter"; ValueData: "{#MailKey}\Capabilities"; Flags: uninsdeletevalue
; Win+R and `start` find the programs by their names.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\letter.exe"; ValueType: string; ValueData: "{app}\letter.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\letter-cli.exe"; ValueType: string; ValueData: "{app}\letter-cli.exe"; Flags: uninsdeletekey

[Run]
Filename: "{app}\letter.exe"; Description: "{cm:LaunchProgram,Letter}"; Flags: nowait postinstall skipifsilent
; Nobody sees a box in a silent update, so what was open opens again.
Filename: "{app}\letter.exe"; Flags: nowait runasoriginaluser skipifnotsilent; Check: WasRunning

[Code]
#include "running.iss"
#include "terminal.iss"
#include "removal.iss"

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    OfferInTerminals(WizardIsTaskSelected('terminal'));
end;
