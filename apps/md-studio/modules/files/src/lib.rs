//! MDStudio 파일·작업 영역의 순수 규칙(툴킷 독립). 화면(GPUI)은 앱 `src/` 쪽이 그린다.
//!
//! | 모듈 | 원본 |
//! |---|---|
//! | [`names`] 이름 검사·새 이름·옮기기·경로 따라가기 | `LumiMD.ExplorerTree`, `NoteCompose.MdSafeFileStem` |
//! | [`bundle`] TextBundle 폴더·TextPack zip 풀기·묶기·info.json | `LumiMD.TextBundle` |
//! | [`compose`] 고른 글 → 새 문서 이름 | `LumiMD.NoteCompose` |
//! | [`session`] 세션 | 셸 세션 복원(이름 붙인 작업 영역은 2026-11-06 뺌) |
//! | [`recent`] 최근 파일 | 셸 MRU |
//! | [`carets`] 파일마다 저장할 때의 캐럿 자리 | `LumiMD.Settings` `RememberCaret`·`TryCaretPlace` |
//! | [`external`] 바깥 변경 판정 | `LumiMD.FileWatch` |
//! | [`find`] 문서 안 찾기 결과 목록 | `LumiMD.FindInDocFrame`·`FindResultList` |
//! | [`templates`] 새 문서 서식·조각 목록 | `LumiMD.Templates` |
//! | [`tokens`] 서식·조각 토큰 채우기(`{{날짜}}`·`{{작성자}}`·`{{커서}}` …) | `LumiMD.Templates.MdExpandTokens` |
//! | [`single`] 단일 실행·파일 넘기기 | `LumiMD.SingleInstance` |
//! | [`start`] 명령줄 시작 모드(clean·mcp·restart·uri) | `LumiMD.ShellUtils` |
//! | [`uri`] `lumimd://` 주소 풀기·검증·만들기 | `LumiMD.Uri` |

pub mod assoc;
pub mod bundle;
pub mod carets;
pub mod compose;
pub mod external;
pub mod find;
pub mod names;
pub mod recent;
pub mod session;
pub mod start;
pub mod templates;
pub mod tokens;
pub mod uri;
pub mod user_folder;
