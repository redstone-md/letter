// Letter may stand beside the clock without a window and may hold a letter that
// is just being sent. Only Letter knows when it can end, so it is asked and
// never stopped by force.

var
  HasEndedLetter, IsInstalled: Boolean;

function WasRunning: Boolean;
begin
  Result := HasEndedLetter;
end;

type
  TLetterEnd = (leEnded, leStays, leUnknown);

// `letter quit` waits for letters that are on their way, and ends what other
// programs started as `letter mcp`. One before 0.0.2 does not know the word.
function EndLetter(const Tool: String; var Code: Integer): TLetterEnd;
var
  Output: TExecOutput;
begin
  Result := leUnknown;
  Code := 0;
  try
    if ExecAndCaptureOutput(Tool, 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code, Output) then
    begin
      // Every other code means that Windows could not run it to its end.
      case Code of
        0: Result := leEnded;
        1: Result := leStays;
      end;
      if (Code = 0) and (GetArrayLength(Output.StdOut) > 0) and (Output.StdOut[0] = 'ended') then
        HasEndedLetter := True;
    end;
  except
    Log(GetExceptionMessage);
  end;
  Log(Format('letter quit: %d', [Code]));
end;

// Asks until Letter has ended or the user gives up. Why is empty when it has.
// Without a tool that runs nobody can ask, and MayGoOn says whether that is
// reason enough to stop.
function WhyNotEnded(const Tool: String; MayGoOn: Boolean): String;
var
  Code: Integer;
  Parting: TLetterEnd;
begin
  repeat
    Parting := EndLetter(Tool, Code);
    Result := '';
    if Parting = leStays then
      Result := CustomMessage('StillRuns')
    else if (Parting = leUnknown) and not MayGoOn then
      Result := FmtMessage(SetupMessage(msgErrorExecutingProgram), [Tool]) + #13#10 + SysErrorMessage(Code);
  until (Result = '') or (SuppressibleMsgBox(Result, mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  WizardForm.PreparingLabel.Caption := CustomMessage('Closing');
  WizardForm.PreparingLabel.AdjustHeight;
  WizardForm.PreparingLabel.Visible := True;
  // Also when nothing is installed yet: the portable Letter uses the same data.
  ExtractTemporaryFile('letter-cli.exe');
  Result := WhyNotEnded(ExpandConstant('{tmp}\letter-cli.exe'), False);
end;

// A setup that fails after it has ended Letter must not leave the mail unwatched.
procedure DeinitializeSetup;
var
  Code: Integer;
begin
  if HasEndedLetter and not IsInstalled then
    if not ExecAsOriginalUser(ExpandConstant('{app}\letter.exe'), '--background', '', SW_SHOWNORMAL, ewNoWait, Code) then
      Log(Format('Letter was not started again: %d', [Code]));
end;
