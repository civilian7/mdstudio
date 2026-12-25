//! MDStudio JS 확장(스크립트). 원본 `LumiMD.Plugins`(목록·매니페스트)·`PluginOps`(앱 기능 `sc.invoke`)·`PluginOpTable`(권한 범주)·
//! `PluginTrust`(켠 기록 = 지문)를 툴킷 없이 다시 썼다. 엔진은 `lumi-script`(rquickjs 를 가두는 유일한 크레이트).
//!
//! 폴더 하나 = 확장 하나: `main.js`(ES 모듈) + 그 밖의 `.js`. **확장의 정보(이름·설명·권한·입력 칸 …)는 `main.js` 머리의 문서 주석**에 있다
//! ([`Manifest::from_header`], 2026-11-11 — 예전에는 `manifest.json` 이었다. 그 파일이 있는 폴더는 그것을 읽는다: AI 가 만든 것).
//! **파일 하나 = 확장 하나**도 된다(2026-11-11): 플러그인 폴더 바로 아래의 `이름.js` — 이름·그룹·설명·권한은 **머리 문서 주석**
//! (`/** @name … @description … */`, 설명은 여러 줄 마크다운 — 따로 설명 파일을 두지 않고 편집기에서 다 고친다)에서
//! 읽고([`Manifest::from_script`]), 없으면 파일 이름과 문서 읽기·고치기 권한. 이때 `Found::dir` 은 그 **파일 경로**다([`is_single`]).
//! 원본 LumiMD 예제와 같은 모양으로 쓴다: `sc.operation(name, fn)`·`sc.command(...)`·`await sc.invoke(이름, 인자)`·
//! `sc.util.range(text, start, end)`.
//!
//! 실행 모델: 실행 전에 문서 글을 떠 와서(스냅샷) 스크립트는 그 사본을 읽고 고친다. 끝나면 앱이 바뀐 글을 **한 번에**
//! 편집기에 넣는다(되돌리기 한 걸음, 원본 「바꾼 것 전체가 되돌리기 한 번으로」). 실패·중지면 문서는 그대로다.
//!
//! 네트워크: `fetch`(매니페스트 `network` 허용 목록, `lumi-rest` NetGuard — DNS 결과까지 사설 주소 차단, 리다이렉트 걸음마다 검사,
//! 호스트가 바뀌면 인증 머리 떼기는 reqwest 가 한다). 비밀: `sc.secrets.get(이름)`(매니페스트에 선언한 것만, 값은 앱이 OS 키 저장소에서
//! 실행 전에 넘긴다, 출력·오류에서는 가린다). `network: ["*"]`(모든 공개 사이트)인 확장은 비밀을 선언할 수 없다(원본 규칙).

pub mod ast;
pub mod author;
pub mod form;
pub mod header;
pub mod host;
pub mod hostapi;
pub mod net;
pub mod newplugin;
pub mod ops;
pub mod pack;
pub mod package;
pub mod run;
pub mod samples;
pub mod slots;
pub mod storage;
pub mod templates;
pub mod workspace;

use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub use host::{DocOrigin, DocSnapshot, SaveRequest, Session};
pub use hostapi::{EVENTS, EventHook, Finding, MAX_FINDINGS, Notice, StatusRequest};
pub use workspace::FileWrite;
pub use net::NetOptions;
pub use run::{RunOutcome, Running, run_operation, start};

/// 매니페스트가 선언한 비밀값 하나(`secrets: [{name, title}]`).
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SecretSpec {
    pub name: String,
    pub title: String,
}

/// 매니페스트의 작업 하나.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Operation {
    pub name: String,
    pub title: String,
    pub description: String,
    pub mcp: bool,
    /// JSON Schema(그대로 보관, 기본값 채우기에 쓴다).
    pub input: serde_json::Value,
}

/// `manifest.json`.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub entry: String,
    pub description: String,
    /// 플러그인 매니저에서 묶일 그룹 이름(비면 그룹 없이 목록 맨 위에 — 앱이 따로 이름을 붙이지 않는다).
    pub group: String,
    pub author: String,
    pub permissions: Vec<String>,
    pub network: Vec<String>,
    pub secrets: Vec<SecretSpec>,
    /// 부를 다른 확장 동작(`<id>.<동작>`). MDStudio 는 확장끼리 부르기를 아직 하지 않는다(보이기만).
    pub calls: Vec<String>,
    pub operations: Vec<Operation>,
    /// 실행 뒤 바뀐 내용을 먼저 나란히 보여 주고 [적용]을 눌러야 넣는다(새로 만든 스크립트·AI 가 만든 스크립트는 켬).
    pub preview: bool,
    /// 앱 이벤트에 묶은 동작(`events: [{ "on": "document.saved", "run": "동작" }]`) — 그 일이 일어나면 앱이 동작을 실행한다
    /// (Delphi ToolsAPI 의 알림자에 해당, `hostapi.rs`). 사용자가 실행을 허락한 스크립트만 돈다.
    pub events: Vec<EventHook>,
    /// 화면 언어별 글(2026-11-14): 머리 주석 `@name:en`·`@title:en`·`@description:en`·`@param:en 이름 제목 — 설명`.
    /// 열쇠 = 언어 태그(`en`). 머리 주석의 바탕 글(`@name` …)은 그대로 기본값이다 — 그 언어 판이 없으면 바탕 글을 보인다.
    pub i18n: std::collections::BTreeMap<String, LocalText>,
}

/// 한 언어의 화면 글([`Manifest::i18n`]). 빈 칸은 바탕 글을 쓴다.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct LocalText {
    pub name: String,
    pub title: String,
    pub description: String,
    /// 입력 칸 이름 → (제목, 설명).
    pub params: std::collections::BTreeMap<String, (String, String)>,
}

/// 지금 화면 언어(시험 스레드 언어 포함, `lumi_i18n`). 지역 꼬리(`en-US`)는 뗀다.
pub fn ui_language() -> String {
    let l = lumi_i18n::global().locale();
    l.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase()
}

impl Manifest {
    /// 그 언어 판(없으면 `None` — 바탕 글).
    pub fn local_in(&self, lang: &str) -> Option<&LocalText> {
        self.i18n.get(lang)
    }

    /// 그 언어로 보일 이름(판이 없거나 비면 바탕 이름, 그것도 비면 id).
    pub fn name_in(&self, lang: &str) -> &str {
        match self.local_in(lang).map(|l| l.name.trim()).filter(|n| !n.is_empty()) {
            Some(n) => n,
            None => self.base_name(),
        }
    }

    /// 머리 주석 바탕 이름(언어와 상관없이 — 묶음 정보·저장값에 쓴다).
    pub fn base_name(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { &self.name }
    }

    /// 그 언어로 보일 설명(판이 없거나 비면 바탕 설명).
    pub fn description_in(&self, lang: &str) -> &str {
        match self.local_in(lang).map(|l| l.description.trim()).filter(|d| !d.is_empty()) {
            Some(d) => d,
            None => &self.description,
        }
    }

    /// 지금 화면 언어의 설명.
    pub fn shown_description(&self) -> &str {
        self.description_in(&ui_language())
    }

    /// 동작 제목(지금 화면 언어). 첫 동작(`run`)의 제목은 `@title:en`, 없으면 그 언어 이름.
    pub fn op_title(&self, op: &str) -> String {
        let lang = ui_language();
        let Some(o) = self.operations.iter().find(|o| o.name == op) else { return op.to_string() };
        let first = self.operations.first().is_some_and(|f| f.name == op);
        if let Some(l) = self.local_in(&lang).filter(|_| first) {
            if !l.title.trim().is_empty() {
                return l.title.trim().to_string();
            }
            if !l.name.trim().is_empty() && (o.title.is_empty() || o.title == self.name) {
                return l.name.trim().to_string();
            }
        }
        if o.title.is_empty() { o.name.clone() } else { o.title.clone() }
    }

    pub fn parse(text: &str) -> Result<Manifest, String> {
        let mut m: Manifest = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        if m.id.trim().is_empty() {
            return Err("manifest: id is empty".into());
        }
        // id 는 한 모양으로(2026-11-15 보안 점검): 영문 소문자·숫자·`-` 만. 대문자는 소문자로 바꿔 받는다(예전 것) — 저장소 파일 이름·
        // 비밀값 계정·실행 허락 기록·겹침 검사가 모두 같은 글자를 쓰게([`id_key`])
        m.id = id_key(&m.id);
        if !valid_id(&m.id) {
            return Err(format!("manifest: id '{}' must use only lowercase letters, digits and '-'", m.id));
        }
        if !m.kind.is_empty() && m.kind != "js" {
            return Err(format!("manifest: kind '{}' is not supported (js only)", m.kind));
        }
        let entry = if m.entry.is_empty() { "main.js" } else { m.entry.as_str() };
        if !safe_relative(entry) || !entry.ends_with(".js") {
            return Err(format!("manifest: entry '{entry}' must be a .js file inside the extension folder"));
        }
        if m.network.iter().any(|h| h.trim() == "*") && !m.secrets.is_empty() {
            return Err("manifest: a script with network [\"*\"] cannot declare secrets".into());
        }
        for h in m.network.iter().filter(|h| h.trim() != "*") {
            lumi_rest::HostRule::parse(h, false).map_err(|e| format!("manifest: network {e}"))?;
        }
        if let Some(s) = m.secrets.iter().find(|s| s.name.trim().is_empty()) {
            return Err(format!("manifest: a secret has no name ('{}')", s.title));
        }
        hostapi::check_events(&m)?;
        Ok(Manifest { entry: entry.to_string(), ..m })
    }

    /// 모든 공개 사이트(`network: ["*"]`)를 쓰는가.
    pub fn network_any(&self) -> bool {
        self.network.iter().any(|h| h.trim() == "*")
    }

    /// AI 에이전트(MCP `invoke_extension`)가 부를 수 있는가(원본 규칙): 동작에 `"mcp": true` 를 적었거나, 접속할 곳·비밀값이 모두
    /// 없고 다른 확장도 부르지 않는 확장. 문서 속 숨은 지시로 에이전트가 글을 밖으로 보내게 하는 길을 막는다.
    pub fn mcp_callable(&self, op: &str) -> bool {
        let Some(o) = self.operations.iter().find(|o| o.name == op) else { return false };
        o.mcp || (self.network.is_empty() && self.secrets.is_empty() && self.calls.is_empty())
    }

    /// 키 저장소 계정 이름(`script:<id>:<비밀 이름>`).
    pub fn secret_account(&self, name: &str) -> String {
        format!("script:{}:{}", id_key(&self.id), name)
    }

    /// 범주를 허락받았나. 옛 이름 `text`·`document` 는 `.read`·`.write` 둘 다(원본 SCPlugin.Manifest).
    pub fn allows(&self, category: &str) -> bool {
        // 자기 저장소는 누구나(자기 칸만 읽고 쓴다 — 머리 주석에 적지 않아도 된다)
        if category.is_empty() || category == "storage" {
            return true;
        }
        let base = category.split('.').next().unwrap_or("");
        self.permissions.iter().any(|p| p == category || (p == base && (category.ends_with(".read") || category.ends_with(".write"))))
    }

    /// 화면에 보일 이름(지금 화면 언어 — `@name:en` 이 있으면 영어 화면에서 그것).
    pub fn display_name(&self) -> &str {
        let lang = ui_language();
        match self.local_in(&lang).map(|l| l.name.trim()).filter(|n| !n.is_empty()) {
            Some(n) => n,
            None => self.base_name(),
        }
    }
}

/// 플러그인 id 를 견주고 저장할 때 쓰는 꼴(앞뒤 빈칸을 떼고 ASCII 소문자로). **id 비교·저장은 모두 이것으로** — 유니코드
/// `to_lowercase` 와 `eq_ignore_ascii_case` 를 섞어 쓰면 비ASCII id 가 한쪽에서만 같아진다(2026-11-15 보안 점검).
pub fn id_key(id: &str) -> String {
    id.trim().to_ascii_lowercase()
}

/// id 모양: 영문 소문자·숫자·`-`, 비지 않고 `-` 로 시작하거나 끝나지 않으며 `--` 가 없다(저장소 파일 이름 `<id>.json` 이 겹치지 않게).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('-') && !id.ends_with('-') && !id.contains("--") && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// 상대 경로가 폴더 밖·절대·드라이브를 가리키지 않는가.
pub fn safe_relative(p: &str) -> bool {
    let p = Path::new(p);
    !p.as_os_str().is_empty() && p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir))
}

/// 앱 기능 이름 전부: 원본 `PluginOpTable` 17개 가운데 16개(`lumimd.toc.run` 은 2026-11-12 목차 삽입과 함께 뺐다) + 호스트 API 4개(`hostapi.rs` — 앱 구성 읽기·명령 실행·상태 칸·알림)
/// + 화면 언어 `app.locale` + 저장소 5개(`storage.rs`, 2026-11-14) + 작업 폴더 파일 4개(`workspace.rs`, 2026-11-14)
/// + 설치한 교정표 `lumimd.corrections.get`(자료 묶음, `pack.rs`, 2026-11-14) + 발견 사항 `ui.findings.add`(점검 결과 탭, 2026-11-14)
/// + 템플릿·스니펫 4개(`templates.rs`, 2026-11-20 — MCP `list_library`·`new_from_template`·`insert_snippet` 과 같은 규칙).
/// **이 표가 기준이다**: 편집 보조의 `sc.invoke('…')` 완성, 선언 파일 `sc.d.ts`(시험 `dts_covers_every_op`), 도움말이 이 이름을 따른다.
pub const OPS: [&str; 36] = [
    "document.list",
    "document.get",
    "document.new",
    "document.open",
    "document.save",
    "text.get",
    "text.selection",
    "text.insert",
    "text.replace",
    "lumimd.ast.get",
    "lumimd.outline.get",
    "lumimd.stats.get",
    "lumimd.lint.list",
    "lumimd.autofix.run",
    "lumimd.numbering.run",
    "lumimd.markdown.import",
    "lumimd.corrections.get",
    "app.describe",
    "app.command.run",
    "app.locale",
    "ui.status.set",
    "ui.notify",
    "ui.findings.add",
    "storage.get",
    "storage.set",
    "storage.delete",
    "storage.keys",
    "storage.clear",
    "workspace.files",
    "workspace.read",
    "workspace.exists",
    "workspace.write",
    "template.list",
    "template.expand",
    "template.new",
    "snippet.insert",
];

/// 권한 범주 전부(머리 주석 `@permissions` 에 적는 이름). 옛 이름 `text`·`document` 는 `.read`·`.write` 둘 다.
pub const PERMISSIONS: [&str; 10] =
    ["text.read", "text.write", "document.read", "document.write", "app.read", "app.commands", "ui.status", "storage", "workspace.read", "workspace.write"];

/// 앱 기능 이름 → 권한 범주(원본 `PluginOpTable`). 빈 글 = 누구나. 표에 없으면 `None`(모르는 기능).
pub fn op_category(name: &str) -> Option<&'static str> {
    Some(match name {
        "document.list" | "document.get" | "document.open" => "document.read",
        "document.new" | "document.save" => "document.write",
        "text.get" | "text.selection" | "lumimd.ast.get" | "lumimd.outline.get" | "lumimd.stats.get" | "lumimd.lint.list" => "text.read",
        "text.insert" | "text.replace" | "lumimd.autofix.run" | "lumimd.numbering.run" => "text.write",
        // HTML → 마크다운 순수 변환(문서·파일·망 어디에도 닿지 않는다) — 누구나(원본 표의 빈 범주).
        "lumimd.markdown.import" => "",
        // 설치한 교정표(자료 묶음이 풀어 둔 데이터 — 읽기만, 문서는 부르는 플러그인이 제 권한으로 고친다)
        "lumimd.corrections.get" => "",
        // 호스트 API: 앱 구성(명령·메뉴·도구 창·작업 폴더) 읽기 / 앱 명령 실행 / 상태 표시줄 칸 / 알림(누구나 — 개수·길이 한도)
        "app.describe" => "app.read",
        "app.command.run" => "app.commands",
        "ui.status.set" => "ui.status",
        "ui.notify" => "",
        // 점검형 플러그인의 발견 사항(누구나 — 문서를 바꾸지 않고 「점검 결과」 탭에 보일 뿐, 개수·길이 한도)
        "ui.findings.add" => "",
        // 화면 언어(생성하는 글을 앱 언어로 쓰려고 — 누구나)
        "app.locale" => "",
        // 자기 저장소(누구나 — [`Manifest::allows`] 가 `storage` 를 늘 허락한다)
        "storage.get" | "storage.set" | "storage.delete" | "storage.keys" | "storage.clear" => "storage",
        // 작업 폴더 파일(탭을 열지 않고)
        "workspace.files" | "workspace.read" | "workspace.exists" => "workspace.read",
        "workspace.write" => "workspace.write",
        // 템플릿·스니펫(`templates.rs`): 목록·펼치기는 앱 자료를 읽기만(펼친 글에 사용자 정보가 들 수 있어 `app.read`), 새 문서는
        // `document.new` 와 같은 `document.write`, 커서 자리 끼우기는 `text.insert` 와 같은 `text.write`
        "template.list" | "template.expand" => "app.read",
        "template.new" => "document.write",
        "snippet.insert" => "text.write",
        _ => return None,
    })
}

/// 찾은 확장 하나.
#[derive(Clone, Debug)]
pub struct Found {
    pub dir: PathBuf,
    pub manifest: Result<Manifest, String>,
}

/// 파일 하나짜리 확장인가(`dir` 이 `.js` 파일 경로).
pub fn is_single(dir: &Path) -> bool {
    dir.is_file() && dir.extension().is_some_and(|x| x.eq_ignore_ascii_case("js"))
}

/// 폴더 확장인가: `main.js`(머리 문서 주석이 매니페스트) 또는 옛 `manifest.json` 이 있는 폴더.
pub fn is_plugin_dir(dir: &Path) -> bool {
    dir.is_dir() && (dir.join("main.js").is_file() || dir.join("manifest.json").is_file())
}

/// 확장의 매니페스트. **정보는 스크립트 머리의 문서 주석에 있다**([`Manifest::from_header`]) — 파일 하나짜리는 그 파일, 폴더는 `main.js`.
/// `manifest.json` 이 있는 폴더(AI 가 만든 것·예전 것)는 그것을 읽는다.
pub fn load_manifest(dir: &Path) -> Result<Manifest, String> {
    if is_single(dir) {
        let text = std::fs::read_to_string(dir).map_err(|e| e.to_string())?;
        return Manifest::from_script(dir, &text);
    }
    if dir.join("manifest.json").is_file() {
        return std::fs::read_to_string(dir.join("manifest.json")).map_err(|e| e.to_string()).and_then(|t| Manifest::parse(&t));
    }
    let text = std::fs::read_to_string(dir.join("main.js")).map_err(|e| e.to_string())?;
    let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Manifest::from_header(&folder, "main.js", &text)
}

/// 이름에서 id 를 만든다(소문자 영숫자와 `-`). 영숫자가 없으면(한글 이름) 이름의 해시.
fn id_of_name(name: &str) -> String {
    let mut id: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    id = id.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    if id.is_empty() {
        let h = Sha256::digest(name.as_bytes());
        id = format!("plugin-{}", h.iter().take(4).map(|b| format!("{b:02x}")).collect::<String>());
    }
    id
}

/// `@param {형} 이름 제목 — 설명` 한 줄 → (이름, JSON Schema 칸, 필수인가).
///
/// - 형: `string` · `integer` · `integer:1..8`(범위) · `number` · `boolean` · `string[]`(목록) · `uri` · `enum:a|b|c`(고르기) ·
///   `string:/정규식/`(모양).
/// - 이름: `이름` = 필수, `[이름]` = 선택, `[이름=기본값]` = 선택 + 기본값(목록은 쉼표로).
/// - 뒤의 글: 입력 창의 칸 이름. ` — ` 뒤는 설명.
fn parse_param(value: &str) -> Option<(String, serde_json::Value, bool)> {
    use serde_json::{Value, json};
    let value = value.trim();
    let (ty, rest) = match value.strip_prefix('{') {
        Some(r) => {
            let end = r.find("} ").or_else(|| r.rfind('}'))?;
            (r[..end].trim(), r[end + 1..].trim_start())
        }
        None => ("string", value),
    };
    let (name, default, required, rest) = match rest.strip_prefix('[') {
        Some(r) => {
            let end = r.find(']')?;
            let (n, d) = r[..end].split_once('=').map_or((&r[..end], None), |(n, d)| (n, Some(d.trim())));
            (n.trim(), d, false, r[end + 1..].trim_start())
        }
        None => {
            let (n, r) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            (n.trim(), None, true, r.trim_start())
        }
    };
    if name.is_empty() {
        return None;
    }
    let (kind, detail) = ty.split_once(':').map_or((ty, ""), |(k, d)| (k.trim(), d.trim()));
    let mut schema = match kind {
        "integer" => {
            let mut s = json!({ "type": "integer" });
            if let Some((lo, hi)) = detail.split_once("..") {
                if let Ok(v) = lo.trim().parse::<i64>() {
                    s["minimum"] = json!(v);
                }
                if let Ok(v) = hi.trim().parse::<i64>() {
                    s["maximum"] = json!(v);
                }
            }
            s
        }
        "number" => json!({ "type": "number" }),
        "boolean" => json!({ "type": "boolean" }),
        "string[]" => json!({ "type": "array", "items": { "type": "string" } }),
        "uri" => json!({ "type": "string", "format": "uri" }),
        "enum" => json!({ "type": "string", "enum": detail.split('|').map(str::trim).filter(|v| !v.is_empty()).collect::<Vec<_>>() }),
        _ => {
            let mut s = json!({ "type": "string" });
            if let Some(re) = detail.strip_prefix('/').and_then(|d| d.strip_suffix('/')) {
                s["pattern"] = json!(re);
            }
            s
        }
    };
    if let Some(d) = default {
        schema["default"] = match kind {
            "integer" => d.parse::<i64>().map(Value::from).unwrap_or(Value::Null),
            "number" => d.parse::<f64>().map(Value::from).unwrap_or(Value::Null),
            "boolean" => Value::Bool(matches!(d, "true" | "on" | "yes")),
            "string[]" => Value::Array(d.split(',').map(str::trim).filter(|v| !v.is_empty()).map(Value::from).collect()),
            _ => Value::from(d),
        };
        if schema["default"].is_null() {
            return None;
        }
    }
    let (title, description) = rest.split_once(" — ").map_or((rest, ""), |(t, d)| (t.trim(), d.trim()));
    if !title.is_empty() {
        schema["title"] = json!(title);
    }
    if !description.is_empty() {
        schema["description"] = json!(description);
    }
    Some((name.to_string(), schema, required))
}

impl Manifest {
    /// 파일 하나짜리 확장(`이름.js`)의 매니페스트: id·이름의 기본값은 파일 이름.
    pub fn from_script(path: &Path, text: &str) -> Result<Manifest, String> {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let entry = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "main.js".into());
        Self::from_header(&stem, &entry, text)
    }

    /// 매니페스트를 **스크립트 머리의 문서 주석**에서 만든다(따로 설명 파일을 두지 않는다 — 편집기에서 다 고친다).
    /// `base` = 이름·id 의 기본값(파일 이름 또는 폴더 이름), `entry` = 시작 파일.
    ///
    /// ```js
    /// /**
    ///  * @name 웹 문서 스크랩
    ///  * @version 1.0.0
    ///  * @group 가져오기
    ///  * @permissions document.read text.write
    ///  * @network *
    ///  * @secret token 접속 토큰
    ///  * @param {uri} url 주소 — 가져올 웹 페이지
    ///  * @param {integer:1..6} [heading=2] 제목 수준
    ///  * @description
    ///  * 여러 줄 **마크다운** 설명. 다음 `@` 줄이나 주석 끝까지.
    ///  */
    /// ```
    ///
    /// 파일 맨 위의 `/** … */` 블록(또는 잇단 `//` 줄)에서 읽는 꼬리표:
    /// `@name` · `@id` · `@version` · `@author` · `@group` · `@description`(여러 줄 마크다운, 꼬리표 앞의 글도 설명) ·
    /// `@permissions a b` · `@network host …` · `@secret 이름 제목` · `@calls id.동작 …` · `@event document.saved` ·
    /// `@param {형} 이름 제목 — 설명`([`parse_param`]) · `@title 동작 이름` · `@agent AI 에이전트에게 보일 동작 설명` ·
    /// `@mcp on`(AI 에이전트가 부를 수 있다) · `@preview off`.
    /// 없는 것은 기본값 — 이름 = `base`, 권한 = 문서 읽기·고치기, 넣기 전 미리 보기 켬. 동작은 `run` 하나(코드에서 `sc.operation('run', …)`).
    pub fn from_header(base: &str, entry: &str, text: &str) -> Result<Manifest, String> {
        use serde_json::{Map, Value, json};
        let (mut name, mut id, mut group, mut version, mut author, mut preview) = (base.to_string(), String::new(), String::new(), String::new(), String::new(), true);
        let (mut title, mut agent, mut mcp) = (String::new(), String::new(), false);
        let mut description: Vec<String> = Vec::new();
        let mut permissions: Option<Vec<String>> = None;
        let (mut network, mut calls): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let (mut secrets, mut events): (Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new());
        let mut props = Map::new();
        let mut required: Vec<String> = Vec::new();
        // 언어별 글(`@name:en` …): 언어 → (이름, 제목, 설명 줄들, 입력 칸)
        let mut local: std::collections::BTreeMap<String, (String, String, Vec<String>, Map<String, Value>)> = Default::default();
        // 여러 줄을 받는 꼬리표는 설명뿐이다(꼬리표가 나오기 전의 글도 설명). `Some(언어)` = 그 언어 설명(`@description:en`)
        let mut in_description = true;
        let mut in_local: Option<String> = None;
        for line in header_lines(text) {
            let Some(tag) = line.trim_start().strip_prefix('@') else {
                // `\@…` 은 설명 글의 `@…`(꼬리표가 아니다 — [`header::escape_line`])
                if let Some(lang) = &in_local {
                    local.entry(lang.clone()).or_default().2.push(header::unescape_line(&line));
                } else if in_description {
                    description.push(header::unescape_line(&line));
                }
                continue;
            };
            let (key, value) = tag.split_once(char::is_whitespace).map_or((tag, ""), |(k, v)| (k, v.trim()));
            let words = || value.split([' ', ',']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
            let on = !matches!(value, "off" | "false" | "no");
            in_description = key == "description";
            in_local = None;
            if let Some((base_key, lang)) = key.split_once(':') {
                let lang = lang.trim().to_ascii_lowercase();
                if lang.is_empty() || !lang.chars().all(|c| c.is_ascii_alphabetic()) {
                    continue;
                }
                let entry = local.entry(lang.clone()).or_default();
                match base_key {
                    "name" => entry.0 = value.to_string(),
                    "title" => entry.1 = value.to_string(),
                    "description" => {
                        entry.2.clear();
                        if !value.is_empty() {
                            entry.2.push(value.to_string());
                        }
                        in_local = Some(lang);
                    }
                    "param" => {
                        let (n, rest) = value.split_once(char::is_whitespace).map_or((value, ""), |(n, r)| (n.trim(), r.trim()));
                        let (t, d) = rest.split_once(" — ").map_or((rest, ""), |(t, d)| (t.trim(), d.trim()));
                        if !n.is_empty() {
                            entry.3.insert(n.to_string(), json!([t, d]));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            match key {
                "name" if !value.is_empty() => name = value.to_string(),
                "id" => id = value.to_string(),
                "group" => group = value.to_string(),
                "version" => version = value.to_string(),
                "author" => author = value.to_string(),
                "title" => title = value.to_string(),
                "agent" => agent = value.to_string(),
                "description" => {
                    description.clear();
                    if !value.is_empty() {
                        description.push(value.to_string());
                    }
                }
                "permissions" => permissions = Some(words()),
                "network" => network = words(),
                "calls" => calls = words(),
                "secret" => {
                    let (n, t) = value.split_once(char::is_whitespace).map_or((value, ""), |(n, t)| (n, t.trim()));
                    secrets.push(json!({ "name": n, "title": t }));
                }
                "event" if !value.is_empty() => events.push(json!({ "on": words().first().cloned().unwrap_or_default(), "run": "run" })),
                "param" => match parse_param(value) {
                    Some((n, schema, req)) => {
                        if req {
                            required.push(n.clone());
                        }
                        props.insert(n, schema);
                    }
                    None => return Err(format!("header: cannot read '@param {value}'")),
                },
                "mcp" => mcp = on,
                "preview" => preview = on,
                _ => {}
            }
        }
        let description = description.join("\n").trim().to_string();
        let id = if id.trim().is_empty() { id_of_name(base) } else { id.trim().to_string() };
        let mut input = json!({ "type": "object", "properties": Value::Object(props) });
        if !required.is_empty() {
            input["required"] = json!(required);
        }
        let mut permissions = permissions.unwrap_or_else(|| vec!["text.read".into(), "text.write".into()]);
        // `sc.storage` 를 쓰는 플러그인은 권한 배지에 「설정 기억」이 보이게 범주를 더한다(쓰기는 늘 허락 — [`Manifest::allows`])
        if !permissions.iter().any(|p| p == "storage") && (text.contains("sc.storage") || text.contains("'storage.") || text.contains("\"storage.")) {
            permissions.push("storage".into());
        }
        let i18n: Map<String, Value> = local
            .into_iter()
            .map(|(lang, (n, t, d, p))| (lang, json!({ "name": n, "title": t, "description": d.join("
").trim(), "params": Value::Object(p) })))
            .collect();
        let json = json!({
            "i18n": Value::Object(i18n),
            "id": id, "name": name, "group": group, "description": description, "version": version, "author": author, "kind": "js", "entry": entry,
            "permissions": permissions,
            "network": network, "secrets": secrets, "calls": calls, "events": events, "preview": preview,
            "operations": [{ "name": "run", "title": if title.is_empty() { name.clone() } else { title }, "description": agent, "mcp": mcp, "input": input }],
        });
        Manifest::parse(&json.to_string())
    }
}

/// 머리 문서 주석의 `@name` 을 `name` 으로 바꾼 글(복사본의 이름). [`set_header_tag`]
pub fn set_header_name(text: &str, name: &str) -> String {
    set_header_tag(text, "name", name)
}

/// 머리 문서 주석의 꼬리표 하나(`@name`·`@group` …)의 값을 바꾼 글. 머리 주석을 칸으로 풀어 통째로 다시 쓴다
/// ([`header::HeaderInfo`]) — 줄을 끼워 넣던 예전 방식은 한 줄짜리 주석(`/** @name x */`)에서 코드 영역에 줄을 넣고, 값의 `*/` 로
/// 주석을 닫아 버렸다(2026-11-11 검토). 값의 줄바꿈은 빈칸이 되고 `*/` 는 풀린다. 한 줄짜리 꼬리표에만 쓴다.
pub fn set_header_tag(text: &str, tag: &str, value: &str) -> String {
    let mut h = header::HeaderInfo::read(text);
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    match tag {
        "name" => h.name = value,
        "group" => h.group = value,
        "version" => h.version = value,
        "author" => h.author = value,
        "agent" => h.agent = value,
        "network" => h.network = value,
        _ => {
            h.rest.retain(|(k, _)| k != tag);
            h.rest.push((tag.to_string(), value));
        }
    }
    h.write(text)
}

/// 확장의 정보가 든 파일: 파일 하나짜리는 그 파일, 폴더는 `main.js`(옛 `manifest.json` 폴더면 `None` — 머리 주석이 아니다).
pub fn header_file(dir: &Path) -> Option<PathBuf> {
    if is_single(dir) {
        Some(dir.to_path_buf())
    } else if dir.join("manifest.json").is_file() {
        None
    } else {
        Some(dir.join("main.js")).filter(|p| p.is_file())
    }
}

/// 파일 머리의 주석 줄들(주석 표시를 뗀 글): 맨 위의 `/** … */`(`/* … */`) 블록, 또는 잇단 `//` 줄.
fn header_lines(text: &str) -> Vec<String> {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    let clean = |l: &str| l.strip_prefix(' ').unwrap_or(l).trim_end().to_string();
    if let Some(rest) = t.strip_prefix("/*") {
        let body = rest.split("*/").next().unwrap_or("");
        return body
            .lines()
            .map(|l| {
                let l = l.trim_start();
                clean(l.strip_prefix('*').unwrap_or(l))
            })
            .collect();
    }
    let mut out = Vec::new();
    for l in t.lines() {
        let l = l.trim();
        let Some(body) = l.strip_prefix("//") else { break };
        out.push(clean(body));
    }
    out
}

/// 확장들: `root` 바로 아래의 폴더(`main.js` 가 있는 것 — 옛 `manifest.json` 폴더도)와 `.js` 파일(파일 하나짜리). `_`·`.` 으로 시작하는 것(공용 라이브러리
/// `_lib` 등)은 뺀다. 이름 차례. **등록은 없다 — 폴더를 읽은 것이 곧 목록이다.**
pub fn discover(root: &Path) -> Vec<Found> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut items: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(['_', '.'])))
        .filter(|p| if p.is_dir() { is_plugin_dir(p) } else { is_single(p) })
        .collect();
    items.sort();
    items.into_iter().map(|dir| Found { manifest: load_manifest(&dir), dir }).collect()
}

/// 목록이 바뀌었는지 볼 때 쓰는 값: 확장마다 (경로, 정보가 든 파일의 수정 시각). **파일을 읽거나 해석하지 않는다** — 주기적으로
/// 불러도 싸다([`discover`] 는 확장마다 파일을 읽고 머리 주석을 해석한다).
pub fn stamps(root: &Path) -> Vec<(PathBuf, Option<std::time::SystemTime>)> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut items: Vec<(PathBuf, Option<std::time::SystemTime>)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(['_', '.'])))
        .filter_map(|p| {
            let stamp = if p.is_dir() {
                [p.join("manifest.json"), p.join("main.js")].into_iter().find(|f| f.is_file())?
            } else if is_single(&p) {
                p.clone()
            } else {
                return None;
            };
            Some((p, std::fs::metadata(stamp).and_then(|m| m.modified()).ok()))
        })
        .collect();
    items.sort();
    items
}

/// 지문: 폴더 안 `manifest.json`·`*.js`(하위 폴더 포함, 이름 차례) 의 상대 경로와 내용을 이은 SHA-256(소문자 16진).
/// 파일이 하나라도 바뀌면 지문이 바뀐다 → 다시 실행 확인(원본 PluginTrust: 켠 뒤 바뀌면 꺼진 것으로 본다).
pub fn fingerprint(dir: &Path) -> Result<String, String> {
    // 파일 하나짜리: 그 파일의 이름과 내용
    if is_single(dir) {
        let bytes = std::fs::read(dir).map_err(|e| e.to_string())?;
        let mut h = Sha256::new();
        h.update(dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default().as_bytes());
        h.update([0]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
        return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect());
    }
    let mut files = Vec::new();
    collect(dir, dir, &mut files, 0)?;
    files.sort();
    let mut h = Sha256::new();
    for rel in files {
        let bytes = std::fs::read(dir.join(&rel)).map_err(|e| e.to_string())?;
        h.update(rel.replace('\\', "/").as_bytes());
        h.update([0]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>, depth: usize) -> Result<(), String> {
    if depth > 8 || out.len() > 2000 {
        return Err("extension folder is too deep or has too many files".into());
    }
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect(root, &p, out, depth + 1)?;
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("js")) || p.file_name().is_some_and(|n| n == "manifest.json") {
            out.push(p.strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().to_string());
        }
    }
    Ok(())
}

/// 새 파일 하나짜리 확장을 만든다(`root/<이름>.js`, 머리 주석 + 본보기). 이름이 겹치면 `-2`, `-3` … 만든 파일 경로.
pub fn scaffold_file(root: &Path, name: &str) -> Result<PathBuf, String> {
    let title = if name.trim().is_empty() { "plugin".to_string() } else { name.trim().to_string() };
    // 파일 이름: 경로에 못 쓰는 글자만 바꾼다(한글 이름 그대로)
    let stem: String = title.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let stem = stem.trim_matches(['.', ' ', '_']).to_string();
    let stem = if stem.is_empty() { "plugin".to_string() } else { stem };
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut path = root.join(format!("{stem}.js"));
    let mut n = 2;
    while path.exists() {
        path = root.join(format!("{stem}-{n}.js"));
        n += 1;
    }
    std::fs::write(&path, FILE_TEMPLATE.replace("{name}", &title)).map_err(|e| e.to_string())?;
    Ok(path)
}

const FILE_TEMPLATE: &str = "/**
 * @name {name}
 * @group
 * @permissions text.read text.write
 * @description
 * 이 플러그인이 하는 일을 여기에 씁니다(마크다운). 플러그인 매니저의 설명 칸에 그대로 보입니다.
 */
/// <reference path=\"./_types/sc.d.ts\" />

sc.operation('run', async ({ doc }) => {
  const sel = await sc.invoke('text.selection', { doc });
  console.log('selected', sel.text.length);
  return { length: sel.text.length };
});
";

/// 신뢰 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// 같은 지문으로 허락한 적이 있다.
    Trusted,
    /// 처음 본다.
    New,
    /// 허락한 뒤 파일이 바뀌었다.
    Changed,
}

/// 기록 한 줄: `<sha256>|<id 소문자>`(키를 마지막에, 원본과 같은 차례).
pub fn trust_record(id: &str, sha: &str) -> String {
    format!("{sha}|{}", id_key(id))
}

/// 기록들에서 신뢰 상태를 본다.
pub fn trust_state(records: &[String], id: &str, sha: &str) -> Trust {
    let key = id_key(id);
    let mine: Vec<&str> = records.iter().filter_map(|r| r.split_once('|')).filter(|(_, k)| *k == key).map(|(s, _)| s).collect();
    if mine.contains(&sha) {
        Trust::Trusted
    } else if mine.is_empty() {
        Trust::New
    } else {
        Trust::Changed
    }
}

/// 허락을 기록에 넣는다(같은 id 의 옛 기록은 지운다).
pub fn trust(records: &mut Vec<String>, id: &str, sha: &str) {
    let key = id_key(id);
    records.retain(|r| r.split_once('|').is_none_or(|(_, k)| k != key));
    records.push(trust_record(id, sha));
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_examples;
#[cfg(test)]
mod tests_m;
#[cfg(test)]
mod tests_plugins_a;
#[cfg(test)]
mod tests_plugins_b;
#[cfg(test)]
mod tests_recipes;
#[cfg(test)]
mod tests_samples;
#[cfg(test)]
mod tests_templates;
