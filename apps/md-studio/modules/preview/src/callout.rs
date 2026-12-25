//! 알림 블록(GitHub 경고 상자): 인용의 첫 줄이 `[!NOTE]` 꼴이면 상자로 그린다.
//!
//! 원본(`LumiMD.LivePreview`·웹 미리보기 `alerts.ts`)과 같은 다섯 종류·색·이름이다.
//! 첫 줄의 표지 뒤 글은 제목으로 쓴다(markdown-it-github-alerts 와 같음, GitHub 은 무시). 옵시디언 접기 표지 `+`/`-` 는 받아 버린다.

/// 알림 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl CalloutKind {
    pub const ALL: [CalloutKind; 5] = [Self::Note, Self::Tip, Self::Important, Self::Warning, Self::Caution];

    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "NOTE" => Some(Self::Note),
            "TIP" => Some(Self::Tip),
            "IMPORTANT" => Some(Self::Important),
            "WARNING" => Some(Self::Warning),
            "CAUTION" => Some(Self::Caution),
            _ => None,
        }
    }

    /// 원본 `ALERT_COLORS`(#2563eb, #16a34a, #7c3aed, #d97706, #dc2626).
    pub fn rgb(self) -> u32 {
        match self {
            Self::Note => 0x2563eb,
            Self::Tip => 0x16a34a,
            Self::Important => 0x7c3aed,
            Self::Warning => 0xd97706,
            Self::Caution => 0xdc2626,
        }
    }

    /// 문구 열쇠(ftl).
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Note => "prv.alert.note",
            Self::Tip => "prv.alert.tip",
            Self::Important => "prv.alert.important",
            Self::Warning => "prv.alert.warning",
            Self::Caution => "prv.alert.caution",
        }
    }
}

/// 바탕은 종류 색을 8% 섞는다(원본 `ALERT_BG_TINT`), 왼쪽 막대 3px(`ALERT_BAR_WIDTH_96`).
pub const BG_TINT: f32 = 0.08;
pub const BAR_WIDTH: f32 = 3.0;

/// 알아본 알림 블록.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callout {
    pub kind: CalloutKind,
    /// 표지 뒤 글(없으면 `None` → 종류 이름).
    pub title: Option<String>,
    /// 둘째 줄부터의 본문(인용 표지 `>` 를 뗀 Markdown).
    pub body: String,
}

/// 인용 블록 원문 → 알림. 첫 줄이 표지가 아니면 `None`(보통 인용).
pub fn parse(blockquote_source: &str) -> Option<Callout> {
    let mut lines = blockquote_source.split('\n').map(strip_quote);
    let first = lines.next()?.trim();
    let inner = first.strip_prefix("[!")?;
    let close = inner.find(']')?;
    let kind = CalloutKind::parse(&inner[..close])?;
    let mut rest = &inner[close + 1..];
    rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
    let title = rest.trim();
    let title = (!title.is_empty()).then(|| title.to_string());
    let body: Vec<&str> = lines.collect();
    Some(Callout { kind, title, body: body.join("\n").trim_end().to_string() })
}

/// 줄 앞 `>` 하나와 그 뒤 빈칸 하나를 뗀다(게으른 이어짐 줄은 그대로).
fn strip_quote(line: &str) -> &str {
    let t = line.trim_start_matches([' ', '\t']);
    match t.strip_prefix('>') {
        Some(r) => r.strip_prefix(' ').unwrap_or(r),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_alert() {
        let c = parse("> [!NOTE]\n> 본문 **굵게**\n> 둘째 줄").unwrap();
        assert_eq!(c.kind, CalloutKind::Note);
        assert_eq!(c.title, None);
        assert_eq!(c.body, "본문 **굵게**\n둘째 줄");
    }

    #[test]
    fn title_case_and_fold_marker() {
        let c = parse(">[!warning]- 조심\n>\n> - 목록").unwrap();
        assert_eq!(c.kind, CalloutKind::Warning);
        assert_eq!(c.title.as_deref(), Some("조심"));
        assert_eq!(c.body, "\n- 목록");
    }

    #[test]
    fn lazy_lines_and_nested_quotes_kept() {
        let c = parse("> [!TIP]\n> 하나\n게으른 줄\n> > 안쪽").unwrap();
        assert_eq!(c.body, "하나\n게으른 줄\n> 안쪽");
    }

    #[test]
    fn plain_quotes_are_not_alerts() {
        assert!(parse("> 그냥 인용").is_none());
        assert!(parse("> [!UNKNOWN]\n> x").is_none());
        assert!(parse("> [링크](x)").is_none());
    }

    #[test]
    fn colors_match_original() {
        assert_eq!(CalloutKind::Caution.rgb(), 0xdc2626);
        assert_eq!(CalloutKind::ALL.len(), 5);
    }
}
