//! 관대한 JSON 읽기 — 델파이 정의 파일은 엄격한 JSON 이 아닌 것이 섞여 있다.
//!
//! 받아 주는 것(엄격한 파서는 실패): 문자열 안 날것의 제어 문자(탭·줄바꿈), 모르는 이스케이프
//! (`\S` → 역슬래시와 글자 그대로), 끝 쉼표, `//`·`/* */` 주석. 키 차례와 같은 키 여럿을 그대로
//! 두고(`get` 은 첫 것), 수는 글 그대로 둔다(정의에는 수를 쓰지 않는다).

/// JSON 값.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// 수는 원문 그대로.
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    /// 키 차례 보존, 같은 키 허용.
    Obj(Vec<(String, Json)>),
}

/// 읽기 실패: 줄·칸(1부터)과 까닭.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JSON {}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for JsonError {}

static NULL: Json = Json::Null;

impl Json {
    /// 개체의 `key` 값(첫 것). 개체가 아니거나 없으면 `None`.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `get` 과 같되 없으면 `Null`.
    pub fn at(&self, key: &str) -> &Json {
        self.get(key).unwrap_or(&NULL)
    }

    /// 글 값. 글이 아니면 빈 글(수·참거짓은 글로).
    pub fn text(&self) -> String {
        match self {
            Json::Str(s) => s.clone(),
            Json::Num(n) => n.clone(),
            Json::Bool(b) => if *b { "true".into() } else { "false".into() },
            _ => String::new(),
        }
    }

    /// 참거짓 값: `true`, 글 `"true"`(대소문자 무시), 0 이 아닌 수.
    pub fn truthy(&self) -> bool {
        match self {
            Json::Bool(b) => *b,
            Json::Str(s) => s.eq_ignore_ascii_case("true"),
            Json::Num(n) => n.parse::<f64>().is_ok_and(|v| v != 0.0),
            _ => false,
        }
    }

    /// 배열 원소. 배열이 아니면 빈 조각.
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(v) => v,
            _ => &[],
        }
    }

    /// 개체 항목(차례대로). 개체가 아니면 빈 조각.
    pub fn entries(&self) -> &[(String, Json)] {
        match self {
            Json::Obj(v) => v,
            _ => &[],
        }
    }

    /// 개체인가.
    pub fn is_obj(&self) -> bool {
        matches!(self, Json::Obj(_))
    }
}

/// `text` 를 읽는다.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let chars: Vec<char> = text.chars().collect();
    let mut p = Parser { s: &chars, i: 0 };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i < p.s.len() {
        return Err(p.err("값 뒤에 남은 글"));
    }
    Ok(v)
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
}

const MAX_DEPTH: usize = 256;

impl Parser<'_> {
    fn err(&self, msg: &str) -> JsonError {
        let upto = &self.s[..self.i.min(self.s.len())];
        let line = upto.iter().filter(|&&c| c == '\n').count() + 1;
        let column = upto.iter().rev().take_while(|&&c| c != '\n').count() + 1;
        JsonError { line, column, message: msg.into() }
    }

    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == '\u{feff}' => self.i += 1,
                Some('/') if self.s.get(self.i + 1) == Some(&'/') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.i += 1;
                    }
                }
                Some('/') if self.s.get(self.i + 1) == Some(&'*') => {
                    self.i += 2;
                    while self.i < self.s.len() && !(self.s[self.i] == '*' && self.s.get(self.i + 1) == Some(&'/')) {
                        self.i += 1;
                    }
                    self.i = (self.i + 2).min(self.s.len());
                }
                _ => break,
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.err("너무 깊게 겹침"));
        }
        match self.peek() {
            None => Err(self.err("값이 없다")),
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some(c) if c == '-' || c.is_ascii_digit() => {
                let start = self.i;
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '.') {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                Ok(Json::Num(self.s[start..self.i].iter().collect()))
            }
            Some(_) => {
                let start = self.i;
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphabetic() {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                let word: String = self.s[start..self.i].iter().collect();
                match word.as_str() {
                    "true" => Ok(Json::Bool(true)),
                    "false" => Ok(Json::Bool(false)),
                    "null" => Ok(Json::Null),
                    _ => {
                        self.i = start;
                        Err(self.err("알 수 없는 값"))
                    }
                }
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.i += 1;
        let mut items = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                Some('}') => {
                    self.i += 1;
                    return Ok(Json::Obj(items));
                }
                Some('"') => {}
                _ => return Err(self.err("개체 키(\"…\") 또는 } 가 와야 한다")),
            }
            let key = self.string()?;
            self.ws();
            if self.peek() != Some(':') {
                return Err(self.err(": 가 와야 한다"));
            }
            self.i += 1;
            self.ws();
            let v = self.value(depth + 1)?;
            items.push((key, v));
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some('}') => {}
                _ => return Err(self.err(", 또는 } 가 와야 한다")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.i += 1;
        let mut items = Vec::new();
        loop {
            self.ws();
            if self.peek() == Some(']') {
                self.i += 1;
                return Ok(Json::Arr(items));
            }
            items.push(self.value(depth + 1)?);
            self.ws();
            match self.peek() {
                Some(',') => self.i += 1,
                Some(']') => {}
                _ => return Err(self.err(", 또는 ] 가 와야 한다")),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut v = 0u32;
        for k in 0..4 {
            let d = self.s.get(self.i + k)?.to_digit(16)?;
            v = v * 16 + d;
        }
        self.i += 4;
        Some(v)
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.err("문자열이 닫히지 않았다"));
            };
            self.i += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.peek() else {
                        return Err(self.err("문자열이 닫히지 않았다"));
                    };
                    self.i += 1;
                    match e {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => match self.hex4() {
                            Some(hi @ 0xD800..=0xDBFF) => {
                                let lo = if self.peek() == Some('\\') && self.s.get(self.i + 1) == Some(&'u') {
                                    self.i += 2;
                                    self.hex4()
                                } else {
                                    None
                                };
                                match lo {
                                    Some(lo @ 0xDC00..=0xDFFF) => {
                                        let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                                    }
                                    Some(other) => {
                                        out.push('\u{fffd}');
                                        out.push(char::from_u32(other).unwrap_or('\u{fffd}'));
                                    }
                                    None => out.push('\u{fffd}'),
                                }
                            }
                            Some(v) => out.push(char::from_u32(v).unwrap_or('\u{fffd}')),
                            None => out.push_str("\\u"),
                        },
                        // 모르는 이스케이프(`Registry.json` 의 `\S`): 역슬래시와 글자를 그대로 둔다
                        other => {
                            out.push('\\');
                            out.push(other);
                        }
                    }
                }
                // 날것의 제어 문자도 받는다(델파이 로더와 같다)
                c => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenient_forms() {
        let v = parse("{\"a\": \"x\ty\", \"b\": [1, 2,], \"c\": \"\\S\\u0041\", /* c */ \"d\": true, // e\n}").unwrap();
        assert_eq!(v.at("a").text(), "x\ty");
        assert_eq!(v.at("b").items().len(), 2);
        assert_eq!(v.at("c").text(), "\\SA");
        assert!(v.at("d").truthy());
        assert_eq!(v.at("zz"), &Json::Null);
    }

    #[test]
    fn error_position() {
        let e = parse("{\n  \"a\" 1}").unwrap_err();
        assert_eq!((e.line, e.column), (2, 7));
    }
}
