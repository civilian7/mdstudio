//! MDStudio 명령 공백(묶음 L)의 순수 규칙. 화면·GPUI 를 모른다 — 앱 `src/cmd_gaps.rs`가 부른다.
//!
//! | 모듈 | 원본 | 하는 일 |
//! |---|---|---|
//! | [`uri`] | `LumiMD.Uri` | `lumimd://open?…` 주소 만들기·풀기 |
//! | [`agent`] | `TfrmMain.SendToAgent` | 에이전트에 붙여 넣을 참조 글(고른 줄·울타리) |
//! | [`problems`] | `MakeProblemNavProc`·`GoToNextIssue` | 문제 줄 모으기·다음/이전 문제 |
//! | [`heading`] | 보기 띠 「제목 경로」 | 캐럿 줄의 제목 경로 |
//! | [`object`] | `TMdEditActions.EditObjectAtCaret` | 커서 자리 개체 판별(차례가 곧 규칙) |
//! | [`spot`] | (MDStudio 에서 더함) | 본문 문맥 메뉴의 누른 자리 판정·링크 풀기·그림 파일 경로 |
//! | [`tabs`] | `mdcNextDocument`·`mdcPrevDocument` | 탭 돌기 |
//! | [`delete`] | `mdcDelete` | 지울 범위 |
//! | [`unbundle`] | `TMdDocument.WriteUnbundled`·`MdCollectBundleImages` | 묶음 풀기(그림을 `이름.assets`로) |

pub mod agent;
pub mod delete;
pub mod heading;
pub mod object;
pub mod problems;
pub mod spot;
pub mod tabs;
pub mod unbundle;
pub mod uri;
