function FindNextWindow(Parent, After: HWND; ClassName, WindowName: NativeInt): HWND;
  external 'FindWindowExW@user32.dll stdcall';
function WindowProperty(Window: HWND; Name: String): NativeInt;
  external 'GetPropW@user32.dll stdcall';
function SetWindowProperty(Window: HWND; Name: String; Value: NativeInt): Boolean;
  external 'SetPropW@user32.dll stdcall';

function InitializeSetup: Boolean;
var
  Window: HWND;
  Attempts: Integer;
begin
  Result := True;
  if WizardSilent or not CheckForMutexes('Local\CursorFinder.SingleInstance') then Exit;
  Window := FindNextWindow(0, 0, 0, 0);
  while Window <> 0 do
  begin
    if (WindowProperty(Window, 'CursorFinder.SettingsWindow') <> 0) and
       (WindowProperty(Window, 'CursorFinder.CanQuit') <> 0) then
    begin
      if MsgBox(CustomMessage('CloseRunningApp'), mbConfirmation, MB_YESNO) <> IDYES then
      begin
        Result := False;
        Exit;
      end;
      if not SetWindowProperty(Window, 'CursorFinder.Quit', 1) then Exit;
      PostMessage(Window, $000F, 0, 0);
      for Attempts := 1 to 100 do
      begin
        if not CheckForMutexes('Local\CursorFinder.SingleInstance') then Exit;
        Sleep(100);
      end;
      Exit;
    end;
    Window := FindNextWindow(0, Window, 0, 0);
  end;
end;
