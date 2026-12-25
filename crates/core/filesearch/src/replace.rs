//! 여러 파일 바꾸기(2026-11-24, docs/24 '파일 찾기'): 내용 찾기와 **같은 일치 규칙**(대소문자·낱말·정규식·여러 줄)으로 파일 글을
//! 바꿔 쓴다. 툴킷 독립 — 화면(확인·로컬 기록·열린 탭)은 앱이 맡는다.
//!
//! - 비교기: 글자 그대로면 `regex::escape`, 낱말이면 앞뒤 `\b`, 대소문자 무시, 정규식 + 여러 줄이면 `(?m)`(찾기와 같게 `.`은 줄 바꿈 제외).
//!   줄 단위 찾기와 같게 여러 줄이 아니면 일치가 줄을 넘지 못한다(`\n`을 맞추는 식은 그 줄에서 끝나야 한다 — 글자 그대로는 원래 못 넘는다).
//! - 바꿀 글: 정규식이면 `$1`·`${이름}`을 펼치고(`$$` = `$`), 글자 그대로면 그대로.
//! - 파일: 인코딩을 지킨다(UTF-8, BOM 있는 UTF-8, CP949). UTF-16 과 CP949 로 쓸 수 없는 글자가 생기면 건너뛴다.
//!   줄 끝(`\r\n`)은 글 안에 그대로라 지켜진다. 같은 폴더 임시 파일에 쓴 뒤 이름을 바꿔 덮는다(중간에 실패해도 원본이 남는다).

use std::borrow::Cow;
use std::path::Path;

use crate::text::{self, TextEncoding};
use crate::{Options, QueryError};

/// 바꾸기 비교기.
#[derive(Clone, Debug)]
pub struct Replacer {
    re: regex::Regex,
    with: String,
    expand: bool,
}

/// 파일 하나를 바꾼 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileOutcome {
    /// 바꿨다(바꾼 곳 수, 바꾸기 전 글 — 되돌리기 기록용).
    Replaced { count: usize, before: String },
    /// 지금 글에는 일치가 없다(찾은 뒤 바뀌었다).
    NoMatch,
    /// 건너뜀(까닭).
    Skipped(SkipReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// 글로 읽지 못했다(바이너리·알 수 없는 인코딩).
    NotText,
    /// UTF-16 은 쓰지 않는다.
    Utf16,
    /// CP949 로 쓸 수 없는 글자가 생긴다.
    Unencodable,
    /// 읽기·쓰기 실패(OS 오류 글).
    Io(String),
}

impl Replacer {
    /// 찾기 옵션과 같은 일치 규칙의 비교기.
    pub fn new(query: &str, with: &str, opt: &Options) -> Result<Self, QueryError> {
        if query.is_empty() {
            return Err(QueryError::Empty);
        }
        let body = if opt.regex { query.to_string() } else { regex::escape(query) };
        let body = if opt.whole_word { format!(r"\b(?:{body})\b") } else { body };
        let flags = if opt.regex && opt.multiline { "(?m)" } else { "" };
        let re = regex::RegexBuilder::new(&format!("{flags}{body}"))
            .case_insensitive(!opt.case_sensitive)
            .size_limit(1 << 22)
            .build()
            .map_err(|e| QueryError::BadRegex(e.to_string()))?;
        Ok(Self { re, with: with.to_string(), expand: opt.regex })
    }

    /// 글 하나를 바꾼다(바꾼 글, 바꾼 곳 수). 여러 줄이 아니면 줄마다 따로 맞춘다(일치가 줄을 넘지 않게 — 찾기와 같다).
    pub fn replace_text<'a>(&self, text: &'a str, multiline: bool) -> (Cow<'a, str>, usize) {
        if multiline {
            return self.replace_piece(text);
        }
        let mut out = String::with_capacity(text.len());
        let mut count = 0;
        for line in text.split_inclusive('\n') {
            // 줄 끝(`\r\n`·`\n`)은 맞추지 않는다
            let body_len = line.trim_end_matches(['\n', '\r']).len();
            let (body, end) = line.split_at(body_len);
            let (b, n) = self.replace_piece(body);
            out.push_str(&b);
            out.push_str(end);
            count += n;
        }
        if count == 0 { (Cow::Borrowed(text), 0) } else { (Cow::Owned(out), count) }
    }

    fn replace_piece<'a>(&self, text: &'a str) -> (Cow<'a, str>, usize) {
        let count = self.re.find_iter(text).count();
        if count == 0 {
            return (Cow::Borrowed(text), 0);
        }
        let out = if self.expand { self.re.replace_all(text, self.with.as_str()) } else { self.re.replace_all(text, regex::NoExpand(&self.with)) };
        (out, count)
    }

    /// 파일 하나를 바꿔 쓴다.
    pub fn apply_file(&self, path: &Path, multiline: bool) -> FileOutcome {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return FileOutcome::Skipped(SkipReason::Io(e.to_string())),
        };
        let Some((text, encoding)) = text::decode(&bytes) else { return FileOutcome::Skipped(SkipReason::NotText) };
        if matches!(encoding, TextEncoding::Utf16Le | TextEncoding::Utf16Be) {
            return FileOutcome::Skipped(SkipReason::Utf16);
        }
        let (new, count) = self.replace_text(&text, multiline);
        if count == 0 {
            return FileOutcome::NoMatch;
        }
        let out: Vec<u8> = match encoding {
            TextEncoding::Utf8 => new.as_bytes().to_vec(),
            TextEncoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], new.as_bytes()].concat(),
            TextEncoding::Cp949 => {
                let (b, _, unmappable) = encoding_rs::EUC_KR.encode(&new);
                if unmappable {
                    return FileOutcome::Skipped(SkipReason::Unencodable);
                }
                b.into_owned()
            }
            TextEncoding::Utf16Le | TextEncoding::Utf16Be => unreachable!("위에서 걸렀다"),
        };
        if let Err(e) = write_atomic(path, &out) {
            return FileOutcome::Skipped(SkipReason::Io(e.to_string()));
        }
        FileOutcome::Replaced { count, before: text.into_owned() }
    }
}

/// 같은 폴더 임시 파일에 쓰고 이름을 바꿔 덮는다(원래 권한은 그대로 — 새 파일이 아니라 덮어쓰기).
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut tmp, bytes)?;
    tmp.as_file().sync_all()?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(tmp.path(), meta.permissions());
    }
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt(case: bool, word: bool, regex: bool, multiline: bool) -> Options {
        Options { case_sensitive: case, whole_word: word, regex, multiline, ..Options::default() }
    }

    #[test]
    fn literal_case_word_and_regex_groups() {
        let r = Replacer::new("a.b", "X", &opt(false, false, false, false)).unwrap();
        assert_eq!(r.replace_text("a.b A.B axb", false), (Cow::Owned::<str>("X X axb".into()), 2), "글자 그대로(. 은 점), 대소문자 무시");
        let r = Replacer::new("id", "key", &opt(true, true, false, false)).unwrap();
        assert_eq!(r.replace_text("id, ID, uid, id_x, (id)", false).0, "key, ID, uid, id_x, (key)", "낱말·대소문자 구분");
        let r = Replacer::new(r"(\w+)_id", "${1}Id", &opt(false, false, true, false)).unwrap();
        assert_eq!(r.replace_text("user_id = order_id", false), (Cow::Owned::<str>("userId = orderId".into()), 2));
        let r = Replacer::new("$", "$1", &opt(false, false, false, false)).unwrap();
        assert_eq!(r.replace_text("a$b", false).0, "a$1b", "글자 그대로면 바꿀 글도 그대로");
        assert!(Replacer::new("(", "x", &opt(false, false, true, false)).is_err());
        assert!(Replacer::new("", "x", &Options::default()).is_err());
    }

    #[test]
    fn lines_keep_endings_and_matches_do_not_cross_lines() {
        let r = Replacer::new(r"b\s+c", "Z", &opt(false, false, true, false)).unwrap();
        assert_eq!(r.replace_text("a b\r\nc d\r\nb  c\r\n", false), (Cow::Owned::<str>("a b\r\nc d\r\nZ\r\n".into()), 1), "줄을 넘지 않고 CRLF 그대로");
        assert_eq!(r.replace_text("a b\nc", true).0, "a Z", "여러 줄이면 넘는다");
        let r = Replacer::new("q", "w", &Options::default()).unwrap();
        assert!(matches!(r.replace_text("none", false), (Cow::Borrowed(_), 0)));
    }

    #[test]
    fn files_keep_encoding_and_skip_what_cannot_be_written() {
        let dir = tempfile::tempdir().unwrap();
        let r = Replacer::new("주문", "발주", &Options::default()).unwrap();
        let utf8 = dir.path().join("a.sql");
        std::fs::write(&utf8, "SELECT '주문'\r\nFROM 주문;\r\n").unwrap();
        assert!(matches!(r.apply_file(&utf8, false), FileOutcome::Replaced { count: 2, ref before } if before.contains("주문")));
        assert_eq!(std::fs::read_to_string(&utf8).unwrap(), "SELECT '발주'\r\nFROM 발주;\r\n");
        let bom = dir.path().join("b.sql");
        std::fs::write(&bom, [&[0xEF, 0xBB, 0xBF][..], "주문".as_bytes()].concat()).unwrap();
        assert!(matches!(r.apply_file(&bom, false), FileOutcome::Replaced { count: 1, .. }));
        assert_eq!(std::fs::read(&bom).unwrap(), [&[0xEF, 0xBB, 0xBF][..], "발주".as_bytes()].concat(), "BOM 그대로");
        let cp = dir.path().join("c.sql");
        std::fs::write(&cp, encoding_rs::EUC_KR.encode("-- 주문 목록\nSELECT 1;\n").0).unwrap();
        assert!(matches!(r.apply_file(&cp, false), FileOutcome::Replaced { count: 1, .. }));
        assert_eq!(encoding_rs::EUC_KR.decode(&std::fs::read(&cp).unwrap()).0, "-- 발주 목록\nSELECT 1;\n", "CP949 로 다시 쓴다");
        // CP949 로 쓸 수 없는 글자로 바꾸면 건너뛴다(파일은 그대로)
        let emoji = Replacer::new("목록", "🙂", &Options::default()).unwrap();
        let before = std::fs::read(&cp).unwrap();
        assert_eq!(emoji.apply_file(&cp, false), FileOutcome::Skipped(SkipReason::Unencodable));
        assert_eq!(std::fs::read(&cp).unwrap(), before);
        let u16 = dir.path().join("d.sql");
        let mut b = vec![0xFF, 0xFE];
        b.extend("주문".encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&u16, b).unwrap();
        assert_eq!(r.apply_file(&u16, false), FileOutcome::Skipped(SkipReason::Utf16));
        assert_eq!(r.apply_file(&utf8, false), FileOutcome::NoMatch, "이미 바뀜");
        assert!(matches!(r.apply_file(&dir.path().join("없음.sql"), false), FileOutcome::Skipped(SkipReason::Io(_))));
    }
}
