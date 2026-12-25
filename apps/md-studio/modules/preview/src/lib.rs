//! MDStudio 미리보기 규칙(툴킷 독립).
//!
//! - [`blocks`]: 맨 위 블록 지도 — 원문 줄 ↔ 미리보기 블록(원본 `LumiMD.BlockMap`·`PreviewSync` 의 자리 맞추기 몫).
//! - [`task`]: 할 일 상자 토글 편집(원본 웹 미리보기의 체크 상자 → 원문 `[ ]`/`[x]`).
//! - [`callout`]: 알림 블록 `> [!NOTE]`(원본 `LivePreview` 의 다섯 종류·색·이름).
//! - [`footnote`]: 각주 번호(원본 `MdLiveFootnoteNumbers` — markdown-it-footnote 차례).
//! - [`inline_math`]: 문장 속 `$…$` 이 진짜 수식인가(값 `$5 and $10` 을 수식으로 그리지 않기).
//! - [`embed`]: 끌어오기 `![[문서#제목]]`(원본 `LumiMD.Embed`, 문서 폴더 안만).
//! - [`livetable`]: 미리보기 표 위 도구 — 열 정렬(원본 `LumiMD.LiveTable` 몫).
//! - [`segment`]: 큰 문서 구간 파싱의 안전한 자를 자리 표(미리보기 창 구간 보기·각주 번호가 쓴다).
//! - [`livemark`]: 실시간 미리보기 모드의 꾸밈·감추기 범위(원본 `LivePreview`, 2026-11-08 부활).
//! - [`liveblock`]: 실시간 미리보기의 소스 안 위젯 자리(제목·표·블록 수식·그림·코드·다이어그램).
//! - [`safe`]: markdown-rs 를 부르는 유일한 길(파서 panic 을 가둔다 — 앱의 모든 파싱이 이리 온다).
//! - [`depth`]: 파싱 전 깊이 검사(깊은 중첩 → 스택 넘침·멈춤 대신 원문 보기, docs/93 M1).
//! - [`view_window`]: 미리보기 창 구간 보기(큰 문서는 보이는 줄 둘레만 + 먼 곳은 어림 높이 빈 칸).
//! - [`links`]: 미리보기 안 링크 누르기 갈래(문서·위키링크·앵커·바깥 주소).
//! - [`syntax_ext`]: 확장 문법(형광펜·첨자·밑줄·`:::` 상자·정의 목록·속성·옵시디언 주석/태그/블록 참조, docs/80 P0).
//! - [`html_tags`]: 원시 HTML `<sub>`/`<sup>`·`<dl>` 을 확장 문법 첨자·정의 목록으로 읽기(docs/98 #27·#33).
//! - [`emoji`]·[`abbr`]: 이모지 단축 이름 `:smile:`·약어 `*[HTML]: …`(docs/80 P1, `syntax_ext` 가 부른다).

pub mod abbr;
pub mod blocks;
pub mod callout;
pub mod depth;
pub mod embed;
pub mod emoji;
pub mod footnote;
pub mod html_tags;
pub mod inline_math;
pub mod links;
pub mod liveblock;
pub mod livemark;
pub mod livesvg;
pub mod livetable;
pub mod safe;
pub mod segment;
pub mod srccolor;
pub mod syntax_ext;
pub mod task;
pub mod view_window;

/// TextView(포크)와 같은 파서 옵션: GFM + 수식 + 앞맺음. 블록 차례를 미리보기와 맞추려면 같아야 한다.
pub fn parse_options() -> markdown::ParseOptions {
    let mut o = markdown::ParseOptions::gfm();
    // `~x~` 는 아래첨자(`syntax_ext`) — 취소선은 `~~` 만(포크 `parse_options` 와 같게)
    o.gfm_strikethrough_single_tilde = false;
    o.constructs.frontmatter = true;
    o.constructs.math_text = true;
    o.constructs.math_flow = true;
    o
}

/// 블록 지도와 각주 표를 글 한 번의 파싱으로 만든다(큰 문서는 파싱이 수 초라 둘을 따로 만들면 두 배).
pub fn build_side(text: &str) -> (footnote::Footnotes, blocks::BlockMap) {
    match safe::parse(text) {
        Some(root) => (footnote::Footnotes::from_root(&root, text), blocks::BlockMap::from_root(&root)),
        None => Default::default(),
    }
}
