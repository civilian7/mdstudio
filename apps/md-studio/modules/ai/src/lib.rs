//! MDStudio 의 AI·MCP·스크립트가 같이 쓰는 순수 규칙(UI 없음).
//!
//! - [`prompt`]: 선택 영역 AI 편집(요약·번역·다듬기·쉽게·제목·구조) 프롬프트, 채팅 프롬프트, 답 다듬기.
//! - [`preset`]: AI 제공자 프리셋 8개(공용 7개 + Gemini CLI)·`[ai]` 설정 해석(기본·작업별 모델, 예전 설정 읽기).
//! - [`history`]: AI 채팅 대화 기록(SQLite 파일 하나, 문서 경로 범위·보존 기간 — 원본 `SCAIChatHistory.SQLite`).
//! - [`textpos`]: 글 위치 변환(바이트 ↔ UTF-16 ↔ 줄·칸)과 여러 범위 편집을 한 번에 적용하는 계획(원본 `LumiMD.AiEdit`).

pub mod history;
pub mod preset;
pub mod prompt;
pub mod textpos;
