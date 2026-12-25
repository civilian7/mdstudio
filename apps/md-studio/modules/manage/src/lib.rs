//! MDStudio 관리 화면 규칙(툴킷 독립). 화면은 앱 `src/manage/`.
//!
//! - [`templates`]: 서식 관리 창(원본 `LumiMD.TemplateManagerForm`) — 뿌리 넷(서식·조각 × 배포본·내 것) 나무, 숨김 목록
//!   (`.hidden`, 원본 `MdHiddenKeys`·`MdSetHidden`), 내 것으로 복사·새 그룹·새 서식·이름 바꾸기·지우기 규칙, 미리 보기 200줄.

pub mod templates;
