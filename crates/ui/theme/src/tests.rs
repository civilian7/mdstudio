use std::collections::BTreeSet;

use crate::{Color, Mode, parse_tokens, tokens};

#[test]
fn 두_테마를_읽는다() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        assert_eq!(t.meta.mode, mode.name());
        assert_eq!(t.is_dark(), mode.is_dark());
        assert_eq!(t.meta.source_commit.len(), 40);
    }
}

#[test]
fn 모든_색_토큰이_있고_출처가_기록돼_있다() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let colors = t.colors();
        // 의미 63 + 컴포넌트 130(ERD 10·워크스페이스 파일 아이콘 7·레퍼런스 종류 칩 12·단축키 키캡 3 포함) + 에디터 25(북마크 3·진단 경고 표식 1·비활성 선택 1·활성 안내선 1 포함)
        // + 구문 17 = 235
        assert_eq!(colors.len(), 235, "{mode:?}");
        assert!(t.palette.len() >= 100);
        // 이름이 겹치지 않는다
        let names: BTreeSet<_> = colors.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names.len(), colors.len());
        // 모든 토큰에 출처가 있다
        for (name, _) in &colors {
            assert!(t.sources.contains_key(name.as_str()), "출처 없음: {name}");
        }
    }
}

#[test]
fn 색은_모두_해석되고_문자열로_되돌릴_수_있다() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        for (name, c) in t.colors().into_iter().chain(t.palette.iter().map(|(n, c)| (n.clone(), *c))) {
            assert_eq!(c.to_hex().parse(), Ok(c), "{name}");
        }
    }
}

#[test]
fn 다크와_라이트는_다르다() {
    let (d, l) = (tokens(Mode::Dark), tokens(Mode::Light));
    assert_ne!(d.semantic.surface.panel, l.semantic.surface.panel);
    assert_ne!(d.editor.bg, l.editor.bg);
    assert_ne!(d.syntax.keyword.color, l.syntax.keyword.color);
    // 어두운 테마는 바탕이 글자보다 어둡다. 라이트는 반대다.
    let lum = |c: Color| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
    assert!(lum(d.editor.bg) < lum(d.editor.fg));
    assert!(lum(l.editor.bg) > lum(l.editor.fg));
    // 색 토큰의 절반 이상이 다르다
    let (dc, lc) = (d.colors(), l.colors());
    let differ = dc.iter().zip(&lc).filter(|(a, b)| a.1 != b.1).count();
    assert!(differ * 2 > dc.len(), "{differ}/{}", dc.len());
}

#[test]
fn islands_값이_원본과_맞는다() {
    // IslandSchemeDark.xml / ManyIslandsDark.theme.json 에서 직접 확인한 값
    let d = tokens(Mode::Dark);
    assert_eq!(d.semantic.surface.panel.to_hex(), "#191A1C"); // layer-0-bg = gray-10
    assert_eq!(d.semantic.surface.window.to_hex(), "#26282C"); // layer-1-bg = gray-30
    assert_eq!(d.semantic.accent.brand.to_hex(), "#3871E1"); // blue-80
    assert_eq!(d.syntax.keyword.color.to_hex(), "#CF8E6D");
    assert_eq!(d.editor.fg.to_hex(), "#BCBEC4");
    assert_eq!(d.semantic.overlay.hover.to_hex(), "#FFFFFF17");
    assert_eq!(d.metrics.radius.panel, 20.0);
}

#[test]
fn 엉뚱한_필드가_있으면_읽기를_거부한다() {
    let mut v: serde_json::Value = serde_json::from_str(include_str!("../themes/islands-dark.json")).unwrap();
    v["semantic"]["surface"]["없는토큰"] = serde_json::json!("#000000");
    assert!(parse_tokens(&v.to_string()).is_err());
}

#[test]
fn 하이라이트_json은_sql_캡처를_덮는다() {
    for mode in Mode::ALL {
        let v = crate::highlight_theme_json(tokens(mode));
        let syntax = &v["syntax"];
        for k in [
            "keyword",
            "string",
            "number",
            "comment",
            "function",
            "type",
            "variable",
            "operator",
            "punctuation",
            "punctuation.bracket",
            "punctuation.delimiter",
            "boolean",
            "attribute",
            // 스크립트 안 SQL 주입 바탕(편집기 글자색)
            "embedded",
        ] {
            assert!(syntax.get(k).is_some(), "{mode:?}: {k}");
        }
        assert_eq!(syntax["embedded"]["color"], v["editor.foreground"], "{mode:?}");
    }
}

#[test]
fn gpui_테마_설정으로_읽힌다() {
    use gpui_kit::component::ThemeConfig;
    for mode in Mode::ALL {
        let value = crate::theme_config_json(tokens(mode), &["Segoe UI".to_string(), "Consolas".to_string()]);
        let cfg: ThemeConfig = serde_json::from_value(value).expect("ThemeConfig 로 읽혀야 한다");
        assert_eq!(cfg.mode.is_dark(), mode.is_dark());
        assert_eq!(cfg.font_family.as_deref(), Some("Segoe UI"));
        assert_eq!(cfg.mono_font_family.as_deref(), Some("Consolas"));
        assert!(cfg.highlight.is_some());
    }
}

/// 글꼴 정책(2026-10-21): UI 는 맑은 고딕(한글 Windows 는 이름이 '맑은 고딕'으로 나올 수 있다), 고정폭은 번들 D2Coding.
#[test]
fn 글꼴은_맑은_고딕과_d2coding을_먼저_고른다() {
    let installed = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    for mode in Mode::ALL {
        let t = tokens(mode);
        let v = crate::theme_config_json(t, &installed(&["Segoe UI", "Consolas", "Malgun Gothic", "D2Coding", "JetBrains Mono"]));
        assert_eq!(v["font.family"], "Malgun Gothic");
        assert_eq!(v["mono_font.family"], "D2Coding");
        let v = crate::theme_config_json(t, &installed(&["Segoe UI", "맑은 고딕", "D2Coding"]));
        assert_eq!(v["font.family"], "맑은 고딕");
        // 크기: UI 13 → rem 14.857, 고정폭 13
        assert!((v["font.size"].as_f64().unwrap() - 13.0 / 0.875).abs() < 1e-3);
        assert_eq!(v["mono_font.size"].as_f64(), Some(13.0));
        assert!((t.metrics.font.ui_size * crate::SMALL_RATIO / crate::TEXT_SM_RATIO - 12.0).abs() < 1e-3);
    }
}

#[test]
fn 하이라이트_테마가_만들어진다() {
    for mode in Mode::ALL {
        let t = crate::highlight_theme(mode).expect("HighlightTheme 로 읽혀야 한다");
        assert_eq!(t.name, tokens(mode).meta.name);
    }
}

#[test]
fn 매핑한_gpui_색_키가_모두_실제_필드다() {
    use gpui_kit::component::ThemeConfigColors;
    // 알 수 없는 키는 serde 가 조용히 버리므로, 필드 목록과 직접 대조한다.
    let fields = serde_json::to_value(ThemeConfigColors::default()).unwrap();
    let fields = fields.as_object().unwrap();
    for mode in Mode::ALL {
        let value = crate::theme_config_json(tokens(mode), &[]);
        for key in value["colors"].as_object().unwrap().keys() {
            assert!(fields.contains_key(key), "gpui-component 에 없는 색 키: {key}");
        }
    }
}

/// 진단 경고 색: 라이트는 흰 편집기 바탕에서 글자 대비(4.5:1) 이상인 짙은 노랑, 다크는 밑줄 노랑 그대로.
#[test]
fn 진단_경고색은_라이트에서_대비가_충분하다() {
    fn lum(c: crate::Color) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    let contrast = |a: crate::Color, b: crate::Color| {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    let light = tokens(Mode::Light);
    assert!(contrast(light.editor.warning_marker, light.editor.bg) >= 4.5);
    assert!(contrast(light.editor.warning_underline, light.editor.bg) < 2.0, "밑줄 노랑은 글자·아이콘에 약하다");
    let dark = tokens(Mode::Dark);
    assert_eq!(dark.editor.warning_marker, dark.editor.warning_underline, "다크는 그대로");
    for mode in Mode::ALL {
        let json = crate::apply::highlight_theme_json(tokens(mode));
        assert_eq!(json["warning"], tokens(mode).editor.warning_marker.to_hex());
    }
}

/// 워크스페이스 파일 아이콘 색: 두 테마 모두 트리 바탕과 선택 줄(초점 있음·없음) 위에서
/// 아이콘(비글자 요소) 대비 3:1 이상, 서로 다른 종류는 서로 다른 색.
#[test]
fn 파일_아이콘색은_트리와_선택_줄에서_보인다() {
    fn lum(c: crate::Color) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    let contrast = |a: crate::Color, b: crate::Color| {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for mode in Mode::ALL {
        let t = tokens(mode).component.tree;
        let icons = [
            ("file_sql", t.file_sql),
            ("file_script", t.file_script),
            ("file_json", t.file_json),
            ("file_table", t.file_table),
            ("file_image", t.file_image),
            ("file_database", t.file_database),
            ("file_pdf", t.file_pdf),
        ];
        for (name, c) in icons {
            for (bg_name, bg) in [("bg", t.bg), ("selection_bg", t.selection_bg), ("selection_bg_inactive", t.selection_bg_inactive)] {
                let r = contrast(c, bg);
                assert!(r >= 3.0, "{mode:?} {name} / {bg_name}: {r:.2}");
            }
        }
        for (i, (a, ca)) in icons.iter().enumerate() {
            for (b, cb) in &icons[i + 1..] {
                assert_ne!(ca, cb, "{mode:?} {a} == {b}");
            }
        }
    }
}

/// WCAG 2.x 상대 휘도 대비. 반투명 글자·바탕은 `under`(불투명 면) 위에 합성한다.
fn contrast_over(fg: Color, bg: Color, under: Color) -> f64 {
    fn over(c: Color, base: Color) -> Color {
        let a = c.a as f64 / 255.0;
        let mix = |x: u8, y: u8| (x as f64 * a + y as f64 * (1.0 - a)).round() as u8;
        Color { r: mix(c.r, base.r), g: mix(c.g, base.g), b: mix(c.b, base.b), a: 255 }
    }
    fn lum(c: Color) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    let bg = over(bg, under);
    let fg = over(fg, bg);
    let (x, y) = (lum(fg), lum(bg));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// 글자-바탕 대비 4.5:1 이상(2026-10-25 UX 점검 묶음 E, docs/32-ux-audit-visual.md 6.1).
///
/// 글자에 쓰는 토큰 조합을 모두 적는다. 예외(목록에 없는 것): `text.secondary`(글자에 쓰지 않는다 — 입력란 안내 글만,
/// WCAG 안내 글 예외), `text.disabled`(비활성, WCAG 예외), `toolbar.run_bg`·`stop_bg` 위 흰 글자(아이콘 색으로만 쓴다).
#[test]
fn contrast_pairs() {
    let mut fails = Vec::new();
    for mode in Mode::ALL {
        let t = tokens(mode);
        let (s, c, e) = (&t.semantic, &t.component, &t.editor);
        let panel = s.surface.panel;
        let st = &s.status;
        let pairs: Vec<(&str, Color, Color)> = vec![
            ("text.primary / panel", s.text.primary, panel),
            ("text.primary / window", s.text.primary, s.surface.window),
            ("text.primary / selection.active", s.text.primary, s.selection.active),
            ("text.muted / panel", s.text.muted, panel),
            ("text.muted / window", s.text.muted, s.surface.window),
            ("text.muted / toolbar", s.text.muted, c.toolbar.bg),
            // 대화상자 캡션바(2026-11-06, 포크 `dialog/caption.rs`): 제목 글자 / 캡션 바탕(= toolbar.bg = gpui `title_bar`).
            // 비활성 창의 흐린 제목은 위 `text.muted / toolbar`·`text.muted / window` 사이(바탕을 앱 바탕 쪽으로 섞는다).
            ("text.primary / toolbar (dialog caption)", s.text.primary, c.toolbar.bg),
            ("text.muted / popup", s.text.muted, c.popup.bg),
            // T1: 선택 줄 안 보조 글자(탐색기 개수·꼬리표·열 타입, 목록 위치·시각·메타, 메뉴 키캡)
            ("text.muted / selection.active", s.text.muted, s.selection.active),
            ("text.muted / selection.inactive", s.text.muted, s.selection.inactive),
            ("text.muted / tree.selection_bg", s.text.muted, c.tree.selection_bg),
            ("text.muted / tree.selection_bg_inactive", s.text.muted, c.tree.selection_bg_inactive),
            ("text.muted / list.selection_bg", s.text.muted, c.list.selection_bg),
            ("text.muted / menu.hover_bg", s.text.muted, c.menu.hover_bg),
            ("list.selection_fg / list.selection_bg", c.list.selection_fg, c.list.selection_bg),
            ("statusbar.fg / statusbar.bg", c.statusbar.fg, c.statusbar.bg),
            ("tab.fg_muted / tab.bg", c.tab.fg_muted, c.tab.bg),
            // 탭 줄 규격(2026-10-26): 고른 탭 글자 / 줄 바탕, 마우스 올린 탭 글자(tab.fg) / 올림 바탕
            ("tab.fg / tab.bg", c.tab.fg, c.tab.bg),
            ("tab.fg / tab.hover_bg", c.tab.fg, c.tab.hover_bg),
            ("tab.fg / tab.selected_bg", c.tab.fg, c.tab.selected_bg),
            ("grid.fg / grid.bg", c.grid.fg, c.grid.bg),
            ("grid.header_fg / grid.header_bg", c.grid.header_fg, c.grid.header_bg),
            // T2: 그리드 NULL
            ("grid.null_fg / grid.bg", c.grid.null_fg, c.grid.bg),
            ("grid.null_fg / grid.stripe", c.grid.null_fg, c.grid.stripe),
            ("grid.null_fg / grid.selection_bg", c.grid.null_fg, c.grid.selection_bg),
            ("grid.null_fg / grid.selection_bg_inactive", c.grid.null_fg, c.grid.selection_bg_inactive),
            ("grid.selection_fg / grid.selection_bg", c.grid.selection_fg, c.grid.selection_bg),
            ("tooltip.fg / tooltip.bg", c.tooltip.fg, c.tooltip.bg),
            ("tooltip.fg_muted / tooltip.bg", c.tooltip.fg_muted, c.tooltip.bg),
            ("button.primary_fg / primary_bg", c.button.primary_fg, c.button.primary_bg),
            ("menu.fg / menu.bg", c.menu.fg, c.menu.bg),
            // 단축키 키캡(2026-10-29): 글자 / 불투명 키캡 바탕 — 메뉴 바탕·선택 줄·툴팁·팔레트 어디서나 같은 상자
            ("menu.keycap_fg / menu.keycap_bg", c.menu.keycap_fg, c.menu.keycap_bg),
            ("editor.fg / editor.bg", e.fg, e.bg),
            ("editor.warning_marker / editor.bg", e.warning_marker, e.bg),
            // 편집기 선택 위 글자(초점 있을 때·잃었을 때, 2026-10-26 선택 유지)
            ("editor.fg / editor.selection_bg", e.fg, e.selection_bg),
            ("editor.fg / editor.selection_bg_inactive", e.fg, e.selection_bg_inactive),
            // T4·T5: 상태 글자 / 상태 바탕(배너·알림), 상태 글자 / 패널
            ("status.error.fg / error.bg", st.error.fg, st.error.bg),
            ("status.warning.fg / warning.bg", st.warning.fg, st.warning.bg),
            ("status.success.fg / success.bg", st.success.fg, st.success.bg),
            ("status.info.fg / info.bg", st.info.fg, st.info.bg),
            ("status.error.fg / panel", st.error.fg, panel),
            ("status.warning.fg / panel", st.warning.fg, panel),
            ("status.success.fg / panel", st.success.fg, panel),
            ("status.info.fg / panel", st.info.fg, panel),
            ("text.link / panel", s.text.link, panel),
            // 레퍼런스 항목 종류 칩(영문자 한 글자, 2026-10-26): 글자 / 불투명 칩 바탕
            ("tree.kind_function_fg / kind_function_bg", c.tree.kind_function_fg, c.tree.kind_function_bg),
            ("tree.kind_method_fg / kind_method_bg", c.tree.kind_method_fg, c.tree.kind_method_bg),
            ("tree.kind_type_fg / kind_type_bg", c.tree.kind_type_fg, c.tree.kind_type_bg),
            ("tree.kind_keyword_fg / kind_keyword_bg", c.tree.kind_keyword_fg, c.tree.kind_keyword_bg),
            ("tree.kind_value_fg / kind_value_bg", c.tree.kind_value_fg, c.tree.kind_value_bg),
            ("tree.kind_other_fg / kind_other_bg", c.tree.kind_other_fg, c.tree.kind_other_bg),
        ];
        for (name, fg, bg) in pairs {
            let r = contrast_over(fg, bg, panel);
            if r < 4.5 {
                fails.push(format!("{mode:?} {name}: {} on {} = {r:.2}", fg.to_hex(), bg.to_hex()));
            }
        }
    }
    assert!(fails.is_empty(), "대비 4.5:1 미만:\n{}", fails.join("\n"));
}

/// 대화상자 캡션바(2026-11-06, 포크 `dialog/caption.rs`): 캡션 바탕(`toolbar.bg` = gpui `title_bar`)이 대화상자 본문 바탕
/// (`surface.panel` = gpui `background`)과 구별되거나, 같더라도 캡션 아래 선(`title_divider`)이 본문 위에서 보인다.
#[test]
fn dialog_caption_is_distinct_from_the_dialog_body() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let (caption, body) = (t.component.toolbar.bg, t.semantic.surface.panel);
        let fill = contrast_over(caption, body, body);
        // 캡션 닫기 단추 마우스 올림: 흰 × / danger 바탕 — 글자가 아니라 아이콘이라 WCAG 1.4.11(그래픽 3:1) 기준.
        // 라이트 3.29:1(#FFFFFF / #E4656E), 메인 창 닫기 단추와 같은 토큰이다.
        let close = contrast_over(t.semantic.text.on_accent, t.semantic.status.error.solid, body);
        assert!(close >= 3.0, "{mode:?} 닫기 단추 올림 × 대비 {close:.2}");
        let line = contrast_over(crate::title_divider(t), body, body);
        assert!(fill >= 1.05 || line >= 1.3, "{mode:?} 캡션({}) / 본문({}) 바탕 {fill:.2}, 선 {line:.2}", caption.to_hex(), body.to_hex());
    }
}

/// 주 도구 모음 보기 형태 세그먼트(2026-11-06, `lumi_shell::chrome::command_segments`): 고른 칸 아이콘(`text.primary`) /
/// 고른 칸 바탕(`selection.active`), 나머지 칸 아이콘(`text.muted`) / 도구 모음 바탕 — 아이콘이라 WCAG 1.4.11 그래픽 3:1.
/// 고른 칸 바탕도 도구 모음 바탕과 구별된다(어느 칸이 골라졌는지).
#[test]
fn toolbar_segment_selection_is_visible() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let (s, bar) = (&t.semantic, t.component.toolbar.bg);
        let on = contrast_over(s.text.primary, s.selection.active, bar);
        let off = contrast_over(s.text.muted, bar, bar);
        let fill = contrast_over(s.selection.active, bar, bar);
        assert!(on >= 3.0, "{mode:?} 고른 칸 아이콘 {on:.2}");
        assert!(off >= 3.0, "{mode:?} 나머지 칸 아이콘 {off:.2}");
        assert!(fill >= 1.1, "{mode:?} 고른 칸 바탕 / 도구 모음 {fill:.2}");
        eprintln!("{mode:?} segment on {on:.2} off {off:.2} fill {fill:.2}");
    }
}

/// 단축키 키캡(2026-10-29): 상자 테두리가 놓이는 면(메뉴·팝업·툴팁·선택 줄)과 구별되고, 바탕도 메뉴 바탕과 다르다.
#[test]
fn keycap_box_is_visible_on_every_surface() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let (c, panel) = (&t.component, t.semantic.surface.panel);
        for (name, surface) in [
            ("menu.bg", c.menu.bg),
            ("menu.hover_bg", c.menu.hover_bg),
            ("popup.bg", c.popup.bg),
            ("tooltip.bg", c.tooltip.bg),
            ("list.selection_bg", c.list.selection_bg),
        ] {
            let r = contrast_over(c.menu.keycap_border, surface, panel);
            assert!(r >= 1.2, "{mode:?} 키캡 테두리가 {name} 위에서 안 보인다: {r:.2}");
        }
        let r = contrast_over(c.menu.keycap_bg, c.menu.bg, panel);
        assert!(r >= 1.15, "{mode:?} 키캡 바탕이 메뉴 바탕과 같아 보인다: {r:.2}");
    }
}

/// 초점 잃은 편집기 선택(`editor.selection_bg_inactive`)은 바탕 위에서 보이되 활성 선택보다 옅다(2026-10-26).
#[test]
fn editor_inactive_selection_is_visible_and_paler() {
    for mode in Mode::ALL {
        let e = &tokens(mode).editor;
        let inactive = contrast_over(e.selection_bg_inactive, e.bg, e.bg);
        let active = contrast_over(e.selection_bg, e.bg, e.bg);
        assert!(inactive >= 1.25, "{mode:?} 비활성 선택이 바탕과 구별되지 않는다: {inactive:.2}");
        assert!(inactive < active, "{mode:?} 비활성 선택({inactive:.2})이 활성({active:.2})보다 옅어야 한다");
    }
}

/// 도구 창 목록 표 머리글(2026-11-03, docs/24 '도구 창 목록 표 보기'): 열 경계 세로선(`title_divider`)이 머리글 바탕
/// (`tab.bg`)·목록 바탕(패널) 위에서 연하지만 보이고(1.3:1 이상), 머리글 글자(`tab.fg_muted`)는 읽힌다(4.5:1 이상).
#[test]
fn 목록_표_열_경계선() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let line = crate::title_divider(t);
        for (name, bg) in [("tab.bg", t.component.tab.bg), ("panel", t.semantic.surface.panel)] {
            let c = crate::contrast_ratio(line, bg);
            assert!(c >= 1.3, "{mode:?}: 열 경계 {} / {name} {} = {c:.2}", line.to_hex(), bg.to_hex());
        }
        let c = crate::contrast_ratio(t.component.tab.fg_muted, t.component.tab.bg);
        assert!(c >= 4.5, "{mode:?}: 머리글 글자 {c:.2}");
    }
}

/// lumi 보정(gen_theme.py `LUMI_FIXES`)은 출처에 원본을 남기고, 보정하지 않은 Islands 값은 그대로다.
#[test]
fn lumi_보정은_출처에_원본을_남긴다() {
    let d = tokens(Mode::Dark);
    assert_eq!(d.semantic.selection.active.to_hex(), "#233558", "T1 다크 선택 줄 = blue-40");
    assert_eq!(d.component.grid.null_fg, d.semantic.text.muted, "T2 NULL = 보조 글자색");
    let l = tokens(Mode::Light);
    assert_eq!(l.semantic.status.error.fg.to_hex(), "#A4414A", "T4 = red-70");
    assert_eq!(l.semantic.status.warning.fg.to_hex(), "#875817", "T5 = yellow-70");
    assert_eq!(l.editor.warning_marker, l.semantic.status.warning.fg, "진단 경고 표식도 따라간다");
    for (mode, path) in [
        (Mode::Dark, "semantic.selection.active"),
        (Mode::Dark, "component.grid.selection_bg"),
        (Mode::Dark, "component.grid.null_fg"),
        (Mode::Light, "semantic.status.error.fg"),
        (Mode::Light, "semantic.status.warning.fg"),
    ] {
        let src = &tokens(mode).sources[path];
        assert!(src.starts_with("ours:lumi 보정") && src.contains("원본"), "{mode:?} {path}: {src}");
    }
    // 보정하지 않은 쪽은 원본 출처 그대로
    assert_eq!(l.sources["semantic.selection.active"], "colors:selection-bg-active");
    assert_eq!(d.sources["semantic.status.error.fg"], "colors:text-error");
}

/// 제목 표시줄|도구 모음 경계 선(2026-10-29 "선이 안 보인다"): 같은 회색 바탕 사이 선이라 대비 1.4:1 이상, 패널 안 선과 같은 회색 계열.
#[test]
fn 제목_표시줄_아래_선은_바탕과_구별된다() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let line = crate::title_divider(t);
        let c = crate::contrast_ratio(line, t.component.toolbar.bg);
        assert!(c >= crate::DIVIDER_MIN_CONTRAST, "{mode:?}: {} / 도구 모음 {} = {c:.2}", line.to_hex(), t.component.toolbar.bg.to_hex());
        assert!(t.palette.values().any(|p| *p == line), "{mode:?}: 팔레트 회색이어야 한다");
        let json = crate::theme_config_json(t, &[]);
        assert_eq!(json["colors"]["title_bar.border"], line.to_hex(), "{mode:?}: gpui 테마에 그대로 들어간다");
    }
    // 다크는 패널 안 선 그대로, 라이트만 한 단계 짙게
    assert_eq!(crate::title_divider(tokens(Mode::Dark)), tokens(Mode::Dark).semantic.border.control);
    assert_eq!(crate::title_divider(tokens(Mode::Light)).to_hex(), "#C3C5CB");
}

/// 활성 들여쓰기 안내선(2026-11-25, 캐럿이 든 블록): 보통 안내선(편집기는 `border.control` × 0.85 로 긋는다)보다 뚜렷하고
/// 바탕 위에서 보이며(2:1 이상), 하이라이트 테마로 편집기에 넘어간다.
#[test]
fn active_indent_guide_is_stronger_than_the_normal_guide() {
    for mode in Mode::ALL {
        let t = tokens(mode);
        let e = &t.editor;
        let mut normal = t.semantic.border.control;
        normal.a = (normal.a as f32 * 0.85).round() as u8;
        let normal = contrast_over(normal, e.bg, e.bg);
        let active = contrast_over(e.indent_guide_active, e.bg, e.bg);
        assert!(active >= 2.0, "{mode:?}: 활성 안내선 대비 {active:.2}");
        assert!(active > normal + 0.5, "{mode:?}: 활성 {active:.2} / 보통 {normal:.2}");
        let style = &crate::highlight_theme(mode).unwrap().style;
        let got = gpui_kit::Rgba::from(style.editor_indent_guide_active.expect("editor.indent_guide.active"));
        let want = gpui_kit::Rgba::from(crate::hsla(e.indent_guide_active));
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(got.r, want.r) && near(got.g, want.g) && near(got.b, want.b), "{mode:?}: {got:?} / {want:?}");
    }
}
