//! MDStudio 문서 구조 규칙(툴킷 독립). 원본 Delphi LumiMD 의 유닛을 명세로 다시 썼다.
//!
//! - [`outline`]: 목차 판의 줄(제목·표·그림)과 절 순서 바꾸기 — `LumiMD.Outline`·`TMdDocTab.ReorderSections`
//! - [`outline_ops`]: 목차 창 손질(절 범위·제목 단계 올리기/내리기·목차 찾기)
//! - [`frontmatter`]: 앞맺음 속성 읽기 — `LumiMD.FrontMatter`
//! - [`pick`]: 빠른 고르기 점수·문서 목록 — `LumiMD.PickScore`·`LumiMD.QuickPick`·`LumiMD.LinkIndex`
//! - [`lint`]: 보고만 하는 markdownlint 규칙(문제 목록) — `LumiMD.OutlineController` 문제 탭
//! - [`bookmarks`]: 북마크 세션 저장 파일(원본 보강)
//! - [`boxdraw`]: 괘선 그리기 모드 — COMPONENT `TextEditor.BoxDraw`
//! - [`complete_extra`]: 자동 완성 나머지(`[[#^` 블록 아이디·`:` 기호·문법 조각) — `TMdSourceCompletion`·`BlockRef`
//! - [`fences`]: 미리보기 앞 글 다듬기(```content 울타리)·성경 구절 주소 — `ContentFence`·`BibleRef`
//! - [`codeformat`]: JSON·XML 서식 정리·줄이기 — `LumiMD.CodeFormat`

pub mod bookmarks;
pub mod boxdraw;
pub mod codeformat;
pub mod complete_extra;
pub mod fences;
pub mod frontmatter;
pub mod lint;
pub mod outline;
pub mod outline_ops;
pub mod pick;
