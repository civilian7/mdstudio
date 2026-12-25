//! MDStudio 창·편집 그룹·링크·찾기의 순수 규칙(툴킷 독립).
//!
//! - [`blockref`] 블록 참조 `#^아이디` 범위·찾기·오리기(원본 `LumiMD.BlockRef`)
//! - [`tree`] 편집 그룹 배치 나무(원본 `LumiMD.GroupTree`)
//! - [`layout`] 세션에 적는 배치(원본 `LumiMD.EditorLayout`)
//! - [`resolve`] 위키링크·상대 링크·앵커 해석, 캐럿 아래 링크(원본 `LumiMD.LinkResolve`·`LinkScan`)
//! - [`os_open`] 로컬 파일을 OS 로 열어도 되는지(바깥·UNC·실행 파일 거르기, docs/93)
//! - [`query`] 검색 연산자 `path:`·`file:`·`line:`·`-제외`(원본 `LumiMD.SearchQuery`)
//! - [`context`] 떠 있는 문맥 툴바 판정(원본 `LumiMD.ContextBars`)
//! - [`replace`] 찾기 결과 바꾸기 계획(원본에 없음 — 결과 목록이 읽기 전용이었다)

pub mod blockref;
pub mod context;
pub mod layout;
pub mod os_open;
pub mod query;
pub mod replace;
pub mod resolve;
pub mod tree;

/// 탐색기 폴더가 필요한 기능이 물러날 때의 공통 문구 키(원본 `LumiMD.ScopeText` — 문구를 한 곳에만 둔다).
pub const SCOPE_NEEDS_ROOT_KEY: &str = "nav.scope.needs_root";
