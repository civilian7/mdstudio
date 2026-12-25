//! `syntax_ext` 시험: 원본 markdown-it 플러그인(mark·ins·sub·sup·container·deflist·attrs)과 `obsidian.ts` 규칙을 사례로 옮겼다.

use super::*;

/// 다듬기 → 파싱 → 다시 쓰기 결과를 HTML 비슷한 글로(시험이 읽기 쉽게).
fn html_of(src: &str) -> String {
    let ready = prepare_blocks(src);
    let mut root = crate::safe::parse(&ready).expect("파싱");
    transform(&mut root, &ready);
    let mut out = String::new();
    write(&root, &mut out);
    out.trim_end().to_string()
}

fn write(node: &Node, out: &mut String) {
    let wrap = |out: &mut String, tag: &str, children: &[Node]| {
        out.push_str(&format!("<{tag}>"));
        for c in children {
            write(c, out);
        }
        out.push_str(&format!("</{tag}>"));
    };
    match node {
        Node::Root(r) => r.children.iter().for_each(|c| {
            write(c, out);
            out.push('\n');
        }),
        Node::Paragraph(p) => wrap(out, "p", &p.children),
        Node::Heading(h) => wrap(out, &format!("h{}", h.depth), &h.children),
        Node::Strong(s) => wrap(out, "strong", &s.children),
        Node::Emphasis(s) => wrap(out, "em", &s.children),
        Node::Delete(s) => wrap(out, "del", &s.children),
        Node::Text(t) => out.push_str(&t.value),
        Node::InlineCode(c) => out.push_str(&format!("<code>{}</code>", c.value)),
        Node::Math(m) => out.push_str(&format!("<math>{}</math>", m.value)),
        Node::Html(h) => out.push_str(&h.value),
        Node::Code(c) => out.push_str(&format!("<pre {}|{}>{}</pre>", c.lang.as_deref().unwrap_or(""), c.meta.as_deref().unwrap_or(""), c.value)),
        Node::MdxJsxTextElement(e) => {
            let tag = match e.name.as_deref() {
                Some(SUB) => "sub",
                Some(SUP) => "sup",
                Some(TAG) => "tag",
                Some(BLOCK_ID) => "bid",
                Some(ABBR) => {
                    out.push_str(&format!("<abbr {}>", abbr_title(e).unwrap_or("")));
                    e.children.iter().for_each(|c| write(c, out));
                    out.push_str("</abbr>");
                    return;
                }
                _ => "jsx",
            };
            wrap(out, tag, &e.children)
        }
        Node::Image(i) => out.push_str(&format!("<img {}>", i.url)),
        other => {
            if let Some(ch) = other.children() {
                for c in ch {
                    write(c, out);
                }
            }
        }
    }
}

/// 다시 쓴 나무의 모든 노드 위치가 원문 범위 안이고, 글 노드의 위치는 그 값의 원문을 가리킨다.
fn positions_hold(src: &str) {
    let ready = prepare_blocks(src).into_owned();
    let mut root = crate::safe::parse(&ready).unwrap();
    transform(&mut root, &ready);
    fn check(n: &Node, src: &str) {
        if let Some(p) = n.position() {
            assert!(p.start.offset <= p.end.offset && p.end.offset <= src.len(), "{n:?}");
            if let Node::Text(t) = n
                && !t.value.contains(['\\', '&', '\n'])
            {
                assert_eq!(&src[p.start.offset..p.end.offset], t.value, "글 노드 위치");
            }
            if let Node::Html(h) = n
                && (h.value == "<mark>" || h.value == "</mark>")
            {
                assert_eq!(&src[p.start.offset..p.end.offset], "==");
            }
        }
        if let Some(ch) = n.children() {
            ch.iter().for_each(|c| check(c, src));
        }
    }
    check(&root, &ready);
}

#[test]
fn mark_and_ins() {
    assert_eq!(html_of("==Foo=="), "<p><mark>Foo</mark></p>");
    assert_eq!(html_of("x ==foo bar== y"), "<p>x <mark>foo bar</mark> y</p>");
    assert_eq!(html_of("==foo\nbar=="), "<p><mark>foo\nbar</mark></p>");
    assert_eq!(html_of("foo==bar==baz"), "<p>foo<mark>bar</mark>baz</p>");
    assert_eq!(html_of("x ==== y"), "<p>x ==== y</p>");
    assert_eq!(html_of("== x =="), "<p>== x ==</p>", "공백에 붙은 구분자는 열고 닫지 못한다");
    assert_eq!(html_of("\\==foo=="), "<p>==foo==</p>", "이스케이프한 것은 구분자가 아니다");
    assert_eq!(html_of("==**굵게** 안=="), "<p><mark><strong>굵게</strong> 안</mark></p>", "형제 노드를 넘어 짝");
    assert_eq!(html_of("**==a==**"), "<p><strong><mark>a</mark></strong></p>");
    assert_eq!(html_of("++삽입++ 과 ==형광=="), "<p><u>삽입</u> 과 <mark>형광</mark></p>");
    assert_eq!(html_of("++삽입== 아닌 ++삽입++"), "<p>++삽입== 아닌 <u>삽입</u></p>", "원본 골든(문법 견본)과 같은 짝(가까운 것)");
    assert_eq!(html_of("`==코드==` ==밖=="), "<p><code>==코드==</code> <mark>밖</mark></p>");
}

#[test]
fn sub_and_sup() {
    assert_eq!(html_of("H~2~O"), "<p>H<sub>2</sub>O</p>");
    assert_eq!(html_of("x^2^ 과 27m^3^"), "<p>x<sup>2</sup> 과 27m<sup>3</sup></p>");
    assert_eq!(html_of("~a b~"), "<p>~a b~</p>", "공백이 있으면 첨자가 아니다");
    assert_eq!(html_of("~~지움~~ 과 H~2~O"), "<p><del>지움</del> 과 H<sub>2</sub>O</p>");
    assert_eq!(html_of("~~ 혼자"), "<p>~~ 혼자</p>");
    assert_eq!(html_of("^^"), "<p>^^</p>");
    assert!(html_of("$x^2$ 와 a^b^").contains("<sup>b</sup>") && !html_of("$x^2$ 와 a^b^").contains("<sup>2"), "수식 안 ^ 는 그대로");
}

#[test]
fn tags_and_block_ids() {
    assert_eq!(
        html_of("태그: #프로젝트 #todo/급함 #v2 — 이건 태그가 아니다: C# · #123"),
        "<p>태그: <tag>#프로젝트</tag> <tag>#todo/급함</tag> <tag>#v2</tag> — 이건 태그가 아니다: C# · #123</p>"
    );
    assert_eq!(html_of("#첫머리 글"), "<p><tag>#첫머리</tag> 글</p>");
    assert_eq!(html_of("주소 https://a/b#c 끝"), "<p>주소 https://a/b#c 끝</p>");
    assert_eq!(html_of("이 문단에는 블록 참조. ^blk-1"), "<p>이 문단에는 블록 참조. <bid>^blk-1</bid></p>");
    assert_eq!(html_of("가운데 ^abc 는 글자"), "<p>가운데 ^abc 는 글자</p>");
    assert_eq!(html_of("a^b"), "<p>a^b</p>");
}

#[test]
fn obsidian_comments() {
    assert_eq!(html_of("주석은 %%이 글자가 사라져야 한다%% 지워진다."), "<p>주석은  지워진다.</p>");
    assert_eq!(html_of("넘어서 %%a **b** c%% 끝"), "<p>넘어서  끝</p>");
    assert_eq!(html_of("닫히지 않은 주석은 %% 그대로"), "<p>닫히지 않은 주석은 %% 그대로</p>");
    let src = "앞\n\n%%\n여러 줄 주석.\n이 줄도.\n%%\n\n뒤";
    let ready = prepare_blocks(src);
    assert_eq!(ready.len(), src.len(), "바이트 수를 지킨다");
    assert_eq!(ready.matches('\n').count(), src.matches('\n').count());
    assert_eq!(html_of(src), "<p>앞</p>\n<p>뒤</p>");
    // 닫는 `%%` 가 없으면 그대로(본문이 사라지지 않게)
    assert!(html_of("%%\n남아야 한다").contains("남아야 한다"));
    // 울타리 안은 건드리지 않는다
    assert!(html_of("```\n%%\n코드\n%%\n```").contains("%%\n코드\n%%"));
    // TeX 주석 %% 가 든 수식 블록
    assert!(html_of("$$\n%%\nx\n%%\n$$").contains("%%"), "수식 블록 안도 그대로");
}

#[test]
fn boxes_become_fences_with_same_lines() {
    let src = "::: note 제목\n`:::` 컨테이너\n:::\n\n뒤";
    let ready = prepare_blocks(src);
    assert_eq!(ready.matches('\n').count(), src.matches('\n').count());
    assert_eq!(html_of(src), "<pre lumi-box|note 제목>`:::` 컨테이너</pre>\n<p>뒤</p>");
    // 안쪽 울타리·자식 상자보다 긴 울타리
    let nested = "::::columns\n:::col\n~~~\n코드\n~~~\n:::\n:::col\n둘\n:::\n::::";
    let ready = prepare_blocks(nested);
    let first = ready.lines().next().unwrap();
    assert!(first.starts_with("~~~~~lumi-box columns"), "{first}");
    let out = html_of(nested);
    assert!(out.starts_with("<pre lumi-box|columns>"), "{out}");
    // 같은 쌍점 수로 쌓아도 안쪽부터 닫힌다(Pandoc)
    let same = "::: details 접기\n::: tip\n안\n:::\n밖\n:::\n끝";
    let out = html_of(same);
    assert!(out.starts_with("<pre lumi-box|details 접기>"), "{out}");
    assert!(out.ends_with("<p>끝</p>"), "{out}");
    // 이름 없는 `:::` 는 상자가 아니다, 닫히지 않은 상자는 끝까지
    assert_eq!(html_of(":::\n글"), "<p>:::\n글</p>");
    assert!(html_of("::: warning\n안 닫힘").starts_with("<pre lumi-box|warning>"));
    // 모르는 이름도 상자, `{.이름}` 꼴
    assert!(html_of("::: 메모 a\nx\n:::").starts_with("<pre lumi-box|메모 a>"));
    assert!(html_of("::: {.tip} 제목\nx\n:::").starts_with("<pre lumi-box|tip 제목>"));
    // 코드 울타리 안의 ::: 는 그대로
    assert!(html_of("```\n::: note\n```").contains("::: note"));
    // CRLF
    let crlf = "::: note\r\n안\r\n:::\r\n";
    assert_eq!(prepare_blocks(crlf).matches("\r\n").count(), 3);
}

#[test]
fn box_kinds_and_columns() {
    assert_eq!(BoxKind::of("note"), BoxKind::Note);
    assert_eq!(BoxKind::of("Details"), BoxKind::Details);
    assert_eq!(BoxKind::of("메모"), BoxKind::Other);
    assert_eq!(box_info(Some("tip 내 제목")), ("tip".into(), "내 제목".into()));
    let ready = prepare_blocks("::: columns\n::: col\n왼쪽\n:::\n::: col\n오른쪽\n:::\n:::");
    let root = crate::safe::parse(&ready).unwrap();
    let Node::Code(code) = &root.children().unwrap()[0] else { panic!() };
    let cols = split_columns(&code.value);
    assert_eq!(cols.iter().map(|c| c.1.trim()).collect::<Vec<_>>(), ["왼쪽", "오른쪽"]);
    assert_eq!(&code.value[cols[1].0..cols[1].0 + 9], "오른쪽");
    assert!(split_columns("한 덩어리\n둘째 줄").is_empty());
    assert_eq!(split_columns("왼\n\n오른").len(), 2);
}

#[test]
fn definition_lists() {
    assert_eq!(
        deflist("정의 목록의 용어\n: 뜻풀이 첫 줄\n: 뜻풀이 둘째 줄"),
        Some(DefItem { term: Some("정의 목록의 용어".into()), defs: vec!["뜻풀이 첫 줄".into(), "뜻풀이 둘째 줄".into()] })
    );
    assert_eq!(deflist("마크다운\n:   읽기 쉬운 평문.\n이어지는 줄").unwrap().defs, ["읽기 쉬운 평문.\n이어지는 줄"]);
    assert_eq!(deflist(":   용어 없이 뜻만").unwrap().term, None);
    assert_eq!(deflist("두 줄\n용어\n: 뜻"), None, "용어는 한 줄");
    assert_eq!(deflist("그냥 문단"), None);
    assert_eq!(deflist("시간\n:10시"), None, "표지 뒤 공백 필요");
    assert_eq!(deflist("a\n: "), None, "빈 뜻풀이");
}

#[test]
fn attributes() {
    assert_eq!(html_of("### 속성 {#내가-정한-아이디 .강조}"), "<h3>속성</h3>");
    assert_eq!(html_of("글 {.cls}"), "<p>글</p>");
    assert_eq!(html_of("글 {아님}"), "<p>글 {아님}</p>", "낱말만 있으면 속성이 아니다");
    assert_eq!(html_of("![a](x.png){width=320 height=200}"), "<p><img src=\"x.png\" alt=\"a\" width=\"320\" height=\"200\" /></p>");
    assert_eq!(html_of("![a](x.png){.c} 뒤"), "<p><img x.png> 뒤</p>");
    assert_eq!(html_of("**굵게**{.red} 뒤"), "<p><strong>굵게</strong> 뒤</p>");
    assert_eq!(html_of("![a](x.png) {width=3}"), "<p><img x.png> {width=3}</p>", "틈이 있으면 아니다");
    let doc = "# 앞\n\n```\n## 가짜 {#x}\n```\n\n## 진짜 {#x}\n";
    assert_eq!(heading_id_line(doc, "x"), Some(6));
    assert_eq!(heading_id_line(doc, "y"), None);
    assert_eq!(parse_attrs("#a .b width=\"50%\"").unwrap(), Attrs { id: Some("a".into()), classes: vec!["b".into()], width: Some("50%".into()), height: None });
}

#[test]
fn positions_stay_inside_the_source() {
    positions_hold("==Foo== 와 H~2~O 와 #태그 %%주석%% 끝 ^id");
    positions_hold("> 인용 ==형광\n> 이어짐== 끝");
    positions_hold("- 목록 ==a== **b ++c++** \\==d== &amp; x^2^");
    positions_hold("# 제목 {#id}\n\n![a](b.png){width=3}");
}

#[test]
fn map_offset_follows_lines() {
    let src = "::: note\n- [ ] 일\n:::\n- [ ] 뒤";
    let ready = prepare_blocks(src).into_owned();
    let at = ready.find("- [ ] 뒤").unwrap();
    assert_eq!(map_offset(&ready, src, at), src.find("- [ ] 뒤").unwrap());
    assert_eq!(map_offset("abc", "abc", 2), 2);
    // 바뀐 줄 안의 자리는 그 줄 끝을 넘지 않는다
    let open = map_offset(&ready, src, 10);
    assert!(open <= src.find('\n').unwrap());
}

/// 약어 정의를 원문에서 모아 다시 쓰기에 넘긴 결과(앱 미리보기와 같은 길).
fn html_with_abbrs(src: &str) -> String {
    let ready = prepare_blocks(src);
    let mut root = crate::safe::parse(&ready).expect("파싱");
    transform_with(&mut root, &ready, &crate::abbr::defs(src));
    let mut out = String::new();
    write(&root, &mut out);
    out.trim_end().to_string()
}

#[test]
fn emoji_shortcodes() {
    assert_eq!(html_of("좋아요 :smile: :+1:"), "<p>좋아요 😄 👍</p>");
    assert_eq!(html_of("감정 :) 끝"), "<p>감정 😃 끝</p>");
    // 코드·이스케이프·자동 링크 안은 그대로(원본과 같다)
    assert_eq!(html_of("`:smile:` \\:smile:"), "<p><code>:smile:</code> :smile:</p>");
    assert_eq!(html_of("<https://a.b/:smile:>"), "<p>https://a.b/:smile:</p>");
    assert_eq!(html_of("[링크 :smile:](https://a.b)"), "<p>링크 😄</p>");
    // 다른 표기 안·제목·표 칸에도
    assert_eq!(html_of("**:fire:** ==:star:=="), "<p><strong>🔥</strong> <mark>⭐</mark></p>");
    assert_eq!(html_of("# 제목 :tada:"), "<h1>제목 🎉</h1>");
    // 이모지 노드의 위치는 원문 `:이름:` 을 가리킨다
    let ready = prepare_blocks("a :smile: b").into_owned();
    let mut root = crate::safe::parse(&ready).unwrap();
    transform(&mut root, &ready);
    let p = &root.children().unwrap()[0];
    let e = &p.children().unwrap()[1];
    assert!(matches!(e, Node::Text(t) if t.value == "😄"));
    let pos = e.position().unwrap();
    assert_eq!(&ready[pos.start.offset..pos.end.offset], ":smile:");
}

#[test]
fn abbreviations() {
    let src = "HTML 과 CSS 를 쓴다.\n*[HTML]: Hyper Text Markup Language\n\n`HTML` HTMLs **CSS**\n\n*[CSS]: Cascading Style Sheets";
    // 정의 줄은 공백으로(줄 수·바이트 수 그대로) — 문단을 끊는다
    let ready = prepare_blocks(src);
    assert_eq!(ready.len(), src.len());
    assert_eq!(ready.matches('\n').count(), src.matches('\n').count());
    assert!(!ready.contains("*["));
    assert_eq!(
        html_with_abbrs(src),
        "<p><abbr Hyper Text Markup Language>HTML</abbr> 과 <abbr Cascading Style Sheets>CSS</abbr> 를 쓴다.</p>\n\
         <p><code>HTML</code> HTMLs <strong><abbr Cascading Style Sheets>CSS</abbr></strong></p>"
    );
    // 정의를 넘기지 않으면(`transform`) 약어 없음 — 정의 줄만 사라진다
    assert_eq!(html_of("HTML\n\n*[HTML]: x"), "<p>HTML</p>");
    // 울타리 안 정의 줄은 그대로 코드
    assert_eq!(html_with_abbrs("```\n*[A]: b\n```\nA"), "<pre |>*[A]: b</pre>\n<p>A</p>");
    // 이모지와 함께
    assert_eq!(html_with_abbrs("*[OK]: 좋음\nOK :ok_hand:"), "<p><abbr 좋음>OK</abbr> 👌</p>");
}

#[test]
fn plain_text_is_untouched() {
    let src = "그냥 **문단** 이고 `코드` 와 [링크](https://a) 뿐.";
    assert!(matches!(prepare_blocks(src), Cow::Borrowed(_)));
    let mut a = crate::safe::parse(src).unwrap();
    let b = a.clone();
    transform(&mut a, src);
    assert_eq!(a, b);
}


/// 큰 문서 구간 보기: 상자는 다듬은 글에서 울타리이므로 자를 자리 표가 상자 안을 자르지 않는다(구간 끝이 상자 가운데에 걸리지 않는다).
#[test]
fn segments_never_cut_inside_boxes() {
    let mut src = String::new();
    for i in 0..200 {
        src.push_str(&format!("문단 {i}\n\n::: note 상자 {i}\n첫 줄\n\n둘째 문단 ==형광==\n\n- 목록\n:::\n\n"));
    }
    let ready = prepare_blocks(&src).into_owned();
    let index = crate::segment::SegmentIndex::new(&ready);
    let lines: Vec<&str> = ready.split('\n').collect();
    let mut inside = vec![false; lines.len()];
    let mut open = false;
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with("~~~") {
            open = !open;
            continue;
        }
        inside[i] = open;
    }
    assert!(!index.safe_starts().is_empty());
    for &s in index.safe_starts().iter().chain(index.weak_starts()) {
        assert!(!inside[s as usize], "줄 {s} 는 상자 안: {}", lines[s as usize]);
    }
}

/// (2026-11-10) HTML `<details>` 블록 → 접는 상자. 줄 수는 그대로, 코드 블록 안·닫는 줄 없는 것은 그대로.
#[test]
fn html_details_become_fold_boxes() {
    let src = "앞\n\n<details>\n<summary>제목 글</summary>\n\n안쪽 **굵게**\n\n</details>\n\n뒤\n";
    let ready = prepare_blocks(src);
    assert_eq!(ready.matches('\n').count(), src.matches('\n').count());
    assert_eq!(ready, prepare_blocks("앞\n\n::: details 제목 글\n\n\n안쪽 **굵게**\n\n:::\n\n뒤\n"));
    let one = "<details><summary>한 줄</summary>\n\n글\n\n</details>\n";
    assert_eq!(prepare_blocks(one), prepare_blocks("::: details 한 줄\n\n글\n\n:::\n"));
    // `<details open>` 은 처음부터 펼친 상자
    let opened = "<details open>\n<summary>펼침</summary>\n\n글\n\n</details>\n";
    assert_eq!(prepare_blocks(opened), prepare_blocks("::: details-open 펼침\n\n\n글\n\n:::\n"));
    assert_eq!(BoxKind::of("details-open"), BoxKind::Details);
    for same in ["```\n<details>\n</details>\n```\n", "<details>\n글\n", "글 <details> 안\n"] {
        assert_eq!(prepare_blocks(same), same, "{same:?}");
    }
}

/// (2026-11-19) 원시 HTML `<sub>`/`<sup>` → 첨자 요소(문단·GFM 표 칸·링크 안), 마크다운 `^x^`·`~x~`·`~~취소~~` 는 그대로(docs/98 #27).
#[test]
fn html_sub_sup_become_script_elements() {
    fn scripts(node: &Node, out: &mut Vec<(String, String)>) {
        if let Node::MdxJsxTextElement(e) = node
            && matches!(e.name.as_deref(), Some(SUB) | Some(SUP))
        {
            out.push((e.name.clone().unwrap_or_default(), node.to_string()));
        }
        node.children().into_iter().flatten().for_each(|c| scripts(c, out));
    }
    let of = |src: &str| {
        let ready = prepare_blocks(src);
        let mut root = crate::safe::parse(&ready).expect("파싱");
        transform(&mut root, &ready);
        let mut out = Vec::new();
        scripts(&root, &mut out);
        out
    };
    let sub = |t: &str| (SUB.to_string(), t.to_string());
    let sup = |t: &str| (SUP.to_string(), t.to_string());
    assert_eq!(of("H<sub>2</sub>O 9m<sup class=\"u\">2</sup>\n"), vec![sub("2"), sup("2")]);
    assert_eq!(of("| a | b |\n|---|---|\n| H<sub>2</sub>O | [x<sup>2</sup>](u) |\n"), vec![sub("2"), sup("2")]);
    // 마크다운 첨자·취소선은 예전 그대로
    assert_eq!(of("x^2^ H~2~O ~~취소~~\n"), vec![sup("2"), sub("2")]);
    assert_eq!(html_of("x^2^ H~2~O ~~취소~~"), "<p>x<sup>2</sup> H<sub>2</sub>O <del>취소</del></p>");
    // 코드 안·닫는 태그 없음은 그대로
    assert!(of("`<sup>2</sup>`\n\n```\n<sub>1</sub>\n```\n\nx<sup>2\n").is_empty());
}

/// docs/98 6.5: 본문 글꼴로는 깨지는 이모지(VS16·ZWJ·키캡)만 [`EMOJI`] 요소로 — 원문 자리 그대로, 코드·글자 표현은 그대로.
#[test]
fn emoji_presentation_becomes_emoji_elements() {
    fn emojis(node: &Node, src: &str, out: &mut Vec<(String, String)>) {
        if let Node::MdxJsxTextElement(e) = node
            && e.name.as_deref() == Some(EMOJI)
        {
            let p = node.position().expect("자리");
            out.push((node.to_string(), src[p.start.offset..p.end.offset].to_string()));
        }
        node.children().into_iter().flatten().for_each(|c| emojis(c, src, out));
    }
    let of = |src: &str| {
        let ready = prepare_blocks(src);
        let mut root = crate::safe::parse(&ready).expect("파싱");
        transform(&mut root, &ready);
        let mut out = Vec::new();
        emojis(&root, &ready, &mut out);
        out
    };
    let e = |t: &str, s: &str| (t.to_string(), s.to_string());
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    // 문단: VS16·ZWJ·키캡만(😀·👍🏽·VS 없는 ❤ 는 그대로), 원문 자리 = 그 자소
    assert_eq!(
        of(&format!("하트 \u{2764}\u{FE0F} 가족 {family} 엄지 \u{1F44D}\u{1F3FD} 키캡 1\u{FE0F}\u{20E3} \u{1F600} \u{2764}\n")),
        vec![e("\u{2764}\u{FE0F}", "\u{2764}\u{FE0F}"), e(family, family), e("1\u{FE0F}\u{20E3}", "1\u{FE0F}\u{20E3}")]
    );
    // 단축 이름: `:warning:`·`:heart:` 은 요소(원문 자리 = 단축 이름), `:rocket:` 은 글
    assert_eq!(of(":warning: :heart: :rocket:\n"), vec![e("\u{26A0}\u{FE0F}", ":warning:"), e("\u{2764}\u{FE0F}", ":heart:")]);
    assert_eq!(html_of(":rocket: x"), "<p>\u{1F680} x</p>");
    // 제목·표 칸·강조·링크 안
    assert_eq!(of("# 제목 \u{26A0}\u{FE0F}\n").len(), 1);
    assert_eq!(of(&format!("| a |\n|---|\n| {family} |\n")).len(), 1);
    assert_eq!(of(&format!("**\u{2764}\u{FE0F}** [{family}](u)\n")).len(), 2);
    // 코드·코드 블록 안은 그대로
    assert!(of("`\u{2764}\u{FE0F}`\n\n```\n\u{2764}\u{FE0F}\n```\n").is_empty());
    // 한글·영문만이면 그대로
    assert_eq!(html_of("한글 English 123"), "<p>한글 English 123</p>");
    assert!(of("한글 English \u{1F600}\n").is_empty());
}
