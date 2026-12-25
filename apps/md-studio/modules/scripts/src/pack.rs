//! 자료 묶음(`.lumiplugin` 의 `kind = "pack"`, docs/71 11.10절): 코드 없이 **데이터 파일만** 담는 묶음 — 템플릿·스니펫·키맵 프리셋·
//! 교정표(틀린 표현 → 바른 표현 표). 한 묶음에 여러 종류를 함께 담을 수 있다(예: 「회의·보고 세트」 = 템플릿 3 + 스니펫 4).
//!
//! 묶음 안 배치(플러그인 묶음과 같은 컨테이너 — zip + `lumiplugin.json` + SHA-256 지문, 풀기 상한·경로 이탈·링크 거절은
//! [`crate::package::read_raw`] 그대로):
//! ```text
//! lumiplugin.json                 kind = "pack", id·이름·판·만든 이·설명·파일 목록·지문
//! README.md | README.txt          (있어도 되는) 묶음 설명 — 설치하지 않는다
//! templates/<분류>/<이름>.md      새 문서 템플릿(분류 폴더는 한 겹, 없어도 된다) → <설정 폴더>/templates/…
//! snippets/<분류>/<이름>.md       스니펫(조각)                                    → <설정 폴더>/snippets/…
//! keymaps/<id>.toml               키맵 프리셋(`[preset] id·title` + `[bindings]`)  → <설정 폴더>/keymaps/<id>.toml
//! corrections/<이름>.csv          교정표(한 줄에 `틀린,바른`, `#` 주석)           → <설정 폴더>/corrections/<이름>.csv
//! ```
//! - **실행 코드는 담을 수 없다**: 확장자는 [`PACK_EXTS`] 만(`.js` 가 하나라도 있으면 묶음 전체를 거절). 그래서 실행 허락(지문 신뢰)이 없다.
//! - **항목 검사는 설치 전에**([`from_files`]): 템플릿·스니펫은 UTF-8·`<!-- lumi: … -->` 머리가 닫혔나·빈 글, 키맵은 TOML·id·바인딩
//!   (형식은 부르는 쪽 [`KeymapCheck`] — 앱이 셸 프리셋 형식으로 읽는다), 교정표는 줄마다 두 칸. 깨진 항목은 **건너뛰고**([`Pack::skipped`])
//!   까닭을 확인 상자에 보인다. 이름이 위험한 파일(경로 이탈·예약 이름)은 묶음 전체를 거절한다.
//! - **설치 기록**([`Record`], 앱이 `<설정 폴더>/packs.json` 에 둔다): 묶음이 풀어 놓은 파일과 그 지문. **묶음 단위로 지운다**
//!   ([`plan_remove`] → [`remove`]) — 그 묶음이 풀어 놓은 파일만, 사용자가 고친 파일(지문이 다름)은 따로 묻는다.
//! - 문서를 바꾸는 데이터(교정표)도 묶음이 직접 문서를 바꾸지 않는다 — 기본 플러그인 「자주 틀리는 표현」(`ko-typos`)이
//!   `lumimd.corrections.get` 으로 읽어 쓴다([`load_corrections`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::package::{self, Meta};

/// 정보 파일의 `kind`.
pub const KIND: &str = "pack";
/// 자료 묶음에 넣을 수 있는 확장자(데이터만 — 실행 코드 없음).
pub const PACK_EXTS: [&str; 5] = ["md", "toml", "csv", "txt", "json"];
/// 항목 하나의 크기 상한(템플릿·스니펫·키맵·교정표 모두).
pub const MAX_ITEM_BYTES: usize = 512 * 1024;
/// 교정표 한 개의 쌍 수 상한.
pub const MAX_PAIRS: usize = 2000;
/// 교정표의 틀린 표현 길이 상한(글자).
pub const MAX_WRONG_CHARS: usize = 40;
/// 실행 때 읽는 교정표 수 상한.
pub const MAX_TABLES: usize = 32;
/// 앱에 들어 있는 키맵 프리셋 id(자료 묶음이 같은 id 를 쓰면 건너뛴다 — 앱 `keymap_presets::PRESET_FILES` 와 시험으로 맞춘다).
pub const BUILTIN_KEYMAPS: [&str; 5] = ["default", "visualstudio", "borland", "jetbrains", "vscode"];
/// 기본 묶음 폴더의 정보 파일.
pub const FOLDER_META: &str = "pack.json";

/// 키맵 TOML 검사(앱이 준다): 글 → (id, 보이는 이름) 또는 까닭.
pub type KeymapCheck = fn(&str) -> Result<(String, String), String>;

/// 항목 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Template,
    Snippet,
    Keymap,
    Corrections,
}

impl ItemKind {
    pub const ALL: [ItemKind; 4] = [ItemKind::Template, ItemKind::Snippet, ItemKind::Keymap, ItemKind::Corrections];

    /// 묶음 안·설정 폴더 안의 폴더 이름.
    pub fn folder(self) -> &'static str {
        match self {
            ItemKind::Template => "templates",
            ItemKind::Snippet => "snippets",
            ItemKind::Keymap => "keymaps",
            ItemKind::Corrections => "corrections",
        }
    }

    /// 항목 파일 확장자.
    pub fn ext(self) -> &'static str {
        match self {
            ItemKind::Template | ItemKind::Snippet => "md",
            ItemKind::Keymap => "toml",
            ItemKind::Corrections => "csv",
        }
    }

    /// 분류 폴더를 한 겹 둘 수 있나(템플릿·스니펫).
    fn nested(self) -> bool {
        matches!(self, ItemKind::Template | ItemKind::Snippet)
    }

    fn of_folder(name: &str) -> Option<ItemKind> {
        ItemKind::ALL.into_iter().find(|k| k.folder() == name)
    }
}

/// 항목 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    /// 종류 폴더 안의 상대 경로(`/`): `회의/주간 회의록.md`, `vscode-lite.toml`.
    pub rel: String,
    /// 보이는 이름(템플릿 `name`·키맵 `title`·없으면 파일 이름).
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Item {
    /// 묶음 안 경로.
    pub fn path_in_pack(&self) -> String {
        format!("{}/{}", self.kind.folder(), self.rel)
    }

    /// 앞부분(확인 상자 「자세히 보기」).
    pub fn head(&self, lines: usize) -> String {
        String::from_utf8_lossy(&self.bytes).replace("\r\n", "\n").lines().take(lines).collect::<Vec<_>>().join("\n")
    }
}

/// 건너뛴 항목(묶음 안 경로, 까닭 — 영어).
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

/// 읽어서 검사한 자료 묶음.
#[derive(Clone, Debug)]
pub struct Pack {
    pub meta: Meta,
    /// 쓸 수 있는 항목(종류 → 경로 차례).
    pub items: Vec<Item>,
    pub skipped: Vec<Skipped>,
    pub readme: Option<String>,
}

impl Pack {
    /// 종류별 개수.
    pub fn counts(&self) -> BTreeMap<ItemKind, usize> {
        let mut m = BTreeMap::new();
        for i in &self.items {
            *m.entry(i.kind).or_insert(0) += 1;
        }
        m
    }
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// 파일 이름 마디가 쓸 만한가(Windows 금지 글자·예약 이름·끝 점/공백·길이).
fn segment_ok(s: &str) -> bool {
    if s.is_empty() || s.chars().count() > 80 || s.starts_with(' ') || s.ends_with(['.', ' ']) || s.starts_with('.') {
        return false;
    }
    if s.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')) {
        return false;
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_lowercase();
    let reserved = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || ((stem.starts_with("com") || stem.starts_with("lpt")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    !reserved
}

/// 템플릿 머리 `<!-- lumi: … -->` 의 `name`. 머리가 열렸는데 닫히지 않았으면 오류.
fn template_name(text: &str) -> Result<Option<String>, String> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text).trim_start();
    let Some(rest) = t.strip_prefix("<!--") else { return Ok(None) };
    let Some(inner) = rest.trim_start().strip_prefix("lumi:") else { return Ok(None) };
    let end = inner.find("-->").ok_or("the template header '<!-- lumi:' is not closed with '-->'")?;
    Ok(inner[..end].lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim() == "name").map(|(_, v)| v.trim().to_string())).filter(|n| !n.is_empty()))
}

/// 교정표 글을 읽는다: 한 줄에 `틀린,바른`(쉼표나 탭), `#` 로 시작하는 줄과 빈 줄은 건너뛴다. 하나라도 틀리면 그 줄 번호와 까닭.
pub fn parse_corrections(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let at = n + 1;
        let (w, r) = l.split_once('\t').or_else(|| l.split_once(',')).ok_or_else(|| format!("line {at}: expected 'wrong,right'"))?;
        let (w, r) = (w.trim().trim_matches('"').trim(), r.trim().trim_matches('"').trim());
        if w.is_empty() || r.is_empty() {
            return Err(format!("line {at}: both columns are needed"));
        }
        if r.contains([',', '\t']) {
            return Err(format!("line {at}: more than two columns"));
        }
        if w == r {
            return Err(format!("line {at}: '{w}' is the same on both sides"));
        }
        if w.chars().count() > MAX_WRONG_CHARS {
            return Err(format!("line {at}: '{w}' is longer than {MAX_WRONG_CHARS} characters"));
        }
        if out.iter().any(|(x, _)| x == w) {
            return Err(format!("line {at}: '{w}' is listed twice"));
        }
        out.push((w.to_string(), r.to_string()));
        if out.len() > MAX_PAIRS {
            return Err(format!("more than {MAX_PAIRS} pairs"));
        }
    }
    if out.is_empty() {
        return Err("the table has no pairs".into());
    }
    Ok(out)
}

/// 항목 하나를 검사한다: (항목) 또는 까닭.
fn check_item(kind: ItemKind, rel: &str, bytes: Vec<u8>, keymap: KeymapCheck) -> Result<Item, String> {
    if bytes.len() > MAX_ITEM_BYTES {
        return Err(format!("larger than {} KB", MAX_ITEM_BYTES / 1024));
    }
    let text = String::from_utf8(bytes.clone()).map_err(|_| "not UTF-8 text".to_string())?;
    let stem = Path::new(rel).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    match kind {
        ItemKind::Template | ItemKind::Snippet => {
            let name = template_name(&text)?;
            if text.trim().is_empty() {
                return Err("empty".into());
            }
            Ok(Item { kind, rel: rel.to_string(), name: name.unwrap_or(stem), bytes })
        }
        ItemKind::Keymap => {
            let (id, title) = keymap(&text)?;
            if crate::newplugin::id_shape(&id).is_err() {
                return Err(format!("preset id '{id}' must be lowercase letters, digits and '-'"));
            }
            if BUILTIN_KEYMAPS.contains(&id.as_str()) {
                return Err(format!("preset id '{id}' is a built-in preset"));
            }
            if stem != id {
                return Err(format!("the file name must be '{id}.toml'"));
            }
            Ok(Item { kind, rel: rel.to_string(), name: if title.trim().is_empty() { id } else { title }, bytes })
        }
        ItemKind::Corrections => {
            parse_corrections(&text)?;
            Ok(Item { kind, rel: rel.to_string(), name: stem, bytes })
        }
    }
}

/// 컨테이너 검사를 지난 파일들 → 자료 묶음. 실행 코드·모르는 확장자는 묶음 전체 거절, 깨진 항목은 건너뛴다.
pub fn from_files(meta: Meta, files: Vec<(String, Vec<u8>)>, keymap: KeymapCheck) -> Result<Pack, String> {
    if crate::newplugin::id_shape(&meta.id).is_err() {
        return Err(format!("pack id '{}' must be lowercase letters, digits and '-'", meta.id));
    }
    if meta.name.trim().is_empty() {
        return Err("the pack has no name".into());
    }
    if let Some((n, _)) = files.iter().find(|(n, _)| !package::ext_in(n, &PACK_EXTS)) {
        return Err(format!("'{n}': a data pack can only carry {} files (no scripts)", PACK_EXTS.join(", ")));
    }
    let (mut items, mut skipped, mut readme) = (Vec::new(), Vec::new(), None);
    for (path, bytes) in files {
        if !path.split('/').all(segment_ok) {
            return Err(format!("'{path}' is not a safe file name"));
        }
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() == 1 {
            if path.eq_ignore_ascii_case("README.md") || path.eq_ignore_ascii_case("README.txt") {
                readme = Some(String::from_utf8_lossy(&bytes).to_string());
            } else {
                skipped.push(Skipped { path, reason: "only README.md or README.txt can be at the top of a pack".into() });
            }
            continue;
        }
        let Some(kind) = ItemKind::of_folder(parts[0]) else {
            skipped.push(Skipped { path, reason: "unknown folder (templates, snippets, keymaps, corrections)".into() });
            continue;
        };
        let depth_ok = parts.len() == 2 || (kind.nested() && parts.len() == 3);
        if !depth_ok {
            skipped.push(Skipped { path, reason: if kind.nested() { "at most one category folder".into() } else { "no sub folders here".into() } });
            continue;
        }
        if !package::ext_in(&path, &[kind.ext()]) {
            skipped.push(Skipped { path, reason: format!("{} must be .{} files", kind.folder(), kind.ext()) });
            continue;
        }
        let rel = parts[1..].join("/");
        match check_item(kind, &rel, bytes, keymap) {
            Ok(item) => items.push(item),
            Err(reason) => skipped.push(Skipped { path, reason }),
        }
    }
    items.sort_by(|a, b| (a.kind, &a.rel).cmp(&(b.kind, &b.rel)));
    if items.is_empty() && skipped.is_empty() {
        return Err("the pack is empty".into());
    }
    Ok(Pack { meta, items, skipped, readme })
}

/// 기본 묶음 폴더(`pack.json` + 종류 폴더들)를 읽는다 — 묶음 파일과 같은 검사를 거친다.
pub fn from_folder(dir: &Path, keymap: KeymapCheck) -> Result<Pack, String> {
    let info: Meta = serde_json::from_slice(&std::fs::read(dir.join(FOLDER_META)).map_err(|e| format!("{FOLDER_META}: {e}"))?).map_err(|e| format!("{FOLDER_META}: {e}"))?;
    let mut files = Vec::new();
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>, depth: usize) -> Result<(), String> {
        if depth > 3 {
            return Ok(());
        }
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let ft = e.file_type().map_err(|e| e.to_string())?;
            let n = e.file_name().to_string_lossy().to_string();
            if ft.is_symlink() || n.starts_with('.') || (depth == 0 && n == FOLDER_META) {
                continue;
            }
            if ft.is_dir() {
                walk(&e.path(), &format!("{prefix}{n}/"), out, depth + 1)?;
            } else {
                out.push((format!("{prefix}{n}"), std::fs::read(e.path()).map_err(|e| e.to_string())?));
            }
        }
        Ok(())
    }
    walk(dir, "", &mut files, 0)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let meta = Meta { format: package::FORMAT, kind: KIND.into(), files: files.iter().map(|f| f.0.clone()).collect(), sha256: package::digest(&files), ..info };
    from_files(meta, files, keymap)
}

/// 새로 만들 묶음의 정보(「자료 묶음 만들기」).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewPack {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
}

/// 항목들로 묶음을 만든다(검사를 거친다 — 깨진 항목이 있으면 오류).
pub fn build(info: &NewPack, items: Vec<Item>, keymap: KeymapCheck) -> Result<Pack, String> {
    if items.is_empty() {
        return Err("choose at least one item".into());
    }
    if items.len() + 1 > package::MAX_ENTRIES {
        return Err(format!("too many items (at most {})", package::MAX_ENTRIES - 1));
    }
    let mut files: Vec<(String, Vec<u8>)> = items.iter().map(|i| (i.path_in_pack(), i.bytes.clone())).collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if files.windows(2).any(|w| w[0].0.eq_ignore_ascii_case(&w[1].0)) {
        return Err("two items have the same path".into());
    }
    let total: usize = files.iter().map(|f| f.1.len()).sum();
    if total as u64 > package::MAX_TOTAL_BYTES {
        return Err(format!("the pack would be larger than {} MB", package::MAX_TOTAL_BYTES >> 20));
    }
    let meta = Meta {
        format: package::FORMAT,
        id: info.id.trim().to_string(),
        name: info.name.trim().to_string(),
        version: if info.version.trim().is_empty() { "1.0.0".into() } else { info.version.trim().to_string() },
        author: info.author.trim().to_string(),
        description: info.description.trim().to_string(),
        kind: KIND.into(),
        entry: String::new(),
        files: files.iter().map(|f| f.0.clone()).collect(),
        sha256: package::digest(&files),
    };
    let pack = from_files(meta, files, keymap)?;
    if let Some(s) = pack.skipped.first() {
        return Err(format!("{}: {}", s.path, s.reason));
    }
    Ok(pack)
}

/// 묶음을 `.lumiplugin` 으로 쓴다(건너뛴 항목은 넣지 않는다 — 지문을 다시 계산).
pub fn write(pack: &Pack, out: &Path) -> Result<Meta, String> {
    let mut files: Vec<(String, Vec<u8>)> = pack.items.iter().map(|i| (i.path_in_pack(), i.bytes.clone())).collect();
    if let Some(r) = &pack.readme {
        files.push(("README.md".into(), r.as_bytes().to_vec()));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let meta = Meta { format: package::FORMAT, kind: KIND.into(), entry: String::new(), files: files.iter().map(|f| f.0.clone()).collect(), sha256: package::digest(&files), ..pack.meta.clone() };
    package::write_zip(&meta, &files, out)?;
    Ok(meta)
}

// ── 설치 ──────────────────────────────────────────────────────────────────

/// 종류별 설치 폴더(앱이 채운다 — 템플릿·스니펫 고르는 창, 키맵 프리셋 창, 교정표를 읽는 쪽과 같은 자리).
#[derive(Clone, Debug, PartialEq)]
pub struct Dirs {
    pub templates: PathBuf,
    pub snippets: PathBuf,
    pub keymaps: PathBuf,
    pub corrections: PathBuf,
}

impl Dirs {
    /// 설정 폴더 아래 기본 자리.
    pub fn under(config: &Path) -> Dirs {
        Dirs { templates: config.join("templates"), snippets: config.join("snippets"), keymaps: config.join("keymaps"), corrections: config.join("corrections") }
    }

    pub fn of(&self, kind: ItemKind) -> &Path {
        match kind {
            ItemKind::Template => &self.templates,
            ItemKind::Snippet => &self.snippets,
            ItemKind::Keymap => &self.keymaps,
            ItemKind::Corrections => &self.corrections,
        }
    }

    /// 항목이 풀릴 자리.
    pub fn target(&self, kind: ItemKind, rel: &str) -> PathBuf {
        rel.split('/').fold(self.of(kind).to_path_buf(), |p, s| p.join(s))
    }
}

/// 같은 이름이 있을 때.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OnConflict {
    #[default]
    Overwrite,
    Skip,
}

/// 설치 기록의 파일 하나.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordFile {
    pub kind: ItemKind,
    pub rel: String,
    pub sha256: String,
}

/// 묶음 하나의 설치 기록(`packs.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    /// `bundled`(앱의 기본 묶음) 또는 설치한 묶음 파일 이름.
    pub source: String,
    /// 설치한 때(앱이 적는 글).
    pub installed: String,
    pub files: Vec<RecordFile>,
}

/// `packs.json` 의 꼴.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Records {
    pub packs: Vec<Record>,
}

impl Records {
    pub fn load(path: &Path) -> Records {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }

    pub fn get(&self, id: &str) -> Option<&Record> {
        self.packs.iter().find(|r| r.id.eq_ignore_ascii_case(id))
    }

    /// 같은 id 를 바꿔 넣거나 더한다.
    pub fn put(&mut self, rec: Record) {
        self.packs.retain(|r| !r.id.eq_ignore_ascii_case(&rec.id));
        self.packs.push(rec);
        self.packs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }

    pub fn drop_id(&mut self, id: &str) {
        self.packs.retain(|r| !r.id.eq_ignore_ascii_case(id));
    }
}

/// 이미 있는데 내용이 다른 항목(덮어쓰기·건너뛰기를 물을 것). `items` 번호.
pub fn conflicts(pack: &Pack, dirs: &Dirs) -> Vec<usize> {
    pack.items
        .iter()
        .enumerate()
        .filter(|(_, i)| std::fs::read(dirs.target(i.kind, &i.rel)).is_ok_and(|old| old != i.bytes))
        .map(|(n, _)| n)
        .collect()
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("lumi-install.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// 설치한다: 항목을 종류별 폴더에 풀고 기록을 돌려준다(저장은 부르는 쪽). 같은 묶음의 앞 기록(`previous`)이 있으면 새 판에 없는 파일 중
/// 고치지 않은 것은 지운다. 같은 이름이 있으면 `on_conflict`(내용이 같으면 겹침이 아니다 — 이 묶음의 것으로 기록).
pub fn install(pack: &Pack, dirs: &Dirs, on_conflict: OnConflict, previous: Option<&Record>, source: &str, when: &str) -> Result<Record, String> {
    let clash = conflicts(pack, dirs);
    let mut files = Vec::new();
    for (n, item) in pack.items.iter().enumerate() {
        let target = dirs.target(item.kind, &item.rel);
        let own = previous.is_some_and(|p| p.files.iter().any(|f| f.kind == item.kind && f.rel == item.rel && std::fs::read(&target).is_ok_and(|b| sha(&b) == f.sha256)));
        if clash.contains(&n) && on_conflict == OnConflict::Skip && !own {
            continue;
        }
        write_file(&target, &item.bytes)?;
        files.push(RecordFile { kind: item.kind, rel: item.rel.clone(), sha256: sha(&item.bytes) });
    }
    if let Some(prev) = previous {
        for f in &prev.files {
            if files.iter().any(|x| x.kind == f.kind && x.rel == f.rel) {
                continue;
            }
            let p = dirs.target(f.kind, &f.rel);
            if std::fs::read(&p).is_ok_and(|b| sha(&b) == f.sha256) {
                let _ = std::fs::remove_file(&p);
                prune(dirs.of(f.kind), &p);
            }
        }
    }
    let m = &pack.meta;
    Ok(Record {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        author: m.author.clone(),
        description: m.description.clone(),
        source: source.to_string(),
        installed: when.to_string(),
        files,
    })
}

/// 지울 계획: 그대로인 파일(지운다) · 고친 파일(묻는다) · 이미 없는 파일 수.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RemovePlan {
    pub unchanged: Vec<PathBuf>,
    pub modified: Vec<PathBuf>,
    pub missing: usize,
}

pub fn plan_remove(rec: &Record, dirs: &Dirs) -> RemovePlan {
    let mut plan = RemovePlan::default();
    for f in &rec.files {
        let p = dirs.target(f.kind, &f.rel);
        match std::fs::read(&p) {
            Ok(b) if sha(&b) == f.sha256 => plan.unchanged.push(p),
            Ok(_) => plan.modified.push(p),
            Err(_) => plan.missing += 1,
        }
    }
    plan
}

/// 계획대로 지운다(`with_modified` = 고친 파일도). 지운 파일 수. 비게 된 분류 폴더도 지운다.
pub fn remove(plan: &RemovePlan, dirs: &Dirs, with_modified: bool) -> usize {
    let mut n = 0;
    for p in plan.unchanged.iter().chain(plan.modified.iter().filter(|_| with_modified)) {
        if std::fs::remove_file(p).is_ok() {
            n += 1;
            for k in ItemKind::ALL {
                if p.starts_with(dirs.of(k)) {
                    prune(dirs.of(k), p);
                }
            }
        }
    }
    n
}

/// 파일을 지운 뒤 그 분류 폴더가 비었으면 지운다(종류 폴더 자체는 둔다).
fn prune(root: &Path, file: &Path) {
    if let Some(dir) = file.parent()
        && dir != root
        && dir.starts_with(root)
    {
        let _ = std::fs::remove_dir(dir);
    }
}

/// 설치 기록의 파일들을 지금 내용으로 다시 묶는다(설치한 묶음 내보내기 — 사용자가 고친 내용 그대로).
pub fn from_record(rec: &Record, dirs: &Dirs, keymap: KeymapCheck) -> Result<Pack, String> {
    let mut items = Vec::new();
    for f in &rec.files {
        let bytes = std::fs::read(dirs.target(f.kind, &f.rel)).map_err(|e| format!("{}/{}: {e}", f.kind.folder(), f.rel))?;
        items.push(check_item(f.kind, &f.rel, bytes, keymap).map_err(|e| format!("{}/{}: {e}", f.kind.folder(), f.rel))?);
    }
    build(&NewPack { id: rec.id.clone(), name: rec.name.clone(), version: rec.version.clone(), author: rec.author.clone(), description: rec.description.clone() }, items, keymap)
}

/// 설정 폴더의 내 항목 하나를 묶음 항목으로(「자료 묶음 만들기」).
pub fn item_from_file(kind: ItemKind, rel: &str, path: &Path, keymap: KeymapCheck) -> Result<Item, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    check_item(kind, rel, bytes, keymap)
}

// ── 교정표(실행 때) ────────────────────────────────────────────────────────

/// 교정표 하나(`lumimd.corrections.get` 이 돌려준다).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CorrectionTable {
    /// 파일 이름(확장자 없이).
    pub name: String,
    pub pairs: Vec<(String, String)>,
}

/// 교정표 폴더의 `.csv` 를 읽는다(이름 차례, 깨진 표는 뺀다, [`MAX_TABLES`] 개까지).
pub fn load_corrections(dir: &Path) -> Vec<CorrectionTable> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && package::ext_in(&p.to_string_lossy(), &["csv"])).collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| {
            let bytes = std::fs::read(&p).ok().filter(|b| b.len() <= MAX_ITEM_BYTES)?;
            let pairs = parse_corrections(&String::from_utf8(bytes).ok()?).ok()?;
            Some(CorrectionTable { name: p.file_stem()?.to_string_lossy().to_string(), pairs })
        })
        .take(MAX_TABLES)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    /// 시험용 키맵 검사: `id = "…"`·`title = "…"` 줄과 `[bindings]` 가 있어야 한다.
    fn km(text: &str) -> Result<(String, String), String> {
        let get = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(&format!("{k} = \"")).and_then(|r| r.strip_suffix('"')).map(str::to_string));
        if !text.contains("[bindings]") {
            return Err("no [bindings]".into());
        }
        Ok((get("id").ok_or("no id")?, get("title").unwrap_or_default()))
    }

    const TPL: &str = "<!-- lumi:\n  name: 주간 회의록\n  order: 10\n-->\n# {{커서}}\n";
    const KEYMAP: &str = "[preset]\nid = \"lite\"\ntitle = \"가벼운 배치\"\n\n[bindings]\n\"format.bold\" = [\"ctrl-b\"]\n";

    fn sample() -> Vec<Item> {
        vec![
            check_item(ItemKind::Template, "회의/주간.md", TPL.as_bytes().to_vec(), km).unwrap(),
            check_item(ItemKind::Snippet, "참석자 표.md", "| 이름 | 역할 |\n".as_bytes().to_vec(), km).unwrap(),
            check_item(ItemKind::Keymap, "lite.toml", KEYMAP.as_bytes().to_vec(), km).unwrap(),
            check_item(ItemKind::Corrections, "외래어.csv", "# 틀린,바른\n컨텐츠,콘텐츠\n메세지\t메시지\n".as_bytes().to_vec(), km).unwrap(),
        ]
    }

    fn info() -> NewPack {
        NewPack { id: "meeting-set".into(), name: "회의 세트".into(), version: "1.0.0".into(), author: "나".into(), description: "회의용".into() }
    }

    fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        for (n, b) in entries {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
    }

    fn meta_for(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        serde_json::to_vec(&Meta {
            format: 1,
            id: "p".into(),
            name: "P".into(),
            kind: KIND.into(),
            files: files.iter().map(|f| f.0.clone()).collect(),
            sha256: package::digest(files),
            ..Default::default()
        })
        .unwrap()
    }

    fn open(path: &Path) -> Result<Pack, String> {
        match package::open(path, km)? {
            package::Opened::Pack(p) => Ok(p),
            package::Opened::Plugin(_) => Err("plugin".into()),
        }
    }

    #[test]
    fn build_write_open_install_round_trip() {
        let pack = build(&info(), sample(), km).unwrap();
        assert_eq!(pack.items[0].name, "주간 회의록", "템플릿 머리의 name");
        assert_eq!(pack.items[2].name, "가벼운 배치", "키맵 title");
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("set.lumiplugin");
        let meta = write(&pack, &out).unwrap();
        assert_eq!(meta.kind, "pack");
        assert_eq!(meta.description, "회의용");
        let back = open(&out).unwrap();
        assert_eq!(back.items, pack.items);
        assert!(back.skipped.is_empty());
        assert_eq!(back.counts().values().sum::<usize>(), 4);
        // 플러그인으로 읽으면 거절(자료 묶음이라고)
        assert!(package::read(&out).unwrap_err().contains("data pack"));
        // 설치: 종류별 폴더에 풀린다
        let cfg = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(cfg.path());
        let rec = install(&back, &dirs, OnConflict::Overwrite, None, "set.lumiplugin", "2026-11-14").unwrap();
        assert_eq!(std::fs::read_to_string(cfg.path().join("templates/회의/주간.md")).unwrap(), TPL);
        assert!(cfg.path().join("snippets/참석자 표.md").is_file());
        assert!(cfg.path().join("keymaps/lite.toml").is_file());
        let tables = load_corrections(&dirs.corrections);
        assert_eq!(tables, vec![CorrectionTable { name: "외래어".into(), pairs: vec![("컨텐츠".into(), "콘텐츠".into()), ("메세지".into(), "메시지".into())] }]);
        assert_eq!(rec.files.len(), 4);
        // 다시 읽어 묶기(설치한 묶음 내보내기)
        let again = from_record(&rec, &dirs, km).unwrap();
        assert_eq!(again.items, pack.items);
    }

    #[test]
    fn code_and_unsafe_names_refuse_the_whole_pack() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.lumiplugin");
        let bad = |mut files: Vec<(String, Vec<u8>)>| {
            files.sort_by(|a, b| a.0.cmp(&b.0));
            let meta = meta_for(&files);
            let mut entries: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
            entries.push((package::META, meta.as_slice()));
            zip_with(&p, &entries);
            open(&p).unwrap_err()
        };
        assert!(bad(vec![("templates/a.md".into(), b"x".to_vec()), ("snippets/run.js".into(), b"alert(1)".to_vec())]).contains("no scripts"));
        assert!(bad(vec![("templates/a.tsv".into(), b"x".to_vec())]).contains("no scripts"), "플러그인에는 되는 tsv 도 묶음에는 안 된다");
        assert!(bad(vec![("templates/con.md".into(), b"x".to_vec())]).contains("safe"));
        assert!(bad(vec![("templates/a?.md".into(), b"x".to_vec())]).contains("safe"));
        // 경로 이탈·확장자 밖은 컨테이너 검사가 먼저 거절
        assert!(bad(vec![("../templates/a.md".into(), b"x".to_vec())]).contains("safe"));
        assert!(bad(vec![("templates/a.exe".into(), b"MZ".to_vec())]).contains("only"));
    }

    #[test]
    fn broken_items_are_skipped_with_reasons() {
        let files: Vec<(String, Vec<u8>)> = vec![
            ("README.md".into(), "# 설명".as_bytes().to_vec()),
            ("corrections/깨짐.csv".into(), "되요,돼요\n하나만\n".as_bytes().to_vec()),
            ("corrections/같음.csv".into(), "가,가\n".as_bytes().to_vec()),
            ("keymaps/default.toml".into(), "[preset]\nid = \"default\"\n[bindings]\n".as_bytes().to_vec()),
            ("keymaps/other.toml".into(), "[preset]\nid = \"lite\"\n[bindings]\n".as_bytes().to_vec()),
            ("keymaps/bad.toml".into(), b"[preset\n".to_vec()),
            ("notes/a.md".into(), b"x".to_vec()),
            ("snippets/a/b/c.md".into(), b"x".to_vec()),
            ("snippets/head.md".into(), "<!-- lumi:\n name: x\n# 닫지 않음".as_bytes().to_vec()),
            ("snippets/latin1.md".into(), vec![0xff, 0xfe, 0x41]),
            ("snippets/ok.md".into(), "좋음".as_bytes().to_vec()),
            ("templates/a.toml".into(), b"x".to_vec()),
            ("top.txt".into(), b"x".to_vec()),
        ];
        let mut sorted = files.clone();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let meta: Meta = serde_json::from_slice(&meta_for(&sorted)).unwrap();
        let pack = from_files(meta, sorted, km).unwrap();
        assert_eq!(pack.items.iter().map(|i| i.path_in_pack()).collect::<Vec<_>>(), vec!["snippets/ok.md"]);
        assert_eq!(pack.readme.as_deref(), Some("# 설명"));
        let why = |path: &str| pack.skipped.iter().find(|s| s.path == path).map(|s| s.reason.clone()).unwrap_or_else(|| panic!("{path}: {:?}", pack.skipped));
        assert!(why("corrections/깨짐.csv").contains("line 2"));
        assert!(why("corrections/같음.csv").contains("same"));
        assert!(why("keymaps/default.toml").contains("built-in"));
        assert!(why("keymaps/other.toml").contains("lite.toml"), "파일 이름 = id");
        assert!(why("keymaps/bad.toml").contains("bindings"), "키맵 검사(부르는 쪽)의 까닭");
        assert!(why("notes/a.md").contains("unknown folder"));
        assert!(why("snippets/a/b/c.md").contains("one category"));
        assert!(why("snippets/head.md").contains("not closed"));
        assert!(why("snippets/latin1.md").contains("UTF-8"));
        assert!(why("templates/a.toml").contains(".md"));
        assert!(why("top.txt").contains("README"));
        assert_eq!(pack.skipped.len(), 11);
    }

    #[test]
    fn conflicts_overwrite_or_skip_and_remove_by_pack() {
        let pack = build(&info(), sample(), km).unwrap();
        let cfg = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(cfg.path());
        // 내 스니펫이 같은 이름으로 이미 있다(내용 다름) · 템플릿은 같은 내용으로 있다(겹침 아님)
        std::fs::create_dir_all(&dirs.snippets).unwrap();
        std::fs::write(dirs.snippets.join("참석자 표.md"), "내 것").unwrap();
        std::fs::create_dir_all(dirs.templates.join("회의")).unwrap();
        std::fs::write(dirs.templates.join("회의/주간.md"), TPL).unwrap();
        assert_eq!(conflicts(&pack, &dirs), vec![1]);
        let rec = install(&pack, &dirs, OnConflict::Skip, None, "bundled", "").unwrap();
        assert_eq!(std::fs::read_to_string(dirs.snippets.join("참석자 표.md")).unwrap(), "내 것", "건너뛰기");
        assert_eq!(rec.files.len(), 3, "건너뛴 것은 기록하지 않는다");
        let rec2 = install(&pack, &dirs, OnConflict::Overwrite, Some(&rec), "bundled", "").unwrap();
        assert_eq!(std::fs::read_to_string(dirs.snippets.join("참석자 표.md")).unwrap(), "| 이름 | 역할 |\n", "덮어쓰기");
        assert_eq!(rec2.files.len(), 4);
        // 사용자가 템플릿을 고쳤다 → 지울 때 따로 묻는다
        std::fs::write(dirs.templates.join("회의/주간.md"), "고침").unwrap();
        let plan = plan_remove(&rec2, &dirs);
        assert_eq!((plan.unchanged.len(), plan.modified.len(), plan.missing), (3, 1, 0));
        // 묶음과 상관없는 내 파일은 그대로
        std::fs::write(dirs.snippets.join("내 조각.md"), "x").unwrap();
        assert_eq!(remove(&plan, &dirs, false), 3);
        assert!(dirs.templates.join("회의/주간.md").is_file(), "고친 파일은 남긴다");
        assert!(dirs.snippets.join("내 조각.md").is_file());
        assert_eq!(plan_remove(&rec2, &dirs).missing, 3);
        assert_eq!(remove(&plan_remove(&rec2, &dirs), &dirs, true), 1);
        assert!(!dirs.templates.join("회의").exists(), "빈 분류 폴더도 지운다");
        assert!(dirs.templates.is_dir(), "종류 폴더는 둔다");
    }

    #[test]
    fn reinstall_drops_files_the_new_version_no_longer_has() {
        let cfg = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(cfg.path());
        let v1 = build(&info(), sample(), km).unwrap();
        let rec = install(&v1, &dirs, OnConflict::Overwrite, None, "", "").unwrap();
        let v2 = build(&info(), sample().into_iter().take(2).collect(), km).unwrap();
        let rec2 = install(&v2, &dirs, OnConflict::Overwrite, Some(&rec), "", "").unwrap();
        assert_eq!(rec2.files.len(), 2);
        assert!(!dirs.keymaps.join("lite.toml").exists() && load_corrections(&dirs.corrections).is_empty());
    }

    #[test]
    fn records_round_trip_and_replace_by_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("packs.json");
        let mut r = Records::load(&path);
        assert!(r.packs.is_empty());
        r.put(Record { id: "b".into(), name: "나".into(), ..Default::default() });
        r.put(Record { id: "a".into(), name: "가".into(), ..Default::default() });
        r.put(Record { id: "B".into(), name: "다".into(), version: "2".into(), ..Default::default() });
        r.save(&path).unwrap();
        let back = Records::load(&path);
        assert_eq!(back.packs.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["가", "다"]);
        assert_eq!(back.get("b").unwrap().version, "2");
    }

    #[test]
    fn corrections_parse_rules() {
        assert_eq!(parse_corrections("\u{feff}# 주석\n\n되요, 돼요\n\"몇일\",\"며칠\"\n").unwrap(), vec![("되요".into(), "돼요".into()), ("몇일".into(), "며칠".into())]);
        assert!(parse_corrections("# 비었음\n").unwrap_err().contains("no pairs"));
        assert!(parse_corrections("a,b,c\n").unwrap_err().contains("two columns"));
        assert!(parse_corrections("a,b\na,c\n").unwrap_err().contains("twice"));
        let long = format!("{},x\n", "가".repeat(MAX_WRONG_CHARS + 1));
        assert!(parse_corrections(&long).unwrap_err().contains("longer"));
        let many: String = (0..=MAX_PAIRS).map(|i| format!("w{i},r{i}\n")).collect();
        assert!(parse_corrections(&many).unwrap_err().contains("more than"));
    }

    #[test]
    fn build_refuses_empty_or_bad_info() {
        assert!(build(&info(), Vec::new(), km).unwrap_err().contains("at least one"));
        assert!(build(&NewPack { id: "Bad Id".into(), ..info() }, sample(), km).unwrap_err().contains("id"));
        assert!(build(&NewPack { name: " ".into(), ..info() }, sample(), km).unwrap_err().contains("name"));
        let twice = vec![sample()[1].clone(), sample()[1].clone()];
        assert!(build(&info(), twice, km).unwrap_err().contains("same path"));
    }

    #[test]
    fn segments_follow_windows_rules() {
        for ok in ["회의록.md", "API 명세.md", "a-b_c.csv"] {
            assert!(segment_ok(ok), "{ok}");
        }
        for bad in ["", "a:b.md", "nul.md", "COM1.csv", "끝.", " 앞", ".hidden", "a*b"] {
            assert!(!segment_ok(bad), "{bad}");
        }
    }
}
