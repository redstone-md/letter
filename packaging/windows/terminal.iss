// Puts the folder of Letter into PATH, or takes it out again.

function EnvironmentKey: String;
begin
  if IsAdminInstallMode then
    Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else
    Result := 'Environment';
end;

procedure OfferInTerminals(const IsWanted: Boolean);
var
  Paths, Kept, Part, Own: String;
  Place: Integer;
begin
  Own := ExpandConstant('{app}');
  if not RegQueryStringValue(HKA, EnvironmentKey, 'Path', Paths) then
    Paths := '';
  if not IsWanted and (Pos(Lowercase(Own), Lowercase(Paths)) = 0) then
    Exit;
  Kept := '';
  while Paths <> '' do
  begin
    Place := Pos(';', Paths);
    if Place = 0 then
      Place := Length(Paths) + 1;
    Part := Copy(Paths, 1, Place - 1);
    Delete(Paths, 1, Place);
    if (Part <> '') and (CompareText(RemoveBackslashUnlessRoot(Part), Own) <> 0) then
      Kept := Kept + Part + ';';
  end;
  if IsWanted then
    Kept := Kept + Own
  else
    Delete(Kept, Length(Kept), 1);
  if Kept = '' then
    RegDeleteValue(HKA, EnvironmentKey, 'Path')
  else if not RegWriteExpandStringValue(HKA, EnvironmentKey, 'Path', Kept) then
    Log('PATH was not changed');
end;
