//! DB 스크립트(`.js`, docs/27) 편집 보조. 툴킷 독립(GPUI 를 모른다). 앱(`apps/sql-studio/src/script/assist.rs`)이 포크
//! 에디터 확장 지점(완성·호버·코드 동작·진단)에 잇는다.
//!
//! - [`api`]: 스크립트 API 표. 원천은 앱의 API 표(TOML, 예: MDStudio `resources/plugins-ref/scref.toml`) 하나.
//! - [`syntax`]: tree-sitter-javascript 파싱, 문자열·주석 영역, 범위·선언·참조.
//! - [`infer`]: 아주 작은 타입 추적(대입 꼴 휴리스틱: `const r = db.select(…)` → Result).
//! - [`complete`]: 자동 완성(전역·멤버·지역 이름·키워드·스니펫·머리 지시어·문자열 인자 — 프로필·파일·테이블·열·SQL 자리).
//! - [`jsdoc`]: JSDoc 읽기·초안 생성·`@param` 이름 점검·같은 파일 함수 마우스 설명(AI 없음).
//! - [`dts`]: JSDoc 타입에서 TypeScript 선언 파일(`.d.ts`) 글을 만든다.
//! - [`typecheck`]: 가벼운 타입 검사 — 같은 파일 JSDoc 함수 호출의 인자 수·리터럴 타입(`jsdoc-arg-count`·`jsdoc-arg-type`).
//! - [`hover`]: 마우스 설명(레퍼런스 항목·추적한 타입).
//! - [`diag`]: 구문 진단(엔진 첫 오류 + tree-sitter 오류 노드).
//! - [`lint`]: 작은 기본 규칙 세트 + 끄기 주석(SQL 린트와 같은 문법) + 빠른 수정.
//! - [`format`]: 포맷(dprint-plugin-typescript) + 토큰 검증.

pub mod api;
pub mod builtins;
pub mod complete;
pub mod diag;
pub mod dts;
pub mod format;
pub mod hover;
pub mod jsdoc;
pub mod infer;
pub mod lint;
pub mod suppress;
pub mod syntax;
pub mod typecheck;

pub use api::Api;
