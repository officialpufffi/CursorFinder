var
  VersionPage: TInputOptionWizardPage;
  VersionStatus: TNewStaticText;
  CheckReleaseButton: TNewButton;
  ReleaseProgress: TOutputProgressWizardPage;
  CheckedRelease, HelpersExtracted, HandingOff: Boolean;
  ReleaseMetadata, LatestVersion, InstalledVersion: String;

function SetupProcessId: LongWord;
  external 'GetCurrentProcessId@kernel32.dll stdcall';

function TakeVersionNumber(var Value: String): Integer;
var
  Separator: Integer;
  Part: String;
begin
  Separator := Pos('.', Value);
  if Separator = 0 then
  begin
    Part := Value;
    Value := '';
  end
  else
  begin
    Part := Copy(Value, 1, Separator - 1);
    Delete(Value, 1, Separator);
  end;
  Result := StrToIntDef(Part, 0);
end;

function CompareVersions(Left, Right: String): Integer;
var
  I, A, B: Integer;
begin
  Result := 0;
  for I := 1 to 4 do
  begin
    A := TakeVersionNumber(Left);
    B := TakeVersionNumber(Right);
    if A > B then begin Result := 1; Exit; end;
    if A < B then begin Result := -1; Exit; end;
  end;
end;

function DestinationVersion(Directory: String): String;
begin
  Result := '';
  GetVersionNumbersString(AddBackslash(Directory) + 'CursorFinder.exe', Result);
end;

procedure ExtractReleaseHelpers;
begin
  if not HelpersExtracted then
  begin
    ExtractTemporaryFile('release-helper.ps1');
    ExtractTemporaryFile('handoff.ps1');
    HelpersExtracted := True;
  end;
end;

function RunReleaseHelper(Action, Extra: String): Boolean;
var
  ResultCode: Integer;
  Parameters: String;
begin
  Result := False;
  try
    ExtractReleaseHelpers;
    Parameters := '-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' +
      ExpandConstant('{tmp}\release-helper.ps1') + '" -Action ' + Action +
      ' -Metadata "' + ReleaseMetadata + '" ' + Extra;
    Result := Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      Parameters, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    if Result then Result := ResultCode = 0;
  except
    Log(GetExceptionMessage);
  end;
end;

procedure CheckReleaseClick(Sender: TObject);
var
  Success: Boolean;
begin
  CheckReleaseButton.Enabled := False;
  CheckedRelease := True;
  VersionPage.SelectedValueIndex := 0;
  VersionPage.CheckListBox.ItemEnabled[1] := False;
  VersionPage.CheckListBox.ItemCaption[1] := CustomMessage('LatestUnavailable');
  LatestVersion := '';
  VersionStatus.Caption := CustomMessage('CheckingGitHub');
  ReleaseProgress.SetText(CustomMessage('CheckingGitHub'), '');
  ReleaseProgress.Show;
  try
    Success := RunReleaseHelper('Check', '');
  finally
    ReleaseProgress.Hide;
    CheckReleaseButton.Enabled := True;
  end;
  if not Success then
    VersionStatus.Caption := CustomMessage('CheckFailed')
  else if GetIniString('Release', 'Status', '', ReleaseMetadata) = 'available' then
  begin
    LatestVersion := GetIniString('Release', 'Version', '', ReleaseMetadata);
    if (CompareVersions(LatestVersion, '{#AppVersion}') > 0) and
      (CompareVersions(LatestVersion, InstalledVersion) >= 0) then
    begin
      VersionPage.CheckListBox.ItemCaption[1] := FmtMessage(CustomMessage('LatestVersion'), [LatestVersion]);
      VersionPage.CheckListBox.ItemEnabled[1] := True;
      VersionStatus.Caption := CustomMessage('NewReleaseReady');
      if not VersionPage.CheckListBox.ItemEnabled[0] then VersionPage.SelectedValueIndex := 1;
    end
    else VersionStatus.Caption := CustomMessage('NoNewRelease');
  end
  else VersionStatus.Caption := CustomMessage('NoNewRelease');
end;

procedure InitializeWizard;
var
  Directory, Description: String;
begin
  ReleaseMetadata := ExpandConstant('{tmp}\cursorfinder-release.ini');
  if not RegQueryStringValue(HKCU, 'Software\CursorFinder', 'InstallPath', Directory) then
    Directory := ExpandConstant('{localappdata}\Programs\CursorFinder');
  InstalledVersion := DestinationVersion(Directory);
  if InstalledVersion <> '' then
    Description := FmtMessage(CustomMessage('InstalledVersion'), [InstalledVersion])
  else Description := CustomMessage('NoInstalledVersion');
  VersionPage := CreateInputOptionPage(wpWelcome, CustomMessage('VersionTitle'),
    CustomMessage('VersionDescription'), Description, True, False);
  VersionPage.Add(FmtMessage(CustomMessage('IncludedVersion'), ['{#AppVersion}']));
  VersionPage.Add(CustomMessage('LatestUnavailable'));
  VersionPage.SelectedValueIndex := 0;
  VersionPage.CheckListBox.Top := ScaleY(40);
  VersionPage.CheckListBox.Height := ScaleY(72);
  VersionPage.CheckListBox.ItemEnabled[1] := False;
  VersionPage.CheckListBox.ItemEnabled[0] := CompareVersions(InstalledVersion, '{#AppVersion}') <= 0;
  VersionStatus := TNewStaticText.Create(VersionPage);
  VersionStatus.Parent := VersionPage.Surface;
  VersionStatus.Top := ScaleY(120);
  VersionStatus.Width := VersionPage.SurfaceWidth;
  VersionStatus.Height := ScaleY(56);
  VersionStatus.AutoSize := False;
  VersionStatus.WordWrap := True;
  if not VersionPage.CheckListBox.ItemEnabled[0] then VersionStatus.Caption := CustomMessage('DowngradeBlocked');
  CheckReleaseButton := TNewButton.Create(VersionPage);
  CheckReleaseButton.Parent := VersionPage.Surface;
  CheckReleaseButton.Top := ScaleY(184);
  CheckReleaseButton.Width := ScaleX(180);
  CheckReleaseButton.Height := ScaleY(26);
  CheckReleaseButton.Caption := CustomMessage('CheckGitHub');
  CheckReleaseButton.OnClick := @CheckReleaseClick;
  ReleaseProgress := CreateOutputProgressPage(CustomMessage('VersionTitle'), '');
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = VersionPage.ID) and
    (WizardSilent or (ExpandConstant('{param:SKIPONLINE|0}') <> '0'));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = VersionPage.ID) and not CheckedRelease and not WizardSilent and
    (ExpandConstant('{param:SKIPONLINE|0}') = '0') then CheckReleaseClick(nil);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Success: Boolean;
  Extra: String;
begin
  Result := True;
  if CurPageID <> VersionPage.ID then Exit;
  if VersionPage.SelectedValueIndex = 0 then
  begin
    Result := VersionPage.CheckListBox.ItemEnabled[0];
    if not Result then MsgBox(CustomMessage('DowngradeBlocked'), mbError, MB_OK);
    Exit;
  end;
  Result := False;
  if not VersionPage.CheckListBox.ItemEnabled[1] then Exit;
  ReleaseProgress.SetText(CustomMessage('DownloadingSetup'), '');
  ReleaseProgress.Show;
  try
    Extra := '-InstallDirectory "' + WizardDirValue + '" -ParentProcessId ' +
      IntToStr(SetupProcessId) + ' -Language ' + ActiveLanguage;
    Success := RunReleaseHelper('Stage', Extra);
  finally
    ReleaseProgress.Hide;
  end;
  if Success and (GetIniString('Release', 'Status', '', ReleaseMetadata) = 'ready') then
  begin
    HandingOff := True;
    WizardForm.Close;
  end
  else MsgBox(CustomMessage('DownloadSetupFailed'), mbError, MB_OK);
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  if HandingOff then begin Cancel := True; Confirm := False; end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if CompareVersions(DestinationVersion(WizardDirValue), '{#AppVersion}') > 0 then
    Result := CustomMessage('DowngradeBlocked');
end;
