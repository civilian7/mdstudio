{ 박스 표 맞추기 정답표 — 원본 COMPONENT `TextEditor.BoxTable.SCAlignBoxTable` 을 그대로 돌린다.

  입력(cases.txt): 사례를 `@@@@` 줄로 가르고, 사례마다 첫 줄은 제목, 나머지가 맞출 줄들.
  출력(expected.txt): 같은 모양 — 제목 다음 줄에 `changed=0|1`, 그다음이 맞춘 줄들.
  ★코드는 가져오지 않는다 — Rust 시험(`boxtable.rs` `delphi_oracle`)이 이 출력과 견준다. }
program boxtable_oracle;

{$APPTYPE CONSOLE}

uses
  System.SysUtils,
  System.Classes,
  System.IOUtils,
  TextEditor.BoxTable;

var
  LText: string;
  LLines: TArray<string>;
  LOut: TStringBuilder;
  LCase: TArray<string>;
  LTitle: string;

procedure Flush;
begin
  if Length(LCase) = 0 then
  begin
    Exit;
  end;

  var LChanged := False;
  var LResult := SCAlignBoxTable(LCase, LChanged);

  if LOut.Length > 0 then
  begin
    LOut.Append('@@@@'#10);
  end;

  LOut.Append(LTitle).Append(#10);
  LOut.Append('changed=').Append(Ord(LChanged)).Append(#10);

  for var S in LResult do
  begin
    LOut.Append(S).Append(#10);
  end;

  LCase := nil;
  LTitle := '';
end;

begin
  try
    LText := TFile.ReadAllText(ParamStr(1), TEncoding.UTF8);
    LText := LText.Replace(#13, '');

    if LText.EndsWith(#10) then
    begin
      LText := LText.Substring(0, LText.Length - 1);
    end;

    LLines := LText.Split([#10]);
    LOut := TStringBuilder.Create;

    try
      var LFirst := True;

      for var L in LLines do
      begin
        if L = '@@@@' then
        begin
          Flush;
          LFirst := True;

          Continue;
        end;

        if LFirst then
        begin
          LTitle := L;
          LFirst := False;

          Continue;
        end;

        LCase := LCase + [L];
      end;

      Flush;

      TFile.WriteAllText(ParamStr(2), LOut.ToString, TEncoding.UTF8);
    finally
      LOut.Free;
    end;
  except
    on E: Exception do
    begin
      Writeln(ErrOutput, E.ClassName, ': ', E.Message);
      ExitCode := 1;
    end;
  end;
end.
