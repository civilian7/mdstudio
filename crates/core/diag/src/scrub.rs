//! 진단 글(크래시 보고서, 진단 정보 복사, 로그 발췌)에서 민감 정보를 가린다.
//!
//! 가리는 것(docs/16 4절, SC `SCPIIScrubber`의 일부):
//! - 경로의 사용자 이름: `C:\Users\<이름>\…`, `/home/<이름>/…`, `/Users/<이름>/…` → `<user>`.
//!   지금 OS 사용자 이름(`USERNAME`/`USER`, 3글자 이상)이 낱말로 나오면 그것도 `<user>`.
//! - URL 사용자 정보: `postgres://lumi:pw@host` → `postgres://***@host`.
//! - 이름=값 비밀: `password=…`, `pwd=…`, `token: …`, `api_key=…`, `secret=…` → `password=***`.
//! - `Bearer …`, `Authorization: …`.
//! - API 키처럼 생긴 글: `sk-…`, `sk-ant-…`, `AIza…`, `ghp_…`, 그 밖의 32자 이상 영문·숫자 덩어리.
//!
//! 완전한 PII 제거기는 아니다(주민번호·전화번호 등은 아직). 진단 글에 **비밀 값이 애초에 들어가지 않게**
//! 하는 것이 먼저이고, 이것은 로그에 섞여 들어온 것을 거르는 두 번째 방어다.

use std::sync::OnceLock;

use regex::Regex;

/// 가린 자리 표시.
pub const MASK: &str = "***";
/// 사용자 이름 자리 표시.
pub const USER_MASK: &str = "<user>";

struct Patterns {
    home: Regex,
    url_userinfo: Regex,
    key_value: Regex,
    bearer: Regex,
    token: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        // `\Users\이름` 또는 `/home/이름` (구분자는 \ 또는 /, 이름은 다음 구분자·공백·따옴표 전까지)
        home: Regex::new(r#"(?i)([\\/](?:Users|home)[\\/]+)([^\\/\s"'<>|:]+)"#).unwrap(),
        url_userinfo: Regex::new(r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s@]+@").unwrap(),
        key_value: Regex::new(
            // 앞 글자가 `:`·낱말 글자이면 이름이 아니다(모듈 경로 `stream::token: 메시지`)
            r#"(?i)(^|[^:\w])(password|passwd|pwd|secret|client_secret|token|access_token|refresh_token|api[_\-]?key|apikey|access[_\-]?key|private[_\-]?key|authorization)(["']?\s*[=:]\s*)("[^"]*"|'[^']*'|[^\s;,&]+)"#,
        )
        .unwrap(),
        bearer: Regex::new(r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=\-]{6,}").unwrap(),
        token: Regex::new(r"\b(?:sk-[A-Za-z0-9_\-]{8,}|AIza[0-9A-Za-z_\-]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|[A-Za-z0-9_\-]{32,})\b")
            .unwrap(),
    })
}

/// 지금 OS 사용자 이름(가릴 대상). 너무 짧으면(2글자 이하) 흔한 낱말을 가릴 수 있어 쓰지 않는다.
fn os_user() -> Option<String> {
    ["USERNAME", "USER"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|s| s.trim().to_string())
        .find(|s| s.chars().count() >= 3)
}

/// 민감 정보를 가린다([`scrub_with`]에 더 가릴 값 없이).
pub fn scrub(text: &str) -> String {
    scrub_with(text, &[])
}

/// 민감 정보를 가리고, `extra`(지금 메모리에 있는 토큰 등 정확히 아는 비밀 값)도 가린다.
pub fn scrub_with(text: &str, extra: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in extra.iter().map(|s| s.trim()).filter(|s| s.len() >= 4) {
        out = out.replace(secret, MASK);
    }
    let p = patterns();
    out = p.home.replace_all(&out, format!("${{1}}{USER_MASK}")).into_owned();
    out = p.url_userinfo.replace_all(&out, format!("${{1}}{MASK}@")).into_owned();
    out = p.bearer.replace_all(&out, format!("${{1}} {MASK}")).into_owned();
    out = p.key_value.replace_all(&out, format!("${{1}}${{2}}${{3}}{MASK}")).into_owned();
    out = p.token.replace_all(&out, MASK).into_owned();
    if let Some(user) = os_user()
        && let Ok(re) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(&user)))
    {
        out = re.replace_all(&out, USER_MASK).into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_home_paths() {
        assert_eq!(scrub(r"C:\Users\kim\AppData\Local\SQLStudio"), r"C:\Users\<user>\AppData\Local\SQLStudio");
        assert_eq!(scrub("/home/lee/.config/SQLStudio"), "/home/<user>/.config/SQLStudio");
        assert_eq!(scrub("/Users/park/Library"), "/Users/<user>/Library");
        assert_eq!(scrub(r"c:/users/kim/x"), "c:/users/<user>/x");
    }

    #[test]
    fn masks_connection_strings_and_key_values() {
        assert_eq!(scrub("postgres://lumi:pw1234@127.0.0.1:5432/db"), "postgres://***@127.0.0.1:5432/db");
        assert_eq!(scrub("host=a user=b password=hunter2 dbname=c"), "host=a user=b password=*** dbname=c");
        assert_eq!(scrub("Server=x;Pwd=abc;Database=y"), "Server=x;Pwd=***;Database=y");
        assert_eq!(scrub(r#"{"api_key": "abcdef"}"#), r#"{"api_key": ***}"#);
        assert_eq!(scrub("token: zzzz"), "token: ***");
        // 모듈 경로(`tiberius::tds::stream::token: 메시지`)의 낱말은 이름=값이 아니다
        assert_eq!(
            scrub("tiberius::tds::stream::token: Incorrect syntax"),
            "tiberius::tds::stream::token: Incorrect syntax"
        );
        assert_eq!(scrub("Authorization: Bearer abc.def.ghi"), "Authorization: *** ***");
        assert_eq!(scrub("header Bearer abc.def.ghi end"), "header Bearer *** end");
    }

    #[test]
    fn masks_api_key_shapes_and_extra_values() {
        assert_eq!(scrub("key sk-ant-api03-AbCdEf123456 end"), "key *** end");
        assert_eq!(scrub("AIzaSyA1234567890abcdefghijklmn"), "***");
        assert_eq!(scrub(&format!("t={}", "a".repeat(40))), "t=***", "긴 덩어리");
        assert_eq!(scrub(&"Ab3".repeat(12)), "***");
        assert_eq!(scrub_with("connect with ZZtop1 now", &["ZZtop1"]), "connect with *** now");
        // 평범한 글은 그대로
        assert_eq!(scrub("SQLStudio 0.1.0 windows x86_64"), "SQLStudio 0.1.0 windows x86_64");
    }
}
