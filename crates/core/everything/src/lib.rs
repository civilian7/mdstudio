//! voidtools **Everything** 색인을 IPC(WM_COPYDATA `Everything_IPC`)로 묻는 툴킷 독립 크레이트(docs/44-everything-ipc.md).
//!
//! SDK DLL(`Everything64.dll`)을 쓰지 않는다 — 델파이 `delphilite/EverythingSDK`(MPL-2.0)의 순수 IPC 구현을 Rust 로 옮겼다.
//! 배포물이 없고, 사용자 PC 에 Everything 이 돌고 있느냐만 남는다(델파이 쪽 얼굴 `SCEverything.TSCEverything`을 명세로 삼음).
//!
//! | 파일 | 라이선스 | 내용 |
//! |---|---|---|
//! | [`ipc`] (`ipc.rs`) | **MPL-2.0**(파생물) | 프로토콜 상수, 질의·응답 바이트 인코딩·디코딩(모든 OS, 단위 시험) |
//! | `win.rs` | **MPL-2.0**(파생물) | 숨은 응답 창 + WM_COPYDATA 주고받기, 기한·취소. **unsafe 는 모두 여기** |
//! | `lib.rs`(이 파일) | MIT OR Apache-2.0 | 우리 쪽 얼굴: [`Client`]·[`Query`]·[`Item`]·[`Status`] |
//! | `fake.rs` | MIT OR Apache-2.0 | **시험용** 가짜 Everything 창(Windows, 숨긴 공개 모듈 — 이 크레이트·`lumi-filesearch` 시험이 쓴다, 시험 전용 unsafe) |
//! | [`settings`] (`settings.rs`) | MIT OR Apache-2.0 | 색인 설정 파일(`Everything.ini`) 읽기 — 제외 규칙 알아채기([`Client::settings`]) |
//! | `proc.rs` | MIT OR Apache-2.0 | 알림 창을 가진 프로세스의 실행 파일 경로(설정 파일 찾기, Windows unsafe) |
//!
//! MPL 은 **파일 단위** 카피레프트라 두 파일만 MPL 이고, 이 파일과 앱 코드에는 번지지 않는다. 두 파일을 고쳐 배포하면 그 파일의
//! 소스를 받는 사람이 구할 수 있게 해야 한다.
//!
//! **없거나 꺼져 있는 것은 정상 경로다**(델파이 명세 그대로): [`Client::status`]가 `NotRunning`이고 [`Client::search`]는
//! [`Error::NotRunning`]을 돌려줄 뿐 패닉하지 않는다 — 부르는 쪽은 제 힘으로 훑는 길로 물러서면 된다. 부팅 직후에는 돌고 있어도
//! 색인이 아직일 수 있다(`Status::Loading`). Windows 가 아니면 늘 `Unsupported`.
//!
//! 질의는 그 스레드에 숨은 창을 만들고 메시지를 꺼내며 기다리므로 **UI 스레드가 아닌 일꾼 스레드**에서 부른다.

#[cfg(windows)]
#[doc(hidden)]
pub mod fake;
pub mod ipc;
#[cfg(windows)]
mod proc;
pub mod settings;
#[cfg(windows)]
mod win;

use std::path::PathBuf;

pub use settings::{NtfsVolume, Settings};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Everything 판.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub revision: u32,
    pub build: u32,
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.major, self.minor, self.revision, self.build)
    }
}

impl Version {
    /// 질의 2(`EVERYTHING_IPC_COPYDATA_QUERY2`)를 받는 판인가(1.4.1 이상).
    pub fn supports_query2(&self) -> bool {
        (self.major, self.minor, self.revision) >= (1, 4, 1)
    }
}

/// 지금 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Windows 가 아니다.
    Unsupported,
    /// 알림 창이 없다(설치 안 됨 또는 꺼져 있음 — 포터블 판은 설치 흔적이 없으므로 둘을 가르지 않는다).
    NotRunning,
    /// 닿지만 색인이 아직 안 올라왔다.
    Loading(Version),
    /// 닿고 색인도 올라왔다. 이때만 검색이 결과를 낸다.
    Ready(Version),
}

impl Status {
    pub fn is_ready(&self) -> bool {
        matches!(self, Status::Ready(_))
    }
}

/// 결과 차례.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// 이름 오름차순 — Everything 이 늘 빠른 차례(권장).
    #[default]
    NameAsc,
    NameDesc,
    PathAsc,
    PathDesc,
    SizeAsc,
    SizeDesc,
    ModifiedAsc,
    ModifiedDesc,
}

impl Sort {
    fn code(self) -> u32 {
        use ipc::*;
        match self {
            Sort::NameAsc => EVERYTHING_IPC_SORT_NAME_ASCENDING,
            Sort::NameDesc => EVERYTHING_IPC_SORT_NAME_DESCENDING,
            Sort::PathAsc => EVERYTHING_IPC_SORT_PATH_ASCENDING,
            Sort::PathDesc => EVERYTHING_IPC_SORT_PATH_DESCENDING,
            Sort::SizeAsc => EVERYTHING_IPC_SORT_SIZE_ASCENDING,
            Sort::SizeDesc => EVERYTHING_IPC_SORT_SIZE_DESCENDING,
            Sort::ModifiedAsc => EVERYTHING_IPC_SORT_DATE_MODIFIED_ASCENDING,
            Sort::ModifiedDesc => EVERYTHING_IPC_SORT_DATE_MODIFIED_DESCENDING,
        }
    }
}

/// 이름·경로 말고 더 받을 칸.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fields {
    pub size: bool,
    pub modified: bool,
    pub attributes: bool,
}

impl Default for Fields {
    fn default() -> Self {
        Self { size: true, modified: true, attributes: true }
    }
}

/// 질의.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    /// Everything 질의문 그대로(와일드카드·`ext:`·`parent:` 같은 문법). 글자 그대로 찾으려면 [`quote`]로 감싼다.
    pub text: String,
    pub match_case: bool,
    pub whole_word: bool,
    /// 경로까지 견준다(기본은 이름만 — 단, 질의 글에 `\`가 있으면 Everything 이 그 낱말은 경로로 본다).
    pub match_path: bool,
    pub regex: bool,
    pub sort: Sort,
    /// 이 차례부터 받는다(쪽 나누기).
    pub offset: u32,
    /// 최대 개수. `None` = 모두(큰 색인에서는 피할 것).
    pub max_results: Option<u32>,
    pub fields: Fields,
}

/// 결과 한 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// 이름만.
    pub name: String,
    /// 전체 경로(담긴 폴더 + 이름).
    pub path: PathBuf,
    /// 바이트. 모르면(폴더·색인에 없음) `None`.
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
    /// Windows 파일 특성(`FILE_ATTRIBUTE_*`). 요청하지 않았으면 `None`.
    pub attributes: Option<u32>,
    pub is_folder: bool,
    /// 드라이브·루트.
    pub is_root: bool,
}

/// 질의 결과(한 쪽).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    /// 찾은 전체 수(이 쪽 밖까지).
    pub total: u32,
    /// 이 쪽의 첫 항목 차례.
    pub offset: u32,
    pub items: Vec<Item>,
}

/// 실패. **결과 0건은 실패가 아니다**(`Ok` + 빈 목록).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Windows 가 아니다.
    Unsupported,
    /// Everything 이 돌고 있지 않다.
    NotRunning,
    /// Everything 이 질의를 받지 않았다(1.4.1 미만, 또는 IPC 거절).
    Rejected,
    /// 기한 안에 응답이 없었다.
    Timeout,
    /// 부르는 쪽이 취소했다.
    Cancelled,
    /// 응답 바이트가 틀렸다.
    BadReply(String),
    /// 응답 창을 만들지 못했다(OS 오류 번호).
    Window(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unsupported => f.write_str("Everything 은 Windows 에서만 쓸 수 있습니다"),
            Error::NotRunning => f.write_str("Everything 이 실행 중이 아닙니다"),
            Error::Rejected => f.write_str("Everything 이 질의를 받지 않았습니다(1.4.1 이상 필요)"),
            Error::Timeout => f.write_str("Everything 응답 시간 초과"),
            Error::Cancelled => f.write_str("취소됨"),
            Error::BadReply(s) => write!(f, "Everything 응답이 올바르지 않습니다: {s}"),
            Error::Window(code) => write!(f, "응답 창을 만들지 못했습니다(오류 {code})"),
        }
    }
}

impl std::error::Error for Error {}

/// 글자 그대로 찾을 낱말을 Everything 질의문으로 감싼다(`"…"`). 안에 `"`가 있으면 감쌀 수 없어 `None`.
pub fn quote(text: &str) -> Option<String> {
    (!text.contains('"')).then(|| format!("\"{text}\""))
}

/// FILETIME(1601-01-01 부터 100ns) → 시각. 0·최댓값(모름)은 `None`.
pub fn filetime_to_system(ft: u64) -> Option<SystemTime> {
    const UNIX_AT: u64 = 116_444_736_000_000_000;
    if ft == 0 || ft == u64::MAX {
        return None;
    }
    if ft >= UNIX_AT {
        let d = ft - UNIX_AT;
        UNIX_EPOCH.checked_add(Duration::new(d / 10_000_000, ((d % 10_000_000) * 100) as u32))
    } else {
        let d = UNIX_AT - ft;
        UNIX_EPOCH.checked_sub(Duration::new(d / 10_000_000, ((d % 10_000_000) * 100) as u32))
    }
}

fn item_from_raw(raw: ipc::RawItem) -> Item {
    let name = raw.name.unwrap_or_default();
    let path = match (raw.full_path, raw.path.as_deref()) {
        (Some(full), _) if !full.is_empty() => PathBuf::from(full),
        (_, Some(dir)) if !dir.is_empty() => PathBuf::from(dir).join(&name),
        _ => PathBuf::from(&name),
    };
    Item {
        name,
        path,
        size: raw.size.and_then(|s| u64::try_from(s).ok()),
        modified: raw.date_modified.and_then(filetime_to_system),
        attributes: raw.attributes,
        is_folder: raw.flags & ipc::EVERYTHING_IPC_FOLDER != 0,
        is_root: raw.flags & ipc::EVERYTHING_IPC_ROOT != 0,
    }
}

/// 질의를 바이트 머리로 바꾼다(응답 창·번호는 보낼 때 채운다).
pub fn query_header(q: &Query) -> ipc::Query2 {
    let mut flags = 0;
    if q.match_case {
        flags |= ipc::EVERYTHING_IPC_MATCHCASE;
    }
    if q.whole_word {
        flags |= ipc::EVERYTHING_IPC_MATCHWHOLEWORD;
    }
    if q.match_path {
        flags |= ipc::EVERYTHING_IPC_MATCHPATH;
    }
    if q.regex {
        flags |= ipc::EVERYTHING_IPC_REGEX;
    }
    let mut request = ipc::REQUEST_NAME | ipc::REQUEST_PATH;
    if q.fields.size {
        request |= ipc::REQUEST_SIZE;
    }
    if q.fields.modified {
        request |= ipc::REQUEST_DATE_MODIFIED;
    }
    if q.fields.attributes {
        request |= ipc::REQUEST_ATTRIBUTES;
    }
    ipc::Query2 {
        reply_hwnd: 0,
        reply_copydata_message: 0,
        search_flags: flags,
        offset: q.offset,
        max_results: q.max_results.unwrap_or(ipc::EVERYTHING_IPC_ALLRESULTS),
        request_flags: request,
        sort_type: q.sort.code(),
    }
}

/// 응답 바이트 → 결과.
pub fn decode_results(bytes: &[u8]) -> Result<Results, Error> {
    let raw = ipc::decode_list2(bytes).map_err(|e| Error::BadReply(e.0))?;
    Ok(Results { total: raw.total, offset: raw.offset, items: raw.items.into_iter().map(item_from_raw).collect() })
}

static NEXT_REPLY: AtomicU32 = AtomicU32::new(0x4C55_0001);

/// Everything 에 묻는 손잡이. 값싸게 만들 수 있고 상태가 없다 — **상태를 기억해 두지 말고 부를 때마다 물을 것**
/// (사용자가 도중에 Everything 을 껐다 켤 수 있다).
#[derive(Clone, Debug)]
pub struct Client {
    classes: Vec<String>,
    timeout: Duration,
    /// 설정 파일을 정해 줬으면 그것(시험), 아니면 돌고 있는 Everything 의 것을 찾는다.
    settings_file: Option<PathBuf>,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            classes: vec![ipc::EVERYTHING_IPC_WNDCLASS.to_string(), ipc::EVERYTHING_IPC_WNDCLASS_15A.to_string()],
            timeout: Duration::from_secs(5),
            settings_file: None,
        }
    }
}

impl Client {
    pub fn new() -> Self {
        Self::default()
    }

    /// 알림 창 클래스 이름을 바꾼다(시험의 가짜 Everything 용).
    pub fn with_window_classes(classes: Vec<String>) -> Self {
        Self { classes, ..Self::default() }
    }

    /// 질의 하나의 기한(기본 5초). 값 묻기는 이것과 1초 중 짧은 쪽.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// 색인 설정 파일을 정해 준다(시험의 가짜 Everything — 가짜 창의 프로세스는 시험 실행 파일이라 설정 파일이 없다).
    pub fn with_settings_file(mut self, path: PathBuf) -> Self {
        self.settings_file = Some(path);
        self
    }

    /// 돌고 있는 Everything 의 색인 설정(제외 규칙). 찾지 못하거나 읽지 못하면 `None`(모름 — 부르는 쪽은 의심해야 한다).
    /// 부를 때마다 파일을 다시 읽는다(Everything 이 설정을 바꿨을 수 있다). 한계는 [`settings`] 머리 설명.
    pub fn settings(&self) -> Option<Settings> {
        if let Some(p) = &self.settings_file {
            return settings::read_file(p);
        }
        #[cfg(windows)]
        {
            let (class, exe) = proc::owner_exe(&self.classes)?;
            let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
            let read = |p: &std::path::Path| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
            let name = settings::ini_name(class == ipc::EVERYTHING_IPC_WNDCLASS_15A);
            let path = settings::resolve_ini(exe.parent()?, name, appdata.as_deref(), &read)?;
            settings::read_file(&path)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// 돌고 있으면 판.
    pub fn version(&self) -> Option<Version> {
        #[cfg(windows)]
        {
            let target = win::find(&self.classes)?;
            let t = self.timeout.min(Duration::from_secs(1));
            let get = |w| win::ask(target, w, 0, t).map(|v| v as u32);
            Some(Version {
                major: get(ipc::EVERYTHING_IPC_GET_MAJOR_VERSION)?,
                minor: get(ipc::EVERYTHING_IPC_GET_MINOR_VERSION)?,
                revision: get(ipc::EVERYTHING_IPC_GET_REVISION)?,
                build: get(ipc::EVERYTHING_IPC_GET_BUILD_NUMBER)?,
            })
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// 지금 상태(설치·실행·색인).
    pub fn status(&self) -> Status {
        #[cfg(windows)]
        {
            let Some(version) = self.version() else { return Status::NotRunning };
            let Some(target) = win::find(&self.classes) else { return Status::NotRunning };
            let t = self.timeout.min(Duration::from_secs(1));
            match win::ask(target, ipc::EVERYTHING_IPC_IS_DB_LOADED, 0, t) {
                Some(0) => Status::Loading(version),
                Some(_) => Status::Ready(version),
                None => Status::NotRunning,
            }
        }
        #[cfg(not(windows))]
        {
            Status::Unsupported
        }
    }

    /// 드라이브(`'C'`)가 NTFS 색인에 있는가. 닿지 않으면 `None`.
    pub fn is_drive_indexed(&self, drive: char) -> Option<bool> {
        let letter = drive.to_ascii_uppercase();
        if !letter.is_ascii_uppercase() {
            return Some(false);
        }
        #[cfg(windows)]
        {
            let target = win::find(&self.classes)?;
            let index = (letter as u8 - b'A') as usize;
            win::ask(target, ipc::EVERYTHING_IPC_IS_NTFS_DRIVE_INDEXED, index as isize, self.timeout.min(Duration::from_secs(1))).map(|v| v != 0)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// 질의 하나(한 쪽). `cancel`이 참을 돌려주면 25 ms 안에 [`Error::Cancelled`]로 끝난다.
    pub fn search(&self, query: &Query, cancel: &dyn Fn() -> bool) -> Result<Results, Error> {
        #[cfg(windows)]
        {
            let target = win::find(&self.classes).ok_or(Error::NotRunning)?;
            let reply_id = NEXT_REPLY.fetch_add(1, Ordering::Relaxed);
            let mut head = query_header(query);
            let deadline = std::time::Instant::now() + self.timeout;
            let bytes = win::query(
                target,
                reply_id,
                |reply_hwnd| {
                    head.reply_hwnd = reply_hwnd;
                    head.reply_copydata_message = reply_id;
                    ipc::encode_query2(&head, &query.text)
                },
                deadline,
                cancel,
            )
            .map_err(|e| match e {
                win::WinError::Window(code) => Error::Window(code),
                win::WinError::Rejected => Error::Rejected,
                win::WinError::Gone => Error::NotRunning,
                win::WinError::Timeout => Error::Timeout,
                win::WinError::Cancelled => Error::Cancelled,
            })?;
            decode_results(&bytes)
        }
        #[cfg(not(windows))]
        {
            let _ = (query, cancel, &NEXT_REPLY, Ordering::Relaxed);
            Err(Error::Unsupported)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_header_maps_options_and_fields() {
        let q = Query {
            text: "x".into(),
            match_case: true,
            whole_word: true,
            match_path: true,
            regex: true,
            sort: Sort::PathAsc,
            offset: 7,
            max_results: Some(50),
            fields: Fields { size: true, modified: false, attributes: true },
        };
        let h = query_header(&q);
        assert_eq!(h.search_flags, 0xF);
        assert_eq!(h.sort_type, 3);
        assert_eq!((h.offset, h.max_results), (7, 50));
        assert_eq!(h.request_flags, ipc::REQUEST_NAME | ipc::REQUEST_PATH | ipc::REQUEST_SIZE | ipc::REQUEST_ATTRIBUTES);
        assert_eq!(query_header(&Query::default()).max_results, u32::MAX);
    }

    #[test]
    fn items_join_path_and_convert_size_and_time() {
        let raw = ipc::RawList {
            total: 2,
            request_flags: ipc::REQUEST_NAME | ipc::REQUEST_PATH | ipc::REQUEST_SIZE | ipc::REQUEST_DATE_MODIFIED,
            items: vec![
                ipc::RawItem {
                    name: Some("a.sql".into()),
                    path: Some("C:\\w".into()),
                    size: Some(10),
                    date_modified: Some(116_444_736_000_000_000 + 10_000_000),
                    ..Default::default()
                },
                ipc::RawItem { flags: ipc::EVERYTHING_IPC_FOLDER, name: Some("d".into()), path: Some("C:\\w".into()), size: Some(-1), ..Default::default() },
            ],
            ..Default::default()
        };
        let r = decode_results(&ipc::encode_list2(&raw)).unwrap();
        assert_eq!(r.items[0].path, PathBuf::from("C:\\w").join("a.sql"));
        assert_eq!(r.items[0].size, Some(10));
        assert_eq!(r.items[0].modified, Some(UNIX_EPOCH + Duration::from_secs(1)));
        assert!(r.items[1].is_folder);
        assert_eq!(r.items[1].size, None);
        assert_eq!(r.items[1].modified, None);
    }

    #[test]
    fn quote_and_filetime_edges() {
        assert_eq!(quote("a b").as_deref(), Some("\"a b\""));
        assert_eq!(quote("a\"b"), None);
        assert_eq!(filetime_to_system(0), None);
        assert!(filetime_to_system(1).is_some());
        assert!(Version { major: 1, minor: 4, revision: 1, build: 0 }.supports_query2());
        assert!(!Version { major: 1, minor: 4, revision: 0, build: 999 }.supports_query2());
    }

    #[cfg(not(windows))]
    #[test]
    fn other_os_is_unsupported() {
        assert_eq!(Client::new().status(), Status::Unsupported);
        assert_eq!(Client::new().search(&Query::default(), &|| false), Err(Error::Unsupported));
    }
}
