//! 선택 범위 복사 직렬화: TSV(Excel에 붙여 넣기), CSV, JSON, Markdown 표, SQL INSERT, HTML 표.
//!
//! 복사는 화면 서식이 아니라 **원래 값 전체**를 쓴다(잘린 셀은 읽어 온 만큼만 — 전체 값 읽기는 나중).

use lumi_data::Value;

use crate::data::GridSource;
use crate::format::plain_text;
use crate::selection::SelRect;

/// SQL INSERT 리터럴 방언(`lumi_export` SQL INSERT 내보내기와 같은 규칙).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SqlLiteralDialect {
    /// SQL 표준·SQLite·DuckDB: `TRUE`/`FALSE`, 바이너리 `X'0A1B'`.
    #[default]
    Standard,
    /// PostgreSQL: 바이너리 `'\x0a1b'`(bytea).
    Postgres,
    /// MySQL·MariaDB: 문자열의 `\`·NUL 이스케이프, 바이너리 `X'..'`.
    MySql,
    /// SQL Server: 불리언 `1`/`0`, 바이너리 `0x..`, ASCII 가 아닌 글은 `N'..'`.
    SqlServer,
    /// Oracle: 불리언 `1`/`0`, 바이너리 `HEXTORAW('..')`, 날짜·시각 `DATE '..'`·`TIMESTAMP '..'`.
    Oracle,
}

/// SQL INSERT 복사 설정.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlInsertOptions {
    /// 대상 테이블 이름(이미 필요한 만큼 인용된 이름). 모르면 앱이 자리 표시 이름을 준다.
    pub table: String,
    /// 식별자 인용 문자(`"`, 대괄호는 아직 없음).
    pub quote: char,
    /// 값 리터럴 방언.
    pub dialect: SqlLiteralDialect,
}

impl Default for SqlInsertOptions {
    fn default() -> Self {
        Self {
            table: "my_table".into(),
            quote: '"',
            dialect: SqlLiteralDialect::Standard,
        }
    }
}

/// 복사 형식.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyFormat {
    /// 탭 구분(Excel 호환 인용).
    Tsv,
    /// 쉼표 구분(RFC 4180).
    Csv,
    /// 객체 배열(열 이름 = 키).
    Json,
    /// Markdown 표(머리글 항상 포함).
    Markdown,
    /// 행마다 `INSERT INTO … VALUES (…);`
    SqlInsert(SqlInsertOptions),
    /// HTML `<table>`(머리글 `<th>`, 숫자 열 오른쪽 정렬). 메일·문서 편집기에 붙여 넣기(원본 `grid.data.copy_html`).
    Html,
}

/// 선택 범위를 직렬화한다. `order`는 화면 행 → 원천 행 표, `rect`는 화면 좌표다.
/// `with_header`는 TSV·CSV에만 쓰인다(JSON·Markdown·SQL은 언제나 열 이름을 쓴다).
pub fn serialize(
    source: &dyn GridSource,
    order: &[usize],
    rect: &SelRect,
    format: &CopyFormat,
    with_header: bool,
) -> String {
    let cols: Vec<usize> = rect.cols.clone().collect();
    serialize_cols(source, order, rect.rows.clone(), &cols, format, with_header)
}

/// [`serialize`]와 같고 열을 목록으로 준다(숨긴 열을 뺀 선택 범위).
pub fn serialize_cols(
    source: &dyn GridSource,
    order: &[usize],
    view_rows: std::ops::Range<usize>,
    cols: &[usize],
    format: &CopyFormat,
    with_header: bool,
) -> String {
    let columns = source.columns();
    let cols: Vec<usize> = cols.iter().copied().filter(|c| *c < columns.len()).collect();
    let rows: Vec<usize> = view_rows.filter_map(|r| order.get(r).copied()).collect();
    let names: Vec<&str> = cols.iter().map(|&c| columns[c].name.as_str()).collect();
    let cell = |r: usize, c: usize| source.value(r, c);
    let mut out = String::new();

    match format {
        CopyFormat::Tsv | CopyFormat::Csv => {
            let (sep, quote): (char, fn(&str) -> bool) = match format {
                CopyFormat::Tsv => ('\t', |s| s.contains(['\t', '\n', '\r', '"'])),
                _ => (',', |s| s.contains([',', '\n', '\r', '"'])),
            };
            let mut push_line = |fields: &mut dyn Iterator<Item = String>| {
                let mut first = true;
                for f in fields {
                    if !first {
                        out.push(sep);
                    }
                    first = false;
                    if quote(&f) {
                        out.push('"');
                        out.push_str(&f.replace('"', "\"\""));
                        out.push('"');
                    } else {
                        out.push_str(&f);
                    }
                }
                out.push('\n');
            };
            if with_header {
                push_line(&mut names.iter().map(|s| s.to_string()));
            }
            for &r in &rows {
                push_line(&mut cols.iter().map(|&c| plain_text(&cell(r, c))));
            }
            // 셀 하나만 복사할 때는 끝 줄바꿈 없이(편집기에 바로 붙여 넣기 좋게).
            if rows.len() == 1 && cols.len() == 1 && !with_header {
                out.pop();
            }
        }
        CopyFormat::Json => {
            out.push('[');
            for (i, &r) in rows.iter().enumerate() {
                out.push_str(if i == 0 { "\n  {" } else { ",\n  {" });
                for (j, &c) in cols.iter().enumerate() {
                    if j > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&json_string(names[j]));
                    out.push_str(": ");
                    out.push_str(&json_value(&cell(r, c)));
                }
                out.push('}');
            }
            out.push_str(if rows.is_empty() { "]" } else { "\n]" });
        }
        CopyFormat::Markdown => {
            let esc = |s: &str| s.replace('|', "\\|").replace("\r\n", "<br>").replace('\n', "<br>");
            out.push('|');
            for n in &names {
                out.push(' ');
                out.push_str(&esc(n));
                out.push_str(" |");
            }
            out.push_str("\n|");
            for &c in &cols {
                let right = matches!(columns[c].align, crate::data::Align::Right);
                out.push_str(if right { " ---: |" } else { " --- |" });
            }
            out.push('\n');
            for &r in &rows {
                out.push('|');
                for &c in &cols {
                    out.push(' ');
                    out.push_str(&esc(&plain_text(&cell(r, c))));
                    out.push_str(" |");
                }
                out.push('\n');
            }
        }
        CopyFormat::SqlInsert(opt) => {
            let col_list = names
                .iter()
                .map(|n| quote_ident(n, opt.quote))
                .collect::<Vec<_>>()
                .join(", ");
            for &r in &rows {
                let values = cols
                    .iter()
                    .map(|&c| sql_literal(&cell(r, c), opt.dialect))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push_str(&format!(
                    "INSERT INTO {} ({col_list}) VALUES ({values});\n",
                    opt.table
                ));
            }
        }
        CopyFormat::Html => {
            let right = |c: usize| matches!(columns[c].align, crate::data::Align::Right);
            out.push_str("<table>\n<thead><tr>");
            for n in &names {
                out.push_str("<th>");
                out.push_str(&html_escape(n));
                out.push_str("</th>");
            }
            out.push_str("</tr></thead>\n<tbody>\n");
            for &r in &rows {
                out.push_str("<tr>");
                for &c in &cols {
                    let v = cell(r, c);
                    out.push_str(if right(c) { "<td align=\"right\">" } else { "<td>" });
                    if !v.is_null() {
                        out.push_str(&html_escape(&plain_text(&v)).replace('\n', "<br>"));
                    }
                    out.push_str("</td>");
                }
                out.push_str("</tr>\n");
            }
            out.push_str("</tbody>\n</table>\n");
        }
    }
    out
}

/// HTML 글 이스케이프(`& < > "`). 표 칸 안 글이라 이것으로 충분하다.
fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn json_value(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) if f.is_finite() => plain_text(v),
        // JSON에는 무한·NaN이 없다.
        Value::Float(_) => "null".into(),
        Value::Decimal(_) => plain_text(v),
        other => json_string(&plain_text(other)),
    }
}

/// 영문 소문자·숫자·`_`로만 된 이름(숫자로 시작하지 않음)은 그대로, 아니면 인용한다.
fn quote_ident(name: &str, q: char) -> String {
    let simple = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if simple {
        name.to_string()
    } else {
        let doubled = name.replace(q, &format!("{q}{q}"));
        format!("{q}{doubled}{q}")
    }
}

fn sql_literal(v: &Value, d: SqlLiteralDialect) -> String {
    use SqlLiteralDialect as D;
    let quote = |s: &str| -> String {
        let mut out = String::with_capacity(s.len() + 3);
        if d == D::SqlServer && !s.is_ascii() {
            out.push('N');
        }
        out.push('\'');
        for c in s.chars() {
            match c {
                '\'' => out.push_str("''"),
                // MySQL·MariaDB 의 `\`는 이스케이프다(두 번 쓰지 않으면 `'C:\'`가 닫는 따옴표를 삼킨다)
                '\\' if d == D::MySql => out.push_str("\\\\"),
                '\0' if d == D::MySql => out.push_str("\\0"),
                c => out.push(c),
            }
        }
        out.push('\'');
        out
    };
    match v {
        Value::Null => "NULL".into(),
        // SQL Server 에는 TRUE/FALSE 리터럴이 없다(bit 1/0). Oracle 은 23ai 전에는 SQL BOOLEAN 이 없다
        Value::Bool(b) if matches!(d, D::SqlServer | D::Oracle) => (if *b { "1" } else { "0" }).into(),
        Value::Bool(b) => (if *b { "TRUE" } else { "FALSE" }).into(),
        Value::Int(_) | Value::Decimal(_) => plain_text(v),
        Value::Float(f) if f.is_finite() => plain_text(v),
        Value::Float(_) => "NULL".into(),
        Value::Bytes(b) => {
            let mut hex = String::with_capacity(b.len() * 2);
            crate::format::push_hex(&mut hex, b, false);
            match d {
                D::Postgres => format!("'\\x{hex}'"),
                D::SqlServer => format!("0x{hex}"),
                D::Oracle => format!("HEXTORAW('{hex}')"),
                D::Standard | D::MySql => format!("X'{hex}'"),
            }
        }
        // Oracle: 글 → 날짜 암묵 변환은 세션 NLS 를 따르므로 ANSI 리터럴로 쓴다
        Value::Date(x) if d == D::Oracle => format!("DATE '{}'", x.format("%Y-%m-%d")),
        Value::DateTime(x) if d == D::Oracle => format!("TIMESTAMP '{}'", x.format("%Y-%m-%d %H:%M:%S%.f")),
        Value::DateTimeTz(x) if d == D::Oracle => format!("TIMESTAMP '{} +00:00'", x.naive_utc().format("%Y-%m-%d %H:%M:%S%.f")),
        other => quote(&plain_text(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{GridColumn, RowsSource};
    use lumi_data::ColumnType;

    fn source() -> RowsSource {
        RowsSource {
            columns: vec![
                GridColumn::new("id", Some(ColumnType::Int)),
                GridColumn::new("Name", Some(ColumnType::Text)),
                GridColumn::new("amt", Some(ColumnType::Float)),
            ],
            rows: vec![
                vec![Value::Int(1), Value::Text("a\tb".into()), Value::Float(1.5)],
                vec![Value::Int(2), Value::Text("it's \"x\"".into()), Value::Null],
                vec![Value::Int(3), Value::Text("p|q".into()), Value::Float(2.0)],
            ],
        }
    }

    fn all() -> SelRect {
        SelRect { rows: 0..3, cols: 0..3 }
    }

    #[test]
    fn tsv_quotes_like_excel_and_header() {
        let s = source();
        let out = serialize(&s, &[0, 1, 2], &all(), &CopyFormat::Tsv, true);
        assert_eq!(
            out,
            "id\tName\tamt\n1\t\"a\tb\"\t1.5\n2\t\"it's \"\"x\"\"\"\t\n3\tp|q\t2\n"
        );
    }

    #[test]
    fn single_cell_has_no_trailing_newline_and_follows_order() {
        let s = source();
        let rect = SelRect { rows: 0..1, cols: 0..1 };
        assert_eq!(serialize(&s, &[2, 1, 0], &rect, &CopyFormat::Tsv, false), "3");
    }

    #[test]
    fn csv() {
        let s = source();
        let rect = SelRect { rows: 0..2, cols: 1..3 };
        let out = serialize(&s, &[0, 1, 2], &rect, &CopyFormat::Csv, false);
        assert_eq!(out, "a\tb,1.5\n\"it's \"\"x\"\"\",\n");
    }

    #[test]
    fn json_types() {
        let s = source();
        let rect = SelRect { rows: 1..2, cols: 0..3 };
        let out = serialize(&s, &[0, 1, 2], &rect, &CopyFormat::Json, false);
        assert_eq!(out, "[\n  {\"id\": 2, \"Name\": \"it's \\\"x\\\"\", \"amt\": null}\n]");
        let empty = SelRect { rows: 0..0, cols: 0..3 };
        assert_eq!(serialize(&s, &[], &empty, &CopyFormat::Json, false), "[]");
    }

    #[test]
    fn markdown_escapes_pipes_and_aligns_numbers() {
        let s = source();
        let rect = SelRect { rows: 2..3, cols: 0..2 };
        let out = serialize(&s, &[0, 1, 2], &rect, &CopyFormat::Markdown, false);
        assert_eq!(out, "| id | Name |\n| ---: | --- |\n| 3 | p\\|q |\n");
    }

    #[test]
    fn sql_insert_literals_and_quoting() {
        let s = source();
        let rect = SelRect { rows: 0..2, cols: 0..3 };
        let opt = SqlInsertOptions { table: "public.t".into(), ..Default::default() };
        let out = serialize(&s, &[0, 1, 2], &rect, &CopyFormat::SqlInsert(opt), false);
        assert_eq!(
            out,
            "INSERT INTO public.t (id, \"Name\", amt) VALUES (1, 'a\tb', 1.5);\n\
             INSERT INTO public.t (id, \"Name\", amt) VALUES (2, 'it''s \"x\"', NULL);\n"
        );
        assert_eq!(sql_literal(&Value::Bytes(vec![1, 255]), SqlLiteralDialect::Standard), "X'01ff'");
        assert_eq!(sql_literal(&Value::Bytes(vec![1]), SqlLiteralDialect::Postgres), "'\\x01'");
    }

    /// 방언별 리터럴: 불리언·바이너리·MySQL 백슬래시·SQL Server 유니코드·Oracle 날짜.
    #[test]
    fn sql_insert_literals_follow_dialect() {
        use SqlLiteralDialect as D;
        let t = Value::Bool(true);
        assert_eq!(sql_literal(&t, D::Standard), "TRUE");
        assert_eq!(sql_literal(&t, D::Postgres), "TRUE");
        assert_eq!(sql_literal(&t, D::MySql), "TRUE");
        assert_eq!(sql_literal(&t, D::SqlServer), "1");
        assert_eq!(sql_literal(&Value::Bool(false), D::Oracle), "0");
        let b = Value::Bytes(vec![0xAB, 1]);
        assert_eq!(sql_literal(&b, D::SqlServer), "0xab01");
        assert_eq!(sql_literal(&b, D::Oracle), "HEXTORAW('ab01')");
        assert_eq!(sql_literal(&b, D::MySql), "X'ab01'");
        let path = Value::Text(r"C:\temp\".into());
        assert_eq!(sql_literal(&path, D::MySql), r"'C:\\temp\\'");
        assert_eq!(sql_literal(&Value::Text("a\0b".into()), D::MySql), r"'a\0b'");
        assert_eq!(sql_literal(&path, D::Postgres), r"'C:\temp\'");
        assert_eq!(sql_literal(&Value::Text("알파".into()), D::SqlServer), "N'알파'");
        assert_eq!(sql_literal(&Value::Text("it's".into()), D::SqlServer), "'it''s'");
        let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        assert_eq!(sql_literal(&Value::Date(day), D::Oracle), "DATE '2026-01-02'");
        assert_eq!(sql_literal(&Value::DateTime(day.and_hms_opt(3, 4, 5).unwrap()), D::Oracle), "TIMESTAMP '2026-01-02 03:04:05'");
        // 전체 INSERT(MySQL): 백틱 인용 + 백슬래시
        let s = RowsSource { columns: vec![GridColumn::new("p", Some(ColumnType::Text))], rows: vec![vec![path.clone()]] };
        let opt = SqlInsertOptions { table: "t".into(), quote: '`', dialect: D::MySql };
        let out = serialize(&s, &[0], &SelRect { rows: 0..1, cols: 0..1 }, &CopyFormat::SqlInsert(opt), false);
        assert_eq!(out, "INSERT INTO t (p) VALUES ('C:\\\\temp\\\\');\n");
    }

    /// 큰 복사 시간(디버그 빌드, docs/88 S11). `cargo test -p lumi-grid -- --ignored copy_cost --nocapture`
    #[test]
    #[ignore]
    fn copy_cost() {
        let (rows, cols) = (100_000usize, 20usize);
        let columns: Vec<GridColumn> = (0..cols)
            .map(|c| match c % 4 {
                0 => GridColumn::new(format!("i{c}"), Some(ColumnType::Int)),
                1 => GridColumn::new(format!("t{c}"), Some(ColumnType::Text)),
                2 => GridColumn::new(format!("f{c}"), Some(ColumnType::Float)),
                _ => GridColumn::new(format!("b{c}"), Some(ColumnType::Bytes)),
            })
            .collect();
        let data: Vec<Vec<Value>> = (0..rows)
            .map(|r| {
                (0..cols)
                    .map(|c| match c % 4 {
                        0 => Value::Int(r as i64 * 7),
                        1 => Value::Text(format!("고객 {r} 이름\t메모")),
                        2 => Value::Float(r as f64 / 3.0),
                        _ => Value::Bytes((0..16u8).map(|b| b.wrapping_mul(r as u8)).collect()),
                    })
                    .collect()
            })
            .collect();
        let s = RowsSource { columns, rows: data };
        let order: Vec<usize> = (0..rows).collect();
        let rect = SelRect { rows: 0..rows, cols: 0..cols };
        for (name, f) in [("TSV", CopyFormat::Tsv), ("SQL", CopyFormat::SqlInsert(SqlInsertOptions::default())), ("JSON", CopyFormat::Json)] {
            let t = std::time::Instant::now();
            let out = serialize(&s, &order, &rect, &f, true);
            eprintln!("복사 {name} {rows}×{cols}: {:.0} ms, {} MB", t.elapsed().as_secs_f64() * 1000.0, out.len() / (1 << 20));
        }
        // 16진만 따로: 예전(바이트마다 format!) / 지금(표 조회)
        let blobs: Vec<&Vec<u8>> = s.rows.iter().flat_map(|r| r.iter()).filter_map(|v| if let Value::Bytes(b) = v { Some(b) } else { None }).collect();
        let t = std::time::Instant::now();
        let mut n = 0;
        for b in &blobs {
            let mut h = String::with_capacity(2 + b.len() * 2);
            for byte in b.iter() {
                h.push_str(&format!("{byte:02X}"));
            }
            n += h.len();
        }
        let t_old = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        for b in &blobs {
            let mut h = String::with_capacity(2 + b.len() * 2);
            crate::format::push_hex(&mut h, b, true);
            n += h.len();
        }
        eprintln!("16진 {}셀: 예전 {t_old:.0} ms → 지금 {:.0} ms ({n})", blobs.len(), t.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    fn html_table_escapes_and_skips_columns() {
        let s = source();
        let out = serialize_cols(&s, &[0, 1, 2], 1..3, &[0, 1], &CopyFormat::Html, false);
        assert_eq!(
            out,
            "<table>\n<thead><tr><th>id</th><th>Name</th></tr></thead>\n<tbody>\n\
             <tr><td align=\"right\">2</td><td>it's &quot;x&quot;</td></tr>\n\
             <tr><td align=\"right\">3</td><td>p|q</td></tr>\n</tbody>\n</table>\n"
        );
    }
}
