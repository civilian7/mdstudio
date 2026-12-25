//! MDStudio 표·그림·링크·기호·수식 삽입의 순수 규칙(툴킷 독립). 편집기를 모른다: 글과 선택을 받아 글을 낸다.
//!
//! 원본(Delphi LumiMD) 유닛 대응:
//! - [`table`] ← `LumiMD.TableEdit`(파이프 표 읽기·쓰기·HTML), `TSCMarkdownSourceEditor.InsertTable`, `TMdDocTab.PastedBlockAtCaret`
//! - [`tabletext`] ← `LumiMD.TableText`(TSV·CSV ↔ 표)
//! - [`boxtable`] ← COMPONENT `TextEditor.BoxTable`(박스 표 테두리 맞춤)
//! - [`image`] ← `LumiMD.ImagePaste`(그림 폴더·번호 이름·대체 텍스트·링크 경로 인코딩)
//! - [`links`] ← `LumiMD.LinkScan`·`LinkResolve`(일부)·`LinkForm`(인라인 링크 고치기), 깨진 로컬 참조 검사
//! - [`math`] ← `LumiMD.CaretContext`(`MdFindInlineMath`)·`MathContextAtCaret`·`MathForm`(결과 모양)
//! - [`symbols`] ← COMPONENT `TextEditor.SCSymbols`(자료 `Symbols.json` 사본)
//! - [`crop`] ← `LumiMD.CropImage`(끌어 고르는 자르기 상자의 셈)
//! - [`image_edit`] ← `LumiMD.ImageForm`(`ApplyEdit`: 자르기·크기·원본 형식으로 다시 굽기)
//! - [`webimages`] ← `LumiMD.WebImages`(웹 그림 찾기·바꾸기·바이트 머리로 형식 가르기)
//! - [`table_html`] ← `LumiMD.TableHtml`(병합·열 폭 HTML 표 모델) + `TableForm` 병합
//! - [`youtube`] ← `LumiMD.Plugin.Youtube`(유튜브 주소 붙여넣기 → 썸네일 링크, 망 접속 없음)
//! - [`width`] ← `SCDisplayWidth`·`SCExpandTabs`
//! - [`path_guard`] 문서에서 온 경로를 OS 에 넘기기 전 거르기(뿌리·UNC·장치 경로, 실행 확장자 — docs/93)

pub mod boxtable;
pub mod crop;
pub mod image;
pub mod image_edit;
pub mod lines;
pub mod links;
pub mod math;
pub mod path_guard;
pub mod symbols;
pub mod table;
pub mod table_html;
pub mod tabletext;
pub mod webimages;
pub mod width;
pub mod youtube;
