//! 내보내기 창의 대상 — **파일 갈래**와 **붙여넣을 자리**를 한 목록에서 고른다(원본 `LumiMD.ShareTargets`
//! `TMdExportEntry`, 사용자 지시 2026-09-18 「같은 일을 두 자리에서 찾지 않게」).
//!
//! 붙여넣을 자리는 원본처럼 둘뿐이다: 인라인 스타일 HTML · 순수 HTML(같은 모양끼리는 결과가 완전히 같아서
//! 서비스 이름별로 늘어놓지 않는다 — 원본 2026-09-22 결정). 원본의 사용자 `targets.json` 덧붙이기는 옮기지 않았다.

/// 담는 모양 / 파일 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExportKind {
    /// 파일: 스타일·그림을 담은 HTML 하나.
    HtmlFile,
    /// 파일: PDF.
    Pdf,
    /// 파일: 아래한글 바이너리 문서(.hwp, HWP 5.0).
    Hwp,
    /// 파일: 아래한글 표준 문서(.hwpx).
    Hwpx,
    /// 파일: Word 문서(.docx) — Pandoc 없이 직접 짓는다([`crate::docx`]).
    Docx,
    /// 파일: TextPack(.textpack, 본문 + 그림을 담은 zip — TextBundle 묶음). 지금 문서는 그대로 두고 사본을 만든다.
    TextPack,
    /// 파일: Pandoc 이 지원하는 형식(설치돼 있을 때만).
    Pandoc,
    /// 붙여넣기: 인라인 style 이 박힌 본문 조각.
    InlineHtml,
    /// 붙여넣기: `<style>` 을 가진 온전한 HTML.
    PlainHtml,
}

impl ExportKind {
    /// 목록 차례(파일 갈래 먼저).
    /// 원본 `LumiMD.ShareTargets` 처럼 아래한글 두 갈래(.hwp 다음 .hwpx)를 나란히 둔다.
    /// Word(.docx)는 아래한글 다음, TextPack·Pandoc 앞(Pandoc 유무와 상관없이 늘 보인다).
    pub const ALL: [ExportKind; 9] = [
        ExportKind::Pdf,
        ExportKind::HtmlFile,
        ExportKind::Hwp,
        ExportKind::Hwpx,
        ExportKind::Docx,
        ExportKind::TextPack,
        ExportKind::Pandoc,
        ExportKind::InlineHtml,
        ExportKind::PlainHtml,
    ];

    /// 클립보드에 담는 갈래인가(주 단추가 「복사」).
    pub fn is_clipboard(self) -> bool {
        matches!(self, ExportKind::InlineHtml | ExportKind::PlainHtml)
    }

    /// 파일 확장자(점 없이). 클립보드 갈래·Pandoc 은 `None`(Pandoc 은 저장 창에서 고른다).
    pub fn extension(self) -> Option<&'static str> {
        match self {
            ExportKind::HtmlFile | ExportKind::PlainHtml => Some("html"),
            ExportKind::Pdf => Some("pdf"),
            ExportKind::Hwp => Some("hwp"),
            ExportKind::Hwpx => Some("hwpx"),
            ExportKind::Docx => Some("docx"),
            ExportKind::TextPack => Some("textpack"),
            ExportKind::Pandoc | ExportKind::InlineHtml => None,
        }
    }

    /// 문구 키 꼬리(`export.kind.<key>`·`export.note.<key>`).
    pub fn key(self) -> &'static str {
        match self {
            ExportKind::HtmlFile => "html",
            ExportKind::Pdf => "pdf",
            ExportKind::Hwp => "hwp",
            ExportKind::Hwpx => "hwpx",
            ExportKind::Docx => "docx",
            ExportKind::TextPack => "textpack",
            ExportKind::Pandoc => "pandoc",
            ExportKind::InlineHtml => "inline",
            ExportKind::PlainHtml => "plain",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for k in ExportKind::ALL {
            assert!(seen.insert(k.key()));
            assert_eq!(ExportKind::from_key(k.key()), Some(k));
        }
        assert!(ExportKind::InlineHtml.is_clipboard() && !ExportKind::Pdf.is_clipboard());
    }
}
