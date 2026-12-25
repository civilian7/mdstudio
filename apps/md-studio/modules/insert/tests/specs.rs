//! 원본 사례 뭉치(`LumiMarkdownEditor/test/specs/*.json`, 사본)를 그대로 먹인다.

use md_studio_insert::{table, tabletext};
use serde_json::Value;

fn load(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/specs/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

#[test]
fn tabletext_cases() {
    for c in load("tabletext.json") {
        let input = c["input"].as_str().unwrap();
        let expect = c["expect"].as_str().unwrap();
        let got = match c["fn"].as_str().unwrap() {
            "tabbed" => tabletext::tabbed_text_to_table(input).unwrap_or_default(),
            "delimited" => tabletext::delimited_text_to_table(input).unwrap_or_default(),
            "tsv" => {
                let lines: Vec<&str> = input.split('\n').collect();
                let (f, l) = table::find_block(&lines, 0).unwrap();
                tabletext::table_to_tsv(&table::parse_table(&lines, f, l).unwrap())
            }
            other => panic!("모르는 fn {other}"),
        };
        assert_eq!(got, expect, "case {} — {}", c["case"], c["section"]);
    }
}

#[test]
fn tablerw_cases() {
    for c in load("tablerw.json") {
        let input = c["lines"].as_str().unwrap();
        let lines: Vec<&str> = input.split('\n').collect();
        let (f, l) = table::find_block(&lines, 0).unwrap();
        let t = table::parse_table(&lines, f, l).unwrap();
        let got = t.to_markdown(c["padded"].as_bool().unwrap());
        assert_eq!(got, c["expect"].as_str().unwrap(), "case {} — {}", c["case"], c["section"]);
    }
}

#[test]
fn linkscan_cases() {
    use md_studio_insert::links;
    for c in load("linkscan.json") {
        if let Some(md) = c["markdown"].as_str() {
            let got: Vec<String> = links::extract_links(md).iter().map(|l| format!("{}:{}", l.kind.name(), l.target)).collect();
            let expect: Vec<String> = c["links"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            assert_eq!(got, expect, "case {} — {}", c["case"], c["section"]);
        } else {
            let line = c["line"].as_str().unwrap();
            let col = c["col"].as_u64().unwrap() as usize;
            let got = links::link_at(line, col).map(|l| format!("{}:{}", l.kind.name(), l.target)).unwrap_or_default();
            assert_eq!(got, c["at"].as_str().unwrap(), "case {} — {}", c["case"], c["section"]);
        }
    }
}

#[test]
fn webimages_cases() {
    use md_studio_insert::webimages;
    for c in load("webimages.json") {
        if let Some(md) = c["markdown"].as_str() {
            let list = webimages::list_remote(md);
            let want: Vec<String> = c["list"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            assert_eq!(list, want, "case {} list", c["case"]);
            let got = webimages::rewrite_remote(md, |u| list.iter().position(|x| x == u).map(|i| format!("#{}", i + 1)));
            assert_eq!(got, c["rewritten"].as_str().unwrap(), "case {} rewritten", c["case"]);
        } else {
            let hex = c["hex"].as_str().unwrap();
            let bytes: Vec<u8> = hex.split_whitespace().map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
            let got = webimages::image_extension(c["contentType"].as_str().unwrap_or(""), &bytes);
            assert_eq!(got, c["expect"].as_str().unwrap(), "case {}", c["case"]);
        }
    }
}
