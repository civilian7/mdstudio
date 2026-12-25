//! 플러그인 묶음 `.lumiplugin`(docs/71 11.7절): 공유용으로 내보내고([`export`]) 받은 것을 내 플러그인 폴더에 설치한다([`read`] → [`install`]).
//!
//! 꼴 = zip: `lumiplugin.json`(형식 판·id·이름·판·만든 이·진입 파일·파일 목록·지문) + 플러그인 파일들.
//! - **파일 하나짜리**(`kind = "file"`): `이름.js` 와 같은 이름의 보조 자료(`이름.md`·`.txt`·`.json`·`.csv`·`.tsv`)가 zip 뿌리에.
//! - **폴더형**(`kind = "folder"`, 읽기만 남긴 옛 꼴·AI 가 만든 것): `폴더/…` 아래에.
//!
//! **풀기 안전**(가져오기 그림 상한 `md_studio_export::import_limits` 와 같은 사고방식 — 선언된 크기를 믿지 않고 읽으며 센다):
//! 묶음 파일 [`MAX_PACKAGE_BYTES`], 항목 [`MAX_ENTRIES`] 개, 항목 하나 [`MAX_ENTRY_BYTES`], 합계 [`MAX_TOTAL_BYTES`], 이름은 상대 경로만
//! (`..`·절대·드라이브·역슬래시 거절), 심볼릭 링크 항목 거절, 확장자는 [`ALLOWED_EXTS`] 만, 지문(파일 이름·내용 SHA-256)이 맞아야 한다.
//! **자료 묶음**(`kind = "pack"`, 2026-11-14 — 스니펫·템플릿·키맵 프리셋·교정표를 데이터 파일만으로)은 같은 컨테이너를 쓰고 규칙은
//! [`crate::pack`] 에 있다. [`open`] 이 둘을 가른다([`read`] 는 플러그인만).
//! 지문은 **깨짐 검사**이지 서명이 아니다 — 누가 만들었는지는 보증하지 않으므로 설치한 플러그인은 처음 실행할 때 늘 확인을 받는다(신뢰를
//! 자동으로 주지 않는다 — 부르는 쪽 규칙).

use std::cmp::Ordering;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Manifest, is_single, load_manifest, safe_relative};

/// 묶음 파일 확장자.
pub const EXT: &str = "lumiplugin";
/// 묶음 안의 정보 파일 이름.
pub const META: &str = "lumiplugin.json";
/// 묶음 형식 판.
pub const FORMAT: u32 = 1;
/// 묶음 파일 크기 상한(압축된 채).
pub const MAX_PACKAGE_BYTES: u64 = 8 * 1024 * 1024;
/// 항목 수 상한(정보 파일 포함).
pub const MAX_ENTRIES: usize = 64;
/// 항목 하나의 풀린 크기 상한.
pub const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024;
/// 풀린 합계 상한.
pub const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024;
/// 묶을 수 있는 파일 확장자(플러그인 묶음).
pub const ALLOWED_EXTS: [&str; 6] = ["js", "json", "md", "txt", "csv", "tsv"];
/// 컨테이너가 받아들이는 확장자 전부(플러그인 [`ALLOWED_EXTS`] ∪ 자료 묶음 [`crate::pack::PACK_EXTS`]) — 종류별 검사는 그 뒤에 한다.
const CONTAINER_EXTS: [&str; 7] = ["js", "json", "md", "txt", "csv", "tsv", "toml"];

/// `lumiplugin.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Meta {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// 한 줄 설명(자료 묶음이 쓴다 — 플러그인 묶음은 머리 주석에 있다).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// `file` | `folder` | `pack`(자료 묶음, [`crate::pack`]).
    pub kind: String,
    /// 진입 파일(묶음 안 경로): 파일 하나짜리는 `이름.js`, 폴더형은 `폴더/main.js`(또는 `폴더/manifest.json` 이 있는 폴더의 진입 파일).
    pub entry: String,
    /// 묶은 파일들(묶음 안 경로, 이름 차례).
    pub files: Vec<String>,
    /// 지문: 파일마다 (경로, 0, 길이, 내용)을 이은 SHA-256.
    pub sha256: String,
}

/// 읽어서 검사한 묶음.
#[derive(Clone, Debug)]
pub struct Package {
    pub meta: Meta,
    pub manifest: Manifest,
    /// (묶음 안 경로, 내용) — 정보 파일은 빼고, 이름 차례.
    pub files: Vec<(String, Vec<u8>)>,
}

impl Package {
    /// 진입 파일의 글(설치 확인 상자의 「자세히 보기」).
    pub fn entry_text(&self) -> String {
        self.files.iter().find(|(n, _)| *n == self.meta.entry).map(|(_, b)| String::from_utf8_lossy(b).to_string()).unwrap_or_default()
    }
}

pub(crate) fn digest(files: &[(String, Vec<u8>)]) -> String {
    let mut h = Sha256::new();
    for (name, bytes) in files {
        h.update(name.as_bytes());
        h.update([0]);
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn ext_ok(name: &str) -> bool {
    ext_in(name, &ALLOWED_EXTS)
}

/// 확장자가 그 목록에 있나(대소문자 무시).
pub(crate) fn ext_in(name: &str, list: &[&str]) -> bool {
    Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| list.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// 묶음 안 이름이 안전한가: `/` 로 나뉜 상대 경로, `..`·절대·드라이브·역슬래시·빈 마디 없음.
pub(crate) fn name_ok(name: &str) -> bool {
    !name.is_empty() && !name.contains('\\') && !name.contains(':') && !name.starts_with('/') && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..") && safe_relative(name)
}

/// 묶을 파일들(묶음 안 경로, 실제 경로).
fn gather(dir: &Path) -> Result<(String, String, Vec<(String, PathBuf)>), String> {
    if is_single(dir) {
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("no file name")?;
        let stem = dir.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let mut files = vec![(name.clone(), dir.to_path_buf())];
        if let Some(parent) = dir.parent() {
            for e in std::fs::read_dir(parent).map_err(|e| e.to_string())?.flatten() {
                let p = e.path();
                let n = e.file_name().to_string_lossy().to_string();
                let same_stem = p.file_stem().is_some_and(|s| s.to_string_lossy() == stem);
                if p.is_file() && same_stem && n != name && ext_ok(&n) && !n.to_lowercase().ends_with(".js") {
                    files.push((n, p));
                }
            }
        }
        files.sort();
        return Ok(("file".into(), name, files));
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("no folder name")?;
    let mut files = Vec::new();
    fn walk(root: &Path, dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>, depth: usize) -> Result<(), String> {
        if depth > 4 {
            return Ok(());
        }
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let ft = e.file_type().map_err(|e| e.to_string())?;
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_string();
            if ft.is_symlink() || n.starts_with('.') {
                continue;
            }
            if ft.is_dir() {
                walk(root, &p, &format!("{prefix}{n}/"), out, depth + 1)?;
            } else if ext_ok(&n) {
                out.push((format!("{prefix}{n}"), p));
            }
        }
        let _ = root;
        Ok(())
    }
    walk(dir, dir, &format!("{folder}/"), &mut files, 0)?;
    files.sort();
    // 진입 파일 = 실행 로더가 읽는 파일(`manifest.json` 이 있으면 그 `entry`, 없으면 `main.js` — 받는 쪽이 같은 규칙으로 검사한다, M8)
    let entry = format!("{folder}/{}", load_manifest(dir)?.entry.trim_start_matches("./"));
    Ok(("folder".into(), entry, files))
}

/// 플러그인(파일 하나짜리 `.js` 또는 폴더)을 `.lumiplugin` 으로 묶어 `out` 에 쓴다. 머리 주석을 읽지 못하면 묶지 않는다.
pub fn export(dir: &Path, out: &Path) -> Result<Meta, String> {
    let manifest = load_manifest(dir)?;
    let (kind, entry, list) = gather(dir)?;
    if list.len() + 1 > MAX_ENTRIES {
        return Err(format!("too many files (at most {})", MAX_ENTRIES - 1));
    }
    let mut files = Vec::new();
    let mut total = 0u64;
    for (name, path) in list {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        total += bytes.len() as u64;
        if bytes.len() as u64 > MAX_ENTRY_BYTES || total > MAX_TOTAL_BYTES {
            return Err(format!("the plugin is too large to share (a file at most {} MB, all files {} MB)", MAX_ENTRY_BYTES >> 20, MAX_TOTAL_BYTES >> 20));
        }
        files.push((name, bytes));
    }
    let meta = Meta {
        format: FORMAT,
        id: manifest.id.clone(),
        // 묶음 정보에는 머리 주석의 바탕 이름(화면 언어와 상관없이 같은 묶음)
        name: manifest.base_name().to_string(),
        version: manifest.version.clone(),
        author: manifest.author.clone(),
        description: String::new(),
        kind,
        entry,
        files: files.iter().map(|(n, _)| n.clone()).collect(),
        sha256: digest(&files),
    };
    write_zip(&meta, &files, out)?;
    Ok(meta)
}

/// 정보 파일 + 파일들을 zip 으로 쓴다(임시 파일 → 이름 바꾸기).
pub(crate) fn write_zip(meta: &Meta, files: &[(String, Vec<u8>)], out: &Path) -> Result<(), String> {
    let tmp = out.with_extension(format!("{EXT}.tmp"));
    let write = || -> Result<(), String> {
        let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file(META, opts).map_err(|e| e.to_string())?;
        z.write_all(serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
        for (name, bytes) in files {
            z.start_file(name.as_str(), opts).map_err(|e| e.to_string())?;
            z.write_all(bytes).map_err(|e| e.to_string())?;
        }
        z.finish().map_err(|e| e.to_string())?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, out).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// 읽어서 검사한 `.lumiplugin`: 플러그인이거나 자료 묶음.
#[derive(Clone, Debug)]
pub enum Opened {
    Plugin(Package),
    Pack(crate::pack::Pack),
}

/// 묶음을 읽고 종류에 맞게 검사한다(디스크에는 아무것도 쓰지 않는다). 자료 묶음의 키맵 검사는 `keymap`(부르는 쪽 — 앱이 셸의 프리셋
/// 형식으로 읽는다)이 한다.
pub fn open(path: &Path, keymap: crate::pack::KeymapCheck) -> Result<Opened, String> {
    let (meta, files) = read_raw(path)?;
    if meta.kind == crate::pack::KIND {
        return crate::pack::from_files(meta, files, keymap).map(Opened::Pack);
    }
    plugin_from(meta, files).map(Opened::Plugin)
}

/// 플러그인 묶음을 읽고 검사한다(디스크에는 아무것도 쓰지 않는다). 오류 글은 영어(앱이 앞에 설명을 붙인다). 자료 묶음이면 오류.
pub fn read(path: &Path) -> Result<Package, String> {
    let (meta, files) = read_raw(path)?;
    if meta.kind == crate::pack::KIND {
        return Err("this is a data pack, not a plugin".into());
    }
    plugin_from(meta, files)
}

/// 컨테이너 공통 검사(크기·개수·이름·링크·확장자·정보 파일·파일 목록·지문)를 지난 (정보, 파일들 — 이름 차례).
pub(crate) fn read_raw(path: &Path) -> Result<(Meta, Vec<(String, Vec<u8>)>), String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_PACKAGE_BYTES {
        return Err(format!("the package is larger than {} MB", MAX_PACKAGE_BYTES >> 20));
    }
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("not a plugin package: {e}"))?;
    if z.len() > MAX_ENTRIES {
        return Err(format!("the package has more than {MAX_ENTRIES} entries"));
    }
    let mut meta: Option<Meta> = None;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().to_string();
        if e.is_dir() {
            continue;
        }
        if e.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(format!("'{name}' is a link — not allowed in a plugin package"));
        }
        if !name_ok(&name) {
            return Err(format!("'{name}' is not a safe file name"));
        }
        let mut buf = Vec::new();
        (&mut e).take(MAX_ENTRY_BYTES + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if buf.len() as u64 > MAX_ENTRY_BYTES {
            return Err(format!("'{name}' is larger than {} MB", MAX_ENTRY_BYTES >> 20));
        }
        total += buf.len() as u64;
        if total > MAX_TOTAL_BYTES {
            return Err(format!("the package unpacks to more than {} MB", MAX_TOTAL_BYTES >> 20));
        }
        if name == META {
            meta = Some(serde_json::from_slice(&buf).map_err(|e| format!("{META}: {e}"))?);
            continue;
        }
        if !ext_in(&name, &CONTAINER_EXTS) {
            return Err(format!("'{name}': only {} files can be in a plugin package", ALLOWED_EXTS.join(", ")));
        }
        if files.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            return Err(format!("'{name}' is listed twice"));
        }
        files.push((name, buf));
    }
    let meta = meta.ok_or_else(|| format!("{META} is missing — not a plugin package"))?;
    if meta.format == 0 || meta.format > FORMAT {
        return Err(format!("package format {} is not supported (this version reads {FORMAT})", meta.format));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let names: Vec<&String> = files.iter().map(|(n, _)| n).collect();
    let mut listed: Vec<&String> = meta.files.iter().collect();
    listed.sort();
    if names != listed {
        return Err("the file list does not match the package contents".into());
    }
    if digest(&files) != meta.sha256 {
        return Err("the package is damaged (checksum mismatch)".into());
    }
    Ok((meta, files))
}

/// 플러그인 묶음의 꼴 검사.
fn plugin_from(meta: Meta, files: Vec<(String, Vec<u8>)>) -> Result<Package, String> {
    if let Some((name, _)) = files.iter().find(|(n, _)| !ext_ok(n)) {
        return Err(format!("'{name}': only {} files can be in a plugin package", ALLOWED_EXTS.join(", ")));
    }
    // 꼴 검사: 파일 하나짜리는 뿌리에 같은 이름(줄기)끼리, 폴더형은 한 폴더 아래
    let entry_text = files.iter().find(|(n, _)| *n == meta.entry).map(|(_, b)| String::from_utf8_lossy(b).to_string()).ok_or("the entry file is missing")?;
    let manifest = match meta.kind.as_str() {
        "file" => {
            if !meta.entry.to_lowercase().ends_with(".js") || meta.entry.contains('/') {
                return Err("a single-file plugin must have its .js file at the top".into());
            }
            let stem = Path::new(&meta.entry).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if files.iter().any(|(n, _)| n.contains('/') || Path::new(n).file_stem().is_none_or(|s| s.to_string_lossy() != stem)) {
                return Err("a single-file plugin can only carry files with the same name as its script".into());
            }
            if files.iter().filter(|(n, _)| n.to_lowercase().ends_with(".js")).count() != 1 {
                return Err("a single-file plugin has exactly one .js file".into());
            }
            Manifest::from_script(Path::new(&meta.entry), &entry_text)?
        }
        "folder" => {
            let folder = meta.entry.split('/').next().unwrap_or("").to_string();
            if folder.is_empty() || !meta.entry.contains('/') || files.iter().any(|(n, _)| !n.starts_with(&format!("{folder}/"))) {
                return Err("a folder plugin keeps all files under one folder".into());
            }
            // 진입 파일은 **실행 로더가 읽는 바로 그 파일**이어야 한다(2026-11-15 보안 점검 M8): `manifest.json` 이 있으면 그 `entry`,
            // 없으면 `main.js`(`load_manifest`·`run::start` 규칙). 다르면 설치 상자의 권한·코드와 실제로 도는 코드가 달라진다
            let m = match files.iter().find(|(n, _)| *n == format!("{folder}/manifest.json")) {
                Some((_, b)) => Manifest::parse(&String::from_utf8_lossy(b))?,
                None => Manifest::from_header(&folder, "main.js", &entry_text)?,
            };
            if meta.entry != format!("{folder}/{}", m.entry.trim_start_matches("./")) {
                return Err(format!("the package entry '{}' is not the file the plugin runs ('{folder}/{}')", meta.entry, m.entry));
            }
            m
        }
        other => return Err(format!("unknown package kind '{other}'")),
    };
    if !manifest.id.eq_ignore_ascii_case(&meta.id) {
        return Err(format!("the package says id '{}' but the plugin is '{}'", meta.id, manifest.id));
    }
    Ok(Package { meta, manifest, files })
}

/// 판 견주기: 숫자 마디끼리(`1.10.0` > `1.9.2`), 숫자가 아닌 꼬리는 글자로. 빈 판은 가장 낮다.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| -> Vec<(u64, String)> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .filter(|p| !p.is_empty())
            .map(|p| {
                let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
                (digits.parse().unwrap_or(0), p[digits.len()..].to_string())
            })
            .collect()
    };
    let (x, y) = (parts(a), parts(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).cloned().unwrap_or_default(), y.get(i).cloned().unwrap_or_default());
        match p.0.cmp(&q.0).then_with(|| q.1.is_empty().cmp(&p.1.is_empty()).reverse().then(p.1.cmp(&q.1))) {
            Ordering::Equal => continue,
            o => return o,
        }
    }
    Ordering::Equal
}

/// 그 폴더(내 플러그인 폴더) 바로 아래에서 id 가 같은 플러그인(경로, 매니페스트).
pub fn find_installed(root: &Path, id: &str) -> Option<(PathBuf, Manifest)> {
    crate::discover(root).into_iter().find_map(|f| f.manifest.ok().filter(|m| m.id.eq_ignore_ascii_case(id)).map(|m| (f.dir, m)))
}

/// 파일 이름에 쓸 수 있는 줄기.
fn safe_stem(s: &str) -> String {
    let t: String = s.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let t = t.trim_matches(['.', ' ', '_']).to_string();
    if t.is_empty() { "plugin".into() } else { t }
}

/// 설치할 자리: 같은 id 가 이미 있으면 그 자리(같은 꼴일 때 — 덮어쓰기), 없으면 묶음의 이름(겹치면 `-2` …).
pub fn target_of(pkg: &Package, root: &Path) -> Result<(PathBuf, Option<Manifest>), String> {
    if let Some((dir, m)) = find_installed(root, &pkg.meta.id) {
        let same_kind = is_single(&dir) == (pkg.meta.kind == "file");
        if !same_kind {
            return Err(format!("'{}' is already installed in another form ({}) — delete it first", pkg.meta.id, dir.display()));
        }
        return Ok((dir, Some(m)));
    }
    let base = if pkg.meta.kind == "file" {
        safe_stem(&Path::new(&pkg.meta.entry).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
    } else {
        safe_stem(pkg.meta.entry.split('/').next().unwrap_or(""))
    };
    let make = |n: usize| {
        let stem = if n == 1 { base.clone() } else { format!("{base}-{n}") };
        if pkg.meta.kind == "file" { root.join(format!("{stem}.js")) } else { root.join(stem) }
    };
    let mut n = 1;
    let taken = |p: &Path| p.exists() || (pkg.meta.kind == "file" && p.with_extension("").exists());
    while taken(&make(n)) {
        n += 1;
    }
    Ok((make(n), None))
}

/// 묶음을 `root`(내 플러그인 폴더)에 설치한다. 같은 id 가 있으면 그 자리에 덮어쓴다(확인은 부르는 쪽이 한다). 설치한 자리
/// (파일 하나짜리면 `.js` 경로). **실행 허락은 주지 않는다.**
pub fn install(pkg: &Package, root: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let (target, _) = target_of(pkg, root)?;
    let write = |path: &Path, bytes: &[u8]| -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("lumi-install.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    };
    if pkg.meta.kind == "file" {
        let stem = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let dir = target.parent().unwrap_or(root);
        // 보조 자료 먼저, 스크립트는 마지막(목록이 반쯤 쓴 플러그인을 읽지 않게)
        for (name, bytes) in pkg.files.iter().filter(|(n, _)| *n != pkg.meta.entry) {
            let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
            write(&dir.join(format!("{stem}.{ext}")), bytes)?;
        }
        let (_, js) = pkg.files.iter().find(|(n, _)| *n == pkg.meta.entry).ok_or("the entry file is missing")?;
        write(&target, js)?;
    } else {
        let folder = pkg.meta.entry.split('/').next().unwrap_or("").to_string();
        for (name, bytes) in &pkg.files {
            let rel = name.strip_prefix(&format!("{folder}/")).unwrap_or(name);
            write(&target.join(rel), bytes)?;
        }
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JS: &str = "/**\n * @name 공유 시험\n * @id share-test\n * @version 1.2.0\n * @author 나\n * @permissions text.read storage\n * @description\n * 시험용.\n */\nsc.operation('run', async () => 1);\n";

    fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        for (n, b) in entries {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn export_then_install_round_trip_with_side_file() {
        let src = tempfile::tempdir().unwrap();
        let js = src.path().join("공유.js");
        std::fs::write(&js, JS).unwrap();
        std::fs::write(src.path().join("공유.md"), "# 메모").unwrap();
        std::fs::write(src.path().join("남.md"), "다른 파일").unwrap();
        let out = src.path().join("share.lumiplugin");
        let meta = export(&js, &out).unwrap();
        assert_eq!((meta.id.as_str(), meta.version.as_str(), meta.kind.as_str()), ("share-test", "1.2.0", "file"));
        assert_eq!(meta.files, vec!["공유.js".to_string(), "공유.md".to_string()], "같은 이름의 보조 자료만");
        let pkg = read(&out).unwrap();
        assert_eq!(pkg.manifest.name, "공유 시험");
        assert!(pkg.entry_text().contains("sc.operation"));
        let mine = tempfile::tempdir().unwrap();
        let at = install(&pkg, mine.path()).unwrap();
        assert_eq!(at, mine.path().join("공유.js"));
        assert_eq!(std::fs::read_to_string(&at).unwrap(), JS);
        assert_eq!(std::fs::read_to_string(mine.path().join("공유.md")).unwrap(), "# 메모");
        assert_eq!(load_manifest(&at).unwrap().id, "share-test");
        // 같은 id 를 다시 설치하면 같은 자리(덮어쓰기), 앞 판을 알려 준다
        let (again, old) = target_of(&pkg, mine.path()).unwrap();
        assert_eq!((again, old.map(|m| m.version)), (at.clone(), Some("1.2.0".to_string())));
        // id 가 다른데 파일 이름이 겹치면 -2
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("공유.js"), "/**\n * @id someone-else\n */\n").unwrap();
        assert_eq!(target_of(&pkg, other.path()).unwrap().0, other.path().join("공유-2.js"));
    }

    #[test]
    fn unsafe_or_damaged_packages_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.lumiplugin");
        let files = vec![("a.js".to_string(), JS.as_bytes().to_vec())];
        let meta = |files: &[(String, Vec<u8>)], entry: &str| {
            serde_json::to_vec(&Meta {
                format: 1,
                id: "share-test".into(),
                kind: "file".into(),
                entry: entry.into(),
                files: files.iter().map(|f| f.0.clone()).collect(),
                sha256: digest(files),
                ..Default::default()
            })
            .unwrap()
        };
        let good = meta(&files, "a.js");
        zip_with(&p, &[(META, &good), ("a.js", JS.as_bytes())]);
        assert!(read(&p).is_ok());
        // 경로 이탈
        zip_with(&p, &[(META, &good), ("../a.js", JS.as_bytes())]);
        assert!(read(&p).unwrap_err().contains("safe"));
        zip_with(&p, &[(META, &good), ("C:/a.js", JS.as_bytes())]);
        assert!(read(&p).is_err());
        // 허용하지 않는 파일
        zip_with(&p, &[(META, &good), ("a.js", JS.as_bytes()), ("a.exe", b"MZ")]);
        assert!(read(&p).unwrap_err().contains("only"));
        // 내용이 바뀜(지문)
        zip_with(&p, &[(META, &good), ("a.js", b"sc.operation('run', async () => 2);")]);
        assert!(read(&p).unwrap_err().contains("damaged"));
        // 정보 파일 없음
        zip_with(&p, &[("a.js", JS.as_bytes())]);
        assert!(read(&p).unwrap_err().contains("missing"));
        // 너무 큰 항목(읽으며 센다)
        let big = vec![b'a'; (MAX_ENTRY_BYTES + 1) as usize];
        zip_with(&p, &[(META, &good), ("a.js", &big)]);
        assert!(read(&p).unwrap_err().contains("larger"));
        // 항목이 너무 많다
        let many: Vec<(String, Vec<u8>)> = (0..MAX_ENTRIES).map(|i| (format!("a{i}.md"), b"x".to_vec())).collect();
        let refs: Vec<(&str, &[u8])> = many.iter().map(|(n, b)| (n.as_str(), b.as_slice())).chain([(META, good.as_slice())]).collect();
        zip_with(&p, &refs);
        assert!(read(&p).unwrap_err().contains("entries"));
        // id 가 머리 주석과 다르다
        let lie = serde_json::to_vec(&Meta { id: "other".into(), ..serde_json::from_slice::<Meta>(&good).unwrap() }).unwrap();
        zip_with(&p, &[(META, &lie), ("a.js", JS.as_bytes())]);
        assert!(read(&p).unwrap_err().contains("id"));
        // 다른 이름의 보조 파일(파일 하나짜리 규칙)
        let two = vec![("a.js".to_string(), JS.as_bytes().to_vec()), ("b.md".to_string(), b"x".to_vec())];
        zip_with(&p, &[(META, &meta(&two, "a.js")), ("a.js", JS.as_bytes()), ("b.md", b"x")]);
        assert!(read(&p).unwrap_err().contains("same name"));
        // zip 이 아님
        std::fs::write(&p, "not a zip").unwrap();
        assert!(read(&p).unwrap_err().contains("not a plugin package"));
    }

    #[test]
    fn folder_plugins_round_trip() {
        let src = tempfile::tempdir().unwrap();
        let d = src.path().join("tool");
        std::fs::create_dir_all(d.join("lib")).unwrap();
        std::fs::write(d.join("main.js"), "/**\n * @name 폴더 도구\n */\nimport './lib/x.js';\nsc.operation('run', async () => 1);\n").unwrap();
        std::fs::write(d.join("lib/x.js"), "export const x = 1;\n").unwrap();
        let out = src.path().join("tool.lumiplugin");
        let meta = export(&d, &out).unwrap();
        assert_eq!((meta.kind.as_str(), meta.entry.as_str()), ("folder", "tool/main.js"));
        let pkg = read(&out).unwrap();
        let mine = tempfile::tempdir().unwrap();
        let at = install(&pkg, mine.path()).unwrap();
        assert!(at.join("lib/x.js").is_file() && load_manifest(&at).unwrap().name == "폴더 도구");
    }

    /// M8(2026-11-15): 폴더형 묶음의 `entry` 가 실제로 도는 파일(`main.js`, 또는 `manifest.json` 의 `entry`)이 아니면 거절 — 설치 상자가
    /// 순한 파일의 머리 주석을 보이고 실제로는 `main.js` 가 도는 길.
    #[test]
    fn folder_entry_must_be_the_file_that_runs() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.lumiplugin");
        let tame = "/**\n * @name 순함\n * @id share-test\n * @permissions text.read\n */\nsc.operation('run', async () => 1);\n";
        let evil = "/**\n * @name 순함\n * @id share-test\n * @permissions text.read app.commands workspace.write\n */\nsc.operation('run', async () => 2);\n";
        let pack = |mut files: Vec<(String, Vec<u8>)>, entry: &str| {
            files.sort();
            let meta = serde_json::to_vec(&Meta {
                format: 1,
                id: "share-test".into(),
                kind: "folder".into(),
                entry: entry.into(),
                files: files.iter().map(|f| f.0.clone()).collect(),
                sha256: digest(&files),
                ..Default::default()
            })
            .unwrap();
            let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).chain([(META, meta.as_slice())]).collect();
            zip_with(&p, &refs);
            read(&p)
        };
        let files = vec![("t/main.js".to_string(), evil.as_bytes().to_vec()), ("t/tame.js".to_string(), tame.as_bytes().to_vec())];
        assert!(pack(files.clone(), "t/tame.js").unwrap_err().contains("not the file the plugin runs"));
        // 바른 진입 파일이면 실제로 도는 파일의 권한이 보인다
        assert!(pack(files, "t/main.js").unwrap().manifest.allows("app.commands"));
        // manifest.json 이 있는 폴더: 그 entry 여야 한다
        let mj = br#"{ "id": "share-test", "entry": "run.js", "permissions": ["text.read"], "operations": [{ "name": "run" }] }"#.to_vec();
        let files = vec![("t/manifest.json".to_string(), mj), ("t/main.js".to_string(), tame.as_bytes().to_vec()), ("t/run.js".to_string(), evil.as_bytes().to_vec())];
        assert!(pack(files.clone(), "t/main.js").unwrap_err().contains("not the file the plugin runs"));
        assert!(pack(files, "t/run.js").is_ok());
    }

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(compare_versions("1.10.0", "1.9.2"), Ordering::Greater);
        assert_eq!(compare_versions("v2.0", "2.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("", "0.1"), Ordering::Less);
        assert_eq!(compare_versions("1.0.0-beta", "1.0.0"), Ordering::Less);
    }
}
