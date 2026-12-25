//! 문서 하나의 상태: 경로·본문·더티 판정·인코딩 판별·저장 (툴킷 독립).
//!
//! Delphi 원본 `LumiMD.Document.pas`(`TMdDocument`)를 옮겼다. 화면을 모른다 — 저장 여부 묻기는 호출자 몫이다.
//!
//! 원본에서 가져온 규칙(어기면 안 되는 것):
//! - 본문은 **늘 LF** 로 들고 있고, 디스크에 쓸 때만 되돌린다(열자마자 「수정됨」이 뜨지 않게 기준값도 정규화).
//! - 연 파일의 **BOM·줄 끝을 기억했다가 그대로 돌려놓는다**(남이 준 파일을 한 글자 고쳐도 diff 가 전체로 번지지 않게).
//!   새 문서는 CRLF(윈도우 관례). 설정으로 항상/절대 선택 가능.
//! - 문서에는 **탭을 들이지 않는다**: 읽을 때 칸 단위로 공백으로 편다(한글 2칸).
//! - 인코딩 판별 차례: BOM(UTF-8·UTF-16) → UTF-8 로 온전히 풀리나 → 아니면 CP949. 변환해 들인 문서는 손상이 아니다.
//! - UTF-8 인데 깨진 바이트가 섞인 파일(UTF-16 인데 짝이 맞지 않는 파일도)은 **손상**: 그 파일에 저장하면 원본 바이트가 사라지므로
//!   **원본 경로로의 저장**을 막는다. 다른 경로로의 저장은 허락한다(2026-11-15, docs/94 H2 — 대체 문자로 굳은 사본이 생기고 원본은 그대로).
//! - 줄 끝이 섞인 파일(CRLF + LF)은 저장할 때 **많은 쪽**으로 통일된다([`Document::mixed_eol`] — 셸이 열 때 알린다).
//! - [`MAX_OPEN_BYTES`] 를 넘는 파일은 열지 않는다(읽기 전에 크기만 본다).
//! - 저장은 원자적이고, 성공한 뒤에만 기준값을 옮긴다(실패하면 다음 종료에서 다시 묻는다).
//!
//! 아직 옮기지 않은 것(원본에 있음): 텍스트팩/폴더 묶음 문서, URL 문서.

pub mod format;
mod plan;
pub mod scan;
mod stamp;

pub use plan::{SavePlan, Written};

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use unicode_width::UnicodeWidthChar;

/// 열 수 있는 가장 큰 파일(바이트). 넘으면 읽지 않고 거절한다([`std::io::ErrorKind::FileTooLarge`]).
///
/// 근거: 큰 문서 처리(구문 창·구간 보기·배경 저장)의 문턱이 2 MiB(`BIG_DOC_MIN_BYTES`)이고 그 길로 수십 MB 문서까지 확인했다.
/// 탭 하나가 글 사본을 3~5벌 쥐므로(기준값·편집기 로프·미리보기) 256 MiB(문턱의 128배) 문서면 1 GB 남짓이다 — 그 위는 메모리
/// 부족으로 앱이 끝날 수 있다(1~2 GB 로그 파일을 실수로 여는 경우).
pub const MAX_OPEN_BYTES: u64 = 256 << 20;

/// 문서의 출처.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source {
    /// 아직 파일이 아닌 새 문서.
    #[default]
    New,
    File,
}

/// 저장할 때 BOM 을 어떻게 할지(원본 `MD_BOM_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BomPolicy {
    /// 연 파일을 따른다(기본).
    #[default]
    Keep,
    Never,
    Always,
}

/// 저장할 때 줄 끝을 어떻게 할지(원본 `MD_EOL_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EolPolicy {
    /// 연 파일을 따른다(새 문서는 CRLF).
    #[default]
    Keep,
    Crlf,
    Lf,
}

/// 문서 설정(앱 설정에서 온다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub save_bom: BomPolicy,
    pub save_eol: EolPolicy,
    /// 탭을 펴는 폭(편집기 탭 폭과 같아야 한다).
    pub tab_width: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { save_bom: BomPolicy::Keep, save_eol: EolPolicy::Keep, tab_width: 4 }
    }
}

/// 디스크 파일의 표식: 바뀌었는지 견주는 데만 쓴다(내용은 읽지 않는다).
///
/// 놓치는 경우: 크기·시각이 같게 되돌려 놓은 편집. 그런 파일은 사용자가 「다시 불러오기」로 부른다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DiskStamp {
    pub exists: bool,
    pub time: Option<SystemTime>,
    pub size: u64,
}

impl DiskStamp {
    /// 파일의 표식을 읽는다. 없거나 읽지 못하면 `exists == false`(예외를 삼킨다: 다른 프로그램이 쓰는 중일 수 있다).
    pub fn of(path: &Path) -> Self {
        match std::fs::metadata(path) {
            Ok(m) => Self { exists: true, time: m.modified().ok(), size: m.len() },
            Err(_) => Self::default(),
        }
    }
}

/// 읽은 바이트를 푼 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    /// UTF-8 BOM 이 있었나(있던 것만 저장 때 다시 붙인다).
    pub has_utf8_bom: bool,
    /// UTF-8 이 아니어서 변환했다면 그 인코딩 이름.
    pub converted_from: Option<&'static str>,
    /// 풀 수 없는 바이트가 있었다(대체 문자로 남김) — 원본 경로로의 저장을 막는다.
    pub damaged: bool,
}

/// 바이트를 인코딩을 판별해 글자로 푼다(원본 `MdDecodeBytes`).
///
/// 판별 차례: ① BOM(UTF-8 · UTF-16 LE/BE) ② BOM 이 없으면 UTF-8 로 온전히 풀리는가 ③ 아니면 CP949.
/// UTF-8 검사를 먼저 하지 않으면 UTF-8 문서가 CP949 로 읽혀 조용히 깨진다(CP949 는 아무 바이트나 받는다).
pub fn decode_bytes(bytes: &[u8]) -> Decoded {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return match std::str::from_utf8(rest) {
            Ok(s) => Decoded { text: s.to_string(), has_utf8_bom: true, converted_from: None, damaged: false },
            Err(_) => Decoded { text: String::from_utf8_lossy(rest).into_owned(), has_utf8_bom: true, converted_from: None, damaged: true },
        };
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        // 짝이 맞지 않는 대리 문자·홀수 바이트는 대체 문자가 된다 — 그대로 저장하면 원본이 사라지므로 손상으로 표시한다
        let (s, bad) = encoding_rs::UTF_16LE.decode_without_bom_handling(rest);
        return Decoded { text: s.into_owned(), has_utf8_bom: false, converted_from: Some("UTF-16 LE"), damaged: bad };
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let (s, bad) = encoding_rs::UTF_16BE.decode_without_bom_handling(rest);
        return Decoded { text: s.into_owned(), has_utf8_bom: false, converted_from: Some("UTF-16 BE"), damaged: bad };
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Decoded { text: s.to_string(), has_utf8_bom: false, converted_from: None, damaged: false },
        Err(_) => {
            // 한국어 환경의 옛 문서: CP949(encoding_rs 의 EUC-KR 이 windows-949). 변환은 바이트를 잃지 않으므로 손상이 아니다.
            let (s, _, had_errors) = encoding_rs::EUC_KR.decode(bytes);
            if had_errors {
                // CP949 로도 못 풀면 UTF-8 로 읽되 손상으로 표시해 원본 경로로의 저장을 막는다
                Decoded { text: String::from_utf8_lossy(bytes).into_owned(), has_utf8_bom: false, converted_from: None, damaged: true }
            } else {
                Decoded { text: s.into_owned(), has_utf8_bom: false, converted_from: Some("CP949"), damaged: false }
            }
        }
    }
}

/// 줄 끝 세기: (CRLF 수, 홀로 선 LF 수). 홀로 선 CR(옛 맥)은 세지 않는다.
pub fn count_eols(s: &str) -> (usize, usize) {
    let b = s.as_bytes();
    let (mut crlf, mut lf) = (0, 0);
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' {
            if i > 0 && b[i - 1] == b'\r' {
                crlf += 1;
            } else {
                lf += 1;
            }
        }
    }
    (crlf, lf)
}

/// 같은 파일을 가리키는 경로인가(Windows 는 대소문자를 가리지 않는다. 둘 다 있으면 풀어 낸 실제 경로로도 견준다 — 바로가기·짧은 이름).
fn same_target(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| {
        let s = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    n(a) == n(b) || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// 개행을 전부 LF 하나로 맞춘다(CR·CRLF 가 남지 않는다). CR 이 없으면 받은 것을 그대로 돌려준다.
///
/// 이 규칙의 유일한 사본이다: 파일에서 읽은 글과 편집기가 돌려준 글이 같은 모양이어야 「열자마자 수정됨」이 되지 않는다.
pub fn normalize_to_lf(s: &str) -> String {
    if !s.contains('\r') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

/// 탭을 탭 자리(칸)까지의 공백으로 편다. 줄바꿈은 LF 여야 한다. 칸은 한글을 두 칸으로 센다.
///
/// 줄마다 센다(줄바꿈에서 칸을 0 으로 되돌린다). 반환: (편 글, 편 탭 수). `first_prefix`는 첫 줄 앞에 이미 놓인 글
/// (붙여넣기의 캐럿 앞 글자)로, 탭 자리를 캐럿이 있던 칸에서 센다.
pub fn expand_tabs(text: &str, tab_width: usize, first_prefix: &str) -> (String, usize) {
    if !text.contains('\t') {
        return (text.to_string(), 0);
    }
    let width = tab_width.max(1);
    let mut count = 0;
    let mut out = String::with_capacity(text.len() + 16);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if !line.contains('\t') {
            out.push_str(line);
            continue;
        }
        let mut col = if i == 0 { display_width(first_prefix) } else { 0 };
        for ch in line.chars() {
            if ch == '\t' {
                count += 1;
                let pad = width - col % width;
                out.extend(std::iter::repeat_n(' ', pad));
                col += pad;
            } else {
                out.push(ch);
                col += ch.width().unwrap_or(0);
            }
        }
    }
    (out, count)
}

fn display_width(s: &str) -> usize {
    // 앞글자의 탭은 이미 펴져 있다(읽을 때 폈다). 마지막 줄 바꿈 뒤부터 센다.
    s.rsplit('\n').next().unwrap_or("").chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// 글자 수가 상한을 넘으면 **가운데**를 `…` 로 줄인다(탭 캡션·최근 파일 목록용: 확장자가 사라지면 안 된다).
/// `max < 5` 면 줄이지 않는다.
pub fn elide_middle(value: &str, max: usize) -> String {
    let chars: Vec<char> = value.chars().collect();
    if max < 5 || chars.len() <= max {
        return value.to_string();
    }
    let keep = max - 1;
    let tail = keep / 2;
    let head = keep - tail;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

/// 문서 오류.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// 읽지 못한 바이트가 있던 문서는 **그 파일에** 저장하지 않는다(대체 문자가 굳어 원본 바이트가 영영 사라진다).
    Damaged,
    /// 파일 문서가 아닌데 경로 없이 저장을 요청했다.
    NoPath,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Damaged => f.write_str("damaged utf-8"),
            Self::NoPath => f.write_str("no path"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// 마크다운 문서 하나의 상태.
#[derive(Debug, Default)]
pub struct Document {
    /// 마지막으로 디스크와 맞춘 본문(LF). 지금 값과 견주어 수정 여부를 판정한다.
    // 같은 글이면 한 벌만 갖는다(열자마자 본문과 기준값이 같다 — 100 MB 문서에서 100 MB 를 아낀다, 2026-11-18)
    baseline: std::sync::Arc<str>,
    text: std::sync::Arc<str>,
    path: Option<PathBuf>,
    source: Source,
    has_bom: bool,
    used_crlf: bool,
    read_damaged: bool,
    /// 연 파일에 CRLF 와 LF 가 섞여 있었다(저장하면 많은 쪽 — `used_crlf` — 으로 통일된다).
    mixed_eol: bool,
    converted_from: Option<&'static str>,
    /// 「UTF-8 로 바뀌어 저장됨」 알림: 저장이 성공해 원래 인코딩이 UTF-8 로 바뀐 뒤 셸이 가져갈 원래 인코딩 이름.
    utf8_notice_due: Option<&'static str>,
    /// 그 알림을 이 문서에서 이미 냈다(문서 = 탭 하나 — 다시 열면 새 문서라 다시 알린다).
    utf8_noticed: bool,
    expanded_tabs: usize,
    stamp: DiskStamp,
    suggested_name: String,
}

impl Document {
    /// 빈 새 문서.
    pub fn new() -> Self {
        Self::default()
    }

    /// 파일을 연다. 읽기에 성공한 뒤에야 상태를 옮긴다(다시 불러오기가 실패해도 지금 문서는 그대로다).
    pub fn open(path: &Path, opts: &Options) -> Result<Self, Error> {
        Self::open_capped(path, opts, MAX_OPEN_BYTES)
    }

    /// [`Self::open`] — 크기 상한을 받는다(시험이 작은 상한으로 부른다).
    pub fn open_capped(path: &Path, opts: &Options, max_bytes: u64) -> Result<Self, Error> {
        // 읽기 전에 크기만 본다: 너무 큰 파일(실수로 고른 로그·덤프)은 메모리에 올리지 않는다
        let size = std::fs::metadata(path)?.len();
        if size > max_bytes {
            return Err(Error::Io(io::Error::new(io::ErrorKind::FileTooLarge, format!("{size} bytes > {max_bytes}"))));
        }
        let bytes = std::fs::read(path)?;
        // 가장 흔한 경우(BOM 없는 UTF-8, 줄 끝 LF 만)는 바이트를 문자열로 그대로 옮긴다 — 복사가 없다. 100 MB 문서를 열 때
        // 바이트·해독본·정규화본이 겹쳐 300 MB 가 더 필요했다(2026-11-18 측정).
        let fast = !bytes.starts_with(&[0xEF, 0xBB, 0xBF]) && !bytes.contains(&13u8) && std::str::from_utf8(&bytes).is_ok();
        let (decoded, fast_lf) = if fast {
            (Decoded { text: String::from_utf8(bytes).unwrap_or_default(), has_utf8_bom: false, converted_from: None, damaged: false }, true)
        } else {
            (decode_bytes(&bytes), false)
        };
        // 원본의 줄 끝은 정규화하기 전에 잰다(저장 때 그대로 돌려놓기 위해). 섞여 있으면 많은 쪽을 따른다(같으면 CRLF) —
        // 예전에는 CRLF 가 하나라도 있으면 전부 CRLF 로 썼다(LF 파일에 CRLF 한 줄이 섞이면 저장 한 번에 모든 줄이 바뀌었다)
        let (crlf, lf) = if fast_lf { (0, 1) } else { count_eols(&decoded.text) };
        let used_crlf = crlf > 0 && crlf >= lf;
        let mixed_eol = crlf > 0 && lf > 0;
        // 정규화한 값(줄 끝만 LF 로)을 기준으로 삼는다. **탭 문자는 그대로 둔다**(2026-11-11 사용자 결정): 마크다운 규격은 탭을
        // 들여쓰기를 해석할 때만 4칸 탭 자리로 셀 뿐 글을 바꾸지 않는다. 예전에는 원본 Delphi 앱처럼 열 때 공백으로 폈는데,
        // 열고 저장만 해도 코드 블록 안의 탭(Makefile)·탭으로 나눈 글이 바뀌었다. Tab 키는 편집기가 공백으로 넣는다(`tab_width`).
        let _ = opts;
        let (baseline, tabs): (std::sync::Arc<str>, usize) = (if fast_lf { std::sync::Arc::from(decoded.text) } else { std::sync::Arc::from(normalize_to_lf(&decoded.text)) }, 0);
        Ok(Self {
            text: baseline.clone(),
            baseline,
            path: Some(path.to_path_buf()),
            source: Source::File,
            has_bom: decoded.has_utf8_bom,
            used_crlf,
            read_damaged: decoded.damaged,
            mixed_eol,
            converted_from: decoded.converted_from,
            utf8_notice_due: None,
            utf8_noticed: false,
            expanded_tabs: tabs,
            // 읽은 직후에 뜬다: 읽기 전에 뜨면 그 사이의 쓰기를 「내가 읽은 것」으로 착각한다
            stamp: DiskStamp::of(path),
            suggested_name: String::new(),
        })
    }

    /// 디스크에서 다시 읽는다. 실패하면 지금 상태를 그대로 둔다(편집 중인 본문을 빈 것으로 갈아 끼우면 안 된다).
    pub fn reload(&mut self, opts: &Options) -> Result<(), Error> {
        let path = self.path.clone().ok_or(Error::NoPath)?;
        *self = Self::open(&path, opts)?;
        Ok(())
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// 본문을 바꾼다(편집기가 돌려준 글). 줄 끝은 호출자가 LF 로 맞춰 넘긴다 — 여기서 정규화하지 않는다
    /// (`raw_text`를 그대로 넣어 되쓰는 처리가 무력해지지 않도록).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = std::sync::Arc::from(text.into());
    }

    pub fn is_dirty(&self) -> bool {
        !std::sync::Arc::ptr_eq(&self.text, &self.baseline) && self.text != self.baseline
    }

    /// 마지막으로 디스크와 맞춘 본문(LF). 편집기가 정본인 화면은 이것과 편집기 글을 견주어 수정 여부를 판정한다.
    pub fn baseline(&self) -> &str {
        &self.baseline
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn source(&self) -> Source {
        self.source
    }

    pub fn has_bom(&self) -> bool {
        self.has_bom
    }

    pub fn used_crlf(&self) -> bool {
        self.used_crlf
    }

    /// 변환해 들였고 **아직 디스크 파일이 그 인코딩이면** 원래 인코딩(저장하면 UTF-8 로 나간다: 셸이 알린다).
    /// 저장에 성공하면 비어 UTF-8 로 보인다(파일이 실제로 UTF-8 이 되었다).
    pub fn converted_from(&self) -> Option<&'static str> {
        self.converted_from
    }

    /// 저장이 이 문서를 처음으로 UTF-8 로 바꿔 썼다면 그 원래 인코딩 이름(한 번만 — 꺼내면 비고, 같은 문서에서 다시 생기지 않는다).
    ///
    /// 저장은 늘 UTF-8 로 쓴다([`SavePlan::encode`]). 그래서 「UTF-8 이 아닌 인코딩(CP949·UTF-16)으로 열린 문서가 저장에 성공했다」가
    /// 곧 「바뀌었다」이다 — UTF-8(BOM 유무)·손상된 UTF-8 은 [`Decoded::converted_from`] 이 비어 대상이 아니다. 셸이 저장 뒤에 꺼내 알린다.
    pub fn take_utf8_notice(&mut self) -> Option<&'static str> {
        self.utf8_notice_due.take()
    }

    /// 열 때 공백으로 편 탭의 수 — 이제 늘 0(탭을 펴지 않는다).
    pub fn expanded_tabs(&self) -> usize {
        self.expanded_tabs
    }

    /// 읽지 못한 바이트가 있어 원본 경로로의 저장을 막는 문서인가(다른 경로로 저장하면 풀린다).
    pub fn read_damaged(&self) -> bool {
        self.read_damaged
    }

    /// 연 파일에 CRLF 와 LF 가 섞여 있었나(저장하면 [`Self::used_crlf`] 쪽으로 통일된다. 한 번 저장하면 풀린다).
    pub fn mixed_eol(&self) -> bool {
        self.mixed_eol
    }

    /// `path` 가 이 문서의 파일인가(손상 문서의 저장 거절 판정).
    pub fn is_own_path(&self, path: &Path) -> bool {
        self.source == Source::File && self.path.as_deref().is_some_and(|p| same_target(p, path))
    }

    pub fn set_suggested_name(&mut self, name: impl Into<String>) {
        self.suggested_name = name.into();
    }

    /// 탭에 쓸 이름: 파일 이름, 새 문서는 제안 이름(없으면 `fallback`).
    pub fn display_name(&self, fallback: &str) -> String {
        match (&self.source, &self.path) {
            (Source::File, Some(p)) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            _ if !self.suggested_name.is_empty() => self.suggested_name.clone(),
            _ => fallback.to_string(),
        }
    }

    /// 디스크 파일이 우리가 마지막으로 맞춘 뒤 바뀌었는가(파일 문서만).
    pub fn disk_changed(&self) -> bool {
        match (&self.source, &self.path) {
            (Source::File, Some(p)) => self.stamp_differs(&DiskStamp::of(p)),
            _ => false,
        }
    }

    pub fn stamp_differs(&self, now: &DiskStamp) -> bool {
        self.stamp != *now
    }

    /// 디스크에 쓸 글: BOM·줄 끝은 설정이 정하고, 기본은 연 파일을 따른다. 새 문서는 CRLF.
    pub fn disk_text(&self, text: &str, opts: &Options) -> (String, bool, bool) {
        let bom = match opts.save_bom {
            BomPolicy::Never => false,
            BomPolicy::Always => true,
            BomPolicy::Keep => self.has_bom,
        };
        let crlf = match opts.save_eol {
            EolPolicy::Crlf => true,
            EolPolicy::Lf => false,
            EolPolicy::Keep => self.used_crlf || self.source != Source::File,
        };
        let out = if crlf { text.replace('\n', "\r\n") } else { text.to_string() };
        (out, bom, crlf)
    }

    /// 디스크에 쓸 바이트(BOM 포함).
    pub fn disk_bytes(&self, opts: &Options) -> Vec<u8> {
        let (text, bom, _) = self.disk_text(&self.text, opts);
        let mut bytes = Vec::with_capacity(text.len() + 3);
        if bom {
            bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        bytes.extend_from_slice(text.as_bytes());
        bytes
    }

    /// 지금 경로에 저장한다(파일 문서만).
    pub fn save(&mut self, opts: &Options) -> Result<(), Error> {
        let path = self.path.clone().filter(|_| self.source == Source::File).ok_or(Error::NoPath)?;
        self.save_as(&path, opts)
    }

    /// 다른 이름으로 저장한다. 저장 경로를 하나로 모았다(저장 뒤 처리를 붙일 자리가 여기 한 곳).
    ///
    /// 실패하면 기준값을 옮기지 않는다(다음 종료에서 다시 묻는다). 성공하면 표식을 다시 떠서
    /// 우리가 쓴 것을 「바깥 변경」으로 읽지 않게 한다(감시가 자기 그림자를 쫓지 않도록).
    pub fn save_as(&mut self, path: &Path, opts: &Options) -> Result<(), Error> {
        // 정하기 → 쓰기 → 반영하기(`plan.rs` — 큰 문서는 쓰기만 배경 스레드에서 같은 단계를 밟는다)
        let plan = self.plan_save(path, opts)?;
        let written = plan.write(self.text.to_string())?;
        // 이제 디스크의 꼴이 기준이다(새 문서 = CRLF 로 쓴 뒤 「keep」이 LF 로 바뀌던 결함, UI 시험 save_close_and_reopen)
        self.finish_save(&plan, written);
        Ok(())
    }

    /// 파일이 옮겨졌을 때 경로만 따라간다(파일 문서만).
    pub fn renamed(&mut self, new_path: &Path) {
        if self.source == Source::File {
            self.path = Some(new_path.to_path_buf());
            self.stamp = DiskStamp::of(new_path);
        }
    }
}

#[cfg(test)]
mod tests;
