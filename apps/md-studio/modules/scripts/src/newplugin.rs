//! 「새 플러그인」 대화상자의 규칙(툴킷 독립, 2026-11-14 사용자 「새 플러그인을 만들 때 초기 입력을 좀 더 꼼꼼하게」).
//!
//! - **ID** = 파일 이름(`<id>.js`): 영문 소문자·숫자·`-`, 앞뒤 `-` 없음, 64자까지, Windows 예약 이름(`con`·`nul`·`com1` …) 금지.
//!   이름에서 [`suggest_id`] 로 제안한다(영문·숫자가 없으면 — 한글 이름 — 빈 글이라 사람이 적는다). 기존 플러그인(기본 포함)과
//!   대소문자 무시로 겹치거나 내 플러그인 폴더에 같은 파일·폴더가 있으면 [`check_id`] 가 막는다.
//! - **머리 주석**은 [`HeaderInfo`] 로 쓴다(「플러그인 정보」 창과 같은 규칙 — 다시 읽으면 같은 칸). 설명은 기본 플러그인 양식대로
//!   한 줄 설명 + `**사용법**` + `**한계**`(뒤의 둘은 채울 자리 글).
//! - **시작 틀**([`Starter`]) 5종은 `sc` 호스트 API 를 바르게 쓰는 실제로 도는 짧은 본문이다(시험 `starters_run_with_their_default_permissions`).
//!   권한은 틀마다 기본값이 있고, 사람이 고칠 수 있다.

use std::path::{Path, PathBuf};

use crate::Manifest;
use crate::header::HeaderInfo;

/// ID 최대 길이.
pub const ID_MAX: usize = 64;

/// 시작 틀.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Starter {
    /// 선택한 글 바꾸기.
    #[default]
    Selection,
    /// 문서 전체 바꾸기.
    Document,
    /// 보고서 만들기(새 문서로).
    Report,
    /// 작업 폴더 점검.
    Workspace,
    /// 빈 틀.
    Blank,
}

impl Starter {
    pub const ALL: [Starter; 5] = [Starter::Selection, Starter::Document, Starter::Report, Starter::Workspace, Starter::Blank];

    /// 문구 키 꼬리(`plugnew.starter_<key>`).
    pub fn key(self) -> &'static str {
        match self {
            Starter::Selection => "selection",
            Starter::Document => "document",
            Starter::Report => "report",
            Starter::Workspace => "workspace",
            Starter::Blank => "blank",
        }
    }

    /// 이 틀의 본문이 쓰는 권한(기본 체크).
    pub fn permissions(self) -> &'static [&'static str] {
        match self {
            Starter::Selection | Starter::Document => &["text.read", "text.write"],
            Starter::Report => &["text.read", "document.write"],
            Starter::Workspace => &["workspace.read", "document.write"],
            Starter::Blank => &[],
        }
    }
}

/// 대화상자에서 받은 값.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewPlugin {
    pub name: String,
    pub id: String,
    /// 한 줄 설명(비면 시작 틀의 기본 설명).
    pub summary: String,
    pub group: String,
    pub version: String,
    pub author: String,
    pub starter: Starter,
    /// 권한 범주(`crate::PERMISSIONS` 의 이름).
    pub permissions: Vec<String>,
    /// 접속할 곳(공백으로 나눈 사이트 이름, `*` = 모든 공개 사이트). 비면 접속하지 않는다.
    pub network: String,
    /// 묶을 이벤트(`crate::EVENTS` 의 이름).
    pub events: Vec<String>,
}

/// ID 가 안 되는 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdProblem {
    Empty,
    /// 영문 소문자·숫자·`-` 밖의 글자, 또는 `-` 로 시작·끝.
    BadChars,
    TooLong,
    /// 파일 이름으로 쓸 수 없는 이름(Windows 예약).
    Reserved,
    /// 같은 ID 의 플러그인이 있다(기본 플러그인 포함).
    Taken,
    /// 내 플러그인 폴더에 같은 이름의 파일·폴더가 있다.
    FileExists,
}

/// 이름 → ID 제안: 영문은 소문자로, 숫자는 그대로, 나머지는 `-`(이어지면 하나), 앞뒤 `-` 는 뗀다. 영문·숫자가 없으면 빈 글.
pub fn suggest_id(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let mut id = out.trim_matches('-').to_string();
    if id.len() > ID_MAX {
        id.truncate(ID_MAX);
        id = id.trim_end_matches('-').to_string();
    }
    id
}

/// Windows 가 파일 이름으로 받지 않는 이름(확장자를 붙여도 안 된다).
fn reserved(id: &str) -> bool {
    matches!(id, "con" | "prn" | "aux" | "nul")
        || ((id.starts_with("com") || id.starts_with("lpt")) && id.len() == 4 && id.as_bytes()[3].is_ascii_digit())
}

/// ID 의 모양만 본다(겹침은 [`check_id`]).
pub fn id_shape(id: &str) -> Result<(), IdProblem> {
    if id.is_empty() {
        return Err(IdProblem::Empty);
    }
    if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || id.starts_with('-') || id.ends_with('-') {
        return Err(IdProblem::BadChars);
    }
    if id.len() > ID_MAX {
        return Err(IdProblem::TooLong);
    }
    if reserved(id) {
        return Err(IdProblem::Reserved);
    }
    Ok(())
}

/// ID 를 쓸 수 있나: 모양 + 이미 있는 ID(`taken`, 대소문자 무시) + 내 플러그인 폴더(`root`)의 `<id>.js`·`<id>` 폴더.
pub fn check_id(id: &str, taken: &[String], root: &Path) -> Result<(), IdProblem> {
    id_shape(id)?;
    if taken.iter().any(|t| t.eq_ignore_ascii_case(id)) {
        return Err(IdProblem::Taken);
    }
    if root.join(format!("{id}.js")).exists() || root.join(id).exists() {
        return Err(IdProblem::FileExists);
    }
    Ok(())
}

/// 버전 모양: 숫자와 점(`1`, `1.0`, `1.0.0`, `2.1.0.3`). 비면 기본 `1.0.0` 이라 통과.
pub fn version_ok(v: &str) -> bool {
    let v = v.trim();
    v.is_empty() || (v.split('.').count() <= 4 && v.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
}

/// 머리 주석 칸들.
pub fn header_info(p: &NewPlugin, ko: bool) -> HeaderInfo {
    let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let summary = if p.summary.trim().is_empty() { default_summary(p.starter, ko).to_string() } else { one(&p.summary) };
    let (usage, limits) = if ko {
        ("**사용법** — 여기에 쓰는 방법(무엇을 선택하고 언제 실행하는지)을 적습니다.", "**한계** — 여기에 안 되는 것·주의할 점을 적습니다.")
    } else {
        ("**How to use** — describe how to use it (what to select, when to run it).", "**Limits** — describe what it does not do and what to watch out for.")
    };
    // 권한: 표의 차례로(사람이 읽기 쉽게)
    let mut perms: Vec<String> = crate::PERMISSIONS.iter().filter(|k| p.permissions.iter().any(|x| x == *k)).map(|k| k.to_string()).collect();
    perms.extend(p.permissions.iter().filter(|x| !crate::PERMISSIONS.contains(&x.as_str())).cloned());
    let events: Vec<&str> = crate::EVENTS.iter().copied().filter(|e| p.events.iter().any(|x| x == e)).collect();
    HeaderInfo {
        name: one(&p.name),
        group: one(&p.group),
        version: if p.version.trim().is_empty() { "1.0.0".into() } else { p.version.trim().to_string() },
        author: one(&p.author),
        description: format!("{summary}\n\n{usage}\n\n{limits}"),
        permissions: Some(perms),
        network: p.network.split([' ', ',']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "),
        mcp: false,
        agent: String::new(),
        on_saved: events.contains(&"document.saved"),
        params: Vec::new(),
        secrets: Vec::new(),
        rest: events.iter().filter(|e| **e != "document.saved").map(|e| ("event".to_string(), e.to_string())).collect(),
        local_descriptions: Vec::new(),
    }
}

/// 머리 주석(`/** … */`, 끝 줄바꿈 없음) — 대화상자의 미리 보기.
pub fn header_text(p: &NewPlugin, ko: bool) -> String {
    header_info(p, ko).write("").trim_end().to_string()
}

/// 만들 파일 전체: 머리 주석 + 선언 파일 참조 + 시작 틀 본문.
pub fn script(p: &NewPlugin, ko: bool) -> String {
    format!("{}\n/// <reference path=\"./_types/sc.d.ts\" />\n\n{}", header_text(p, ko), body(p.starter, ko))
}

/// 만들 파일을 앱이 읽는 그대로 읽은 매니페스트(접속할 곳 모양 등 검사).
pub fn manifest(p: &NewPlugin, ko: bool) -> Result<Manifest, String> {
    let file = format!("{}.js", if p.id.is_empty() { "plugin" } else { p.id.as_str() });
    Manifest::from_script(Path::new(&file), &script(p, ko))
}

/// `root/<id>.js` 를 만든다(ID 를 다시 검사한다 — 그 사이 생긴 파일을 덮지 않는다). 만든 파일.
pub fn create(root: &Path, p: &NewPlugin, taken: &[String], ko: bool) -> Result<PathBuf, String> {
    check_id(&p.id, taken, root).map_err(|e| format!("id '{}': {e:?}", p.id))?;
    manifest(p, ko)?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join(format!("{}.js", p.id));
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    f.write_all(script(p, ko).as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// 시작 틀의 기본 한 줄 설명.
pub fn default_summary(s: Starter, ko: bool) -> &'static str {
    match (s, ko) {
        (Starter::Selection, true) => "선택한 글을 바꿉니다.",
        (Starter::Document, true) => "문서 전체를 정리합니다.",
        (Starter::Report, true) => "지금 문서를 읽어 보고서를 새 문서로 만듭니다.",
        (Starter::Workspace, true) => "작업 폴더의 마크다운 파일을 점검해 결과를 새 문서로 만듭니다.",
        (Starter::Blank, true) => "이 플러그인이 하는 일을 한 줄로 적습니다.",
        (Starter::Selection, false) => "Changes the selected text.",
        (Starter::Document, false) => "Tidies the whole document.",
        (Starter::Report, false) => "Reads the current document and writes a report into a new document.",
        (Starter::Workspace, false) => "Checks the Markdown files in the workspace folders and writes the result into a new document.",
        (Starter::Blank, false) => "Describe what this plugin does in one line.",
    }
}

/// 시작 틀 본문(코드). 주석·메시지는 화면 언어로.
pub fn body(s: Starter, ko: bool) -> String {
    let b = match (s, ko) {
        (Starter::Selection, true) => SELECTION_KO,
        (Starter::Selection, false) => SELECTION_EN,
        (Starter::Document, true) => DOCUMENT_KO,
        (Starter::Document, false) => DOCUMENT_EN,
        (Starter::Report, true) => REPORT_KO,
        (Starter::Report, false) => REPORT_EN,
        (Starter::Workspace, true) => WORKSPACE_KO,
        (Starter::Workspace, false) => WORKSPACE_EN,
        (Starter::Blank, true) => BLANK_KO,
        (Starter::Blank, false) => BLANK_EN,
    };
    b.to_string()
}

const SELECTION_KO: &str = r#"// 선택한 글을 바꿉니다. 바꾸는 규칙은 transform() 만 고치면 됩니다.
// 바뀐 글은 한 번의 편집으로 들어갑니다(Ctrl+Z 한 번으로 되돌립니다).

/** 바꾸는 규칙 — 예제: 영문자를 대문자로 바꿉니다. */
function transform(text) {
  return text.toUpperCase();
}

sc.operation('run', async ({ doc }) => {
  // 선택 영역: text(글) · range(text.replace 에 넘길 범위) · start/end(UTF-16 위치)
  const sel = await sc.invoke('text.selection', { doc });
  if (sel.start === sel.end) throw new Error('바꿀 글을 먼저 선택하세요.');
  const out = transform(sel.text);
  if (out === sel.text) return { changed: false };
  await sc.invoke('text.replace', { doc, edits: [{ range: sel.range, text: out }] });
  return { changed: true, length: out.length };
});
"#;

const SELECTION_EN: &str = r#"// Changes the selected text. Edit transform() to change the rule.
// The change goes in as one edit (one Ctrl+Z undoes it).

/** The rule — example: make Latin letters upper case. */
function transform(text) {
  return text.toUpperCase();
}

sc.operation('run', async ({ doc }) => {
  // Selection: text · range (for text.replace) · start/end (UTF-16 offsets)
  const sel = await sc.invoke('text.selection', { doc });
  if (sel.start === sel.end) throw new Error('Select the text to change first.');
  const out = transform(sel.text);
  if (out === sel.text) return { changed: false };
  await sc.invoke('text.replace', { doc, edits: [{ range: sel.range, text: out }] });
  return { changed: true, length: out.length };
});
"#;

const DOCUMENT_KO: &str = r#"// 문서 전체를 읽어 바꾼 뒤 한 번에 넣습니다(Ctrl+Z 한 번으로 되돌립니다).
// 코드 블록(``` · ~~~) 안은 건드리지 않습니다. 바꾸는 규칙은 tidyLine() 쪽을 고칩니다.

function transform(text) {
  const out = [];
  let fence = null; // 열린 코드 블록의 울타리(``` 또는 ~~~)
  let blank = 0;
  for (const line of text.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      out.push(line);
      continue;
    }
    if (f) fence = f[1];
    // 예제 규칙: 빈 줄이 둘 이상 이어지면 하나만 남깁니다.
    blank = line.trim() === '' ? blank + 1 : 0;
    if (blank > 1) continue;
    out.push(line);
  }
  return out.join('\n');
}

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const out = transform(text);
  if (out === text) return { changed: false };
  // 문서 전체 범위를 한 번의 편집으로 바꿉니다.
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  return { changed: true };
});
"#;

const DOCUMENT_EN: &str = r#"// Reads the whole document, changes it and writes it back in one edit (one Ctrl+Z undoes it).
// Code blocks (``` · ~~~) are left alone. Change the rule inside transform().

function transform(text) {
  const out = [];
  let fence = null; // fence of the open code block (``` or ~~~)
  let blank = 0;
  for (const line of text.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      out.push(line);
      continue;
    }
    if (f) fence = f[1];
    // Example rule: keep only one blank line where several follow each other.
    blank = line.trim() === '' ? blank + 1 : 0;
    if (blank > 1) continue;
    out.push(line);
  }
  return out.join('\n');
}

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const out = transform(text);
  if (out === text) return { changed: false };
  // Replace the whole document in one edit.
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  return { changed: true };
});
"#;

const REPORT_KO: &str = r#"// 지금 문서를 읽어 보고서를 새 문서(탭)로 만듭니다. 원래 문서는 고치지 않습니다.

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const { headings } = await sc.invoke('lumimd.outline.get', { doc });
  // 예제 보고서: 줄·글자 수와 제목 목록
  const lines = [
    '# 문서 보고서',
    '',
    `- 줄: ${text.split('\n').length}`,
    `- 글자(줄바꿈 제외): ${[...text.replace(/\n/g, '')].length}`,
    `- 제목: ${headings.length}개`,
    '',
    ...headings.map(h => `${'  '.repeat(Math.max(0, h.level - 1))}- ${h.title} (${h.line}줄)`),
    '',
  ];
  // 새 문서는 실행이 끝나면 새 탭으로 열립니다(document.write 권한).
  const created = await sc.invoke('document.new', { title: '문서 보고서', text: lines.join('\n') });
  return { doc: created.doc, headings: headings.length };
});
"#;

const REPORT_EN: &str = r#"// Reads the current document and writes a report into a new document (tab). The document itself is not changed.

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const { headings } = await sc.invoke('lumimd.outline.get', { doc });
  // Example report: line and character counts and the list of headings
  const lines = [
    '# Document report',
    '',
    `- Lines: ${text.split('\n').length}`,
    `- Characters (without line breaks): ${[...text.replace(/\n/g, '')].length}`,
    `- Headings: ${headings.length}`,
    '',
    ...headings.map(h => `${'  '.repeat(Math.max(0, h.level - 1))}- ${h.title} (line ${h.line})`),
    '',
  ];
  // The new document opens in a new tab when the run ends (document.write permission).
  const created = await sc.invoke('document.new', { title: 'Document report', text: lines.join('\n') });
  return { doc: created.doc, headings: headings.length };
});
"#;

const WORKSPACE_KO: &str = r#"// 작업 폴더(탐색기에 연 폴더 + 열린 문서의 폴더)의 마크다운 파일을 탭으로 열지 않고 읽어 점검하고,
// 결과를 새 문서로 만듭니다. 파일은 고치지 않습니다(고치려면 workspace.write 권한과 sc.workspace.write).

sc.operation('run', async (_args, ctx) => {
  const listing = await sc.workspace.files({ max: 2000 });
  if (listing.files.length === 0) {
    await sc.notify('작업 폴더에 마크다운 파일이 없습니다.', 'warning');
    return { files: 0 };
  }
  const found = [];
  let done = 0;
  for (const f of listing.files) {
    ctx.signal.throwIfAborted(); // [중지]를 누르면 여기서 멈춥니다
    const text = await sc.workspace.read(f.path);
    // 예제 점검: 첫 줄(빈 줄 제외)이 제목(#)이 아닌 파일
    const first = text.replace(/^\uFEFF/, '').split('\n').find(l => l.trim() !== '') || '';
    if (!/^#{1,6}\s/.test(first)) found.push(`- ${f.rel}`);
    done++;
    ctx.progress(Math.round((done * 100) / listing.files.length), `${done}/${listing.files.length}`);
  }
  const report = ['# 작업 폴더 점검', '', `파일 ${listing.files.length}개 가운데 제목으로 시작하지 않는 파일 ${found.length}개`, '', ...found, ''];
  await sc.invoke('document.new', { title: '작업 폴더 점검', text: report.join('\n') });
  return { files: listing.files.length, issues: found.length };
});
"#;

const WORKSPACE_EN: &str = r#"// Reads the Markdown files of the workspace folders (folders open in the explorer + folders of open documents)
// without opening tabs, checks them and writes the result into a new document. Files are not changed
// (to change them, use the workspace.write permission and sc.workspace.write).

sc.operation('run', async (_args, ctx) => {
  const listing = await sc.workspace.files({ max: 2000 });
  if (listing.files.length === 0) {
    await sc.notify('No Markdown files in the workspace folders.', 'warning');
    return { files: 0 };
  }
  const found = [];
  let done = 0;
  for (const f of listing.files) {
    ctx.signal.throwIfAborted(); // stops here when you press [Stop]
    const text = await sc.workspace.read(f.path);
    // Example check: files whose first non-blank line is not a heading (#)
    const first = text.replace(/^\uFEFF/, '').split('\n').find(l => l.trim() !== '') || '';
    if (!/^#{1,6}\s/.test(first)) found.push(`- ${f.rel}`);
    done++;
    ctx.progress(Math.round((done * 100) / listing.files.length), `${done}/${listing.files.length}`);
  }
  const report = ['# Workspace check', '', `${found.length} of ${listing.files.length} files do not start with a heading`, '', ...found, ''];
  await sc.invoke('document.new', { title: 'Workspace check', text: report.join('\n') });
  return { files: listing.files.length, issues: found.length };
});
"#;

const BLANK_KO: &str = r#"// 빈 틀입니다. 자주 쓰는 기능(괄호 안은 필요한 권한 — 코드 탭의 [플러그인 정보]에서 고칩니다):
//   const { text } = await sc.invoke('text.get', { doc });              문서 전체 글 (text.read)
//   const sel = await sc.invoke('text.selection', { doc });             선택한 글 (text.read)
//   await sc.invoke('text.replace', { doc, edits: [{ range, text }] }); 글 바꾸기 (text.write)
//   await sc.invoke('document.new', { title, text });                   새 문서 (document.write)
//   await sc.notify('알림 글', 'info');                                  알림 (권한 없이)
//   console.log(...);                                                   메시지 창에 적기

sc.operation('run', async ({ doc }, ctx) => {
  console.log('실행했습니다.');
  return {};
});
"#;

const BLANK_EN: &str = r#"// A blank start. Common calls (the permission each needs is in brackets — change them with [Plugin info] in the code tab):
//   const { text } = await sc.invoke('text.get', { doc });              whole document (text.read)
//   const sel = await sc.invoke('text.selection', { doc });             selected text (text.read)
//   await sc.invoke('text.replace', { doc, edits: [{ range, text }] }); replace text (text.write)
//   await sc.invoke('document.new', { title, text });                   new document (document.write)
//   await sc.notify('message', 'info');                                 notification (no permission)
//   console.log(...);                                                   write to the Messages pane

sc.operation('run', async ({ doc }, ctx) => {
  console.log('Done.');
  return {};
});
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocSnapshot, NetOptions, Session, load_manifest, run_operation};
    use lumi_script::Limits;
    use serde_json::json;

    #[test]
    fn id_suggestions_and_checks() {
        assert_eq!(suggest_id("Sort Lines!"), "sort-lines");
        assert_eq!(suggest_id("  My__Tool 2 "), "my-tool-2");
        assert_eq!(suggest_id("줄 정리"), "", "한글 이름은 제안이 비어 사람이 적는다");
        assert_eq!(suggest_id("표 CSV 변환"), "csv");
        assert_eq!(suggest_id(&"a".repeat(80)).len(), ID_MAX);
        let t = tempfile::tempdir().unwrap();
        let taken = vec!["Sort-Lines".to_string()];
        assert_eq!(check_id("", &taken, t.path()), Err(IdProblem::Empty));
        assert_eq!(check_id("My-Tool", &taken, t.path()), Err(IdProblem::BadChars));
        assert_eq!(check_id("-tool", &taken, t.path()), Err(IdProblem::BadChars));
        assert_eq!(check_id("a.b", &taken, t.path()), Err(IdProblem::BadChars));
        assert_eq!(check_id("../x", &taken, t.path()), Err(IdProblem::BadChars));
        assert_eq!(check_id(&"a".repeat(65), &taken, t.path()), Err(IdProblem::TooLong));
        assert_eq!(check_id("con", &taken, t.path()), Err(IdProblem::Reserved));
        assert_eq!(check_id("com1", &taken, t.path()), Err(IdProblem::Reserved));
        assert_eq!(check_id("com", &taken, t.path()), Ok(()));
        assert_eq!(check_id("sort-lines", &taken, t.path()), Err(IdProblem::Taken), "대소문자 무시");
        std::fs::write(t.path().join("mine.js"), "").unwrap();
        std::fs::create_dir_all(t.path().join("folder")).unwrap();
        assert_eq!(check_id("mine", &taken, t.path()), Err(IdProblem::FileExists));
        assert_eq!(check_id("folder", &taken, t.path()), Err(IdProblem::FileExists));
        assert_eq!(check_id("new-one", &taken, t.path()), Ok(()));
        assert!(version_ok("") && version_ok("1.0.0") && version_ok("2") && !version_ok("1.0.0-beta") && !version_ok("1..0") && !version_ok("v1"));
    }

    fn sample() -> NewPlugin {
        NewPlugin {
            name: "줄 끝 정리".into(),
            id: "tidy-ends".into(),
            summary: "줄 끝 공백을 지웁니다.".into(),
            group: "내 도구".into(),
            version: "1.2.0".into(),
            author: "홍길동".into(),
            starter: Starter::Document,
            permissions: vec!["text.write".into(), "text.read".into(), "storage".into(), "workspace.read".into()],
            network: "api.example.com  example.org".into(),
            events: vec!["document.closed".into(), "document.saved".into()],
        }
    }

    /// 만든 파일을 앱이 읽는 그대로(`load_manifest`) 다시 읽으면 대화상자에 넣은 값이 나온다.
    #[test]
    fn created_file_reads_back_the_same_values() {
        let t = tempfile::tempdir().unwrap();
        let p = sample();
        let path = create(t.path(), &p, &[], true).unwrap();
        assert!(path.ends_with("tidy-ends.js"));
        let m = load_manifest(&path).unwrap();
        assert_eq!((m.id.as_str(), m.name.as_str(), m.group.as_str(), m.version.as_str(), m.author.as_str()), ("tidy-ends", "줄 끝 정리", "내 도구", "1.2.0", "홍길동"));
        assert!(m.description.starts_with("줄 끝 공백을 지웁니다.") && m.description.contains("**사용법**") && m.description.contains("**한계**"), "{}", m.description);
        assert_eq!(m.permissions, vec!["text.read", "text.write", "storage", "workspace.read"], "표 차례");
        assert_eq!(m.network, vec!["api.example.com", "example.org"]);
        let mut ev: Vec<&str> = m.events.iter().map(|e| e.on.as_str()).collect();
        ev.sort();
        assert_eq!(ev, vec!["document.closed", "document.saved"]);
        assert!(!m.operations[0].mcp, "새 플러그인은 AI 에이전트 호출을 켜지 않는다");
        // 「플러그인 정보」 창이 읽어 다시 써도 같은 머리 주석
        let text = std::fs::read_to_string(&path).unwrap();
        let h = HeaderInfo::read(&text);
        assert_eq!(h, header_info(&p, true));
        assert_eq!(h.write(&text), text, "다시 써도 그대로");
        // 같은 ID 로 다시 만들면 덮지 않는다
        assert!(create(t.path(), &p, &[], true).is_err());
        // 권한 없음·접속 없음·이벤트 없음도 그대로 읽힌다(기본 권한으로 바뀌지 않는다)
        let bare = NewPlugin { id: "bare".into(), name: "Bare".into(), starter: Starter::Blank, ..Default::default() };
        let m = load_manifest(&create(t.path(), &bare, &[], false).unwrap()).unwrap();
        assert!(m.permissions.is_empty() && m.network.is_empty() && m.events.is_empty(), "{:?}", m.permissions);
        assert_eq!(m.version, "1.0.0");
        assert!(m.description.starts_with(default_summary(Starter::Blank, false)));
        // 잘못된 접속할 곳은 만들기 전에 막는다
        let bad = NewPlugin { id: "bad".into(), name: "x".into(), network: "example.com/path".into(), ..Default::default() };
        assert!(manifest(&bad, true).is_err());
        // 이름의 `*/` 는 주석을 닫지 않는다
        let odd = NewPlugin { id: "odd".into(), name: "a */ b".into(), ..Default::default() };
        let s = header_text(&odd, true);
        assert_eq!(s.matches("*/").count(), 1, "{s}");
    }

    /// 시작 틀 5종 × 두 언어: 틀의 기본 권한으로 실제 엔진에서 돌아 정상 끝난다(문법·API·권한이 맞다).
    #[test]
    fn starters_run_with_their_default_permissions() {
        let t = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(t.path()).unwrap();
        let root = root.to_string_lossy().strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(root.clone());
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("a.md"), "# 제목\n본문\n").unwrap();
        std::fs::write(ws.join("b.md"), "제목 없음\n").unwrap();
        let plugins = root.join("plugins");
        for ko in [true, false] {
            for s in Starter::ALL {
                let id = format!("t-{}-{}", s.key(), if ko { "ko" } else { "en" });
                let p = NewPlugin { name: id.clone(), id: id.clone(), starter: s, permissions: s.permissions().iter().map(|x| x.to_string()).collect(), ..Default::default() };
                let path = create(&plugins, &p, &[], ko).unwrap();
                let m = load_manifest(&path).unwrap();
                let text = "# one\n\n\n\n## two\nabc\n";
                let session = Session {
                    docs: vec![DocSnapshot::tab(1, "doc.md", None, text, 0..5)],
                    active: Some(1),
                    roots: vec![ws.clone()],
                    ..Default::default()
                };
                let out = run_operation(&path, &m, "run", json!({}), session, Limits::default(), NetOptions::default()).unwrap_or_else(|(e, log)| panic!("{id}: {e} / {log:?}"));
                let doc = &out.session.docs[0].text;
                match s {
                    Starter::Selection => assert_eq!(doc, "# ONE\n\n\n\n## two\nabc\n", "{id}"),
                    Starter::Document => assert_eq!(doc, "# one\n\n## two\nabc\n", "{id}"),
                    Starter::Report => {
                        let new = out.session.new_doc_texts();
                        assert_eq!(new.len(), 1, "{id}");
                        assert!(new[0].contains("one") && new[0].contains("two"), "{id}: {}", new[0]);
                        assert_eq!(out.result["headings"], json!(2), "{id}");
                    }
                    Starter::Workspace => {
                        assert_eq!(out.result["files"], json!(2), "{id}: {}", out.result);
                        assert_eq!(out.result["issues"], json!(1), "{id}");
                        let new = out.session.new_doc_texts();
                        assert!(new.len() == 1 && new[0].contains("b.md") && !new[0].contains("a.md"), "{id}: {new:?}");
                    }
                    Starter::Blank => assert_eq!(doc, text, "{id}"),
                }
            }
        }
        // 선택 틀: 선택이 없으면 알아들을 수 있는 오류
        let path = plugins.join("t-selection-ko.js");
        let m = load_manifest(&path).unwrap();
        let session = Session { docs: vec![DocSnapshot::tab(1, "문서.md", None, "abc\n", 0..0)], active: Some(1), ..Default::default() };
        let err = run_operation(&path, &m, "run", json!({}), session, Limits::default(), NetOptions::default()).err().unwrap().0;
        assert!(err.to_string().contains("선택하세요"), "{err}");
        // 권한을 빼면 막힌다(틀이 쓰는 권한이 맞다는 반대 확인)
        let p = NewPlugin { name: "rep".into(), id: "rep".into(), starter: Starter::Report, permissions: vec!["text.read".into()], ..Default::default() };
        let path = create(&plugins, &p, &[], true).unwrap();
        let m = load_manifest(&path).unwrap();
        let session = Session { docs: vec![DocSnapshot::tab(1, "문서.md", None, "# a\n", 0..0)], active: Some(1), ..Default::default() };
        assert!(run_operation(&path, &m, "run", json!({}), session, Limits::default(), NetOptions::default()).is_err(), "document.write 없이 새 문서는 안 된다");
    }
}
