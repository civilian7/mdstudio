//! 접기 범위 — tree-sitter 문법이 없는 언어(델파이 `.pas`·`.dfm`, C#, SQL, XML …)의 코드 편집기 접기(2026-11-12).
//!
//! 강조 결과로 주석·문자열·지시어를 가린 글을 훑는다(그 안의 `begin`·`{` 은 세지 않는다). 범위는 `(첫 줄, 끝 줄)`, 줄 번호는
//! 0부터 — 포크 편집기 `FoldRange` 와 같은 뜻이다(첫 줄과 끝 줄은 보이고 그 사이를 감춘다). 사이에 감출 줄이 없는 범위는 뺀다.
//!
//! - **델파이 계열**(Object Pascal·Free Pascal·DWScript·Component Pascal): `begin`·`case`·`try`·`asm`·`repeat`·`record`·`class`·
//!   `object`·`interface`(형) … `end`/`until`, 프로시저·함수는 머리 줄부터 본문 `end` 까지, 유닛 절(`interface`·`implementation`·
//!   `initialization`·`finalization`), `{$REGION}`·`{$IFDEF}` 짝.
//! - **델파이 폼**(`.dfm`): `object`·`inherited`·`inline`·`item` … `end`, 여러 줄 `<`·`(`·`{` 묶음.
//! - **그 밖**: 여러 줄 괄호 `{}`·`()`·`[]`, 들여쓰기 블록, 영역 표시(`#region`·`// #region`·`-- region`).
//! - 모두: 주석만 있는 줄이 셋 이상 이어지면(여러 줄 주석·머리 주석) 한 범위.

use std::ops::Range;

use crate::{Definition, TokenKind};

/// 정의 이름 → 접기 방식.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Pascal,
    Form,
    Generic,
}

fn mode_of(name: &str) -> Mode {
    match name {
        "Object Pascal" | "Free Pascal" | "DWScript" | "Component Pascal" => Mode::Pascal,
        "Delphi Form Module" => Mode::Form,
        _ => Mode::Generic,
    }
}

/// 줄 시작 바이트 표.
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn new(code: &str) -> Lines {
        let mut starts = vec![0];
        starts.extend(code.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
        Lines { starts }
    }

    fn of(&self, at: usize) -> usize {
        self.starts.partition_point(|&s| s <= at).saturating_sub(1)
    }

    fn count(&self) -> usize {
        self.starts.len()
    }
}

/// 범위 모음(넣은 차례 = 같은 첫 줄일 때 이기는 차례).
#[derive(Default)]
struct Folds(Vec<(usize, usize)>);

impl Folds {
    fn add(&mut self, start: usize, end: usize) {
        if end >= start + 2 {
            self.0.push((start, end));
        }
    }
}

impl Definition {
    /// `code` 의 접기 범위(첫 줄 차례, 같은 첫 줄은 하나). 강조를 한 번 돌린다(큰 글은 부르는 쪽이 줄인다).
    pub fn fold_lines(&self, code: &str) -> Vec<(usize, usize)> {
        let spans = self.highlight(code);
        fold_lines_with(self.name(), code, &spans)
    }
}

/// [`Definition::fold_lines`] 의 몸통 — 강조 결과를 이미 가진 쪽이 부른다.
pub fn fold_lines_with(def_name: &str, code: &str, spans: &[(Range<usize>, TokenKind)]) -> Vec<(usize, usize)> {
    let lines = Lines::new(code);
    // 주석·문자열·지시어를 빈칸으로 가린 글(줄 바꿈은 남긴다)
    let mut masked = code.as_bytes().to_vec();
    let mut in_comment = vec![false; code.len()];
    let mut directives = Vec::new();
    for (r, k) in spans {
        let hide = match k {
            TokenKind::Comment
            | TokenKind::AssemblerComment
            | TokenKind::CommentTagBang
            | TokenKind::CommentTagQuestion
            | TokenKind::CommentTagStar
            | TokenKind::CommentTagTodo => {
                in_comment[r.clone()].iter_mut().for_each(|c| *c = true);
                true
            }
            TokenKind::String | TokenKind::Character => true,
            TokenKind::Directive => {
                directives.push(r.clone());
                true
            }
            _ => false,
        };
        if hide {
            for b in &mut masked[r.clone()] {
                if *b != b'\n' && *b != b'\r' {
                    *b = b' ';
                }
            }
        }
    }
    let mut folds = Folds::default();
    regions(code, &lines, &mut folds);
    let mode = mode_of(def_name);
    match mode {
        Mode::Pascal => {
            pascal_directives(code, &directives, &lines, &mut folds);
            pascal(&masked, &mut folds);
        }
        Mode::Form => {
            form(&masked, &mut folds);
            brackets(&masked, b"({<", &mut folds);
        }
        Mode::Generic => {
            hash_directives(code, &directives, &lines, &mut folds);
            if def_name.starts_with("SQL - ") {
                sql_statements(&masked, &mut folds);
            }
            brackets(&masked, b"{([", &mut folds)
        }
    }
    comment_runs(code, &in_comment, &lines, &mut folds);
    if mode == Mode::Generic {
        indentation(code, &lines, &mut folds);
    }
    let mut out = folds.0;
    out.sort_by_key(|f| f.0);
    out.dedup_by_key(|f| f.0);
    out
}

/// 줄 하나(줄 끝 `\r` 뺌).
fn line_text<'a>(code: &'a str, lines: &Lines, no: usize) -> &'a str {
    let start = lines.starts[no];
    let end = lines.starts.get(no + 1).map_or(code.len(), |&s| s - 1);
    code[start..end].strip_suffix('\r').unwrap_or(&code[start..end])
}

/// 영역 표시 줄: `#region`(C#)·`#pragma region`(C++)·`// #region`·`//region`(JS·IntelliJ)·`-- region`(SQL)·`{$REGION}`(델파이).
fn regions(code: &str, lines: &Lines, folds: &mut Folds) {
    /// 줄이 영역을 열면 `Some(true)`, 닫으면 `Some(false)`.
    fn kind(line: &str) -> Option<bool> {
        let t = line.trim_start().to_ascii_lowercase();
        let body = ["//", "--", "#pragma", "{$"].iter().find_map(|p| t.strip_prefix(p))?.trim_start();
        let body = body.trim_start_matches('#');
        let word = |w: &str| body.strip_prefix(w).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()));
        if word("endregion") {
            Some(false)
        } else if word("region") {
            Some(true)
        } else {
            None
        }
    }
    let mut open = Vec::new();
    for no in 0..lines.count() {
        let text = line_text(code, lines, no);
        // C# `#region` 은 접두어 없이 `#` 로 시작한다
        let k = kind(text).or_else(|| text.trim_start().starts_with('#').then(|| kind(&format!("//{}", text.trim_start()))).flatten());
        match k {
            Some(true) => open.push(no),
            Some(false) => {
                if let Some(s) = open.pop() {
                    folds.add(s, no);
                }
            }
            None => {}
        }
    }
}

/// 주석만 있는 줄이 셋 이상 이어지면 한 범위(여러 줄 주석, 머리 주석 묶음).
fn comment_runs(code: &str, in_comment: &[bool], lines: &Lines, folds: &mut Folds) {
    let bytes = code.as_bytes();
    let only_comment = |no: usize| {
        let start = lines.starts[no];
        let end = lines.starts.get(no + 1).copied().unwrap_or(code.len());
        let mut any = false;
        for i in start..end {
            if !bytes[i].is_ascii_whitespace() {
                if !in_comment[i] {
                    return false;
                }
                any = true;
            }
        }
        any
    };
    let mut run: Option<usize> = None;
    for no in 0..=lines.count() {
        let c = no < lines.count() && only_comment(no);
        match (c, run) {
            (true, None) => run = Some(no),
            (false, Some(s)) => {
                folds.add(s, no - 1);
                run = None;
            }
            _ => {}
        }
    }
}

/// 여러 줄 괄호. 종류마다 따로 센다(짝이 어긋나도 다른 종류를 망치지 않게).
fn brackets(masked: &[u8], opens: &[u8], folds: &mut Folds) {
    let close_of = |o: u8| match o {
        b'{' => b'}',
        b'(' => b')',
        b'[' => b']',
        _ => b'>',
    };
    let mut stacks: Vec<Vec<usize>> = vec![Vec::new(); opens.len()];
    let mut line = 0;
    for &b in masked {
        if b == b'\n' {
            line += 1;
            continue;
        }
        if let Some(k) = opens.iter().position(|&o| o == b) {
            stacks[k].push(line);
        } else if let Some(k) = opens.iter().position(|&o| close_of(o) == b) {
            if let Some(s) = stacks[k].pop() {
                folds.add(s, line);
            }
        }
    }
}

/// 들여쓰기 블록: 더 들여 쓴 줄이 이어지면 머리 줄부터 그 다음 줄까지(빈 줄은 건너 본다). 탭 = 4칸.
fn indentation(code: &str, lines: &Lines, folds: &mut Folds) {
    let indent = |s: &str| -> Option<usize> {
        let mut w = 0;
        for c in s.chars() {
            match c {
                ' ' => w += 1,
                '\t' => w += 4 - w % 4,
                _ => return Some(w),
            }
        }
        None
    };
    let last = lines.count() - 1;
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut prev: Option<usize> = None;
    let close = |tl: usize, p: usize, folds: &mut Folds| {
        if p > tl {
            folds.add(tl, (p + 1).min(last));
        }
    };
    for no in 0..lines.count() {
        let Some(d) = indent(line_text(code, lines, no)) else { continue };
        while let Some(&(ti, tl)) = stack.last()
            && ti >= d
        {
            stack.pop();
            close(tl, prev.unwrap_or(tl), folds);
        }
        stack.push((d, no));
        prev = Some(no);
    }
    if let Some(p) = prev {
        while let Some((_, tl)) = stack.pop() {
            close(tl, p, folds);
        }
    }
}

/// 가린 글의 낱말·기호(공백은 건너뛴다).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item<'a> {
    Word(&'a [u8]),
    Sym(u8),
}

fn items(masked: &[u8]) -> Vec<(Item<'_>, usize)> {
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 0;
    while i < masked.len() {
        let b = masked[i];
        if b == b'\n' {
            line += 1;
            i += 1;
        } else if b.is_ascii_whitespace() {
            i += 1;
        } else if is_word(b) {
            let s = i;
            while i < masked.len() && is_word(masked[i]) {
                i += 1;
            }
            out.push((Item::Word(&masked[s..i]), line));
        } else {
            out.push((Item::Sym(b), line));
            i += 1;
        }
    }
    out
}

fn is(item: Option<&(Item, usize)>, word: &str) -> bool {
    matches!(item, Some((Item::Word(w), _)) if w.eq_ignore_ascii_case(word.as_bytes()))
}

fn sym(item: Option<&(Item, usize)>, c: u8) -> bool {
    matches!(item, Some((Item::Sym(s), _)) if *s == c)
}

/// 델파이 `{$IF…}`·`{$IFDEF}` … `{$ENDIF}`·`{$IFEND}` 짝(지시어 토큰 글로).
/// SQL 문장(2026-11-12 전수 점검): 문장 첫 줄부터 `;` 줄까지(주석·문자열 안 `;` 는 가려져 있다). 전에는 괄호·들여쓰기만 봐서
/// 들여쓰지 않은 여러 줄 `SELECT … FROM … WHERE …;` 가 접히지 않았다.
fn sql_statements(masked: &[u8], folds: &mut Folds) {
    let mut line = 0usize;
    let mut start: Option<usize> = None;
    for &b in masked {
        match b {
            b'\n' => line += 1,
            b';' => {
                if let Some(s) = start.take() {
                    folds.add(s, line);
                }
            }
            b if !b.is_ascii_whitespace() && start.is_none() => start = Some(line),
            _ => {}
        }
    }
}

/// C 계열 지시어 짝(2026-11-12 전수 점검): `#if`·`#ifdef`·`#ifndef` … `#endif`(C·C++·C#·Objective-C — 헤더 감싸기·조건부 덩이).
/// 지시어 토큰만 본다(`#` 주석 언어의 `# if …` 주석은 지시어가 아니다).
fn hash_directives(code: &str, directives: &[Range<usize>], lines: &Lines, folds: &mut Folds) {
    let mut open = Vec::new();
    for r in directives {
        let t = code[r.clone()].trim_start();
        let Some(body) = t.strip_prefix('#') else { continue };
        let body = body.trim_start();
        let word = body.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        match word {
            "endif" => {
                if let Some(s) = open.pop() {
                    folds.add(s, lines.of(r.start));
                }
            }
            "if" | "ifdef" | "ifndef" => open.push(lines.of(r.start)),
            _ => {}
        }
    }
}

fn pascal_directives(code: &str, directives: &[Range<usize>], lines: &Lines, folds: &mut Folds) {
    let mut open = Vec::new();
    for r in directives {
        let t = code[r.clone()].to_ascii_lowercase();
        let Some(body) = t.strip_prefix("{$").or_else(|| t.strip_prefix("(*$")) else { continue };
        if body.starts_with("endif") || body.starts_with("ifend") {
            if let Some(s) = open.pop() {
                folds.add(s, lines.of(r.start));
            }
        } else if body.starts_with("if") {
            open.push(lines.of(r.start));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Block {
    Begin,
    Case,
    Try,
    Asm,
    Repeat,
    Record,
    Class,
}

/// 델파이 블록 구조.
fn pascal(masked: &[u8], folds: &mut Folds) {
    let list = items(masked);
    let mut stack: Vec<(Block, usize)> = Vec::new();
    // 본문을 기다리는 프로시저·함수 머리 줄(중첩 프로시저는 쌓인다)
    let mut headers: Vec<usize> = Vec::new();
    // 지금 유닛 절(이름, 시작 줄)
    let mut section: Option<(&[u8], usize)> = None;
    // `class`·`interface`(형)이 블록을 여는가: 뒤가 `;`(앞선 선언)거나 `of`·`function` … 이면 아니다
    let opens_type = |at: usize| -> bool {
        let mut j = at + 1;
        if sym(list.get(j), b'(') {
            let mut depth = 0usize;
            while let Some((it, _)) = list.get(j) {
                match it {
                    Item::Sym(b'(') => depth += 1,
                    Item::Sym(b')') => {
                        depth -= 1;
                        if depth == 0 {
                            j += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        let next = list.get(j);
        if sym(next, b';') {
            return false;
        }
        !["of", "function", "procedure", "constructor", "destructor", "operator", "property", "var", "threadvar", "const"]
            .iter()
            .any(|w| is(next, w))
    };
    for (i, &(item, line)) in list.iter().enumerate() {
        let Item::Word(w) = item else { continue };
        let lower = w.to_ascii_lowercase();
        let prev = i.checked_sub(1).and_then(|p| list.get(p));
        match lower.as_slice() {
            b"begin" => {
                let start = if stack.is_empty() { headers.pop().unwrap_or(line) } else { line };
                stack.push((Block::Begin, start));
            }
            b"case" => {
                // 레코드의 가변 부분(`case … of`)은 따로 `end` 가 없다
                if stack.last().is_none_or(|t| t.0 != Block::Record) {
                    stack.push((Block::Case, line));
                }
            }
            b"try" => stack.push((Block::Try, line)),
            b"asm" => stack.push((Block::Asm, line)),
            b"repeat" => stack.push((Block::Repeat, line)),
            b"record" => stack.push((Block::Record, line)),
            b"class" | b"object" | b"dispinterface" => {
                if !is(prev, "of") && opens_type(i) {
                    stack.push((Block::Class, line));
                }
            }
            b"interface" => {
                if sym(prev, b'=') {
                    if opens_type(i) {
                        stack.push((Block::Class, line));
                    }
                } else if stack.is_empty() {
                    if let Some((_, s)) = section {
                        folds.add(s, line);
                    }
                    section = Some((&b"interface"[..], line));
                }
            }
            b"implementation" | b"initialization" | b"finalization" if stack.is_empty() => {
                if let Some((_, s)) = section {
                    folds.add(s, line);
                }
                section = Some((w, line));
                headers.clear();
            }
            b"end" => match stack.pop() {
                Some((_, s)) => {
                    folds.add(s, line);
                }
                None => {
                    // 유닛 끝 `end.`
                    if let Some((_, s)) = section.take() {
                        folds.add(s, line);
                    }
                }
            },
            b"until" => {
                if stack.last().is_some_and(|t| t.0 == Block::Repeat)
                    && let Some((_, s)) = stack.pop()
                {
                    folds.add(s, line);
                }
            }
            b"procedure" | b"function" | b"constructor" | b"destructor" | b"operator" => {
                let in_interface = section.is_some_and(|(n, _)| n.eq_ignore_ascii_case(b"interface"));
                // 형 선언(`TProc = procedure …`, `reference to function`)은 머리가 아니다
                if stack.is_empty() && !in_interface && !sym(prev, b'=') && !is(prev, "to") {
                    headers.push(list[i].1);
                    // `class procedure TFoo.X` 는 `class` 줄부터
                    if is(prev, "class")
                        && let Some(h) = headers.last_mut()
                    {
                        *h = prev.map_or(line, |p| p.1);
                    }
                }
            }
            // 본문 없는 선언
            b"forward" | b"external" if stack.is_empty() => {
                headers.pop();
            }
            _ => {}
        }
    }
}

/// 델파이 폼: 줄 첫 낱말 `object`·`inherited`·`inline`·`item` … `end`.
fn form(masked: &[u8], folds: &mut Folds) {
    let list = items(masked);
    let mut stack = Vec::new();
    let mut last_line = usize::MAX;
    for &(item, line) in &list {
        let first = line != last_line;
        last_line = line;
        let Item::Word(w) = item else { continue };
        if !first {
            continue;
        }
        if ["object", "inherited", "inline", "item"].iter().any(|k| w.eq_ignore_ascii_case(k.as_bytes())) {
            stack.push(line);
        } else if w.eq_ignore_ascii_case(b"end")
            && let Some(s) = stack.pop()
        {
            folds.add(s, line);
        }
    }
}

#[cfg(test)]
mod tests {
    fn folds(lang: &str, code: &str) -> Vec<(usize, usize)> {
        crate::for_language(lang).unwrap().fold_lines(code)
    }

    #[test]
    fn indentation_and_brackets() {
        let code = "<a>\n  <b>\n    x\n  </b>\n</a>\n";
        assert_eq!(folds("xml", code), vec![(0, 4), (1, 3)]);
        let c = "int f(void)\n{\n  if (x) {\n    y();\n  }\n  return 0;\n}\n";
        let got = folds("c", c);
        assert!(got.contains(&(1, 6)) && got.contains(&(2, 4)), "{got:?}");
        // 문자열·주석 안의 괄호는 세지 않는다
        let s = "x = \"{\";\n// {\ny = 1;\nz = 2;\n";
        assert!(folds("c", s).iter().all(|f| f.0 != 0 && f.0 != 1), "{:?}", folds("c", s));
    }

    #[test]
    fn regions_and_comment_runs() {
        let cs = "#region 이름\nint a;\nint b;\n#endregion\n/*\n 설명\n*/\nint c;\n";
        let got = folds("csharp", cs);
        assert!(got.contains(&(0, 3)) && got.contains(&(4, 6)), "{got:?}");
        let sql = "-- region 조회\nselect 1\nfrom dual;\n-- endregion\n";
        assert!(folds("sql", sql).contains(&(0, 3)));
    }

    #[test]
    fn delphi_unit() {
        let code = "unit U;
interface
uses SysUtils;
type
  TProc = procedure(A: Integer) of object;
  TFwd = class;
  TFoo = class(TObject)
  private
    FX: Integer;
  public
    procedure Run;
    class function Make: TFoo;
  end;
  TRec = record
    case Integer of
      0: (A: Integer);
      1: (B: Byte);
  end;
procedure Global;
implementation
{$REGION 'Helpers'}
procedure Helper; forward;
procedure TFoo.Run;
var
  I: Integer;
  procedure Local;
  begin
    Inc(I);
  end;
begin
  for I := 0 to 1 do
  begin
    try
      WriteLn('begin');
    finally
      Local;
    end;
  end;
end;
{$ENDREGION}
class function TFoo.Make: TFoo;
begin
  Result := nil;
end;
procedure Helper;
begin
  repeat
    Sleep(1);
    Sleep(2);
  until True;
end;
{ 여러 줄
  주석은
  접힌다 }
procedure Global;
begin
  Helper;
end;
initialization
  Global;
  Helper;
end.
";
        let got = folds("pascal", code);
        let line = |s: &str| code.lines().position(|l| l == s).unwrap_or_else(|| panic!("{s}"));
        let want = [
            (line("interface"), line("implementation")),
            (line("  TFoo = class(TObject)"), line("  end;")),
            (line("  TRec = record"), line("  TRec = record") + 4),
            (line("implementation"), line("initialization")),
            (line("{$REGION 'Helpers'}"), line("{$ENDREGION}")),
            // 프로시저는 머리 줄부터 본문 `end;` 까지(지역 변수·중첩 프로시저 포함)
            (line("procedure TFoo.Run;"), line("{$ENDREGION}") - 1),
            (line("  procedure Local;"), line("    Inc(I);") + 1),
            (line("  for I := 0 to 1 do") + 1, line("{$ENDREGION}") - 2),
            (line("class function TFoo.Make: TFoo;"), line("class function TFoo.Make: TFoo;") + 3),
            (line("  repeat"), line("  until True;")),
            (line("{ 여러 줄"), line("  접힌다 }")),
            (line("initialization"), line("end.")),
        ];
        for w in want {
            assert!(got.contains(&w), "{w:?} 없음: {got:?}");
        }
        // 앞선 선언·형·인터페이스 절의 선언은 접지 않는다
        for s in ["  TFwd = class;", "  TProc = procedure(A: Integer) of object;", "procedure Global;", "procedure Helper; forward;"] {
            assert!(got.iter().all(|f| f.0 != line(s)), "{s}: {got:?}");
        }
    }

    #[test]
    fn delphi_form() {
        let code = "object Form1: TForm1
  Caption = 'end'
  object Panel1: TPanel
    Left = 0
    Top = 0
  end
  object List: TListView
    Columns = <
      item
        Caption = 'A'
        Width = 10
      end>
  end
end
";
        let got = folds("dfm", code);
        for w in [(0, 13), (2, 5), (6, 12), (7, 11), (8, 11)] {
            assert!(got.contains(&w), "{w:?}: {got:?}");
        }
    }
}
