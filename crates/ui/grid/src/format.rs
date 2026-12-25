//! 셀 값 → 화면 글자. 그리드는 한 줄로 그리므로 줄바꿈·탭은 보이는 기호로 바꾸고, 아주 긴 값은 잘라 그린다.

use lumi_data::Value;

use crate::data::{GridColumn, ValueRef};
use crate::dateformat::DateMask;
use crate::numformat::{NumberDisplay, NumberMask};
use crate::timezone::TimeZoneSetting;

/// NULL 표시 글자(DataGrip과 같다).
pub const NULL_TEXT: &str = "<null>";
/// 잘린 값 뒤에 붙이는 표시.
pub const TRUNCATED_MARK: char = '…';
/// 화면에 그릴 최대 글자 수(그 뒤는 그리지 않는다. 복사는 원래 값 전체).
pub const MAX_DISPLAY_CHARS: usize = 1000;

/// 셀 글자의 종류(색을 고른다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    Normal,
    Null,
    Number,
    Bool,
    /// 바이너리: 글 대신 종류 아이콘 하나(자산 경로, [`crate::blob`]). 글(`text`)은 너비 추정용 빈칸 두 개.
    Blob(&'static str),
}

/// 바이너리 셀 글(아이콘만 그린다 — 자동 너비는 아이콘 + 여백 정도).
pub const BLOB_CELL_TEXT: &str = "  ";

/// 화면에 그릴 셀 글자.
#[derive(Clone, Debug, PartialEq)]
pub struct CellText {
    pub text: String,
    pub kind: CellKind,
}

/// 셀 값을 화면 글자로. `truncated`이면 끝에 "…"를 붙인다. 숫자 마스크는 열의 `display_format`(앱 코드가 정한 것).
pub fn display_text(value: &Value, column: &GridColumn, truncated: bool) -> CellText {
    display_text_in(value, column, TimeZoneSetting::default(), truncated)
}

/// [`display_text`] + 표시 시간대.
pub fn display_text_in(value: &Value, column: &GridColumn, zone: TimeZoneSetting, truncated: bool) -> CellText {
    let mask = column.display_format.as_deref().filter(|m| !m.trim().is_empty()).map(|m| NumberDisplay::Mask(NumberMask::lenient(m)));
    display_text_zoned(value, mask.as_ref(), None, zone, truncated)
}

/// 셀 값을 화면 글자로(숫자 표시를 직접 준다, [`crate::GridModel::value_text`]). 서식할 수 없는 값
/// (숫자가 아님, 자릿수를 잃음)은 기본 표기다.
pub fn display_text_with(value: &Value, mask: Option<&NumberDisplay>, truncated: bool) -> CellText {
    display_text_full(value, mask, None, truncated)
}

/// 셀 값을 화면 글자로(숫자 표시와 날짜 마스크를 함께 준다, [`crate::GridModel::cell_text`]). 날짜 마스크는
/// 날짜·날짜시간 값에만 쓰고, 서식할 수 없으면(기원전 등) 기본 표기다.
pub fn display_text_full(value: &Value, mask: Option<&NumberDisplay>, date: Option<&DateMask>, truncated: bool) -> CellText {
    display_text_zoned(value, mask, date, TimeZoneSetting::default(), truncated)
}

/// [`display_text_full`] + 표시 시간대(`DateTimeTz`만 그 시간대 시각으로, 기본 표기는 `2026-10-28 19:46:00 +09:00`).
pub fn display_text_zoned(value: &Value, mask: Option<&NumberDisplay>, date: Option<&DateMask>, zone: TimeZoneSetting, truncated: bool) -> CellText {
    let dated = |default: &dyn Fn() -> String| date.and_then(|m| m.format_in(value, zone)).unwrap_or_else(default);
    let numbered = |default: &dyn Fn() -> String| mask.and_then(|m| m.format(value)).unwrap_or_else(default);
    let (mut text, kind) = match value {
        Value::Null => return CellText { text: NULL_TEXT.to_string(), kind: CellKind::Null },
        Value::Bool(b) => ((if *b { "true" } else { "false" }).to_string(), CellKind::Bool),
        Value::Int(v) => (numbered(&|| v.to_string()), CellKind::Number),
        Value::Float(v) => (numbered(&|| format_float(*v)), CellKind::Number),
        Value::Decimal(d) => (numbered(&|| d.normalize().to_string()), CellKind::Number),
        Value::Text(s) => (single_line(s), CellKind::Normal),
        // 16진 대신 종류 아이콘 하나([`crate::blob`]). 종류·크기·잘림은 마우스 올림 툴팁에서.
        Value::Bytes(b) => return CellText { text: BLOB_CELL_TEXT.to_string(), kind: CellKind::Blob(crate::blob::icon_of(b)) },
        Value::Date(d) => (dated(&|| d.format("%Y-%m-%d").to_string()), CellKind::Normal),
        Value::DateTime(d) => (dated(&|| d.format("%Y-%m-%d %H:%M:%S%.f").to_string()), CellKind::Normal),
        Value::DateTimeTz(d) => (dated(&|| crate::timezone::default_text(*d, zone)), CellKind::Normal),
    };
    if truncated {
        text.push(TRUNCATED_MARK);
    }
    CellText { text, kind }
}

/// [`display_text_zoned`]의 빌린 값 판(그리기, docs/88 S10): 글은 복제하지 않고 보이는 만큼만 만들고, 바이트는
/// 머리만 보고 아이콘을 고른다. 결과는 [`display_text_zoned`]와 같다.
pub fn display_text_ref(value: ValueRef<'_>, mask: Option<&NumberDisplay>, date: Option<&DateMask>, zone: TimeZoneSetting, truncated: bool) -> CellText {
    match value {
        ValueRef::Text(s) => {
            let mut text = single_line(s);
            if truncated {
                text.push(TRUNCATED_MARK);
            }
            CellText { text, kind: CellKind::Normal }
        }
        ValueRef::Bytes(b) => CellText { text: BLOB_CELL_TEXT.to_string(), kind: CellKind::Blob(crate::blob::icon_of(b)) },
        // 나머지는 복사가 싸다
        other => display_text_zoned(&other.to_value(), mask, date, zone, truncated),
    }
}

/// 실수 기본 표기: 정수면 `.0` 없이, 아니면 최단 왕복 표기. 무한·NaN은 그대로.
fn format_float(v: f64) -> String {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// 줄바꿈은 `↵`, 탭은 `→`, 그 밖 제어 문자는 `·`로 바꾸고 `MAX_DISPLAY_CHARS`에서 자른다.
fn single_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(MAX_DISPLAY_CHARS * 3));
    let mut chars = s.chars().peekable();
    let mut n = 0;
    while let Some(c) = chars.next() {
        if n >= MAX_DISPLAY_CHARS {
            out.push(TRUNCATED_MARK);
            break;
        }
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('↵');
            }
            '\n' => out.push('↵'),
            '\t' => out.push('→'),
            c if c.is_control() => out.push('·'),
            c => out.push(c),
        }
        n += 1;
    }
    out
}

/// 바이트를 16진 글자로 덧붙인다(표 조회 — 바이트마다 `format!`을 부르지 않는다, docs/88 S11).
pub fn push_hex(out: &mut String, bytes: &[u8], upper: bool) {
    const UPPER: &[u8; 16] = b"0123456789ABCDEF";
    const LOWER: &[u8; 16] = b"0123456789abcdef";
    let digits = if upper { UPPER } else { LOWER };
    out.reserve(bytes.len() * 2);
    for &b in bytes {
        out.push(digits[(b >> 4) as usize] as char);
        out.push(digits[(b & 0x0f) as usize] as char);
    }
}

/// 복사용 평문(TSV·CSV·Markdown): NULL은 빈 글자, 나머지는 원래 값 전체(서식·자르기 없음). 시간대 있는 값은
/// 표시 시간대와 상관없이 UTC 표기(`…+00:00`)다(절대 시각 보존).
pub fn plain_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Float(v) => format_float(*v),
        Value::Decimal(d) => d.normalize().to_string(),
        Value::Bytes(b) => {
            let mut s = String::with_capacity(2 + b.len() * 2);
            s.push_str("0x");
            push_hex(&mut s, b, true);
            s
        }
        Value::DateTime(d) => d.format("%Y-%m-%d %H:%M:%S%.f").to_string(),
        Value::DateTimeTz(d) => d.format("%Y-%m-%d %H:%M:%S%.f%:z").to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone, Utc};
    use lumi_data::ColumnType;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn col(t: ColumnType) -> GridColumn {
        GridColumn::new("c", Some(t))
    }

    #[test]
    fn null_bool_numbers() {
        let c = col(ColumnType::Int);
        assert_eq!(display_text(&Value::Null, &c, false).text, "<null>");
        assert_eq!(display_text(&Value::Null, &c, false).kind, CellKind::Null);
        assert_eq!(display_text(&Value::Bool(true), &c, false).text, "true");
        assert_eq!(display_text(&Value::Int(-42), &c, false).text, "-42");
        assert_eq!(display_text(&Value::Float(2.0), &c, false).text, "2");
        assert_eq!(display_text(&Value::Float(0.1), &c, false).text, "0.1");
        let d = Decimal::from_str("12.3400").unwrap();
        assert_eq!(display_text(&Value::Decimal(d), &c, false).text, "12.34");
    }

    #[test]
    fn mask_uses_delphi_format_float() {
        let c = col(ColumnType::Float).display_format("#,##0.00");
        assert_eq!(display_text(&Value::Float(1234.5), &c, false).text, "1,234.50");
        assert_eq!(display_text(&Value::Int(1000000), &c, false).text, "1,000,000.00");
    }

    #[test]
    fn dates() {
        let c = col(ColumnType::Date);
        let d = NaiveDate::from_ymd_opt(2026, 10, 15).unwrap();
        assert_eq!(display_text(&Value::Date(d), &c, false).text, "2026-10-15");
        let dt = d.and_hms_opt(9, 5, 1).unwrap();
        assert_eq!(display_text(&Value::DateTime(dt), &c, false).text, "2026-10-15 09:05:01");
        let dt = d.and_hms_milli_opt(9, 5, 1, 250).unwrap();
        assert_eq!(display_text(&Value::DateTime(dt), &c, false).text, "2026-10-15 09:05:01.250");
        let tz = Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap());
        // 시간대 있는 값: 기본 표시 시간대 KST(+9시간, 오프셋 앞 공백). 복사 평문은 UTC 그대로
        assert_eq!(display_text(&Value::DateTimeTz(tz), &c, false).text, "2026-10-15 09:00:00 +09:00");
        assert_eq!(display_text_zoned(&Value::DateTimeTz(tz), None, None, TimeZoneSetting::Utc, false).text, "2026-10-15 00:00:00 +00:00");
        assert_eq!(plain_text(&Value::DateTimeTz(tz)), "2026-10-15 00:00:00+00:00");
        // 시간대 없는 값은 바뀌지 않는다
        let naive = Value::DateTime(d.and_hms_opt(0, 0, 0).unwrap());
        assert_eq!(display_text_zoned(&naive, None, None, TimeZoneSetting::Fixed(-300), false).text, "2026-10-15 00:00:00");
    }

    #[test]
    fn text_is_single_line_and_truncation_marked() {
        let c = col(ColumnType::Text);
        let t = display_text(&Value::Text("a\r\nb\tc".into()), &c, true);
        assert_eq!(t.text, "a↵b→c…");
        let long = "가".repeat(MAX_DISPLAY_CHARS + 10);
        let t = display_text(&Value::Text(long), &c, false);
        assert_eq!(t.text.chars().count(), MAX_DISPLAY_CHARS + 1);
    }

    #[test]
    fn bytes_preview_and_plain() {
        let c = col(ColumnType::Bytes);
        // 셀은 종류 아이콘만(16진은 복사·값 보기에서), 잘려도 같은 아이콘
        assert_eq!(display_text(&Value::Bytes(vec![1, 0xAB]), &c, false).kind, CellKind::Blob("icons/binary.svg"));
        let png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        let t = display_text(&Value::Bytes(png), &c, true);
        assert_eq!((t.text.as_str(), t.kind), (BLOB_CELL_TEXT, CellKind::Blob("icons/image.svg")));
        assert_eq!(plain_text(&Value::Bytes(vec![1, 0xAB])), "0x01AB");
        assert_eq!(plain_text(&Value::Null), "");
        // 표 조회 16진 = format!(모든 바이트, 대소문자)
        let all: Vec<u8> = (0..=255).collect();
        let (mut up, mut low) = (String::new(), String::new());
        push_hex(&mut up, &all, true);
        push_hex(&mut low, &all, false);
        assert_eq!(up, all.iter().map(|b| format!("{b:02X}")).collect::<String>());
        assert_eq!(low, all.iter().map(|b| format!("{b:02x}")).collect::<String>());
    }
}
