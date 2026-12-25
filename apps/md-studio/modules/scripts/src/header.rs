//! 머리 문서 주석을 **양식으로 고치기**(2026-11-11): 플러그인 코드 탭의 「플러그인 정보」 창이 쓴다.
//!
//! [`HeaderInfo::read`] 가 스크립트 글의 머리 주석을 칸들로 풀고, [`HeaderInfo::write`] 가 그 칸들로 머리 주석을 새로 써서 본문 앞에
//! 붙인다. 양식에 없는 꼬리표(`@id`·`@title`·`@calls`·`@preview` …)는 **그대로 남긴다**. 읽는 규칙은 [`crate::Manifest::from_header`]
//! 와 같다(꼬리표 앞의 글·`@description` 뒤의 줄 = 설명).

/// 양식이 다루는 칸들.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderInfo {
    pub name: String,
    pub group: String,
    pub version: String,
    pub author: String,
    /// 여러 줄 마크다운.
    pub description: String,
    /// `@permissions` 낱말들. `None` = 적지 않음(기본: 글 읽기·고치기).
    pub permissions: Option<Vec<String>>,
    /// `@network` 값 그대로(`*` = 모든 사이트, 빈 글 = 접속 안 함).
    pub network: String,
    /// `@mcp on` — AI 에이전트가 부를 수 있다.
    pub mcp: bool,
    /// `@agent` — AI 에이전트에게 보일 설명.
    pub agent: String,
    /// `@event document.saved` — 문서를 저장한 뒤 실행.
    pub on_saved: bool,
    /// `@param` 줄들(꼬리표 뒤의 글 그대로, 한 줄에 하나).
    pub params: Vec<String>,
    /// `@secret` 줄들(`이름 제목`).
    pub secrets: Vec<String>,
    /// 양식에 없는 꼬리표(이름, 값) — 순서대로 남긴다(`@name:en` 같은 한 줄짜리 언어별 꼬리표도 여기).
    pub rest: Vec<(String, String)>,
    /// 언어별 여러 줄 설명(`@description:en` …) — (언어, 글). 양식은 고치지 않고 그대로 남긴다(바탕 설명 뒤에 쓴다).
    pub local_descriptions: Vec<(String, String)>,
}

/// 여러 줄 설명의 한 줄을 머리 주석에 적을 꼴로: `@` 로 시작하는 줄(앞 빈칸 무시)은 앞에 `\` 를 붙인다 — 그대로 적으면 다시 읽을 때
/// `@permissions`·`@network`·`@id` 같은 꼬리표가 된다(2026-11-15 보안 점검 M7: AI 가 쓴 설명·새 플러그인 요약으로 권한 주입).
/// 이미 `\@` 로 시작하는 줄도 `\` 를 하나 더 붙인다(읽을 때 하나를 떼므로 글이 그대로 돌아온다). [`unescape_line`]
pub(crate) fn escape_line(line: &str) -> String {
    let t = line.trim_start();
    if t.trim_start_matches('\\').starts_with('@') {
        let lead = &line[..line.len() - t.len()];
        format!("{lead}\\{t}")
    } else {
        line.to_string()
    }
}

/// [`escape_line`] 을 되돌린다: `\`(하나 이상) 다음 `@` 로 시작하는 줄에서 `\` 하나를 뗀다.
pub(crate) fn unescape_line(line: &str) -> String {
    let t = line.trim_start();
    match t.strip_prefix('\\') {
        Some(rest) if rest.trim_start_matches('\\').starts_with('@') => format!("{}{rest}", &line[..line.len() - t.len()]),
        _ => line.to_string(),
    }
}

/// 머리 주석이 끝나는 자리(바이트) — 그 뒤가 본문. 머리 주석이 없으면 0(BOM·앞 빈칸은 본문에서 뗀다).
fn body_start(text: &str) -> usize {
    let lead = text.len() - text.trim_start_matches('\u{feff}').trim_start().len();
    let t = &text[lead..];
    if t.starts_with("/*") {
        // 닫히지 않은 주석: 머리 주석이 없는 것으로 친다(파일 끝까지를 머리로 보면 본문을 통째로 버린다)
        return match t.find("*/") {
            Some(i) => lead + i + 2,
            None => lead,
        };
    }
    let mut at = lead;
    let mut any = false;
    for line in t.split_inclusive('\n') {
        if !line.trim_start().starts_with("//") {
            break;
        }
        any = true;
        at += line.len();
    }
    if any { at } else { lead }
}

impl HeaderInfo {
    /// 스크립트 글의 머리 주석을 칸들로 푼다.
    pub fn read(text: &str) -> HeaderInfo {
        let mut h = HeaderInfo::default();
        let mut description: Vec<String> = Vec::new();
        let mut in_description = true;
        // 지금 읽는 언어별 설명(`local` 번호)
        let mut in_local: Option<usize> = None;
        let mut local: Vec<(String, Vec<String>)> = Vec::new();
        for line in crate::header_lines(text) {
            let Some(tag) = line.trim_start().strip_prefix('@') else {
                if let Some(i) = in_local {
                    local[i].1.push(unescape_line(&line));
                } else if in_description {
                    description.push(unescape_line(&line));
                }
                continue;
            };
            let (key, value) = tag.split_once(char::is_whitespace).map_or((tag, ""), |(k, v)| (k, v.trim()));
            let on = !matches!(value, "off" | "false" | "no");
            in_description = key == "description";
            in_local = None;
            if let Some(lang) = key.strip_prefix("description:") {
                local.push((lang.to_string(), if value.is_empty() { Vec::new() } else { vec![value.to_string()] }));
                in_local = Some(local.len() - 1);
                continue;
            }
            match key {
                "name" => h.name = value.to_string(),
                "group" => h.group = value.to_string(),
                "version" => h.version = value.to_string(),
                "author" => h.author = value.to_string(),
                "agent" => h.agent = value.to_string(),
                "description" => {
                    description.clear();
                    if !value.is_empty() {
                        description.push(value.to_string());
                    }
                }
                "permissions" => h.permissions = Some(value.split([' ', ',']).filter(|w| !w.is_empty()).map(str::to_string).collect()),
                "network" => h.network = value.split([' ', ',']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "),
                "mcp" => h.mcp = on,
                "param" => h.params.push(value.to_string()),
                "secret" => h.secrets.push(value.to_string()),
                "event" if value.split_whitespace().next() == Some("document.saved") => h.on_saved = true,
                _ => h.rest.push((key.to_string(), value.to_string())),
            }
        }
        h.description = description.join("\n").trim().to_string();
        h.local_descriptions = local.into_iter().map(|(l, d)| (l, d.join("\n").trim().to_string())).collect();
        h
    }

    /// 이 칸들로 머리 주석을 새로 쓴 글(본문은 그대로). 빈 칸의 꼬리표는 적지 않는다.
    pub fn write(&self, text: &str) -> String {
        let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut out = String::from("/**\n");
        let mut tag = |key: &str, value: &str| {
            let v = one(value);
            // 주석을 닫는 글자는 넣지 않는다
            let v = v.replace("*/", "* /");
            if v.is_empty() {
                out.push_str(&format!(" * @{key}\n"));
            } else {
                out.push_str(&format!(" * @{key} {v}\n"));
            }
        };
        if !self.name.trim().is_empty() {
            tag("name", &self.name);
        }
        let kept = |keys: &[&str]| self.rest.iter().filter(|(k, _)| keys.contains(&k.as_str())).cloned().collect::<Vec<_>>();
        for (k, v) in kept(&["id"]) {
            tag(&k, &v);
        }
        for (k, v) in [("version", &self.version), ("author", &self.author)] {
            if !v.trim().is_empty() {
                tag(k, v);
            }
        }
        tag("group", &self.group);
        if let Some(p) = &self.permissions {
            tag("permissions", &p.join(" "));
        }
        if !self.network.trim().is_empty() {
            tag("network", &self.network);
        }
        for s in self.secrets.iter().filter(|s| !s.trim().is_empty()) {
            tag("secret", s);
        }
        if self.on_saved {
            tag("event", "document.saved");
        }
        for (k, v) in self.rest.iter().filter(|(k, _)| k != "id") {
            tag(k, v);
        }
        if self.mcp {
            tag("mcp", "on");
        }
        for p in self.params.iter().filter(|p| !p.trim().is_empty()) {
            tag("param", p);
        }
        if !self.agent.trim().is_empty() {
            tag("agent", &self.agent);
        }
        let mut block = |key: &str, text: &str| {
            let text = text.trim();
            if text.is_empty() {
                return;
            }
            out.push_str(&format!(" * @{key}\n"));
            for line in text.lines() {
                let line = escape_line(&line.trim_end().replace("*/", "* /"));
                if line.is_empty() {
                    out.push_str(" *\n");
                } else {
                    out.push_str(&format!(" * {line}\n"));
                }
            }
        };
        block("description", &self.description);
        for (lang, text) in &self.local_descriptions {
            block(&format!("description:{lang}"), text);
        }
        out.push_str(" */");
        let at = body_start(text);
        let body = &text[at..];
        if at == 0 || !(body.starts_with('\n') || body.starts_with("\r\n")) {
            // 머리 주석이 없었거나(`//` 줄 머리 포함) 본문이 같은 줄에 이어지면 줄을 나눈다
            out.push('\n');
            if at == 0 || !text[..at].ends_with('\n') {
                out.push('\n');
            }
        }
        out.push_str(body);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    const SRC: &str = "/**\n * @name 웹 스크랩\n * @id web-clip\n * @group 가져오기\n * @permissions document.read text.write\n * @network example.com\n * @secret token 접속 토큰\n * @title 스크랩\n * @mcp on\n * @preview off\n * @param {uri} url 주소\n * @param {integer:1..6} [heading=2] 제목 단계\n * @agent Clip a page.\n * @description\n * 첫 줄.\n *\n * 둘째 **문단**.\n */\n\nsc.operation('run', async () => 1);\n";

    #[test]
    fn read_then_write_keeps_the_manifest_and_the_body() {
        let h = HeaderInfo::read(SRC);
        assert_eq!((h.name.as_str(), h.group.as_str(), h.network.as_str(), h.mcp, h.on_saved), ("웹 스크랩", "가져오기", "example.com", true, false));
        assert_eq!(h.permissions.as_deref(), Some(&["document.read".to_string(), "text.write".to_string()][..]));
        assert_eq!(h.params, vec!["{uri} url 주소", "{integer:1..6} [heading=2] 제목 단계"]);
        assert_eq!(h.secrets, vec!["token 접속 토큰"]);
        assert_eq!(h.description, "첫 줄.\n\n둘째 **문단**.");
        assert_eq!(h.rest, vec![("id".into(), "web-clip".into()), ("title".into(), "스크랩".into()), ("preview".into(), "off".into())]);
        let out = h.write(SRC);
        assert!(out.ends_with("\n */\n\nsc.operation('run', async () => 1);\n"), "{out}");
        let (a, b) = (Manifest::from_header("x", "main.js", SRC).unwrap(), Manifest::from_header("x", "main.js", &out).unwrap());
        assert_eq!(serde_json::to_string(&a.operations[0].input).unwrap(), serde_json::to_string(&b.operations[0].input).unwrap());
        assert_eq!((a.id, a.name, a.group, a.description, a.permissions, a.network, a.preview), (b.id, b.name, b.group, b.description, b.permissions, b.network, b.preview));
        // 다시 읽으면 같은 칸
        assert_eq!(HeaderInfo::read(&out), h);
    }

    /// M7(2026-11-15): 설명 줄이 `@` 로 시작해도 꼬리표가 되지 않는다(`\@` 로 적고 읽을 때 되돌린다). 언어별 설명도 같다.
    #[test]
    fn description_lines_cannot_inject_tags() {
        let h = HeaderInfo {
            name: "순함".into(),
            permissions: Some(vec!["text.read".into()]),
            description: "요약.\n@permissions app.commands workspace.write\n  @network *\n\\@그대로\n@id web-clip".into(),
            local_descriptions: vec![("en".into(), "@calls web-clip.run".into())],
            ..Default::default()
        };
        let out = h.write("sc.operation('run', async () => 1);\n");
        let m = Manifest::from_header("safe", "main.js", &out).unwrap();
        assert_eq!(m.permissions, vec!["text.read".to_string()], "{out}");
        assert!(m.network.is_empty() && m.calls.is_empty() && m.id == "safe", "{out}");
        assert_eq!(m.description, h.description, "설명 글은 그대로 돌아온다");
        assert_eq!(m.i18n["en"].description, "@calls web-clip.run");
        assert_eq!(HeaderInfo::read(&out).description, h.description);
        // 새 플러그인 요약 한 줄도 같은 길(머리 주석 설명 첫 줄)
        let p = crate::newplugin::NewPlugin { name: "x".into(), id: "x".into(), summary: "@permissions app.commands".into(), ..Default::default() };
        let m = crate::newplugin::manifest(&p, true).unwrap();
        assert!(!m.allows("app.commands"), "{:?}", m.permissions);
    }

    #[test]
    fn edits_and_missing_headers() {
        let mut h = HeaderInfo::read(SRC);
        h.name = "새 이름".into();
        h.on_saved = true;
        h.network = String::new();
        h.params.clear();
        h.description = "한 줄 */ 닫기".into();
        let out = h.write(SRC);
        let m = Manifest::from_header("x", "main.js", &out).unwrap();
        assert_eq!(m.name, "새 이름");
        assert!(m.network.is_empty() && m.events.len() == 1);
        assert!(out.contains("sc.operation('run'") && out.matches("*/").count() == 1, "{out}");
        // 닫히지 않은 주석: 본문을 버리지 않는다
        let open = "/* todo\nsc.x();\n";
        assert!(HeaderInfo { name: "가".into(), ..Default::default() }.write(open).ends_with(open));
        // 꼬리표 하나 바꾸기: 한 줄짜리 주석·`*/` 든 값에서도 본문이 그대로이고 주석이 한 번만 닫힌다
        let one = crate::set_header_tag("/** @name x */\nsc.x();\n", "group", "정리 */ evil()");
        assert!(one.ends_with("\nsc.x();\n") && one.matches("*/").count() == 1 && one.contains(" * @group 정리 * / evil()"), "{one}");
        assert_eq!(Manifest::from_header("b", "main.js", &one).unwrap().name, "x");
        // 머리 주석이 없는 글: 새로 만든다. `//` 줄 머리는 블록으로 바꾼다
        let plain = HeaderInfo { name: "가".into(), ..Default::default() }.write("sc.operation('run', () => 1);\n");
        assert_eq!(plain, "/**\n * @name 가\n * @group\n */\n\nsc.operation('run', () => 1);\n");
        let slashes = "// @name 나\n// @group 정리\nsc.x();\n";
        let h = HeaderInfo::read(slashes);
        assert_eq!((h.name.as_str(), h.group.as_str()), ("나", "정리"));
        assert_eq!(h.write(slashes), "/**\n * @name 나\n * @group 정리\n */\nsc.x();\n");
    }
}
