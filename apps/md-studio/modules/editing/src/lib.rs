//! MDStudio 편집·탐색 명령의 글 규칙. 편집기를 모른다: 글(줄)을 받아 글(줄)이나 편집 목록을 돌려준다.
//!
//! 원본(Delphi LumiMD / COMPONENT TextEditor)에서 옮긴 유닛:
//! - [`toc`] ← `LumiMD.Toc` 의 앵커 슬러그(목차 짓기·넣기는 2026-11-12 뺐다)
//! - [`numbering`] ← `LumiMD.Numbering`(제목 번호 매기기·걷어내기·앵커 링크 따라 고치기)
//! - [`autofix`] ← `LumiMD.AutoFix`(답이 글 안에 있는 린트 문제만 고친다). 원본은 markdownlint 결과를 받지만
//!   여기는 린터가 없어 **고칠 수 있는 여덟 규칙을 직접 찾는다**(`detect`).
//! - [`codelang`] ← `LumiMD.CodeLang`(코드 언어 어림 — 확실한 표식이 있을 때만)
//! - [`paste`] ← `TMdDocTab.PasteAsCode`(클립보드 글을 울타리 코드 블록으로)
//! - [`stats`] ← `SCMdScanStats`·`SCMdReadingMinutes`(문서 정보) + `LumiMD.DocStats`(표 항목)
//! - [`fold`] ← `SCMdScanFoldRanges`(제목 구역·울타리·표·앞맺음 접기 구간)
//! - [`nav`] ← `TSCMarkdownSourceEditor.GoToHeading`·`TMdEditActions.GotoLine`(제목·줄 이동)
//! - [`boxtree`] ← `LumiMD.BoxTree`(들여쓰기 → 폴더 트리 연결선, ```boxtree 블록)
//! - [`complete`] ← `TMdSourceCompletion.Proposal`(울타리 언어·`[[#` 제목 — 일부)
//! - [`blocks`] 본문 문맥 메뉴의 줄·블록 판정(울타리·제목 절·목록 종류 바꾸기, MDStudio 에서 더함)
//! - [`edits`] 줄 단위 결과를 편집기 편집 목록(바이트 범위 → 새 글)으로 바꾸는 공용 도구

pub mod autofix;
pub mod blocks;
pub mod boxtree;
pub mod codelang;
pub mod complete;
pub mod edits;
pub mod fold;
pub mod indent;
mod lines;
pub mod nav;
pub mod numbering;
pub mod paste;
pub mod stats;
pub mod toc;

pub use md_studio_document::scan::{Heading, headings, split_lines};
