//! 문서 사본만으로 되는 도구(원본 `LumiMD.McpToolsEdit`·`McpTools` 일부): 문제 목록·자동 교정·제목 번호·목차·표·CSV·괘선 그림·
//! 통계·AST·미리보기 HTML·기호 찾기·맥락. 쓰기 도구는 여기서 **편집 계획만** 세우고(`Plan`), 적용은 앱 확인을 거친다.
//! 규칙은 이미 옮겨 둔 크레이트(`md-studio-editing`·`md-studio-insert`·`md-studio-structure`·`md-studio-export`)를 그대로 부른다.

use std::ops::Range;

use md_studio_ai::textpos;
use md_studio_editing::edits::{apply, edits_from_lines};
use md_studio_editing::numbering::{NumberStyle, number_headings};
use md_studio_editing::{autofix, boxtree, headings, split_lines};
use md_studio_insert::{boxtable, table, tabletext};
use serde_json::{Value as J, json};

use crate::Doc;

/// 쓰기 도구의 계획: 문서 사본 기준 편집 + 확인 창에 보일 요약.
pub struct Plan {
    pub edits: Vec<(Range<usize>, String)>,
    pub summary: String,
    pub preview: String,
    /// 확인·적용 뒤 돌려줄 결과(편집 수 외에 더 줄 것).
    pub result: J,
}

/// 계획 없음(고칠 것이 없음) 또는 계획.
pub enum Outcome {
    Read(J),
    Write(Plan),
}

fn arg_i64(a: &J, k: &str) -> Option<i64> {
    a.get(k).and_then(J::as_i64)
}

fn arg_str<'a>(a: &'a J, k: &str) -> Option<&'a str> {
    a.get(k).and_then(J::as_str)
}

fn lines_of(text: &str) -> Vec<&str> {
    split_lines(text)
}

/// 줄(0부터)의 바이트 시작.
fn line_start(text: &str, line: usize) -> usize {
    textpos::linecol_to_byte(text, textpos::LineCol { line: line + 1, column: 1 }).unwrap_or(text.len())
}

/// 줄들(0부터 `first..=last`)의 바이트 범위(마지막 줄 줄바꿈 제외).
fn lines_range(text: &str, first: usize, last: usize) -> Range<usize> {
    let s = line_start(text, first);
    let e = line_start(text, last + 1);
    let e = if e > s && text[..e].ends_with('\n') && last + 1 < lines_of(text).len() { e - 1 } else { e };
    let e = if text[s..e].ends_with('\n') { e - 1 } else { e };
    s..e
}

fn caret_line(d: &Doc) -> usize {
    d.text[..d.selection.start.min(d.text.len())].matches('\n').count()
}

/// `get_problems`: 고칠 수 있는 12규칙(`autofix::detect`, fixable) + 그 밖의 5규칙(`structure::lint::report`, MD057 은 앱만).
pub fn problems(text: &str) -> J {
    let lines = lines_of(text);
    let row = |rule: &str, line: usize, fixable: bool| {
        let len = lines.get(line).map_or(0, |l| l.chars().count());
        json!({ "line": line + 1, "column": 1, "end_line": line + 1, "end_column": len + 1, "severity": "warning", "rule": rule, "message": message(rule), "fixable": fixable })
    };
    let mut out: Vec<(usize, J)> = autofix::detect(&lines).into_iter().map(|i| (i.line, row(i.rule, i.line, true))).collect();
    out.extend(md_studio_structure::lint::report(text).into_iter().map(|r| (r.line, row(r.rule, r.line, false))));
    out.sort_by_key(|(l, _)| *l);
    json!({ "problems": out.into_iter().map(|(_, v)| v).collect::<Vec<_>>() })
}

fn message(rule: &str) -> &'static str {
    match rule {
        "MD001" => "Heading levels should only increment by one level at a time",
        "MD009" => "Trailing spaces",
        "MD010" => "Hard tabs",
        "MD011" => "Reversed link syntax",
        "MD012" => "Multiple consecutive blank lines",
        "MD018" => "No space after hash on atx style heading",
        "MD019" => "Multiple spaces after hash on atx style heading",
        "MD022" => "Headings should be surrounded by blank lines",
        "MD023" => "Headings must start at the beginning of the line",
        "MD024" => "Multiple headings with the same content",
        "MD025" => "Multiple top-level headings in the same document",
        "MD026" => "Trailing punctuation in heading",
        "MD034" => "Bare URL used",
        "MD040" => "Fenced code blocks should have a language specified",
        "MD042" => "No empty links",
        "MD045" => "Images should have alternate text",
        "MD047" => "Files should end with a single newline character",
        _ => "",
    }
}

/// 원문 전체를 새 글로 바꾸는 최소 편집.
fn whole(text: &str, new: &str) -> Vec<(Range<usize>, String)> {
    textpos::minimal_edit(text, new).map(|e| vec![e]).unwrap_or_default()
}

fn style(id: &str) -> Result<NumberStyle, String> {
    NumberStyle::ALL.iter().copied().find(|s| s.id() == id).ok_or_else(|| format!("unknown style '{id}'"))
}

/// 도구 하나. `None` = 이 모듈의 도구가 아님.
pub fn run(name: &str, d: &Doc, a: &J) -> Option<Result<Outcome, String>> {
    Some(match name {
        "get_problems" => Ok(Outcome::Read(problems(&d.text))),
        "get_stats" => {
            let s = md_studio_editing::stats::scan_stats(&d.text);
            Ok(Outcome::Read(json!({
                "id": d.id, "lines": s.lines, "chars": s.chars, "chars_no_space": s.chars_no_space, "words": s.words, "paragraphs": s.paragraphs,
                "headings": s.heading_count, "headings_by_level": s.headings, "code_blocks": s.code_blocks, "code_lines": s.code_lines,
                "tables": s.tables, "images": s.images, "links": s.links, "list_items": s.list_items, "quote_lines": s.quote_lines,
                "reading_minutes": s.reading_minutes(),
            })))
        }
        "get_ast" => {
            let types: Vec<String> = a.get("types").and_then(J::as_array).map(|v| v.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
            md_studio_scripts::ast::nodes(&d.text, &types).and_then(|nodes| {
                if types.is_empty() && nodes.len() > 20_000 {
                    Err(format!("the document has {} nodes; pass types to get only some", nodes.len()))
                } else {
                    Ok(Outcome::Read(json!({ "id": d.id, "nodes": nodes })))
                }
            })
        }
        "get_preview_html" => {
            let body = a.get("body_only").and_then(J::as_bool).unwrap_or(true);
            let html = md_studio_export::contained(|| {
                if body { md_studio_export::html::body_html(&d.text) } else { md_studio_export::html::file_html(&d.text, &Default::default()).html }
            });
            html.map(|html| Outcome::Read(json!({ "id": d.id, "html": html })))
        }
        "auto_fix" => auto_fix(d, a),
        "number_headings" => (|| {
            let st = style(arg_str(a, "style").ok_or("style is required")?)?;
            let mut lines: Vec<String> = lines_of(&d.text).into_iter().map(str::to_string).collect();
            let r = number_headings(&mut lines, st);
            let mut new = lines.join("\n");
            if d.text.ends_with('\n') && !new.ends_with('\n') {
                new.push('\n');
            }
            let edits = whole(&d.text, &new);
            Ok(Outcome::Write(Plan {
                summary: format!("number {} headings ({}), fix {} anchor links", r.headings, st.id(), r.links),
                preview: String::new(),
                result: json!({ "headings": r.headings, "links": r.links }),
                edits,
            }))
        })(),
        "table" => table_tool(d, a),
        "insert_table" => (|| {
            let rows = arg_i64(a, "rows").ok_or("rows is required")?.clamp(1, 200) as usize;
            let cols = arg_i64(a, "cols").ok_or("cols is required")?.clamp(1, 50) as usize;
            let block = table::empty_table_markdown(rows + 1, cols);
            let ins = table::block_at_selection(&d.text, d.selection.clone(), &block);
            Ok(Outcome::Write(Plan { summary: format!("insert a {cols}×{rows} table"), preview: block, result: json!({}), edits: vec![(d.selection.clone(), ins)] }))
        })(),
        "csv_to_table" => (|| {
            let text = arg_str(a, "text").ok_or("text is required")?.replace("\r\n", "\n");
            let t = tabletext::delimited_text_to_table(&text).ok_or("could not read the text as delimited rows")?;
            if !a.get("insert").and_then(J::as_bool).unwrap_or(false) {
                return Ok(Outcome::Read(json!({ "table": t })));
            }
            let ins = table::block_at_selection(&d.text, d.selection.clone(), &t);
            Ok(Outcome::Write(Plan { summary: "insert a table from delimited text".into(), preview: t.clone(), result: json!({ "table": t }), edits: vec![(d.selection.clone(), ins)] }))
        })(),
        "box_draw" => box_draw(d, a),
        "get_links" => Ok(Outcome::Read(links_json(d))),
        "add_link" => add_link_tool(d, a),
        "get_front_matter" => Ok(Outcome::Read(front_matter_json(d))),
        "set_front_matter" => set_front_matter_tool(d, a),
        "section" => section_tool(d, a),
        "insert_footnote" => insert_footnote_tool(d, a),
        "insert_math" => insert_math_tool(d, a),
        "format_code" => format_code_tool(d, a),
        "delete_range" => delete_range_tool(d, a),
        "write_document" => (|| {
            let text = arg_str(a, "text").ok_or("text is required")?.replace("\r\n", "\n");
            let edits = whole(&d.text, &text);
            Ok(Outcome::Write(Plan { summary: format!("replace the whole document ({} chars)", text.chars().count()), preview: text.chars().take(2000).collect(), result: json!({}), edits }))
        })(),
        "edit_document" => (|| {
            let old = arg_str(a, "old_text").ok_or("old_text is required")?;
            let new = arg_str(a, "new_text").ok_or("new_text is required")?;
            let all = a.get("replace_all").and_then(J::as_bool).unwrap_or(false);
            let e = textpos::plan_replace(&d.text, old, new, all).map_err(|e| format!("{e} — call read_document again: the user may have edited the document"))?;
            Ok(Outcome::Write(Plan { summary: format!("replace {} occurrence(s)", e.len()), preview: format!("- {old}\n+ {new}"), result: json!({ "replaced": e.len() }), edits: e }))
        })(),
        _ => return None,
    })
}

fn auto_fix(d: &Doc, a: &J) -> Result<Outcome, String> {
    let lines = lines_of(&d.text);
    let mut issues = autofix::detect(&lines);
    if let Some(rule) = arg_str(a, "rule") {
        let line = arg_i64(a, "line").ok_or("rule needs line")?;
        issues.retain(|i| i.rule == rule && i.line + 1 == line as usize);
        if issues.is_empty() {
            return Err(format!("no fixable {rule} problem on line {line} (see get_problems)"));
        }
    }
    let r = autofix::auto_fix_with_newline(&lines, &issues, md_studio_editing::edits::newline_of(&d.text));
    let edits = edits_from_lines(&d.text, &r.lines);
    let result = json!({ "fixed": r.report.fixed, "uncertain": r.report.uncertain, "manual": r.report.unfixable });
    if edits.is_empty() {
        return Ok(Outcome::Read(result));
    }
    Ok(Outcome::Write(Plan { summary: format!("auto-fix {} problem(s)", r.report.fixed), preview: String::new(), result, edits }))
}

fn table_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let line = arg_i64(a, "line").ok_or("line is required")?.max(1) as usize - 1;
    let at = table::table_at(&d.text, line_start(&d.text, line)).ok_or_else(|| format!("no pipe table on line {}", line + 1))?;
    match arg_str(a, "action").unwrap_or("") {
        "tsv" => Ok(Outcome::Read(json!({ "tsv": tabletext::table_to_tsv(&at.table).replace("\r\n", "\n") }))),
        act @ ("format" | "compact") => {
            let md = at.table.to_markdown(act == "format");
            if md == at.source {
                return Ok(Outcome::Read(json!({ "changed": false })));
            }
            Ok(Outcome::Write(Plan { summary: format!("{act} the table on lines {}-{}", at.first_line + 1, at.last_line + 1), preview: md.clone(), result: json!({ "changed": true }), edits: vec![(at.range, md)] }))
        }
        other => Err(format!("unknown action '{other}'")),
    }
}

/// `get_links`·`get_outline` 의 연결 문서 목록(앞맺음 `links:` / `-- links:` 머리 줄).
pub fn links_json(d: &Doc) -> J {
    let links: Vec<J> = md_studio_structure::frontmatter::front_links(&d.text).into_iter().map(|(l, t)| json!({ "target": t, "line": l + 1 })).collect();
    json!({ "id": d.id, "links": links })
}

/// `add_link`: 연결 문서를 `links:` 에 더한다(한 줄에 하나씩 다시 쓰고 새 연결은 맨 뒤에 붙인다 — 탐색기 「링크로 등록」과 같다).
fn add_link_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let target = arg_str(a, "target").ok_or("target is required")?.trim();
    if target.is_empty() {
        return Err("target must not be empty".into());
    }
    match md_studio_structure::frontmatter::add_link(&d.text, target) {
        None => Ok(Outcome::Read(json!({ "changed": false, "reason": "already linked" }))),
        Some(e) => Ok(Outcome::Write(Plan {
            summary: format!("add linked document '{target}' (links are kept one per line; the new one is added at the end)"),
            preview: e.text.clone(),
            result: json!({ "changed": true, "target": target }),
            edits: vec![(e.range, e.text)],
        })),
    }
}

/// `get_front_matter`: 앞맺음 속성들(키·종류·값·줄). 앞맺음이 없으면 `present: false`, 깨졌으면 `error`.
pub fn front_matter_json(d: &Doc) -> J {
    let p = md_studio_structure::frontmatter::read_properties(&d.text);
    let items: Vec<J> = p
        .items
        .iter()
        .map(|it| {
            let value = if it.kind == md_studio_structure::frontmatter::PropKind::List { json!(it.items) } else { json!(it.text) };
            json!({ "key": it.key, "kind": it.kind.id(), "value": value, "line": it.line.map(|l| l + 1) })
        })
        .collect();
    json!({ "id": d.id, "present": p.present, "properties": items, "error": p.error })
}

/// `set_front_matter`: 속성 하나를 넣거나 바꾸거나(`value`) 지운다(`remove: true`). 앞맺음이 없으면 만든다.
fn set_front_matter_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    use md_studio_structure::frontmatter::{PropValue, set_property};
    let key = arg_str(a, "key").ok_or("key is required")?.trim();
    if key.is_empty() || key.contains([':', '\n']) {
        return Err("key must be a plain name (no colon or line break)".into());
    }
    let remove = a.get("remove").and_then(J::as_bool).unwrap_or(false);
    let (value, literal) = match a.get("value") {
        _ if remove => (None, false),
        Some(J::String(v)) => (Some(PropValue::Scalar(v.clone())), false),
        Some(J::Number(n)) => (Some(PropValue::Scalar(n.to_string())), true),
        Some(J::Bool(b)) => (Some(PropValue::Scalar(b.to_string())), true),
        Some(J::Array(items)) => {
            let list: Option<Vec<String>> = items
                .iter()
                .map(|x| match x {
                    J::String(v) => Some(v.clone()),
                    J::Number(n) => Some(n.to_string()),
                    J::Bool(b) => Some(b.to_string()),
                    _ => None,
                })
                .collect();
            (Some(PropValue::List(list.ok_or("list items must be strings, numbers or booleans")?)), false)
        }
        _ => return Err("value is required (string, number, boolean or a list of them) — or pass remove=true".into()),
    };
    match set_property(&d.text, key, value.as_ref(), literal) {
        None => Ok(Outcome::Read(json!({ "changed": false, "reason": if remove { "no such property" } else { "already has this value" } }))),
        Some(e) => Ok(Outcome::Write(Plan {
            summary: if remove { format!("remove front matter property '{key}'") } else { format!("set front matter property '{key}'") },
            preview: if e.text.is_empty() { format!("- {key}") } else { e.text.clone() },
            result: json!({ "changed": true, "key": key }),
            edits: vec![(e.range, e.text)],
        })),
    }
}

/// 넣을 자리: `line`·`column`(1부터) 을 주면 그 자리, 아니면 캐럿(고른 글이 있으면 그 끝).
fn insert_point(d: &Doc, a: &J) -> Result<usize, String> {
    match arg_i64(a, "line") {
        Some(line) => textpos::linecol_to_byte(&d.text, textpos::LineCol { line: line.max(1) as usize, column: arg_i64(a, "column").unwrap_or(1).max(1) as usize })
            .ok_or_else(|| "line/column is outside the document".to_string()),
        None => Ok(d.selection.end.min(d.text.len())),
    }
}

/// 확인 창에 보일 지울 글의 최대 글자 수(넘으면 앞뒤만 보이고 가운데를 줄인다).
pub const DELETE_PREVIEW_CHARS: usize = 600;

/// `delete_range`: 1부터 센 줄·칸(코드 포인트) 범위(끝 제외)를 지운다. 문서 밖·뒤집힌 범위는 오류, 빈 범위는 바꾸지 않는다.
/// 확인 창 미리 보기는 지울 글(길면 앞 400자 + `…(N자 줄임)…` + 뒤 150자).
fn delete_range_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let at = |l: &str, c: &str| -> Result<(i64, i64, usize), String> {
        let (line, col) = (arg_i64(a, l).ok_or(format!("{l} is required"))?, arg_i64(a, c).ok_or(format!("{c} is required"))?);
        if line < 1 || col < 1 {
            return Err(format!("{l}/{c} start at 1"));
        }
        let b = textpos::linecol_to_byte(&d.text, textpos::LineCol { line: line as usize, column: col as usize })
            .ok_or_else(|| format!("{l} {line}, {c} {col} is outside the document (call read_document again)"))?;
        Ok((line, col, b))
    };
    let (l0, c0, s) = at("line", "column")?;
    let (l1, c1, e) = at("end_line", "end_column")?;
    if e < s {
        return Err(format!("the end ({l1}:{c1}) is before the start ({l0}:{c0})"));
    }
    if e == s {
        return Ok(Outcome::Read(json!({ "changed": false, "reason": "the range is empty" })));
    }
    let gone = &d.text[s..e];
    let n = gone.chars().count();
    let preview = if n > DELETE_PREVIEW_CHARS {
        let head: String = gone.chars().take(400).collect();
        let tail: String = gone.chars().skip(n - 150).collect();
        format!("{head}\n…({} chars omitted)…\n{tail}", n - 550)
    } else {
        gone.to_string()
    };
    Ok(Outcome::Write(Plan {
        summary: format!("delete {n} chars from {l0}:{c0} to {l1}:{c1}"),
        preview,
        result: json!({ "deleted": n }),
        edits: vec![(s..e, String::new())],
    }))
}

/// `insert_footnote`: 각주 참조 `[^n]` 을 그 자리에 넣고 정의 `[^n]: 글` 을 문서 끝에 더한다. 번호는 문서에 있는 숫자 각주 다음.
fn insert_footnote_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let note = arg_str(a, "text").ok_or("text is required")?.trim().replace("\r\n", "\n");
    if note.is_empty() {
        return Err("text must not be empty".into());
    }
    let at = insert_point(d, a)?;
    // 있는 숫자 각주 이름 중 가장 큰 것 + 1
    let mut next = 1u32;
    let mut rest = d.text.as_str();
    while let Some(i) = rest.find("[^") {
        let tail = &rest[i + 2..];
        if let Some(e) = tail.find(']')
            && let Ok(n) = tail[..e].parse::<u32>()
        {
            next = next.max(n + 1);
        }
        rest = tail;
    }
    let eol = if d.text.contains("\r\n") { "\r\n" } else { "\n" };
    let two = format!("{eol}{eol}");
    let mark = format!("[^{next}]");
    // 정의는 문서 끝에(앞 글과 빈 줄 하나). 여러 줄 글은 이어지는 줄을 4칸 들여 쓴다
    let body = note.lines().enumerate().map(|(i, l)| if i == 0 { l.to_string() } else { format!("    {l}") }).collect::<Vec<_>>().join(eol);
    let lead = if d.text.is_empty() || d.text.ends_with("\n\n") || d.text.ends_with("\r\n\r\n") { "" } else if d.text.ends_with('\n') { eol } else { two.as_str() }.to_string();
    let def = format!("{lead}{mark}: {body}{eol}");
    let end = d.text.len();
    Ok(Outcome::Write(Plan {
        summary: format!("insert footnote {mark} and its definition at the end"),
        preview: format!("{mark}\n{mark}: {note}"),
        result: json!({ "label": next.to_string() }),
        edits: vec![(at..at, mark.clone()), (end..end, def)],
    }))
}

/// `insert_math`: 수식을 넣는다 — 줄 안 `$…$`, `block` 이면 한 덩어리 `$$ … $$`(앞뒤 빈 줄).
fn insert_math_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let tex = arg_str(a, "tex").ok_or("tex is required")?.trim().replace("\r\n", "\n");
    if tex.is_empty() {
        return Err("tex must not be empty".into());
    }
    let block = a.get("block").and_then(J::as_bool).unwrap_or(tex.contains('\n'));
    if !block && tex.contains('$') {
        return Err("inline math must not contain `$`".into());
    }
    let at = insert_point(d, a)?;
    let eol = if d.text.contains("\r\n") { "\r\n" } else { "\n" };
    let two = format!("{eol}{eol}");
    let ins = if block {
        let before = &d.text[..at];
        let lead = if before.is_empty() || before.ends_with("\n\n") { "" } else if before.ends_with('\n') { eol } else { two.as_str() }.to_string();
        let after = &d.text[at..];
        // 덩어리 끝 줄바꿈 뒤에 바로 글이 오면 빈 줄 하나를 둔다(뒤가 줄 끝·문서 끝이면 그대로)
        let tail = if after.is_empty() || after.starts_with('\n') || after.starts_with("\r\n") { String::new() } else { eol.to_string() };
        format!("{lead}$${eol}{}{eol}$${eol}{tail}", tex.replace('\n', eol))
    } else {
        format!("${tex}$")
    };
    Ok(Outcome::Write(Plan { summary: format!("insert {} math", if block { "display" } else { "inline" }), preview: ins.clone(), result: json!({ "block": block }), edits: vec![(at..at, ins)] }))
}

/// `section`: 절(제목 + 다음 같은·높은 단계 제목 앞까지) 단위 조작 — 단계 올리기·내리기(아래 제목들도 함께), 위·아래 같은 단계 절과
/// 자리 바꾸기, 지우기. 절은 `heading`(제목 글, 대소문자 무시) 또는 `line`(그 절 안 아무 줄, 1부터)으로 가리킨다.
fn section_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    let action = arg_str(a, "action").ok_or("action is required")?;
    let heads = headings(&d.text);
    if heads.is_empty() {
        return Err("the document has no headings".into());
    }
    let lines = lines_of(&d.text);
    let ix = match (arg_str(a, "heading"), arg_i64(a, "line")) {
        (Some(title), _) => {
            let want = title.trim().trim_start_matches('#').trim().to_lowercase();
            let hits: Vec<usize> = heads.iter().enumerate().filter(|(_, h)| h.title.trim().to_lowercase() == want).map(|(i, _)| i).collect();
            match hits.as_slice() {
                [one] => *one,
                [] => return Err(format!("heading '{title}' not found (see get_outline)")),
                _ => return Err(format!("heading '{title}' occurs {} times — pass line instead", hits.len())),
            }
        }
        (None, Some(line)) => {
            let l = (line.max(1) as usize) - 1;
            heads.iter().rposition(|h| h.line <= l).ok_or("that line is before the first heading")?
        }
        (None, None) => {
            let l = caret_line(d);
            heads.iter().rposition(|h| h.line <= l).ok_or("the caret is before the first heading — pass heading or line")?
        }
    };
    let level = heads[ix].level;
    // 절 끝(들지 않음): 같은·높은 단계의 다음 제목 줄, 없으면 문서 끝
    let end_of = |i: usize| heads[i + 1..].iter().find(|h| h.level <= heads[i].level).map_or(lines.len(), |h| h.line);
    let (first, end) = (heads[ix].line, end_of(ix));
    let title = heads[ix].title.clone();
    let byte = |line: usize| line_start(&d.text, line);
    let plan = |summary: String, preview: String, edits: Vec<(Range<usize>, String)>| {
        Ok(Outcome::Write(Plan { summary, preview, result: json!({ "heading": title, "line": first + 1, "action": action }), edits }))
    };
    match action {
        "promote" | "demote" => {
            let delta: i32 = if action == "promote" { -1 } else { 1 };
            let targets: Vec<usize> = heads.iter().filter(|h| h.line >= first && h.line < end).map(|h| h.line).collect();
            let changed = md_studio_structure::outline_ops::shift_levels(&lines, &targets, delta)
                .ok_or(if delta < 0 { "a heading in this section is already level 1" } else { "a heading in this section is already level 6" })?;
            let edits: Vec<(Range<usize>, String)> = changed.into_iter().map(|(l, new)| (lines_range(&d.text, l, l), new)).collect();
            let preview = edits.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
            plan(format!("{action} section '{title}' ({} heading(s))", edits.len()), preview, edits)
        }
        "delete" => {
            let range = byte(first)..byte(end);
            let preview: String = d.text[range.clone()].chars().take(600).collect();
            plan(format!("delete section '{title}' ({} line(s))", end - first), preview, vec![(range, String::new())])
        }
        "move_up" | "move_down" => {
            // 같은 부모 아래 같은 단계의 이웃 절
            let other = if action == "move_up" {
                heads[..ix].iter().rposition(|h| h.level <= level).filter(|&j| heads[j].level == level)
            } else {
                heads.iter().enumerate().skip(ix + 1).find(|(_, h)| h.level <= level).filter(|(_, h)| h.level == level).map(|(j, _)| j)
            };
            let j = other.ok_or(if action == "move_up" { "there is no section of the same level above it" } else { "there is no section of the same level below it" })?;
            let (a_ix, b_ix) = if j < ix { (j, ix) } else { (ix, j) };
            let (a0, a1, b1) = (heads[a_ix].line, heads[b_ix].line, end_of(b_ix));
            let range = byte(a0)..byte(b1);
            // 두 절의 본문은 자리를 바꾸고 뒤따르던 빈 줄(절 사이 간격·문서 끝 줄바꿈)은 자리에 남긴다
            let split = |t: &str| -> (String, String) {
                let body = t.trim_end_matches(['\n', '\r']);
                (body.to_string(), t[body.len()..].to_string())
            };
            let (upper, upper_gap) = split(&d.text[byte(a0)..byte(a1)]);
            let (lower, lower_gap) = split(&d.text[byte(a1)..byte(b1)]);
            let gap = if upper_gap.is_empty() { "\n".to_string() } else { upper_gap };
            let swapped = format!("{lower}{gap}{upper}{lower_gap}");
            plan(format!("move section '{title}' {} past '{}'", if action == "move_up" { "up" } else { "down" }, heads[j].title), format!("{} ⇄ {}", heads[a_ix].title, heads[b_ix].title), vec![(range, swapped)])
        }
        _ => Err("action must be promote, demote, move_up, move_down or delete".into()),
    }
}

/// 울타리 코드 블록 하나: (여는 줄, 닫는 줄 — 안 닫혔으면 마지막 줄 다음, 정보 글). 줄은 0부터.
fn fence_block_at(lines: &[&str], line: usize) -> Option<(usize, usize, String)> {
    let mut open: Option<(usize, char, usize, String)> = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let ch = t.chars().next().filter(|c| matches!(c, '`' | '~'));
        let run = ch.map_or(0, |c| t.chars().take_while(|x| *x == c).count());
        match (&open, ch) {
            (None, Some(c)) if run >= 3 => open = Some((i, c, run, t[run..].trim().to_string())),
            (Some((s, oc, on, info)), Some(c)) if c == *oc && run >= *on && t[run..].trim().is_empty() => {
                if (*s..=i).contains(&line) {
                    return Some((*s, i, info.clone()));
                }
                open = None;
            }
            _ => {}
        }
    }
    open.filter(|(s, ..)| *s <= line).map(|(s, _, _, info)| (s, lines.len(), info))
}

/// `format_code`: 캐럿(또는 `line`)이 든 ```json·```xml 울타리 안 코드를 펼치거나(`minify` 없음) 한 줄로 줄인다.
fn format_code_tool(d: &Doc, a: &J) -> Result<Outcome, String> {
    use md_studio_structure::codeformat::{CodeKind, ErrorKind, format_code};
    let line = arg_i64(a, "line").map(|l| (l.max(1) - 1) as usize).unwrap_or_else(|| caret_line(d));
    let lines = lines_of(&d.text);
    let (open, close, info) = fence_block_at(&lines, line).ok_or_else(|| format!("line {} is not inside a fenced code block", line + 1))?;
    let kind = CodeKind::from_name(info.split_whitespace().next().unwrap_or("")).ok_or_else(|| format!("only json and xml code blocks can be formatted (this one is '{info}')"))?;
    if close <= open + 1 {
        return Ok(Outcome::Read(json!({ "changed": false, "reason": "the code block is empty" })));
    }
    let minify = a.get("minify").and_then(J::as_bool).unwrap_or(false);
    let indent = arg_i64(a, "indent").unwrap_or(2).clamp(1, 8) as usize;
    let body = lines[open + 1..close].join("\n");
    let new = format_code(kind, &body, minify, indent).map_err(|e| {
        let why = match e.kind {
            ErrorKind::NoRoot => "no content".to_string(),
            other => format!("{other:?}"),
        };
        format!("the code is not valid {}: {why} at line {}, column {} of the block", if kind == CodeKind::Json { "JSON" } else { "XML" }, e.line, e.col)
    })?;
    let new = new.trim_end_matches('\n').to_string();
    if new == body {
        return Ok(Outcome::Read(json!({ "changed": false })));
    }
    Ok(Outcome::Write(Plan {
        summary: format!("{} the code block on lines {}-{}", if minify { "minify" } else { "format" }, open + 2, close),
        preview: new.clone(),
        result: json!({ "changed": true }),
        edits: vec![(lines_range(&d.text, open + 1, close - 1), new)],
    }))
}

fn box_draw(d: &Doc, a: &J) -> Result<Outcome, String> {
    let line = arg_i64(a, "line").ok_or("line is required")?.max(1) as usize - 1;
    let lines = lines_of(&d.text);
    match arg_str(a, "action").unwrap_or("") {
        "align_table" => {
            let is_fence = |l: &str| {
                let t = l.trim_start();
                t.starts_with("```") || t.starts_with("~~~")
            };
            let (first, last) = boxtable::box_range(&lines, line, line, is_fence).ok_or("the line is not inside a fenced code block with a box table")?;
            let body: Vec<String> = lines[first..=last].iter().map(|l| boxtree::expand_tabs(l, 4)).collect();
            let Some(new) = boxtable::align_box_table(&body) else { return Ok(Outcome::Read(json!({ "changed": false }))) };
            let new = new.join("\n");
            Ok(Outcome::Write(Plan { summary: format!("align the box table on lines {}-{}", first + 1, last + 1), preview: new.clone(), result: json!({ "changed": true }), edits: vec![(lines_range(&d.text, first, last), new)] }))
        }
        "tree" => {
            let (first, last) = boxtree::boxtree_range_at(&lines, line).ok_or("the line is not inside a ```boxtree block")?;
            let st = if arg_str(a, "style") == Some("ascii") { boxtree::TreeStyle::Ascii } else { boxtree::TreeStyle::Line };
            let body = lines[first..=last].join("\n");
            let new = boxtree::draw_tree(&body, st);
            if new == body {
                return Ok(Outcome::Read(json!({ "changed": false })));
            }
            Ok(Outcome::Write(Plan { summary: format!("draw tree connectors on lines {}-{}", first + 1, last + 1), preview: new.clone(), result: json!({ "changed": true }), edits: vec![(lines_range(&d.text, first, last), new)] }))
        }
        other => Err(format!("unknown action '{other}'")),
    }
}

/// `find_symbols`.
pub fn find_symbols(a: &J) -> Result<J, String> {
    let q = arg_str(a, "query").ok_or("query is required")?;
    let limit = arg_i64(a, "limit").unwrap_or(30).clamp(1, 200) as usize;
    let groups = md_studio_insert::symbols::groups();
    let found: Vec<J> = md_studio_insert::symbols::matching(q, None)
        .into_iter()
        .take(limit)
        .map(|s| json!({ "symbol": s.text, "name": s.name, "keywords": s.keys, "category": groups.get(s.group).cloned().unwrap_or_default() }))
        .collect();
    Ok(json!({ "symbols": found }))
}

/// `get_context`: 지금 문서·고른 글(4000자 자름)·캐럿·캐럿 절의 제목 길·열린 문서 수.
pub fn context(docs: &[Doc], workspace: Option<String>) -> J {
    let Some(d) = docs.iter().find(|d| d.active) else {
        return json!({ "active": false, "open_documents": docs.len(), "workspace": workspace });
    };
    let sel = d.text.get(d.selection.clone()).unwrap_or("");
    let truncated = sel.chars().count() > 4000;
    let shown: String = sel.chars().take(4000).collect();
    let (s, e) = (textpos::byte_to_linecol(&d.text, d.selection.start), textpos::byte_to_linecol(&d.text, d.selection.end));
    let caret = caret_line(d);
    // 캐럿 위 제목들로 절 길(H1 > H2 …)
    let mut path: Vec<(usize, String)> = Vec::new();
    for h in headings(&d.text).into_iter().filter(|h| h.line <= caret) {
        path.retain(|(l, _)| *l < h.level);
        path.push((h.level, h.title));
    }
    json!({
        "active": true,
        "document": { "id": d.id, "title": d.title, "path": d.path.as_ref().map(|p| p.display().to_string()), "modified": d.dirty, "lines": lines_of(&d.text).len(),
            "disk": d.disk.as_str(), "view": d.view.as_str(), "live_preview": d.live_preview },
        "selection": { "text": shown, "truncated": truncated, "start": { "line": s.line, "column": s.column }, "end": { "line": e.line, "column": e.column } },
        "caret": { "line": e.line, "column": e.column },
        "section": path.iter().map(|(l, t)| json!({ "level": l, "title": t })).collect::<Vec<_>>(),
        "open_documents": docs.len(),
        "workspace": workspace,
    })
}

/// 미리 보기용: 계획을 적용한 글(시험).
pub fn applied(text: &str, plan: &Plan) -> String {
    apply(text, &plan.edits)
}
