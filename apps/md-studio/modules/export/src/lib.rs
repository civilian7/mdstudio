//! MDStudio 내보내기·가져오기의 순수 규칙(툴킷 독립). 화면 쪽은 앱 `src/export.rs`.
//!
//! | 모듈 | 무엇 | 원본 |
//! |---|---|---|
//! | [`html`] | 파일 하나로 열리는 HTML(스타일·그림 내장) | `LumiMD.ExportController` · `exportHtml.ts` file 갈래 |
//! | [`inline`] | 붙여넣기용 인라인 스타일 HTML(네이버·티스토리 …) | `exportHtml.ts` naver 갈래 |
//! | [`cf_html`] | 클립보드 「HTML Format」 짓기·읽기 | `LumiMD.ClipboardHtml` |
//! | [`html2md`] | HTML → 마크다운(붙여넣기) | `LumiMD.HtmlToMarkdown` · `Plugin.Html2Md` · `HtmlScan` |
//! | [`pdf`] | PDF(직접 배치 + krilla) | `ExportToPdf`(원본은 웹뷰 인쇄) |
//! | [`hwpx`] | 아래한글 표준 문서(.hwpx, zip + OWPML) | `LumiMD.HwpExport`·`HwpDoc`(원본은 sc_rhwp.dll) |
//! | [`docx`] | Word 문서(.docx, zip + WordprocessingML) | 새로(원본은 Pandoc 길만) |
//! | [`hwp5`] | 아래한글 바이너리 문서(.hwp, HWP 5.0 OLE) | `LumiMD.HwpExport` `hfHwp`(원본은 sc_rhwp.dll) |
//! | [`hwpx_import`] | 아래한글 .hwpx → 마크다운(그림 풀기) | COMPONENT `SCHwp.Hwpx` · `LumiMD.HwpDoc` 들여오기 |
//! | [`hwpeqn`] | LaTeX 수식 → 한글 수식 스크립트(모르면 실패) | `LumiMD.HwpEqn` |
//! | [`article`] | 웹 페이지 본문 → 마크다운 | `LumiMD.WebArticle` |
//! | [`pandoc`] | Pandoc 찾기·인자 | `LumiMD.Pandoc` |
//! | [`targets`] | 내보내기 창의 대상 목록 | `LumiMD.ShareTargets` |

pub mod article;
pub mod ast;
pub mod cf_html;
pub mod doc_crypt;
pub mod doc_import;
pub mod docx;
pub mod html;
pub mod html_ext;
pub mod html2md;
pub mod hwp3_import;
mod hwp3_johab;
pub mod hwpeqn;
pub mod hwpeqn_rev;
pub mod hwp5;
pub mod hwpx;
pub mod hwpx_import;
pub mod import_limits;
pub mod inline;
pub mod math_bake;
pub mod pandoc;
pub mod pdf;
mod pdf_clip;
mod pdf_cluster;
mod pdf_columns;
mod pdf_fix;
mod pdf_geom;
mod pdf_regions;
pub mod pdf_import;
pub mod sanitize;
pub mod share;
pub mod targets;

#[cfg(test)]
mod tests;

/// 엔진 패닉을 오류 글로 가둔다(릴리스 `panic = "unwind"`). 엔진은 실행 파일에 정적으로 들어 있어(docs/94 12.13) 가두지 않으면
/// 깨진 문서·바깥 크레이트의 `unwrap` 하나가 앱을 끝낸다. **앱·MCP·플러그인이 이 크레이트의 엔진을 부를 때는 이것으로 감싼다.**
/// 스택 넘침은 잡지 못한다(깊이 사전 검사 몫).
pub fn contained<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
        let why = p.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
        format!("engine failure: {why}")
    })
}

#[cfg(test)]
mod contained_tests {
    #[test]
    fn engine_panics_become_errors() {
        assert_eq!(super::contained(|| 7), Ok(7));
        assert_eq!(super::contained(|| -> u8 { panic!("boom") }), Err("engine failure: boom".to_string()));
        assert_eq!(super::contained(|| -> u8 { panic!("{}", String::from("글")) }), Err("engine failure: 글".to_string()));
    }
}

/// 내보낼 파일의 기본 이름 — 문서 이름의 확장자만 갈아 끼운다(원본 `BaseName`). 이름이 없으면 `fallback`.
pub fn base_name(doc_name: &str, ext: &str, fallback: &str) -> String {
    let name = doc_name.trim();
    let stem = match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    };
    let stem = if stem.is_empty() { fallback } else { stem };
    format!("{stem}.{ext}")
}
