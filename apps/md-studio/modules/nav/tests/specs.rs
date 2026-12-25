//! 원본 사례 뭉치(`LumiMarkdownEditor/test/specs/*.json`, 사본)를 그대로 먹인다.

use md_studio_nav::layout::EditorLayout;
use md_studio_nav::query;
use md_studio_nav::tree::{GroupTree, Rect, Side, drop_preview, drop_zone_at};
use serde_json::Value;

fn load(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/specs/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

fn rect(s: &str) -> Rect {
    let v: Vec<i32> = s.split(',').map(|x| x.trim().parse().unwrap()).collect();
    Rect::new(v[0], v[1], v[2], v[3])
}

fn rect_text(r: Rect) -> String {
    format!("{},{},{},{}", r.left, r.top, r.right, r.bottom)
}

fn s<'a>(c: &'a Value, k: &str) -> &'a str {
    c[k].as_str().unwrap_or("")
}

#[test]
fn grouptree_cases() {
    for c in load("grouptree.json") {
        let expect = s(&c, "expect");
        let got = match s(&c, "fn") {
            "parse" => GroupTree::parse(s(&c, "input")).map_or("invalid".into(), |t| t.to_text(false)),
            "indexed" => GroupTree::parse(s(&c, "input")).unwrap().to_text(true),
            "leaves" => GroupTree::parse(s(&c, "input")).unwrap().leaf_ids().iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" "),
            "ops" => {
                let mut t = GroupTree::parse(s(&c, "tree")).unwrap();
                let mut ok = true;
                for op in c["ops"].as_array().unwrap() {
                    let w: Vec<&str> = op.as_str().unwrap().split(' ').collect();
                    ok &= match w[0] {
                        "split" => {
                            let side = match w[2] {
                                "left" => Side::Left,
                                "right" => Side::Right,
                                "top" => Side::Top,
                                _ => Side::Bottom,
                            };
                            t.split(w[1].parse().unwrap(), side, w[3].parse().unwrap())
                        }
                        "remove" => t.remove(w[1].parse().unwrap()),
                        "remap" => t.remap_leaves(&w[1..].iter().map(|x| x.parse().unwrap()).collect::<Vec<u32>>()),
                        o => panic!("모르는 op {o}"),
                    };
                }
                if ok { t.to_text(false) } else { "rejected".into() }
            }
            "layout" => {
                let t = GroupTree::parse(s(&c, "tree")).unwrap();
                let (g, b) = t.layout(rect(s(&c, "bounds")), c["bar"].as_i64().unwrap() as i32, c["min"].as_i64().unwrap() as i32);
                let gs: Vec<String> = g.iter().map(|(id, r)| format!("g{id}={}", rect_text(*r))).collect();
                let bs: Vec<String> = b.iter().map(|b| rect_text(b.rect)).collect();
                format!("{} |{}", gs.join(" "), if bs.is_empty() { String::new() } else { format!(" {}", bs.join(" ")) })
            }
            "drag" => {
                let mut t = GroupTree::parse(s(&c, "tree")).unwrap();
                let (bar, min) = (c["bar"].as_i64().unwrap() as i32, c["min"].as_i64().unwrap() as i32);
                let (_, bars) = t.layout(rect(s(&c, "bounds")), bar, min);
                let b = bars[c["index"].as_u64().unwrap() as usize].clone();
                t.set_bar_position(&b, c["pos"].as_i64().unwrap() as i32, bar, min);
                t.to_text(false)
            }
            "zone" => {
                let body = rect(s(&c, "body"));
                let p: Vec<i32> = s(&c, "pt").split(',').map(|x| x.parse().unwrap()).collect();
                let z = drop_zone_at(body, p[0], p[1]);
                format!("{} {}", z.name(), rect_text(drop_preview(body, z)))
            }
            o => panic!("모르는 fn {o}"),
        };
        assert_eq!(got, expect, "case {} — {}", c["case"], c["section"]);
    }
}

#[test]
fn editorlayout_cases() {
    for c in load("editorlayout.json") {
        let got = EditorLayout::from_json(s(&c, "input")).map_or("invalid".into(), |l| l.to_json());
        assert_eq!(got, s(&c, "expect"), "case {} — {}", c["case"], c["section"]);
    }
}

#[test]
fn searchquery_cases() {
    for c in load("searchquery.json") {
        let raw = s(&c, "query");
        let q = query::parse(raw);
        let got = match s(&c, "fn") {
            "parse" => format!(
                "path={} file={} line={} rest={} scan={}",
                q.paths.join(","),
                q.files.join(","),
                q.line_terms.join(","),
                q.rest,
                q.scan_text(raw.trim())
            ),
            "path" => if q.path_matches(s(&c, "input")) { "True" } else { "False" }.into(),
            "line" => if q.line_matches(s(&c, "input"), c["caseSensitive"].as_bool().unwrap_or(false)) { "True" } else { "False" }.into(),
            o => panic!("모르는 fn {o}"),
        };
        assert_eq!(got, s(&c, "expect"), "case {} — {}", c["case"], c["section"]);
    }
}

#[test]
fn blockref_cases() {
    use md_studio_nav::{blockref, resolve};
    let lines = |c: &Value| c["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect::<Vec<_>>().join("\n");
    let mut seen = 0;
    for c in load("blockref.json") {
        let got: Value = match s(&c, "fn") {
            "anchor" => blockref::block_anchor(s(&c, "input")).unwrap_or("(아님)").into(),
            "lineid" => blockref::line_block_id(s(&c, "input")).unwrap_or("").into(),
            "find" => blockref::find_block(&lines(&c), s(&c, "id")).map_or("(없음)".into(), |b| format!("{}-{}", b.first, b.last)).into(),
            "list" => Value::Array(blockref::list_blocks(&lines(&c)).into_iter().map(|b| format!("{}@{}-{}:{}", b.id, b.first, b.last, b.text).into()).collect()),
            "cut" => Value::Array(blockref::cut_block(&lines(&c), s(&c, "id")).map_or(vec![], |t| t.lines().map(|l| l.into()).collect())),
            "split" => {
                let (n, a) = resolve::split_target(s(&c, "input"));
                format!("{n}|{a}").into()
            }
            "linkat" => {
                let input = s(&c, "input");
                let col = c["col"].as_u64().unwrap() as usize;
                let at = input.char_indices().nth(col).map_or(input.len(), |(i, _)| i);
                match resolve::link_at(input, at) {
                    Some(resolve::Clicked::Doc { target, wiki }) => {
                        let (n, a) = target.split_once('#').unwrap_or((&target, ""));
                        format!("{}:{n}#{a}", if wiki { "wiki" } else { "file" }).into()
                    }
                    o => format!("{o:?}").into(),
                }
            }
            // 미리보기(웹뷰) 링크 주소 풀이 — MDStudio 미리보기는 주소 꼴이 달라 해당 없음
            "wiki" | "file" => continue,
            o => panic!("모르는 fn {o}"),
        };
        seen += 1;
        let want = if c["expect"].is_array() { c["expect"].clone() } else { s(&c, "expect").into() };
        assert_eq!(got, want, "case {} — {}", c["case"], c["section"]);
    }
    assert_eq!(seen, 29);
}
