//! 문서 종류(`doc_kind.rs`): `.txt`·소스코드는 손님으로 연다 — 편집은 되지만 미리보기·목차·서식 명령은 마크다운 문서에서만.

use super::*;

fn enabled(cx: &mut TestAppContext, id: &str) -> bool {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).unwrap().is_enabled(cx))
}

fn open(cx: &mut TestAppContext, h: &Harness, name: &str, text: &str) -> Entity<MdTab> {
    let path = h.dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![path], window, cx))).unwrap();
    settle(cx, h);
    active_tab(cx)
}

#[gpui::test]
fn text_and_code_tabs_edit_but_markdown_commands_are_off(cx: &mut TestAppContext) {
    let h = start(cx);
    // 마크다운 문서: 서식·삽입·보기 형태가 켜져 있다
    let md = open(cx, &h, "글.md", "# 제목\n\n본문\n");
    assert!(cx.read(|cx| md.read(cx).is_markdown()));
    for id in ["format.bold", "view.mode_split", "tools.number_headings", "file.export"] {
        assert!(enabled(cx, id), "마크다운 문서에서 {id}");
    }

    // 소스코드: 코드 탭(마크다운 아님), 마크다운 전용 명령은 꺼지고 편집·찾기·저장은 그대로
    let code = open(cx, &h, "main.py", "# 주석은 제목이 아니다\nprint('hi')\n");
    assert!(cx.read(|cx| !code.read(cx).is_markdown() && !code.read(cx).is_plugin()));
    for id in ["format.bold", "view.mode_split", "view.preview", "tools.number_headings", "file.export", "editor.line_comment"] {
        assert!(!enabled(cx, id), "코드 탭에서 {id} 는 꺼진다");
    }
    for id in ["edit.find", "file.save_as", "editor.line_duplicate", "go.line"] {
        assert!(enabled(cx, id), "코드 탭에서도 {id}");
    }
    // 저장은 고친 문서에서만 켜진다(2026-11-13: 방금 연 문서는 저장할 것이 없다)
    assert!(!enabled(cx, "file.save"), "방금 연 문서");
    // 공통 편집 도구 모음: 저장·찾기·북마크는 있고, 보기 형태·굵게 단추는 없다
    frame(cx, &h);
    let has = |cx: &mut TestAppContext, sel: &'static str| gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel).is_some();
    assert!(has(cx, "md-etb"), "코드 탭에도 도구 모음 줄");
    for id in crate::editor_toolbar::PLAIN_GROUPS.iter().flat_map(|g| g.iter().map(|(id, _)| *id)) {
        let spec_has_icon = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some_and(|s| s.icon_name().is_some()));
        assert!(spec_has_icon, "공통 도구 모음 명령 {id} 에 아이콘");
        assert!(enabled(cx, id) || matches!(id, "edit.undo" | "edit.redo" | "edit.cut" | "edit.copy" | "edit.paste" | "go.bookmark_prev" | "go.bookmark_next" | "file.save"), "코드 탭에서 {id}");
    }
    // 목차는 비어 있다(`# 주석` 을 제목으로 읽지 않는다)
    let o = outline(cx);
    frame(cx, &h);
    assert_eq!(cx.read(|cx| o.read(cx).rows().len()), 0, "코드 탭의 목차");
    // 고친 것은 그대로 저장된다
    set_text(cx, &h, "print('bye')\n", 0..0);
    run_command(cx, &h, "file.save");
    settle(cx, &h);
    assert_eq!(std::fs::read_to_string(h.dir.path().join("main.py")).unwrap().replace("\r\n", "\n"), "print('bye')\n");

    // 일반 텍스트도 같다
    let txt = open(cx, &h, "메모.txt", "# 그냥 글자\n**별표도 그대로**\n");
    assert!(cx.read(|cx| !txt.read(cx).is_markdown()));
    assert!(!enabled(cx, "format.bold") && enabled(cx, "edit.find"));

    // 마크다운 탭으로 돌아오면 다시 켜진다
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![h.dir.path().join("글.md")], window, cx))).unwrap();
    settle(cx, &h);
    assert!(enabled(cx, "format.bold") && enabled(cx, "view.mode_split"));
}

/// 떠 있는 문맥 툴바(굵게·기울임 …)는 마크다운 문서에서만 뜬다(2026-11-25 사용자 「파일 포맷이 마크다운일 때에만」) —
/// `.txt`·소스코드 탭에서 글을 골라도 뜨지 않는다.
#[gpui::test]
fn context_bar_shows_only_in_markdown_tabs(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let shown = |cx: &mut TestAppContext, h: &Harness, name: &str| -> bool {
        open(cx, h, name, "");
        set_text(cx, h, "alpha beta gamma\n", 6..10);
        cx.executor().advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
        frame(cx, h);
        frame(cx, h);
        gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("md-context-bar").is_some()
    };
    assert!(shown(cx, &h, "글.md"), "마크다운 문서에서 글을 고르면 툴바가 뜬다");
    assert!(!shown(cx, &h, "메모.txt"), "텍스트 탭에는 뜨지 않는다");
    assert!(!shown(cx, &h, "main.py"), "코드 탭에는 뜨지 않는다");
}

/// 문법이 앱에 없는 언어(델파이·C#·SQL …)의 코드 탭: 강조 정의(마크다운 코드 블록과 같은 125종)로 문서 전체를 칠한다.
#[gpui::test]
fn languages_without_a_grammar_are_painted_by_the_definitions(cx: &mut TestAppContext) {
    let h = start(cx);
    for (name, text, word) in [
        ("Unit1.pas", "unit Unit1;
interface
// 주석
procedure A;
implementation
end.
", "procedure"),
        ("Form1.dfm", "object Form1: TForm1
  Caption = 'x'
end
", "object"),
        ("a.cs", "// c
public class A { }
", "public"),
        ("q.sql", "select 1 from dual;
", "select"),
    ] {
        let tab = open(cx, &h, name, text);
        assert!(cx.read(|cx| !tab.read(cx).is_markdown()), "{name}");
        let editor = cx.read(|cx| tab.read(cx).primary_editor().clone());
        wait_until(cx, name, |cx| {
            frame(cx, &h);
            let (list, _) = cx.read(|cx| crate::fence_colors::painted_for_test(&editor, cx));
            let at = text.find(word).unwrap();
            list.iter().any(|d| d.range.start <= at && at < d.range.end)
        });
    }
}

/// 델파이 코드 탭의 XML 문서 주석(2026-11-12 사용자 요청 「삼중 주석 내의 하이라이터 개선」): `<summary>` 태그는 본문과 다른 색,
/// 본문은 문서 주석 색, 속성 값은 문자열 색으로 실제 꾸밈이 걸린다.
#[gpui::test]
fn delphi_xml_doc_comment_tags_are_painted(cx: &mut TestAppContext) {
    let h = start(cx);
    let text = "unit Unit1;
interface
type
  TFoo = class
    /// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>
    /// <param name=\"A\">값</param>
    procedure Run(const A: string);
  end;
implementation
end.
";
    let tab = open(cx, &h, "Unit1.pas", text);
    let editor = cx.read(|cx| tab.read(cx).primary_editor().clone());
    let color_at = |list: &[gpui_kit::component::input::TextDecoration], needle: &str| {
        let at = text.find(needle).unwrap();
        list.iter().find(|d| d.range.start <= at && at < d.range.end).and_then(|d| d.style.color)
    };
    wait_until(cx, "문서 주석 태그 색", |cx| {
        frame(cx, &h);
        let (list, _) = cx.read(|cx| crate::fence_colors::painted_for_test(&editor, cx));
        color_at(&list, "<summary>").is_some() && color_at(&list, "같은 줄").is_some()
    });
    let (list, _) = cx.read(|cx| crate::fence_colors::painted_for_test(&editor, cx));
    let theme = cx.read(|cx| {
        use gpui_kit::component::ActiveTheme as _;
        cx.theme().highlight_theme.clone()
    });
    let named = |name: &str| theme.style(name).and_then(|s| s.color);
    assert_eq!(color_at(&list, "같은 줄"), named("comment.doc"), "본문 = 문서 주석 색");
    // 태그·속성 이름은 보통 주석 색(물러난다), 값은 본문과 같다 — 코드 색(키워드·문자열)을 쓰지 않는다
    assert_eq!(color_at(&list, "<summary>"), named("comment"), "태그");
    assert_eq!(color_at(&list, "</summary>"), named("comment"), "닫는 태그");
    assert_eq!(color_at(&list, "name="), named("comment"), "속성 이름");
    assert_eq!(color_at(&list, "\"A\""), named("comment.doc"), "속성 값");
    assert_ne!(color_at(&list, "<summary>"), named("keyword"), "태그 ≠ 키워드 색");
}

/// 문법 없는 언어의 코드 탭도 접힌다(2026-11-12 사용자 지적 「델파이는 접기가 지원되지 않는다」): 강조 정의로 센 범위가 포크 편집기의
/// 접기 후보가 된다(`code_folds.rs`). 델파이는 프로시저·`begin … end`·클래스·`{$REGION}`·유닛 절, 그 밖은 괄호·영역 표시.
#[gpui::test]
fn languages_without_a_grammar_fold(cx: &mut TestAppContext) {
    let h = start(cx);
    let pas = "unit Unit1;
interface
type
  TFoo = class(TObject)
  public
    procedure Run;
  end;
implementation
{$REGION 'x'}
procedure TFoo.Run;
var
  I: Integer;
begin
  for I := 0 to 1 do
  begin
    WriteLn(I);
  end;
end;
{$ENDREGION}
end.
";
    let cs = "namespace N
{
    #region 필드
    class A
    {
        int a;
    }
    #endregion
}
";
    for (name, text, starts) in [
        ("Unit1.pas", pas, &["interface", "  TFoo = class(TObject)", "implementation", "{$REGION 'x'}", "procedure TFoo.Run;", "  begin"][..]),
        ("a.cs", cs, &["{", "    #region 필드", "    {"][..]),
    ] {
        let tab = open(cx, &h, name, text);
        let editor = cx.read(|cx| tab.read(cx).primary_editor().clone());
        let lines: Vec<usize> = starts.iter().map(|s| text.lines().position(|l| l == *s).unwrap_or_else(|| panic!("{s}"))).collect();
        wait_until(cx, name, |cx| {
            frame(cx, &h);
            cx.read(|cx| lines.iter().all(|&l| editor.read(cx).display_map().is_fold_candidate(l)))
        });
        // 접을 것이 없는 줄은 후보가 아니다
        assert!(cx.read(|cx| !editor.read(cx).display_map().is_fold_candidate(0)) || name.ends_with(".cs"), "{name}: 첫 줄");
    }
}

/// 보기 > 구문 강조를 껐다 켜도 코드 탭은 제 언어를 지킨다(예전: 모든 탭이 `markdown` 으로 바뀌어 코드 탭이 마크다운으로 칠해졌다).
#[gpui::test]
fn syntax_toggle_keeps_the_code_tab_language(cx: &mut TestAppContext) {
    let h = start(cx);
    let code = open(cx, &h, "main.py", "# c\nprint(1)\n");
    let editor = cx.read(|cx| code.read(cx).primary_editor().clone());
    open(cx, &h, "글.md", "# 제목\n");
    run_command(cx, &h, "view.syntax_highlight");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| editor.read(cx).language_name()).as_ref(), "text", "끄면 강조 없음");
    run_command(cx, &h, "view.syntax_highlight");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| editor.read(cx).language_name()).as_ref(), "python", "켜면 제 언어");
}

/// 한영 변환(도구 메뉴·Ctrl+Alt+H): 캐럿 앞 낱말을 바꾸고, 한 번 더 부르면 되돌아간다. 자동으로는 바뀌지 않는다(상태 칸도 없다).
#[gpui::test]
fn hangul_swap_converts_the_word_before_the_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "오늘은 gksrmf";
    set_text(cx, &h, body, body.len()..body.len());
    frame(cx, &h);
    assert!(gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("md-status-hangul").is_none(), "상태 표시줄 칸 없음");
    assert_eq!(text(cx), body, "자동으로 바뀌지 않는다");
    run_command(cx, &h, "tools.hangul_fix");
    settle(cx, &h);
    assert_eq!(text(cx), "오늘은 한글");
    run_command(cx, &h, "tools.hangul_fix");
    settle(cx, &h);
    assert_eq!(text(cx), body, "다시 누르면 되돌아간다");
}

/// 탭 줄 이름: 문서 맨 앞에 제목(머리 줄 `-- title:` 또는 앞맺음 `title:`)이 있으면 그것, 없으면 파일 이름. 글을 고치면 따라온다.
/// 파일 이름이 필요한 곳이 쓰는 `title()` 은 그대로다. 코드 탭은 제목을 읽지 않는다.
#[gpui::test]
fn tab_label_follows_the_document_title(cx: &mut TestAppContext) {
    let h = start(cx);
    let tab = open(cx, &h, "catalog.md", "-- title: 마크다운 샘플 문서 카탈로그\n\n# 본문\n");
    let label = |cx: &mut TestAppContext, tab: &Entity<MdTab>| cx.read(|cx| (tab.read(cx).tab_label(cx), tab.read(cx).title()));
    assert_eq!(label(cx, &tab), ("마크다운 샘플 문서 카탈로그".to_string(), "catalog.md".to_string()));
    // 창 메뉴의 문서 목록도 같은 이름
    frame(cx, &h);
    assert!(cx.read(|cx| crate::area::docs_state(cx).titles.iter().any(|t| t == "마크다운 샘플 문서 카탈로그")), "창 메뉴 목록");
    // 제목 줄을 지우면 파일 이름으로, 앞맺음으로 적으면 그 제목으로
    set_text(cx, &h, "# 본문\n", 0..0);
    assert_eq!(label(cx, &tab).0, "catalog.md");
    set_text(cx, &h, "---\ntitle: \"앞맺음 제목\"\n---\n# 본문\n", 0..0);
    assert_eq!(label(cx, &tab).0, "앞맺음 제목");
    // 코드 탭: 파일 이름 그대로
    let code = open(cx, &h, "a.yaml", "title: 설정\n");
    assert_eq!(label(cx, &code).0, "a.yaml");
}

/// 삽입 > 다이어그램(2026-11-12 사용자 「삽입 메뉴에 mermaid 관련이 없다」 → 같은 날 종류별 항목을 하나로: 넷이 사실상 하나다): 순서도 예제가 든
/// ```mermaid 블록을 캐럿 자리에 넣고, 그 예제를 앱의 Mermaid 그리기(merman)가 그린다(넣자마자 오류가 뜨는 예제는 쓸모가 없다).
/// 삽입 메뉴의 항목 이름에는 「삽입」을 붙이지 않는다(명령 팔레트의 이름은 그대로).
#[gpui::test]
fn insert_menu_has_one_diagram_sample_that_renders(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 문서\n\n", 8..8);
    focus_editor(cx, &h);
    run_command(cx, &h, "insert.diagram");
    let doc = text(cx);
    assert!(doc.contains("```mermaid\nflowchart TD\n") && doc.contains("A[시작]") && doc.trim_end().ends_with("```"), "{doc}");
    // 캐럿은 블록 다음 줄에(닫는 울타리 줄에 남으면 실시간 미리보기가 코드와 그림을 함께 보인다, 2026-11-12)
    let e = editor(cx);
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert!(caret > doc.rfind("```").unwrap() + 3 && doc[..caret].ends_with('\n'), "캐럿 {caret}: {doc:?}");
    let block = crate::insert::diagram_block();
    assert!(!block.contains('%'), "바뀌지 않은 낱말 자리가 남았다: {block}");
    assert!(!block.contains("mddiag"), "번역 키가 그대로 들어갔다: {block}");
    let body = block.trim_start_matches("```mermaid\n").trim_end_matches("```");
    let drawn = md_studio_render::diagram_png(md_studio_render::DiagramKind::Mermaid, body, &Default::default());
    assert!(drawn.is_ok(), "그리지 못한다: {:?}\n{body}", drawn.err());
    // 종류별 예제 명령은 없다(다이어그램 한 항목)
    cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        for kind in ["flowchart", "sequence", "class", "state", "er", "gantt", "pie", "mindmap"] {
            assert!(reg.get(&format!("insert.diagram_{kind}")).is_none(), "{kind}");
        }
    });
    // 메뉴에서만 쓰는 이름: 「삽입」 없이. 팔레트 이름은 그대로
    for (id, menu, palette) in [("insert.table", "표...", "표 삽입..."), ("insert.diagram", "다이어그램", "다이어그램 삽입")] {
        assert_eq!(lumi_i18n::t!(&format!("action.{id}.menu")), menu, "{id}");
        assert_eq!(lumi_i18n::t!(&format!("action.{id}")), palette, "{id}");
    }
}
