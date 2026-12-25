//! 묶음 E(설정·AI·MCP·스크립트·업데이트)의 설정 절. `Prefs` 에 납작하게(`#[serde(flatten)]`) 들어가
//! `config.toml` 의 최상위 절 `[user]`·`[ai]`·`[mcp]`·`[scripts]`·`[update]` 가 된다(옛 `[find]` 는 읽기만 — 이름 찾기 색인은 `[files] everything`).
//!
//! **비밀(API 키 등)은 여기 두지 않는다** — OS 키 저장소(`crate::secrets`)에만.

use serde::{Deserialize, Serialize};

/// `[user]` 사용자 정보(원본 설정 창 「사용자」 칸): 서식·조각 토큰 `{{작성자}}`·`{{소속}}`·`{{이메일}}`과 MCP `get_user_info`.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct UserPrefs {
    pub name: String,
    pub org: String,
    pub email: String,
}

impl UserPrefs {
    pub fn info(&self) -> md_studio_files::tokens::UserInfo {
        md_studio_files::tokens::UserInfo { name: self.name.clone(), org: self.org.clone(), email: self.email.clone() }
    }
}

/// `[ai]` AI 제공자(키 제외): 프리셋 여러 개·기본·작업별 모델(`md_studio_ai::preset`, 예전 `provider`·`model` 칸도 읽는다).
pub(crate) type AiPrefs = md_studio_ai::preset::AiSettings;

/// `[mcp]` MCP 서버(원본 `McpEnabled`·`McpPort`). 기본 꺼짐.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct McpPrefs {
    pub enabled: bool,
    pub port: u16,
    /// 쓰기 도구(삽입·치환)를 목록에 낸다. 켜도 문장마다 확인한다.
    pub allow_write: bool,
    /// 파일 도구(열기·저장·내보내기·그림 넣기·폴더 내용 찾기)가 더 닿을 수 있는 폴더. 탐색기에 연 폴더와 열린 문서의 폴더는
    /// 적지 않아도 늘 허용된다(`mcp_tools_more::allowed_roots`). 기본은 비어 있다.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allowed_folders: Vec<String>,
    /// MCP `get_user_info` 가 사용자 정보(`[user]` 이름·소속·이메일·서명)를 AI 앱에 준다. 기본 끔 — 꺼져 있으면 도구가 이유를 담은
    /// 오류로 답한다(docs/93 받아들인 위험 → 고침).
    pub share_user_info: bool,
}

impl Default for McpPrefs {
    fn default() -> Self {
        Self { enabled: false, port: 7710, allow_write: false, allowed_folders: Vec::new(), share_user_info: false }
    }
}

/// `[scripts]` JS 확장(원본 `EditorPluginTrust`): 신뢰한 스크립트의 지문(경로 + SHA-256).
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct ScriptPrefs {
    /// 스크립트 폴더(비면 `<데이터 폴더>/scripts`).
    pub folder: String,
    /// 신뢰한 스크립트: `경로|sha256` 글.
    pub trusted: Vec<String>,
    /// 예전의 꺼 둔 플러그인 id — **더 쓰지 않는다**(스위치를 없앴다, `scripts_ui::is_disabled`). 옛 설정 파일을 읽기만 하고 다시 쓰지 않는다.
    #[serde(skip_serializing)]
    pub disabled: Vec<String>,
    /// 그룹을 바꾼 기본 플러그인: `id|그룹`(기본 플러그인 파일은 고치지 않는다 — 앱을 업데이트하면 되돌아가기 때문에 여기에 적는다).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    /// 지운(숨긴) 기본 플러그인 id(소문자). 기본 플러그인 파일은 업데이트 때 통째로 바뀌므로 지우지 않고 여기에 적어 목록·팔레트·
    /// AI 에서 뺀다(⋯ 메뉴 「숨긴 기본 플러그인 다시 보이기」로 되살린다). 지금 없는 id 도 그대로 둔다(다른 판의 기본 플러그인일 수 있다).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// 명령 칸(`script.run_0..63`) 차례의 스크립트 id(빈 글 = 빈 칸). 단축키가 스크립트를 따라가게 한 번 받은 칸은 그대로 둔다.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<String>,
    /// 「새 플러그인」 대화상자에 마지막으로 적은 만든 사람(다음에 기본값으로).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
}

/// `[update]` 업데이트 확인(원본 `UpdateCheck`·`UpdateSkipVersion`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct UpdatePrefs {
    /// 시작할 때 확인(기본 켬 — 패키지 밖 실행만, 읽기 전용 GET 한 번).
    pub auto_check: bool,
    /// GitHub 공개 릴리스 저장소(`owner/repo`). 비면 기본 저장소(`update_ui::DEFAULT_GITHUB_REPO`).
    pub github_repo: String,
    pub skip_version: String,
    /// **추가** 릴리스 서명 공개 키(base64, 여럿이면 공백·쉼표). 앱에 넣은 키(`update_ui::DEFAULT_PUBLIC_KEYS`)는 늘 믿는다.
    pub public_key: String,
    /// 업데이트를 적용하러 끝낼 때 남긴 새 판 번호(원본 `updateNotesVersion`). 다음 시작이 그 판(이상)이면 업데이트 내역 탭을 열고
    /// 지운다. 적용을 거두면 지운다.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes_version: String,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self { auto_check: true, github_repo: String::new(), skip_version: String::new(), public_key: String::new(), notes_version: String::new() }
    }
}

/// 찾기 도구 창의 이름 찾기 색인 원천(SQLStudio `[files] everything` 과 같은 값, docs/44). 끔이 기본인 까닭: Everything 에서
/// 제외한 폴더·색인하지 않는 볼륨은 결과에서 빠지므로 사용자가 고른다.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EverythingIndex {
    #[default]
    Off,
    /// Everything 이 실행 중이고 색인이 올라와 있으면 쓴다(아니면 훑기).
    Auto,
}

/// 옛 `[find]` 절(6차 A 전): `everything` 만 있었다. 지금은 SQLStudio 와 같은 `[files] everything` 에 둔다 — 옛 값은 읽기만 하고,
/// 설정을 바꾸면 새 자리에 쓰고 옛 키를 지운다([`set_everything_index`]). 옵션·최근 찾은 글은 설정 폴더 `find_files.json`.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct FindPrefs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub everything: Option<EverythingIndex>,
}

impl FindPrefs {
    fn is_empty(&self) -> bool {
        self.everything.is_none()
    }
}

/// 이름 찾기 색인 설정: `[files] everything`, 없으면 옛 `[find] everything`, 둘 다 없으면 끔.
pub(crate) fn everything_of(p: &crate::Prefs) -> EverythingIndex {
    p.files.everything.or(p.ext.find.everything).unwrap_or_default()
}

/// 지금 이름 찾기 색인 설정.
pub(crate) fn everything_index(cx: &gpui_kit::App) -> EverythingIndex {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(everything_of).unwrap_or_default()
}

/// 새 자리(`[files] everything`)에 쓰고 옛 `[find] everything` 을 지운다.
pub(crate) fn set_everything_index(cx: &mut gpui_kit::App, v: EverythingIndex) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| {
        p.files.everything = Some(v);
        p.ext.find.everything = None;
    });
}

/// 묶음 E 설정 전부(`Prefs` 에 납작하게).
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct ExtPrefs {
    pub user: UserPrefs,
    pub ai: AiPrefs,
    pub mcp: McpPrefs,
    pub scripts: ScriptPrefs,
    pub update: UpdatePrefs,
    /// 옛 `[find]`(이름 찾기 색인 — 이제 `[files] everything`, 읽어서 옮김).
    #[serde(skip_serializing_if = "FindPrefs::is_empty")]
    pub find: FindPrefs,
}

/// 지금 설정(없으면 기본).
pub(crate) fn ext(cx: &gpui_kit::App) -> ExtPrefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.ext.clone()).unwrap_or_default()
}

/// 고쳐서 저장한다.
pub(crate) fn update_ext(cx: &mut gpui_kit::App, f: impl Fn(&mut ExtPrefs) + 'static) {
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| f(&mut p.ext));
}

/// 설정 폴더(`config.toml` 이 있는 곳). 메모리로만 돌면 데이터 폴더. 스크립트·AI 대화 기록·단축키 파일이 이 아래에 놓인다.
pub(crate) fn config_dir(cx: &gpui_kit::App) -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("MDSTUDIO_CONFIG_DIR")
        && !dir.trim().is_empty()
    {
        return dir.into();
    }
    lumi_shell::prefs_path(cx)
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .or_else(crate::data_dir)
        .unwrap_or_else(|| std::env::temp_dir().join(crate::APP_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_sections_and_defaults() {
        let e: ExtPrefs =
            toml_edit::de::from_str("[user]\nname = \"홍\"\n[ai]\nprovider = \"openai_compatible\"\nmodel = \"m\"\nedit_model = \"small\"\n").unwrap();
        assert_eq!(e.user.name, "홍");
        assert!(!e.mcp.enabled, "MCP 서버는 기본 끔");
        assert!(e.update.auto_check, "시작할 때 업데이트 확인은 기본 켬");
        // 옛 [find] everything 을 읽고, 새 [files] everything 이 앞선다(SQLStudio 와 같은 키)
        let p: crate::Prefs = toml_edit::de::from_str("[find]\neverything = \"auto\"\n").unwrap();
        assert_eq!(everything_of(&p), EverythingIndex::Auto);
        let p: crate::Prefs = toml_edit::de::from_str("[find]\neverything = \"auto\"\n[files]\neverything = \"off\"\n").unwrap();
        assert_eq!(everything_of(&p), EverythingIndex::Off);
        let mut p: crate::Prefs = toml_edit::de::from_str("[find]\neverything = \"auto\"\n").unwrap();
        p.files.everything = Some(EverythingIndex::Auto);
        p.ext.find.everything = None;
        let text = toml_edit::ser::to_string(&p).unwrap();
        assert!(!text.contains("find"), "옛 [find] 를 쓰지 않는다: {text}");
        let back: crate::Prefs = toml_edit::de::from_str(&text).unwrap();
        assert_eq!((back.files.everything, back.ext.find.everything), (Some(EverythingIndex::Auto), None));
        use md_studio_ai::preset::{AiPreset, Work};
        assert_eq!(e.ai.default_preset(), AiPreset::OpenAiCompatible, "예전 provider 칸");
        assert_eq!(e.ai.resolve(Work::Chat).model, "m");
        assert_eq!(e.ai.resolve(Work::Edit).model, "small");
        // 새 칸: 프리셋별 값·작업별 지정이 TOML 절로 왕복
        let mut n = e.clone();
        n.ai.set_default(AiPreset::Gemini);
        n.ai.route_mut(Work::Edit).preset = Some(AiPreset::ClaudeCli);
        let text = toml_edit::ser::to_string(&n).unwrap();
        let back: ExtPrefs = toml_edit::de::from_str(&text).unwrap();
        assert_eq!(back.ai, n.ai, "{text}");
        let out = toml_edit::ser::to_string(&e).unwrap();
        // 업데이트 공개 키(public_key)는 비밀이 아니다. API 키·토큰 칸만 없어야 한다
        assert!(!out.contains("api_key") && !out.contains("
token") && !out.contains("secret"), "비밀 칸이 없다");
    }
}
