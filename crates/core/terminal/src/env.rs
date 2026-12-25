//! 터미널 자식 프로세스의 환경 변수.
//!
//! **비밀은 구성상 들어갈 수 없다**: [`DataSourceInfo`]에 사용자 이름·비밀번호·키·토큰·연결 문자열 칸이
//! 없다(docs/39 2절). 이름·드라이버·호스트·포트·DB 이름만 `LUMI_DS_*`로 나간다.

/// 현재 데이터 소스에서 터미널에 알려도 되는 값.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataSourceInfo {
    pub name: String,
    /// 드라이버 이름(`sqlite`·`postgres`…).
    pub driver: String,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
}

/// [`base_env`]가 `TERM_PROGRAM`에 쓰는 기본 앱 이름(예전 고정값 그대로).
pub const DEFAULT_TERM_PROGRAM: &str = "SQLStudio";

/// 터미널 기본 환경(색 지원 알림 등). `TERM_PROGRAM`은 [`DEFAULT_TERM_PROGRAM`] — 다른 앱은 [`base_env_for`]를 쓴다.
pub fn base_env() -> Vec<(String, String)> {
    base_env_for(DEFAULT_TERM_PROGRAM)
}

/// 터미널 기본 환경, `TERM_PROGRAM` = `program`(부르는 앱 이름).
pub fn base_env_for(program: &str) -> Vec<(String, String)> {
    vec![
        ("TERM".into(), "xterm-256color".into()),
        ("COLORTERM".into(), "truecolor".into()),
        ("TERM_PROGRAM".into(), program.into()),
    ]
}

/// 데이터 소스 환경 변수(`LUMI_DS_NAME`·`LUMI_DS_DRIVER`·`LUMI_DS_HOST`·`LUMI_DS_PORT`·`LUMI_DS_DATABASE`).
/// 값이 없는 칸은 만들지 않는다. 제어 문자는 공백으로 바꾼다.
pub fn data_source_env(info: &DataSourceInfo) -> Vec<(String, String)> {
    fn clean(s: &str) -> String {
        s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
    }
    let mut out = vec![
        ("LUMI_DS_NAME".to_string(), clean(&info.name)),
        ("LUMI_DS_DRIVER".to_string(), clean(&info.driver)),
    ];
    if let Some(h) = info.host.as_deref().filter(|h| !h.is_empty()) {
        out.push(("LUMI_DS_HOST".into(), clean(h)));
    }
    if let Some(p) = info.port {
        out.push(("LUMI_DS_PORT".into(), p.to_string()));
    }
    if let Some(d) = info.database.as_deref().filter(|d| !d.is_empty()) {
        out.push(("LUMI_DS_DATABASE".into(), clean(d)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_program_defaults_to_the_old_name_and_follows_the_caller() {
        let get = |env: Vec<(String, String)>| env.into_iter().find(|(k, _)| k == "TERM_PROGRAM").map(|(_, v)| v);
        assert_eq!(get(base_env()).as_deref(), Some("SQLStudio"));
        assert_eq!(get(base_env_for("MDStudio")).as_deref(), Some("MDStudio"));
        assert_eq!(base_env_for("X").len(), base_env().len());
    }

    #[test]
    fn only_the_five_safe_names_exist() {
        let info = DataSourceInfo {
            name: "운영".into(),
            driver: "postgres".into(),
            host: Some("10.0.0.5".into()),
            port: Some(5432),
            database: Some("erp\r\nX=1".into()),
        };
        let env = data_source_env(&info);
        let names: Vec<_> = env.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["LUMI_DS_NAME", "LUMI_DS_DRIVER", "LUMI_DS_HOST", "LUMI_DS_PORT", "LUMI_DS_DATABASE"]);
        assert!(env.iter().all(|(_, v)| !v.contains('\n') && !v.contains('\r')));
        for (k, _) in &env {
            let lower = k.to_lowercase();
            assert!(!["pass", "secret", "token", "key", "user", "uri", "url"].iter().any(|w| lower.contains(w)), "{k}");
        }
    }

    #[test]
    fn empty_values_are_omitted() {
        let env = data_source_env(&DataSourceInfo { name: "a".into(), driver: "sqlite".into(), ..Default::default() });
        assert_eq!(env.len(), 2);
    }
}
