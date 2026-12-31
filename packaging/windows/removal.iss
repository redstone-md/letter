// What uninstalling asks and takes with it.

const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';

var
  DeletesData: Boolean;

// The folder of LETTER_HOME belongs to its user and may hold other things.
function IsDataElsewhere: Boolean;
begin
  Result := GetEnv('LETTER_HOME') <> '';
end;

// Mail and decisions stay, unless the box is ticked.
function AskAboutData: Boolean;
var
  Form: TSetupForm;
  Words: TNewStaticText;
  Box: TNewCheckListBox;
  Remove, Cancel: TNewButton;
  Width: Integer;
begin
  Form := CreateCustomForm(460, 200, False, True);
  try
    Form.Caption := FmtMessage(SetupMessage(msgUninstallAppFullTitle), ['Letter']);
    Width := Form.ClientWidth - ScaleX(48);

    Words := TNewStaticText.Create(Form);
    Words.Parent := Form;
    Words.AutoSize := False;
    Words.WordWrap := True;
    Words.SetBounds(ScaleX(24), ScaleY(20), Width, ScaleY(84));
    Words.Caption := CustomMessage('DataStays');

    // A list, because a plain box cannot break a long line.
    Box := TNewCheckListBox.Create(Form);
    Box.Parent := Form;
    Box.Visible := not IsDataElsewhere;
    Box.SetBounds(ScaleX(20), ScaleY(110), Width, ScaleY(44));
    Box.BorderStyle := bsNone;
    Box.Color := Form.Color;
    Box.WantTabs := True;
    Box.AddCheckBox(CustomMessage('DeleteData'), '', 0, False, True, False, True, nil);

    Cancel := TNewButton.Create(Form);
    Cancel.Parent := Form;
    Cancel.Caption := SetupMessage(msgButtonCancel);
    Cancel.ModalResult := mrCancel;
    Cancel.Cancel := True;
    Remove := TNewButton.Create(Form);
    Remove.Parent := Form;
    Remove.Caption := CustomMessage('Remove');
    Remove.ModalResult := mrOk;
    Remove.Default := True;
    Width := Form.CalculateButtonWidth([Remove.Caption, Cancel.Caption]);
    Cancel.SetBounds(Form.ClientWidth - ScaleX(24) - Width, Form.ClientHeight - ScaleY(39), Width, ScaleY(23));
    Remove.SetBounds(Cancel.Left - ScaleX(8) - Width, Cancel.Top, Width, ScaleY(23));

    Form.ActiveControl := Remove;
    Result := Form.ShowModal = mrOk;
    DeletesData := Box.Checked[0];
  finally
    Form.Free;
  end;
end;

// The program wrote these itself. A portable Letter in another folder keeps
// its start with the computer.
procedure ForgetInRegistry;
var
  Start: String;
begin
  if RegQueryStringValue(HKCU, RunKey, 'Letter', Start)
    and (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Start)) > 0) then
  begin
    RegDeleteValue(HKCU, RunKey, 'Letter');
    RegDeleteValue(HKCU, ApprovedKey, 'Letter');
  end;
  RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\AppUserModelId\md.redstone.letter');
end;

procedure DeleteData;
var
  Code: Integer;
begin
  // The names of the accounts stand in the files, so the passwords go first.
  if not Exec(ExpandConstant('{app}\letter-cli.exe'), 'forget-passwords', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    SuppressibleMsgBox(CustomMessage('PasswordsStay'), mbError, MB_OK, IDOK);
  DelTree(ExpandConstant('{userappdata}\Redstone\Letter'), True, True, True);
  DelTree(ExpandConstant('{localappdata}\Redstone\Letter'), True, True, True);
  RemoveDir(ExpandConstant('{userappdata}\Redstone'));
  RemoveDir(ExpandConstant('{localappdata}\Redstone'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  case CurUninstallStep of
    // The last moment to stop.
    usAppMutexCheck:
      begin
        DeletesData := ExpandConstant('{param:DELETEDATA|0}') = '1';
        if not UninstallSilent and not AskAboutData then
          Abort;
        // A missing or damaged tool must not keep Letter on the computer.
        if WhyNotEnded(ExpandConstant('{app}\letter-cli.exe'), True) <> '' then
          Abort;
      end;
    usUninstall:
      begin
        if DeletesData and IsDataElsewhere then
          Log('LETTER_HOME names another folder, so the data stays')
        else if DeletesData then
          DeleteData;
        ForgetInRegistry;
        OfferInTerminals(False);
      end;
  end;
end;
