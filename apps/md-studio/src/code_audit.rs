//! 코드 탭 구문 강조 전수 점검(2026-11-12, 시험 전용): 앱이 여는 확장자마다 「어느 길로 칠하는가(tree-sitter / 강조 정의 / 안 칠함)
//! · 어떤 언어 이름으로 풀리는가」와 언어별 견본의 토큰 색·접기 후보를 뽑는다.
//!
//! - `cargo test -p md-studio code_audit::print_survey -- --ignored --nocapture` 가 표를 찍는다(사람이 읽는 점검표).
//! - 나머지 시험은 재발 방지: 여는 확장자마다 색이 하나 이상 든다(예외는 [`UNCOLORED`]에 명시), 고친 결함마다 하나.

use std::ops::Range;
use std::path::Path;

use gpui_kit::component::highlighter::{HighlightTheme, LanguageRegistry, SyntaxHighlighter, code_block_fallback_styles};

use crate::doc_kind::{self, DocKind};

/// 파일을 칠하는 길.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Route {
    /// 마크다운 편집기.
    Markdown,
    /// 포크 tree-sitter 강조기(언어 이름).
    TreeSitter(&'static str),
    /// `lumi-highlight` 강조 정의(정의 이름) — `lumi_code_highlight::attach_whole`.
    Definition(&'static str),
    /// 칠하지 않는다. `Some(lang)` = 코드 탭인데 앱에 그 문법이 없다.
    None(Option<&'static str>),
}

/// 탭(`tab.rs` `MdTab::build`)이 이 경로를 칠하는 길 — 같은 판단을 그대로 따른다.
pub(crate) fn route(path: &Path) -> Route {
    crate::code_colors::install();
    match doc_kind::of(Some(path)) {
        DocKind::Markdown => Route::Markdown,
        DocKind::Code(lang) => {
            if LanguageRegistry::singleton().language(lang).is_some() {
                Route::TreeSitter(lang)
            } else {
                Route::None(Some(lang))
            }
        }
        DocKind::Text => match doc_kind::fallback_language(path) {
            Some(name) => Route::Definition(name),
            None => Route::None(None),
        },
    }
}

/// `(바이트 범위, 색)` — 칠한 범위만.
pub(crate) fn colored(path: &Path, code: &str, theme: &HighlightTheme) -> Vec<(Range<usize>, gpui_kit::Hsla)> {
    let styles = match route(path) {
        Route::TreeSitter(lang) => {
            let rope = gpui_kit::component::input::Rope::from(code);
            let mut h = SyntaxHighlighter::new(lang);
            h.update(None, &rope, None);
            h.styles(&(0..code.len()), theme)
        }
        Route::Definition(name) => {
            crate::code_colors::install();
            code_block_fallback_styles(name, code, theme).unwrap_or_default()
        }
        _ => Vec::new(),
    };
    styles.into_iter().filter_map(|(r, s)| s.color.map(|c| (r, c))).collect()
}

/// 접기 후보 `(첫 줄, 끝 줄)`: tree-sitter 는 포크와 같은 규칙(3줄 이상인 이름 붙은 노드), 강조 정의는 `fold_lines`.
pub(crate) fn folds(path: &Path, code: &str) -> Vec<(usize, usize)> {
    match route(path) {
        Route::TreeSitter(lang) => {
            let rope = gpui_kit::component::input::Rope::from(code);
            let mut h = SyntaxHighlighter::new(lang);
            h.update(None, &rope, None);
            let mut out = Vec::new();
            if let Some(tree) = h.tree() {
                let mut c = tree.walk();
                'walk: loop {
                    let n = c.node();
                    let (s, e) = (n.start_position().row, n.end_position().row);
                    if n.is_named() && n.parent().is_some() && e >= s + 2 {
                        out.push((s, e));
                    }
                    if c.goto_first_child() {
                        continue;
                    }
                    loop {
                        if c.goto_next_sibling() {
                            break;
                        }
                        if !c.goto_parent() {
                            break 'walk;
                        }
                    }
                }
            }
            out.sort();
            out.dedup_by_key(|f| f.0);
            out
        }
        Route::Definition(name) => lumi_highlight::definition(name).map(|d| d.fold_lines(code)).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// 테마 색 → 이름(같은 색이면 앞 이름).
const NAMES: &[&str] = &[
    "comment.doc",
    "comment",
    "string",
    "number",
    "keyword",
    "function",
    "property",
    "constant",
    "operator",
    "attribute",
    "variable.special",
    "variable",
    "punctuation",
    "type",
    "string.escape",
    "embedded",
    "title",
];

pub(crate) fn label(theme: &HighlightTheme, color: gpui_kit::Hsla) -> &'static str {
    NAMES.iter().find(|n| theme.style(n).and_then(|s| s.color) == Some(color)).copied().unwrap_or("?")
}

/// 견본: (파일 이름, 코드). 주석·문서 주석·키워드·문자열(여러 줄 포함)·숫자·함수 선언·호출·타입·연산자·전처리기/어노테이션.
pub(crate) const SAMPLES: &[(&str, &str)] = &[
    ("a.c", r##"/* block
   comment */
/** doc */
#include <stdio.h>
#define MAX 0x1F
// line
static int add(int a, int b) { return a + b; }
int main(void) {
    char c = '\n';
    const char *s = "a\"b";
    double d = 1.5e-3;
    unsigned long n = 10UL;
    if (n > 0) { printf("%d\n", add(1, 2)); }
    while (0) {}
    for (;;) break;
    switch (c) { default: break; }
    return sizeof(int);
}
"##),
    ("a.h", "#ifndef A_H\n#define A_H\n/** doc */\ntypedef struct { int x; } P;\nint f(void);\n#endif\n"),
    ("a.cpp", r##"// c
#include <vector>
namespace ns {
template <typename T>
class Box : public Base {
public:
    explicit Box(T v) : v_(v) {}
    virtual ~Box() override = default;
    auto get() const -> T { return v_; }
private:
    T v_;
};
}
int main() {
    auto s = R"(raw
string)";
    std::vector<int> xs{1, 2, 0x10};
    if (xs.empty()) return 1;
    for (auto& x : xs) std::cout << x << '\n';
    return nullptr == nullptr;
}
"##),
    ("a.cs", r##"using System;
/// <summary>doc</summary>
[Serializable]
public class Foo : IBar {
    // c
    /* multi
       line */
    private const int X = 0xFF;
    public string Name { get; set; }
    public void Run(int a) {
        var s = @"line1
line2";
        var t = $"x {a}";
        char c = 'q';
        if (a > 1) Console.WriteLine("x\n");
        foreach (var i in list) { }
        return;
    }
}
"##),
    ("A.java", r##"package a.b;
import java.util.List;
/** doc */
@Override
public class A extends B {
  // c
  /* m
     l */
  private static final long N = 0x1FL;
  public int f(String s) {
    char c = 'x';
    String t = """
        text block
        """;
    if (s != null) { System.out.println("x\n" + 1.5e3); }
    while (true) { break; }
    return s.length();
  }
}
"##),
    ("a.kt", r##"package a
/** doc */
@JvmStatic
fun main(args: Array<String>) {
    // c
    val s = """multi
line"""
    var n: Int = 0x1F
    if (n > 0) println("x $n")
    when (n) { else -> {} }
}
data class P(val x: Int)
"##),
    ("a.swift", r##"import Foundation
/// doc
@objc
func add(_ a: Int, b: Int) -> Int {
    // c
    let s = """
    multi
    """
    var n = 0x1F
    if n > 0 { print("x \(n)") }
    return a + b
}
struct P { let x: Double = 1.5e3 }
"##),
    ("a.go", r##"package main
import "fmt"
// Add doc
func Add(a, b int) int { return a + b }
/* block
   comment */
type P struct { X int `json:"x"` }
func main() {
    s := `raw
string`
    n := 0x1F
    if n > 0 { fmt.Println("x\n", Add(1, 2), s) }
    for i := 0; i < 3; i++ {}
}
"##),
    ("a.rs", r##"//! module doc
/// item doc
#[derive(Debug)]
pub struct P { x: i32 }
// c
/* block
   comment */
fn add(a: i32, b: i32) -> i32 { a + b }
fn main() {
    let s = "multi
line";
    let r = r#"raw"#;
    let c = 'x';
    let n = 0x1Fu8 + 1_000 + 1.5e3 as u8;
    if n > 0 { println!("{}", add(1, 2)); }
    while false {}
    match n { _ => {} }
}
"##),
    ("a.py", r##"#!/usr/bin/env python
"""module doc
second line"""
import os
# c
@decorator
def add(a: int, b: int) -> int:
    """doc
    more"""
    s = f"x {a}"
    t = '''multi
line'''
    n = 0x1F + 1.5e3
    if n > 0 and not None:
        print("x\n", add(1, 2))
    return a + b
class P(Base):
    pass
"##),
    ("a.rb", r##"# c
=begin
block comment
=end
require 'json'
module M
  class P < Base
    def add(a, b)
      s = "x #{a}"
      t = <<~EOS
        heredoc
      EOS
      n = 0x1F
      puts("x") if n > 0
      return a + b
    end
  end
end
"##),
    ("a.php", r##"<?php
// c
/** doc */
namespace App;
#[Attr]
class P extends Base {
    public function add(int $a, int $b): int {
        $s = "x {$a}\n";
        $t = <<<EOT
heredoc
EOT;
        $n = 0x1F;
        if ($n > 0) { echo strlen($s); }
        return $a + $b;
    }
}
"##),
    ("a.js", r##"// c
/** doc */
import x from "y";
/* block
   comment */
export function add(a, b) { return a + b; }
const s = `multi
line ${add(1, 2)}`;
const r = /ab+c/gi;
let n = 0x1F + 1.5e3;
if (n > 0) { console.log("x\n"); }
class P extends Base { constructor() { super(); } }
"##),
    ("a.jsx", r##"// c
export function App({ name }) {
  return <div className="x">{name}</div>;
}
"##),
    ("a.ts", r##"// c
/** doc */
import { x } from "y";
interface P { x: number; }
@Component({})
export class A<T> implements P {
  x = 0x1F;
  add(a: number, b: number): number { return a + b; }
}
const s = `multi
line`;
enum E { A = 1 }
"##),
    ("a.tsx", r##"// c
/** doc */
interface Props { name: string }
export function App({ name }: Props): JSX.Element {
  const n: number = 5;
  return <div className="x">{name}</div>;
}
"##),
    ("a.json", "{\n  \"a\": \"x\",\n  \"n\": 5,\n  \"b\": true,\n  \"z\": null,\n  \"l\": [1, 2.5e3]\n}\n"),
    ("a.yaml", "# c\na: \"x\"\nn: 5\nb: true\nlist:\n  - one\n  - two\ntext: |\n  multi\n  line\n"),
    ("a.yml", "# c\nname: ci\non: [push]\njobs:\n  build:\n    runs-on: ubuntu\n"),
    ("a.toml", "# c\n[package]\nname = \"x\"\nn = 5\nb = true\ns = \"\"\"\nmulti\n\"\"\"\n"),
    ("a.xml", r##"<?xml version="1.0" encoding="UTF-8"?>
<!-- comment
     second -->
<root attr="v">
  <item id='1'>text &amp; more</item>
  <![CDATA[raw <data>]]>
  <empty/>
</root>
"##),
    ("a.html", r##"<!DOCTYPE html>
<!-- c -->
<html>
<head>
  <style>
    .a { color: red; }
  </style>
  <script>
    function f() { return "x"; }
  </script>
</head>
<body class="x"><p>t &amp; u</p></body>
</html>
"##),
    ("a.htm", "<!-- c -->\n<div class=\"x\">t</div>\n"),
    ("a.css", "/* c */\n@media screen {\n  .a > #b:hover {\n    width: 5px;\n    color: #fff;\n    content: \"x\";\n  }\n}\n"),
    ("a.scss", "// c\n/* b */\n$w: 5px;\n@mixin m($x) { width: $x; }\n.a {\n  &:hover { color: #fff; }\n  @include m(10px);\n  .b { content: \"x\"; }\n}\n"),
    ("a.less", "// c\n@w: 5px;\n.a {\n  width: @w;\n  .b { color: #fff; }\n}\n"),
    ("a.sql", r##"-- c
/* block
   comment */
SELECT a, COUNT(*) AS n, 'it''s' AS s
FROM t
WHERE a = 1 AND b <> 2.5 OR c IS NOT NULL
GROUP BY a
ORDER BY n DESC;
create table x (id integer primary key, v varchar(10));
INSERT INTO x VALUES (1, 'a');
"##),
    ("a.sh", r##"#!/bin/bash
# c
NAME="x $HOME"
function add() { echo $(( $1 + $2 )); }
if [ -f "$NAME" ]; then
  echo "yes" | grep -q y
fi
cat <<EOF
heredoc $NAME
EOF
for i in 1 2 3; do echo $i; done
"##),
    ("a.bat", r##"@ECHO OFF
REM c
:: d
SET NAME=x
IF EXIST "%NAME%" (
  ECHO yes
) ELSE (
  echo no
)
:label
GOTO :EOF
call :label 5
"##),
    ("a.cmd", "@echo off\nrem c\nset A=1\nif \"%A%\"==\"1\" echo one\n"),
    ("a.ps1", r##"# c
<# block
   comment #>
function Get-Thing {
    param([string]$Name, [int]$N = 0x1F)
    $s = "x $Name`n"
    $t = @"
here
string
"@
    if ($N -gt 0) { Write-Host $s }
    foreach ($i in 1..3) { }
    return $N
}
Get-Thing -Name 'a'
"##),
    ("a.lua", "-- c\n--[[ block\n  comment ]]\nlocal function add(a, b)\n  return a + b\nend\nlocal s = [[multi\nline]]\nlocal n = 0x1F\nif n > 0 then print(\"x\\n\", add(1, 2)) end\n"),
    ("a.zig", "// c\n/// doc\nconst std = @import(\"std\");\npub fn add(a: i32, b: i32) i32 {\n    return a + b;\n}\npub fn main() void {\n    const s =\n        \\\\multi\n        \\\\line\n    ;\n    const n: u8 = 0x1F;\n    if (n > 0) std.debug.print(\"x\\n\", .{});\n    _ = s;\n}\n"),
    ("a.diff", "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n context\n-old\n+new\n"),
    ("a.ini", "; c\n# d\n[section]\nkey = value\nn = 5\n"),
    ("a.properties", "# c\n! d\nkey=value\nn.x = 5\n"),
    ("a.pas", r##"unit U;
{ brace comment }
(* paren
   comment *)
/// <summary>doc</summary>
interface
uses SysUtils;
type
  TFoo = class(TObject)
  public
    procedure Run(const A: string);
  end;
implementation
{$IFDEF DEBUG}
const X = $FF;
{$ENDIF}
procedure TFoo.Run(const A: string);
var I: Integer;
BEGIN
  IF A <> '' THEN WriteLn('it''s', #13#10, 1.5E3);
  for I := 0 to 5 do Inc(I);
  case I of 1: ; end;
END;
end.
"##),
    ("a.dpr", "program P;\nuses Forms;\n{$R *.res}\nbegin\n  Application.Initialize;\n  Application.Run;\nend.\n"),
    ("a.dfm", "object Form1: TForm1\n  Caption = 'Form1'\n  ClientHeight = 300\n  object Button1: TButton\n    Left = 8\n    Items.Strings = (\n      'a'\n      'b')\n  end\nend\n"),
    ("a.vb", r##"' c
''' <summary>doc</summary>
Imports System
<Serializable>
Public Class Foo
    Private Const X As Integer = &HFF
    Public Function Add(a As Integer, b As Integer) As Integer
        Dim s As String = "x"" y"
        If a > 1 AndAlso b < 2 Then Console.WriteLine(s)
        For i = 0 To 3 : Next
        Return a + b
    End Function
END CLASS
"##),
    ("a.dart", "// c\n/// doc\nimport 'dart:io';\n@override\nclass P extends Base {\n  int add(int a, int b) => a + b;\n}\nvoid main() {\n  var s = '''multi\nline''';\n  final n = 0x1F;\n  if (n > 0) print('x \\$n');\n}\n"),
    ("a.scala", "// c\n/** doc */\npackage a\n@deprecated\nobject Main extends App {\n  def add(a: Int, b: Int): Int = a + b\n  val s = \"\"\"multi\nline\"\"\"\n  val n = 0x1F\n  if (n > 0) println(s\"x $n\")\n}\n"),
    ("a.r", "# c\nadd <- function(a, b) {\n  a + b\n}\ns <- \"x\"\nn <- 0x1F + 1.5e3\nif (n > 0 && TRUE) print(add(1, 2))\nlibrary(stats)\n"),
    ("a.pl", "#!/usr/bin/perl\n# c\nuse strict;\nsub add {\n  my ($a, $b) = @_;\n  return $a + $b;\n}\nmy $s = \"x $a\\n\";\nmy @l = (1, 0x1F);\nif ($s =~ /ab+c/) { print add(1, 2); }\n=pod\ndoc\n=cut\n"),
    ("a.tex", "% c\n\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\\section{Title}\nText $x^2 + 1$ and \\textbf{bold}.\n\\end{document}\n"),
    ("a.proto", "// c\nsyntax = \"proto3\";\npackage a;\nmessage P {\n  string name = 1;\n  int32 n = 2;\n  repeated P kids = 3;\n}\nservice S { rpc Get(P) returns (P); }\n"),
    ("a.graphql", "# c\nquery GetUser($id: ID!) {\n  user(id: $id) {\n    name\n    age\n  }\n}\ntype User { name: String! }\n"),
    ("a.cmake", "# c\ncmake_minimum_required(VERSION 3.20)\nproject(a C CXX)\nset(SRC a.c b.c)\nif(WIN32)\n  add_definitions(-DWIN)\nendif()\nadd_executable(a ${SRC})\n"),
    ("CMakeLists.txt", "# c\ncmake_minimum_required(VERSION 3.20)\nproject(a)\nadd_executable(a main.c)\n"),
    ("Makefile", "# c\nCC = gcc\nCFLAGS := -O2\nall: main.o\n\t$(CC) $(CFLAGS) -o a main.o\n.PHONY: clean\nclean:\n\trm -f *.o\n"),
    ("a.mk", "# c\nCC = gcc\nall:\n\t$(CC) -o a a.c\n"),
    ("Dockerfile", "# c\nFROM rust:1.80 AS build\nWORKDIR /app\nCOPY . .\nRUN cargo build --release && \\\n    strip target/release/a\nENV A=\"x\"\nCMD [\"./a\"]\n"),
    ("build.gradle", "// c\nplugins { id 'java' }\ndependencies {\n  implementation 'a:b:1.0'\n}\ntask hello { doLast { println \"x\" } }\n"),
    ("a.groovy", "// c\nclass P {\n  def add(a, b) { return a + b }\n}\nprintln \"x ${1 + 2}\"\n"),
    ("App.vue", "<template>\n  <div class=\"x\">{{ msg }}</div>\n</template>\n<script>\nexport default { data() { return { msg: \"x\" } } }\n</script>\n<style>\n.x { color: red; }\n</style>\n"),
    ("App.svelte", "<script>\n  let n = 0;\n</script>\n<button on:click={() => n++}>{n}</button>\n<style>\n  button { color: red; }\n</style>\n"),
    ("a.ex", "# c\ndefmodule M do\n  @doc \"\"\"\n  doc\n  \"\"\"\n  def add(a, b), do: a + b\nend\n"),
    ("a.hs", "-- c\n{- block -}\nmodule Main where\nadd :: Int -> Int -> Int\nadd a b = a + b\nmain = putStrLn \"x\"\n"),
    ("a.m", "// c\n#import <Foundation/Foundation.h>\n@interface P : NSObject\n- (int)add:(int)a;\n@end\n"),
    ("a.txt", "plain text\nhttps://example.com\n"),
    ("a.log", "2026-11-12 10:00:00 INFO start\n2026-11-12 10:00:01 ERROR failed\n2026-11-12 10:00:02 WARNING slow\n"),
    ("a.csv", "a,b,c\n1,\"x\",3\n"),
    (".gitignore", "# c\ntarget/\n*.log\n!keep.log\n"),
    (".env", "# c\nA=1\nB=\"x\"\n"),
    ("a.conf", "# c\nserver {\n  listen 80;\n}\n"),
    ("a.cfg", "; c\n[s]\nk = v\n"),
    ("a.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"><!-- c --><rect width=\"5\"/></svg>\n"),
    ("a.dproj", "<Project xmlns=\"x\">\n  <!-- c -->\n  <PropertyGroup Condition=\"'$(Config)'=='Debug'\"/>\n</Project>\n"),
    ("a.inc", "{ c }\nconst X = 1;\n"),
    ("a.kts", "// c\nplugins { kotlin(\"jvm\") }\nval n = 5\n"),
    ("a.mjs", "// c\nexport const n = 5;\n"),
    ("a.patch", "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n"),
    ("a.psm1", "# c\nfunction F { $x = 1 }\n"),
    ("a.hpp", "// c\n#pragma once\nclass A { public: int x; };\n"),
    ("a.cc", "// c\nint main() { return 0; }\n"),
    ("a.exs", "# c\nIO.puts(\"x\")\n"),
    ("a.bash", "# c\necho \"x\"\n"),
    ("a.xhtml", "<!-- c -->\n<html><body class=\"x\">t</body></html>\n"),
    ("a.pyw", "# c\nprint('x')\n"),
    ("a.jsonc", "// c\n{\"a\": 5}\n"),
];

/// 견본으로 칠한 토큰 `(글, 이름)` — 같은 이름이 이어지면 하나로.
pub(crate) fn tokens(path: &Path, code: &str, theme: &HighlightTheme) -> Vec<(String, &'static str)> {
    let mut out: Vec<(Range<usize>, &'static str)> = Vec::new();
    // 강조 정의 길은 이름을 그대로(색은 이름이 겹칠 수 있다 — 어두운 테마는 키워드·이스케이프가 같은 색)
    let named: Vec<(Range<usize>, &'static str)> = match route(path) {
        Route::Definition(name) => lumi_code_highlight::spans(name, code).unwrap_or_default(),
        _ => colored(path, code, theme).into_iter().map(|(r, c)| (r, label(theme, c))).collect(),
    };
    for (r, name) in named {
        if name == "variable" {
            continue;
        }
        match out.last_mut() {
            Some((last, n)) if *n == name && last.end == r.start => last.end = r.end,
            _ => out.push((r, name)),
        }
    }
    out.into_iter().map(|(r, n)| (code[r].to_string(), n)).collect()
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;
    use std::path::Path;

    use super::*;

    fn dark() -> std::sync::Arc<HighlightTheme> {
        lumi_theme::highlight_theme(lumi_theme::Mode::Dark).unwrap()
    }

    /// 사람이 읽는 점검표: 확장자 → 길·언어, 견본 토큰 색, 접기 후보.
    #[test]
    #[ignore]
    fn print_survey() {
        let theme = dark();
        for (name, code) in SAMPLES {
            let path = Path::new(name);
            let r = route(path);
            let toks = tokens(path, code, &theme);
            let f = folds(path, code);
            println!("=== {name}: {r:?} · 색 토큰 {} · 접기 {:?}", toks.len(), f);
            for (t, n) in toks {
                let t: String = t.replace('\n', "⏎").chars().take(40).collect();
                println!("    {n:<14} {t}");
            }
        }
    }

    /// 앱이 여는 확장자·파일 이름(`doc_kind::kind_of_ext`·`kind_of_name` 표 + 강조 정의로만 여는 흔한 것).
    const OPENED: &[&str] = &[
        "x.txt", "x.text", "x.log", "x.csv", "x.tsv", "x.ini", "x.cfg", "x.conf", "x.env", "x.properties", "x.gitignore", "x.gitattributes",
        "x.editorconfig", "x.js", "x.mjs", "x.cjs", "x.jsx", "x.ts", "x.mts", "x.cts", "x.tsx", "x.json", "x.jsonc", "x.jsonl", "x.rs", "x.py",
        "x.pyw", "x.sh", "x.bash", "x.zsh", "x.css", "x.scss", "x.less", "x.html", "x.htm", "x.xhtml", "x.vue", "x.svelte", "x.yaml",
        "x.yml", "x.toml", "x.go", "x.java", "x.lua", "x.zig", "x.diff", "x.patch", "x.c", "x.h", "x.cpp", "x.hpp", "x.cc", "x.cs", "x.kt",
        "x.kts", "x.swift", "x.rb", "x.php", "x.sql", "x.xml", "x.svg", "x.pas", "x.dpr", "x.dpk", "x.inc", "x.dfm", "x.lfm", "x.fmx",
        "x.dproj", "x.groupproj", "x.bat", "x.cmd", "x.ps1", "x.psm1", "x.gradle", "x.groovy", "x.tex", "x.r", "x.pl", "x.dart", "x.ex",
        "x.exs", "x.hs", "x.scala", "x.proto", "x.graphql", "x.cmake", "x.mk", "x.vb", "x.bas", "x.m", "Makefile", "Dockerfile",
        "CMakeLists.txt", ".gitignore", ".env", ".env.local", "LICENSE", "README", "CHANGELOG",
    ];

    /// 열지만 칠하지 않는 것(일부러): 표·글 데이터, 문법도 강조 정의도 없는 언어. 이 목록이 아닌 것은 반드시 색이 든다.
    const UNCOLORED: &[&str] =
        &["x.csv", "x.tsv", "x.text", "x.gitattributes", "x.proto", "x.graphql", "LICENSE", "README", "CHANGELOG"];

    /// 여는 확장자마다 색이 하나 이상 든다 — 같은 길(같은 언어)의 견본으로 칠해 본다. 칠하지 않는 것은 [`UNCOLORED`] 에 적힌 것뿐.
    #[test]
    fn every_opened_file_kind_gets_colors() {
        let theme = dark();
        for name in OPENED {
            let path = Path::new(name);
            assert!(doc_kind::openable(path).is_some(), "{name}: 탐색기에서 열려야 한다");
            let r = route(path);
            if UNCOLORED.contains(name) {
                assert!(matches!(r, Route::None(None)), "{name}: 이제 칠해진다면 UNCOLORED 에서 뺀다 ({r:?})");
                continue;
            }
            assert!(!matches!(r, Route::None(_)), "{name}: 열지만 칠하지 않는다 ({r:?})");
            let (sample_name, code) = SAMPLES
                .iter()
                .find(|(n, _)| route(Path::new(n)) == r)
                .unwrap_or_else(|| panic!("{name}: 같은 길({r:?})의 견본이 없다"));
            assert!(!colored(path, code, &theme).is_empty(), "{name}: {r:?} 견본 {sample_name} 에 색이 없다");
        }
        // 견본은 모두 칠해진다(칠하지 않는 것 빼고)
        for (name, code) in SAMPLES {
            let path = Path::new(name);
            if matches!(route(path), Route::None(_)) {
                assert!(UNCOLORED.iter().any(|u| Path::new(u).extension() == path.extension()), "{name}: 칠하지 않는다");
                continue;
            }
            assert!(!colored(path, code, &theme).is_empty(), "{name}: 색이 없다");
        }
    }

    /// 확장자 → 길·언어(2026-11-12 전수 점검에서 고친 것): `.tsx` 는 문법이 꺼져 있어 강조 없음이었다, `.vue`·`.svelte`·`.env` 는 강조
    /// 없음, `.scss`·`.less` 는 강조 정의 CSS(`//` 주석을 키워드로 칠함).
    #[test]
    fn routes_of_fixed_extensions() {
        assert_eq!(route(Path::new("a.tsx")), Route::TreeSitter("tsx"));
        assert_eq!(route(Path::new("a.jsx")), Route::TreeSitter("javascript"));
        for name in ["a.vue", "a.svelte", "a.htm"] {
            assert_eq!(route(Path::new(name)), Route::TreeSitter("html"), "{name}");
        }
        for name in ["a.scss", "a.less"] {
            assert_eq!(route(Path::new(name)), Route::TreeSitter("css"), "{name}");
        }
        for name in [".env", ".env.local", "prod.env", "a.ini", "a.properties"] {
            assert_eq!(route(Path::new(name)), Route::Definition("INI"), "{name}");
        }
        for (name, def) in [("a.h", "C++"), ("a.hpp", "C++"), ("a.cs", "C#"), ("a.sql", "SQL - Standard"), ("Makefile", "Makefile"), ("Dockerfile", "Dockerfile"), ("a.ps1", "PowerShell"), ("a.bat", "Batch"), ("a.cmd", "Batch")] {
            assert_eq!(route(Path::new(name)), Route::Definition(def), "{name}");
        }
        assert_eq!(route(Path::new("a.yml")), Route::TreeSitter("yaml"));
    }

    /// 견본 토큰 하나의 색 이름(`label`): `needle` 첫 글자.
    fn name_at(file: &str, needle: &str) -> Option<&'static str> {
        let theme = dark();
        let code = SAMPLES.iter().find(|(n, _)| *n == file).unwrap_or_else(|| panic!("{file}")).1;
        let at = code.find(needle).unwrap_or_else(|| panic!("{file}: {needle:?}"));
        colored(Path::new(file), code, &theme).into_iter().find(|(r, _)| r.start <= at && at < r.end).map(|(_, c)| label(&theme, c))
    }

    /// TSX·JSX: 문자열·주석·숫자가 칠해지고 소문자 JSX 태그는 HTML 태그와 같은 색(키워드 색), 속성은 HTML 속성 색.
    #[test]
    fn tsx_and_jsx_get_colors_and_tags() {
        assert_eq!(name_at("a.tsx", "// c"), Some("comment"));
        assert_eq!(name_at("a.tsx", "/** doc"), Some("comment.doc"));
        assert_eq!(name_at("a.tsx", "interface"), Some("keyword"));
        assert_eq!(name_at("a.tsx", "\"x\""), Some("string"));
        assert_eq!(name_at("a.tsx", "5;"), Some("number"));
        for file in ["a.tsx", "a.jsx"] {
            assert_eq!(name_at(file, "div className"), Some("keyword"), "{file}: 태그");
            assert_eq!(name_at(file, "className"), Some("attribute"), "{file}: 속성");
        }
    }

    /// Python 모듈 독스트링 앞에 `#!` 줄이 있어도 문서 주석 색(전에는 문자열 색).
    #[test]
    fn python_module_docstring_after_shebang() {
        assert_eq!(name_at("a.py", "\"\"\"module doc"), Some("comment.doc"));
        assert_eq!(name_at("a.py", "\"\"\"doc"), Some("comment.doc"));
        assert_eq!(name_at("a.py", "'''multi"), Some("string"));
    }

    /// 강조 정의 길(코드 탭)의 고친 결함: 숫자 꼴(지수·접미사), 여러 줄 문자열 둘째 줄, C++ 템플릿 인자, SQL `AS`·`NULL`·형, 제어문
    /// 키워드가 함수 색이 아님.
    #[test]
    fn definition_route_fixes_reach_the_code_tab() {
        assert_eq!(name_at("a.c", "1.5e-3"), Some("number"));
        assert_eq!(name_at("a.c", "10UL"), Some("number"));
        assert_eq!(name_at("a.c", "sizeof"), Some("keyword"));
        assert_eq!(name_at("a.cs", "line2"), Some("string"));
        assert_eq!(name_at("a.kt", "line\"\"\""), Some("string"));
        assert_eq!(name_at("a.ps1", "here\n"), Some("string"));
        assert_eq!(name_at("a.cpp", "int> xs"), Some("keyword"));
        assert_eq!(name_at("a.cpp", "#include <vector>"), Some("keyword"), "지시어(전처리기 = 키워드 색)");
        assert_eq!(name_at("a.cpp", "<vector>"), Some("keyword"));
        assert_eq!(name_at("a.sql", "AS n"), Some("keyword"));
        assert_eq!(name_at("a.sql", "NULL"), Some("keyword"));
        assert_eq!(name_at("a.sql", "varchar"), Some("keyword"));
        assert_eq!(name_at("a.dart", "int add"), Some("keyword"));
        assert_eq!(name_at("a.php", "0x1F"), Some("number"));
        assert_eq!(name_at("a.php", "strlen"), Some("function"));
    }

    /// 접기: 함수·클래스·블록이 있는 견본은 접기 후보가 하나 이상 나온다(tree-sitter 는 3줄 이상 노드, 강조 정의는 `fold_lines`).
    #[test]
    fn samples_with_blocks_fold() {
        for name in [
            "a.c", "a.h", "a.cpp", "a.cs", "A.java", "a.kt", "a.swift", "a.go", "a.rs", "a.py", "a.rb", "a.php", "a.jsx", "a.ts", "a.tsx",
            "a.json", "a.yaml", "a.toml", "a.xml", "a.html", "a.css", "a.scss", "a.sh", "a.ps1", "a.lua", "a.zig", "a.pas", "a.dfm", "a.vb",
            "a.dart", "a.scala", "a.r", "a.pl", "a.cmake", "Makefile", "App.vue",
        ] {
            let code = SAMPLES.iter().find(|(n, _)| *n == name).unwrap().1;
            assert!(!folds(Path::new(name), code).is_empty(), "{name}: 접기 후보가 없다");
        }
    }
}
