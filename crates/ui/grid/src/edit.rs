//! 셀 편집 입력: 편집기에 넣을 처음 글, 입력 글 → 값(열 타입별 검사), TSV 붙여넣기 해석, 거절 이유.
//!
//! - 정수: `i64`(앞뒤 공백 무시, `_`·`,` 자릿수 구분 없음).
//! - 고정 소수(`Decimal`): `rust_decimal` 정확히(지수 표기 허용). **실수로 바꾸지 않는다**.
//! - 실수: `f64`.
//! - 논리: `true/false`, `t/f`, `1/0`, `yes/no`, `y/n`, `on/off` (대소문자 무시).
//! - 날짜 `YYYY-MM-DD`, 일시 `YYYY-MM-DD HH:MM[:SS[.f]]`(`T` 구분 허용), 시간대 일시는 RFC 3339 또는 `… +09:00`.
//!   시간대 일시에 오프셋이 없으면 표시 시간대(설정 `[grid] time_zone`, 기본 KST)의 시각으로 읽는다.
//! - 글자: 그대로. 바이너리·잘린 값은 편집하지 않는다(값 보기·파일 불러오기는 나중).

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use lumi_data::{ColumnType, Value};

use crate::format::plain_text;
use crate::timezone::TimeZoneSetting;

/// 편집을 거절한 이유(앱이 문구로 바꾼다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditRejection {
    /// 그리드가 읽기 전용이다(앱이 이유를 따로 보인다).
    ReadOnlyGrid,
    /// 앱이 변경을 제출하는 중이다(끝날 때까지 잠김, [`crate::GridModel::set_locked`]).
    Busy,
    /// 이 열은 편집할 수 없다(식, 생성 열, 다른 테이블).
    ReadOnlyColumn { column: String },
    /// 이 셀은 편집할 수 없다(원천이 셀마다 막았다 — [`crate::GridSource::cell_editable`]).
    ReadOnlyCell { column: String },
    /// 잘린 값(LOB): 전체 값을 읽지 않았다.
    Truncated { column: String },
    /// 바이너리.
    Binary { column: String },
    /// 지운 행.
    DeletedRow,
    /// DEFAULT 는 새 행에만.
    DefaultOnlyForNewRows,
    /// 입력 글을 그 열 타입으로 읽지 못했다.
    Parse { column: String, expected: ColumnType, text: String },
}

/// 편집기에 넣을 처음 글. NULL 은 빈 글, 고정 소수는 자릿수 그대로(`100.00`).
pub fn edit_text(value: &Value) -> String {
    match value {
        Value::Decimal(d) => d.to_string(),
        other => plain_text(other),
    }
}

/// 입력 글 → 값. `column_type`이 없으면(모르는 타입) 글자 그대로. 오프셋 없는 시간대 일시는 기본 표시 시간대(KST)로 읽는다.
pub fn parse_input(text: &str, column_type: Option<ColumnType>) -> Result<Value, ColumnType> {
    parse_input_in(text, column_type, TimeZoneSetting::default())
}

/// [`parse_input`] + 표시 시간대: 시간대 있는 열에 오프셋(`+09:00`·`Z`) 없이 친 일시는 `zone`의 시각으로 읽는다
/// (화면에 보이는 시간대로 입력). 오프셋이 있으면 그대로다.
pub fn parse_input_in(text: &str, column_type: Option<ColumnType>, zone: TimeZoneSetting) -> Result<Value, ColumnType> {
    let Some(t) = column_type else {
        return Ok(Value::Text(text.to_string()));
    };
    let s = text.trim();
    let err = || t;
    Ok(match t {
        ColumnType::Text => Value::Text(text.to_string()),
        ColumnType::Int => Value::Int(s.replace(['_', ','], "").parse::<i64>().map_err(|_| err())?),
        ColumnType::Decimal => {
            let s = s.replace(['_', ','], "");
            let d = s
                .parse::<rust_decimal::Decimal>()
                .or_else(|_| rust_decimal::Decimal::from_scientific(&s))
                .map_err(|_| err())?;
            Value::Decimal(d)
        }
        ColumnType::Float => Value::Float(s.replace(['_', ','], "").parse::<f64>().map_err(|_| err())?),
        ColumnType::Bool => Value::Bool(match s.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "y" | "on" => true,
            "false" | "f" | "0" | "no" | "n" | "off" => false,
            _ => return Err(err()),
        }),
        ColumnType::Date => Value::Date(NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| err())?),
        ColumnType::DateTime => Value::DateTime(parse_naive_datetime(s).ok_or_else(err)?),
        ColumnType::DateTimeTz => Value::DateTimeTz(
            parse_tz_datetime(s).or_else(|| parse_naive_datetime(s).and_then(|n| zone.from_local(n))).ok_or_else(err)?,
        ),
        ColumnType::Bytes => return Err(err()),
    })
}

fn parse_naive_datetime(s: &str) -> Option<NaiveDateTime> {
    const FORMATS: [&str; 4] = ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M"];
    FORMATS
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
        .or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)))
}

fn parse_tz_datetime(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some(d.with_timezone(&Utc));
    }
    const FORMATS: [&str; 3] = ["%Y-%m-%d %H:%M:%S%.f%:z", "%Y-%m-%d %H:%M:%S%.f%#z", "%Y-%m-%d %H:%M%:z"];
    FORMATS.iter().find_map(|f| DateTime::parse_from_str(s, f).ok()).map(|d| d.with_timezone(&Utc))
}

/// 클립보드 TSV(Excel 인용 규칙) → 행·칸. 마지막 줄바꿈은 무시한다.
pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut chars = text.chars().peekable();
    let mut at_cell_start = true;
    while let Some(c) = chars.next() {
        if at_cell_start && c == '"' {
            // 인용 칸: "" 는 따옴표 하나, 닫는 따옴표 뒤 탭·줄바꿈까지
            at_cell_start = false;
            while let Some(c) = chars.next() {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        cell.push('"');
                    } else {
                        break;
                    }
                } else {
                    cell.push(c);
                }
            }
            continue;
        }
        at_cell_start = false;
        match c {
            '\t' => {
                row.push(std::mem::take(&mut cell));
                at_cell_start = true;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                at_cell_start = true;
            }
            c => cell.push(c),
        }
    }
    if !at_cell_start || !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_by_type_keeps_decimal_exact() {
        let d = parse_input(" 1,234.50 ", Some(ColumnType::Decimal)).unwrap();
        assert_eq!(d.to_string(), "1234.50");
        assert_eq!(edit_text(&d), "1234.50");
        assert_eq!(parse_input("1e3", Some(ColumnType::Decimal)).unwrap().to_string(), "1000");
        assert_eq!(parse_input("42", Some(ColumnType::Int)), Ok(Value::Int(42)));
        assert_eq!(parse_input("4.2", Some(ColumnType::Int)), Err(ColumnType::Int));
        assert_eq!(parse_input("Yes", Some(ColumnType::Bool)), Ok(Value::Bool(true)));
        assert_eq!(parse_input("2", Some(ColumnType::Bool)), Err(ColumnType::Bool));
        assert!(matches!(parse_input("2026-10-15", Some(ColumnType::Date)), Ok(Value::Date(_))));
        assert!(matches!(parse_input("2026-10-15 09:30", Some(ColumnType::DateTime)), Ok(Value::DateTime(_))));
        assert!(matches!(parse_input("2026-10-15T09:30:01.5", Some(ColumnType::DateTime)), Ok(Value::DateTime(_))));
        assert_eq!(parse_input("2026-13-01", Some(ColumnType::Date)), Err(ColumnType::Date));
        let tz = parse_input("2026-10-15 09:00:00+09:00", Some(ColumnType::DateTimeTz)).unwrap();
        assert_eq!(tz.to_string(), "2026-10-15T00:00:00+00:00");
        // 오프셋 없이 치면 표시 시간대(기본 KST)로 읽는다. `Z`·오프셋이 있으면 그대로
        let utc = |s: &str, z| parse_input_in(s, Some(ColumnType::DateTimeTz), z).unwrap().to_string();
        assert_eq!(utc("2026-10-15 09:00:00", TimeZoneSetting::Kst), "2026-10-15T00:00:00+00:00");
        assert_eq!(utc("2026-10-15 09:00", TimeZoneSetting::Utc), "2026-10-15T09:00:00+00:00");
        assert_eq!(utc("2026-10-15", TimeZoneSetting::Fixed(-210)), "2026-10-15T03:30:00+00:00");
        assert_eq!(utc("2026-10-15T09:00:00Z", TimeZoneSetting::Kst), "2026-10-15T09:00:00+00:00");
        assert_eq!(utc("2026-10-15 09:00:00-05:00", TimeZoneSetting::Kst), "2026-10-15T14:00:00+00:00");
        assert_eq!(parse_input("2026-10-15 09:00", Some(ColumnType::DateTimeTz)).unwrap().to_string(), "2026-10-15T00:00:00+00:00");
        assert_eq!(parse_input_in("어제", Some(ColumnType::DateTimeTz), TimeZoneSetting::Kst), Err(ColumnType::DateTimeTz));
        assert_eq!(parse_input(" 앞뒤 공백 ", Some(ColumnType::Text)), Ok(Value::Text(" 앞뒤 공백 ".into())));
        assert_eq!(parse_input("x", Some(ColumnType::Bytes)), Err(ColumnType::Bytes));
    }

    #[test]
    fn tsv_with_excel_quoting() {
        assert_eq!(parse_tsv("a\tb\r\nc\td\n"), vec![vec!["a", "b"], vec!["c", "d"]]);
        assert_eq!(parse_tsv("\"x\ty\"\t\"줄\n바꿈\"\t\"\"\"q\"\"\""), vec![vec!["x\ty", "줄\n바꿈", "\"q\""]]);
        assert_eq!(parse_tsv("one"), vec![vec!["one"]]);
        assert_eq!(parse_tsv("a\t\n"), vec![vec!["a", ""]]);
        assert!(parse_tsv("").is_empty());
    }
}
