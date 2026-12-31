// Letter may stand beside the clock without a window and may hold a letter that
// is just being sent. Only Letter knows when it can end, so it is asked and
// never stopped by force.

var
  HasEndedLetter: Boolean;

function WasRunning: Boolean;
begin
  Result := HasEndedLetter;
end;

// True when no Letter runs any more. `letter quit` waits for letters that are
// on their way. One before 0.0.2 does not know the word.
function EndLetter(const Tool: String): Boolean;
var
  Code: Integer;
  Output: TExecOutput;
begin
  Result := False;
  try
    if ExecAndCaptureOutput(Tool, 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code, Output) then
    begin
      Result := Code = 0;
      if Result and (GetArrayLength(Output.StdOut) > 0) and (Output.StdOut[0] = 'ended') then
        HasEndedLetter := True;
    end;
  except
    Log(GetExceptionMessage);
  end;
  Log(Format('letter quit: %d', [Code]));
end;

// Asks until Letter has ended or the user gives up.
function HasLetterEnded(const Tool: String): Boolean;
begin
  Result := EndLetter(Tool);
  while not Result do
  begin
    if SuppressibleMsgBox(CustomMessage('StillRuns'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
      Exit;
    Result := EndLetter(Tool);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  WizardForm.PreparingLabel.Caption := CustomMessage('Closing');
  WizardForm.PreparingLabel.AdjustHeight;
  WizardForm.PreparingLabel.Visible := True;
  // Also when nothing is installed yet: the portable Letter uses the same data.
  ExtractTemporaryFile('letter-cli.exe');
  if not HasLetterEnded(ExpandConstant('{tmp}\letter-cli.exe')) then
    Result := CustomMessage('StillRuns');
end;
