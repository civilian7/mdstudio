//! 열 필터(툴킷 독립): 머리글 → 고유 값 체크 목록(원본 LumiQuery `SCGridFilter`, docs/33 G2).
//!
//! - 필터는 **읽은 행**(지금 결과 페이지)을 거른다. 새 행(제출 전)은 늘 보인다.
//! - 값 비교는 글 열쇠([`key_text`])로 한다: 글은 그대로, 수·날짜는 복사와 같은 평문, 바이너리는 앞 32바이트 16진 + 크기.
//!   열쇠 글은 행마다 새로 만들지 않으려고 버퍼에 쓴다(글 셀은 버퍼 없이 바로 찾는다).
//! - 고유 값 목록([`distinct`])은 **다른 열의 필터를 통과한 행**에서 센다(Excel 과 같다). 값 순서는 정렬 순서
//!   ([`crate::sort::compare_values`], NULL 이 맨 앞).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use lumi_data::Value;

use crate::data::ValueRef;
use crate::format::plain_text;
use crate::sort::compare_values;

/// 바이너리 열쇠에 쓰는 앞쪽 바이트 수.
const BYTES_KEY: usize = 32;

/// 열 하나의 필터: 남길 값(열쇠 글)과 NULL 을 남길지.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnFilter {
    pub null: bool,
    pub values: HashSet<String>,
}

impl ColumnFilter {
    /// 값 하나만 남기는 필터("이 값으로 거르기").
    pub fn only(value: &Value) -> Self {
        let mut f = Self::default();
        match value {
            Value::Null => f.null = true,
            v => {
                let mut buf = String::new();
                f.values.insert(key_text(v, &mut buf).to_string());
            }
        }
        f
    }

    /// 이 값을 남기는가. `buf`는 열쇠 글을 만드는 데 다시 쓰는 버퍼다.
    pub fn accepts(&self, value: &Value, buf: &mut String) -> bool {
        match value {
            Value::Null => self.null,
            v => self.values.contains(key_text(v, buf)),
        }
    }

    /// [`Self::accepts`]의 빌린 값판(셀을 복제하지 않는다, docs/88 10.3 Q4).
    pub fn accepts_ref(&self, value: ValueRef<'_>, buf: &mut String) -> bool {
        match value {
            ValueRef::Null => self.null,
            v => self.values.contains(key_text_ref(v, buf)),
        }
    }

    /// 남기는 값 수(NULL 포함).
    pub fn len(&self) -> usize {
        self.values.len() + usize::from(self.null)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// 값의 열쇠 글. 글 값은 그대로(`buf`를 쓰지 않는다), 나머지는 `buf`에 써서 돌려준다.
pub fn key_text<'a>(value: &'a Value, buf: &'a mut String) -> &'a str {
    key_text_ref(ValueRef::of(value), buf)
}

/// [`key_text`]의 빌린 값판.
pub fn key_text_ref<'a>(value: ValueRef<'a>, buf: &'a mut String) -> &'a str {
    match value {
        ValueRef::Text(s) => s,
        ValueRef::Bytes(b) => {
            buf.clear();
            buf.push_str("0x");
            for byte in b.iter().take(BYTES_KEY) {
                let _ = write!(buf, "{byte:02X}");
            }
            if b.len() > BYTES_KEY {
                let _ = write!(buf, "…({})", b.len());
            }
            buf.as_str()
        }
        ValueRef::Int(i) => {
            buf.clear();
            let _ = write!(buf, "{i}");
            buf.as_str()
        }
        v => {
            *buf = plain_text(&v.to_value());
            buf.as_str()
        }
    }
}

/// 고유 값 하나(체크 목록의 줄).
#[derive(Clone, Debug, PartialEq)]
pub struct DistinctValue {
    /// NULL 줄.
    pub null: bool,
    /// 열쇠 글(필터에 넣는 값). NULL 이면 빈 글.
    pub key: String,
    /// 이 값을 가진 행 수.
    pub count: usize,
    /// 대표 값(정렬·표시).
    pub sample: Value,
}

/// 값 목록에서 고유 값과 개수를 센다(NULL 맨 앞, 나머지는 값 정렬 순서).
pub fn distinct(values: impl IntoIterator<Item = Value>) -> Vec<DistinctValue> {
    let mut nulls = 0usize;
    let mut map: HashMap<String, (usize, Value)> = HashMap::new();
    let mut buf = String::new();
    for v in values {
        if v.is_null() {
            nulls += 1;
            continue;
        }
        let k = key_text(&v, &mut buf);
        if let Some(e) = map.get_mut(k) {
            e.0 += 1;
        } else {
            map.insert(k.to_string(), (1, v));
        }
    }
    let mut out: Vec<DistinctValue> =
        map.into_iter().map(|(key, (count, sample))| DistinctValue { null: false, key, count, sample }).collect();
    out.sort_by(|a, b| compare_values(&a.sample, &b.sample).then_with(|| a.key.cmp(&b.key)));
    if nulls > 0 {
        out.insert(0, DistinctValue { null: true, key: String::new(), count: nulls, sample: Value::Null });
    }
    out
}

/// 체크 목록에서 고른 줄로 필터를 만든다. 모두 골랐으면 `None`(필터 없음).
pub fn filter_from(list: &[DistinctValue], checked: impl Fn(usize) -> bool) -> Option<ColumnFilter> {
    let mut f = ColumnFilter::default();
    let mut all = true;
    for (i, d) in list.iter().enumerate() {
        if !checked(i) {
            all = false;
            continue;
        }
        if d.null {
            f.null = true;
        } else {
            f.values.insert(d.key.clone());
        }
    }
    (!all).then_some(f)
}

/// 찾기 글이 줄에 맞는가(대소문자 무시, 열쇠 글 안에 들어 있음). 빈 찾기 글은 모두 맞는다.
/// NULL 줄은 `null_label`(화면 표시, 예: `<null>`)로 찾는다.
pub fn matches_search(d: &DistinctValue, search: &str, null_label: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    let hay = if d.null { null_label } else { d.key.as_str() };
    contains_ignore_case(hay, search)
}

fn contains_ignore_case(hay: &str, needle: &str) -> bool {
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        return n.len() <= h.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_counts_sorts_and_puts_null_first() {
        let vals = vec![Value::Int(3), Value::Null, Value::Int(1), Value::Int(3), Value::Text("x".into())];
        let d = distinct(vals);
        let keys: Vec<(&str, usize, bool)> = d.iter().map(|d| (d.key.as_str(), d.count, d.null)).collect();
        assert_eq!(keys, vec![("", 1, true), ("1", 1, false), ("3", 2, false), ("x", 1, false)]);
    }

    #[test]
    fn filter_accepts_by_key_and_from_checklist() {
        let d = distinct(vec![Value::Int(1), Value::Int(2), Value::Null, Value::Text("가".into())]);
        // NULL, 1, 2, 가 → 1 과 가 만
        let f = filter_from(&d, |i| i == 1 || i == 3).unwrap();
        let mut buf = String::new();
        assert!(f.accepts(&Value::Int(1), &mut buf));
        assert!(!f.accepts(&Value::Int(2), &mut buf));
        assert!(!f.accepts(&Value::Null, &mut buf));
        assert!(f.accepts(&Value::Text("가".into()), &mut buf));
        assert_eq!(f.len(), 2);
        // 모두 고르면 필터 없음
        assert_eq!(filter_from(&d, |_| true), None);
        // 하나만
        let only = ColumnFilter::only(&Value::Null);
        assert!(only.accepts(&Value::Null, &mut buf) && !only.accepts(&Value::Int(1), &mut buf));
    }

    #[test]
    fn bytes_key_and_search() {
        let mut buf = String::new();
        assert_eq!(key_text(&Value::Bytes(vec![1, 0xab]), &mut buf), "0x01AB");
        let long = vec![0u8; 40];
        assert!(key_text(&Value::Bytes(long), &mut buf).ends_with("…(40)"));
        let d = distinct(vec![Value::Text("Seoul".into()), Value::Text("서울".into()), Value::Null]);
        assert!(matches_search(&d[1], "SEO", "<null>"));
        assert!(!matches_search(&d[2], "seo", "<null>"));
        assert!(matches_search(&d[2], "서", "<null>"));
        assert!(matches_search(&d[0], "null", "<null>"));
    }
}
