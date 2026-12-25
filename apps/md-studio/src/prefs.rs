//! MDStudio 설정(`<설정 폴더>/MDStudio/config.toml`). 셸 설정은 최상위 절 `[window]`·`[appearance]`·`[layout]` 등.

use lumi_settings::Settings;
use lumi_shell::{HasShellPrefs, ShellPrefs};
use md_studio_document as doc;
use serde::{Deserialize, Serialize};

/// 저장할 때 BOM(`[document] save_bom`): keep(연 파일을 따른다, 기본) | never | always.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BomSetting {
    #[default]
    Keep,
    Never,
    Always,
}

/// 저장할 때 줄 끝(`[document] save_eol`): keep(연 파일을 따른다, 새 문서는 CRLF) | crlf | lf.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum EolSetting {
    #[default]
    Keep,
    Crlf,
    Lf,
}

/// `[document]` 문서 읽기·쓰기 설정.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct DocumentPrefs {
    pub save_bom: BomSetting,
    pub save_eol: EolSetting,
    /// 탭을 펴는 폭(편집기 탭 폭과 같다).
    pub tab_width: usize,
}

impl Default for DocumentPrefs {
    fn default() -> Self {
        Self { save_bom: BomSetting::Keep, save_eol: EolSetting::Keep, tab_width: 4 }
    }
}

impl DocumentPrefs {
    pub fn options(&self) -> doc::Options {
        doc::Options {
            save_bom: match self.save_bom {
                BomSetting::Keep => doc::BomPolicy::Keep,
                BomSetting::Never => doc::BomPolicy::Never,
                BomSetting::Always => doc::BomPolicy::Always,
            },
            save_eol: match self.save_eol {
                EolSetting::Keep => doc::EolPolicy::Keep,
                EolSetting::Crlf => doc::EolPolicy::Crlf,
                EolSetting::Lf => doc::EolPolicy::Lf,
            },
            tab_width: self.tab_width.clamp(1, 16),
        }
    }
}

/// `[view]` 화면 설정.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct ViewPrefs {
    /// 편집기 옆에 미리보기를 둔다.
    pub preview: bool,
    /// 편집기 자동 줄 바꿈.
    pub soft_wrap: bool,
    /// 파일을 열면 미리보기만 보인다(원본 `startInPreview`, 기본 끔 — 「문서를 미리보기로 열기」).
    pub start_in_preview: bool,
    // (2026-11-07) 옛 `outline_heading_tab`·`outline_problem_tab`(목차 창 쪽 감추기)은 뺐다 — 목차 창은 목차 한 쪽뿐이고 문제는
    // 아래 「문제」 탭이다. 옛 설정 파일의 그 키는 읽을 때 무시한다(serde 는 모르는 키를 버린다).
}

impl Default for ViewPrefs {
    fn default() -> Self {
        Self { preview: true, soft_wrap: true, start_in_preview: false }
    }
}

/// `[files]` 최근 파일·마지막 폴더.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct FilePrefs {
    pub recent: Vec<String>,
    pub last_dir: Option<String>,
    /// 탐색기에 열어 둔 폴더들.
    pub roots: Vec<String>,
    /// 「URL 에서 열기」 기록(맨 앞이 가장 최근, 8개). 원본 `md.recentUrls`.
    pub recent_urls: Vec<String>,
    /// 「URL 에서 열기」 창의 「그림도 내려받기」(원본 `urlIncludeImages`, 기본 끔). 창에서 [열기]를 눌렀을 때만 기억한다.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub url_include_images: bool,
    /// 이름 찾기 색인(Everything) — SQLStudio 와 같은 키 `[files] everything`. 비면(옛 설정) 옛 `[find] everything` 을 읽는다
    /// (`crate::ext::ext_prefs::everything_index`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub everything: Option<crate::ext::ext_prefs::EverythingIndex>,
    /// 시작할 때 파일 연결 여부를 묻지 않는다(원본 `fileAssocPrompt` 의 반대 — 원본 기본은 묻기, 10차).
    /// 「다시 표시하지 않음」·설정 > 파일 연결의 체크 상자가 켠다.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub assoc_prompt_off: bool,
    /// 시작할 때 D2Coding 글꼴을 시스템에 설치하지 않는다(기본은 없으면 설치 — font_install.rs).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub font_install_off: bool,
    /// 파일마다 저장할 때의 캐럿 자리(원본 `md.caretPlaces`, 최대 200). 다시 열면 그 자리로.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub caret_places: Vec<md_studio_files::carets::CaretPlace>,
    /// 최근 폴더(탐색기에 더한 폴더, 맨 앞이 가장 최근, 20개) — 홈 탭 「최근 폴더」(`src/home.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_folders: Vec<String>,
}

/// `[workspace]` 탐색기·세션·자동 저장·바깥 변경(묶음 C). 원본 `LumiMD.Settings` 의 같은 칸들.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct WorkPrefs {
    /// 탐색기에서 펼쳐 둔 폴더(원본 CaptureExpanded/RestoreExpanded).
    pub expanded: Vec<String>,
    /// 탐색기에 숨김 파일도 보인다.
    pub show_hidden: bool,
    /// 탐색기에서 접어 둔 구역(`workspace`·`computer`). 비면 둘 다 펼침(옛 설정 파일 호환).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collapsed_sections: Vec<String>,
    /// 열린 문서를 바깥에서 고쳤을 때(저장하지 않은 편집이 있으면): ask | reload | ignore.
    pub external_change: md_studio_files::external::ExternalPolicy,
    /// 자동 저장 간격(초, 0 = 끔). 경로가 있는 문서만.
    pub autosave_secs: u32,
    /// 앱을 하나만 띄우고 둘째 실행의 파일은 첫째에게 넘긴다.
    pub single_instance: bool,
}

impl Default for WorkPrefs {
    fn default() -> Self {
        Self {
            expanded: Vec::new(),
            show_hidden: false,
            collapsed_sections: Vec::new(),
            external_change: Default::default(),
            autosave_secs: 0,
            single_instance: true,
        }
    }
}

/// `[insert]` 삽입 메뉴(묶음 B): 기호 창의 최근 쓴 글자(가장 최근이 앞, 최대 40).
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct InsertPrefs {
    pub recent_symbols: Vec<String>,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Prefs {
    #[serde(flatten)]
    shell: ShellPrefs,
    pub document: DocumentPrefs,
    pub view: ViewPrefs,
    pub files: FilePrefs,
    /// `[editing]` 편집·탐색 명령(src/editing).
    pub editing: crate::editing::EditingPrefs,
    pub workspace: WorkPrefs,
    pub insert: InsertPrefs,
    /// `[editor]` 소스 편집기 표시(묶음 I: 줄 번호·접기 여백·들여쓰기 안내선).
    pub editor: crate::manage::editor_prefs::EditorPrefs,
    /// `[display]` 보기 > 편집기 표시(묶음 L: 구문 강조·제목 경로·미니맵). 옛 Git 표시 키(변경 줄·블레임)는 읽을 때 무시된다.
    pub display: crate::cmd_gaps::DisplayPrefs,
    /// 묶음 K: `[image]`·`[print]`·`[library]`·`[diag]`(설정 「파일·그림」).
    #[serde(flatten)]
    pub media: crate::media_prefs::MediaPrefs,
    /// 묶음 N: `[preview]`(미리보기 모양)·`[complete]`(자동 완성 칸).
    #[serde(flatten)]
    pub look: crate::look_prefs::LookPrefs,
    /// `[nav]` 묶음 J: 떠 있는 문맥 툴바.
    pub nav: crate::context_bar::NavPrefs,
    /// 묶음 E: `[user]`·`[ai]`·`[mcp]`·`[scripts]`·`[update]`.
    #[serde(flatten)]
    pub ext: crate::ext::ext_prefs::ExtPrefs,
    /// 6차 A: `[network]`(프록시)·`[crash]`(`src/system_prefs.rs`). 옛 `[git]`·`[editor_split]` 은 읽을 때 무시된다.
    #[serde(flatten)]
    pub system: crate::system_prefs::SystemPrefs,
    /// 9차 G: `[source_colors]` 구문·제목 사용자 색(빈 칸 = 테마 색).
    pub source_colors: crate::source_colors::SourceColorPrefs,
    /// `[terminal]` 아래 도크 터미널(셸·스크롤백·깜빡임·붙여넣기 확인 = SQLStudio 와 같은 키, 글꼴 크기·문서 폴더·`LUMI_DOC`).
    pub terminal: crate::terminal::TerminalPrefs,
    /// `[home]` 홈 탭(시작할 때 열기·고정한 최근 파일, `src/home.rs`).
    pub home: crate::home::model::HomePrefs,
    /// `[programs]` 도구 > 외부 프로그램(등록한 실행 파일·인자·작업 폴더, `src/programs.rs`).
    #[serde(skip_serializing_if = "crate::programs::ProgramPrefs::is_empty")]
    pub programs: crate::programs::ProgramPrefs,
}

impl Settings for Prefs {
    const APP_ID: &'static str = crate::APP_NAME;
    const SCHEMA_VERSION: u32 = 1;
}

impl HasShellPrefs for Prefs {
    fn shell(&self) -> &ShellPrefs {
        &self.shell
    }
    fn shell_mut(&mut self) -> &mut ShellPrefs {
        &mut self.shell
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// Git 기능을 없앤 뒤(2026-11-13)에도 옛 설정 파일의 `[git]`·`[history_diff]`·`[display]` Git 키를 오류 없이 읽고 버린다.
    #[test]
    fn old_git_sections_are_ignored() {
        let old = "[git]\npath = \"C:/git/bin/git.exe\"\n[history_diff]\ninline = true\n[display]\ngit_changes = false\ngit_blame = true\nminimap = true\n";
        let p: Prefs = toml_edit::de::from_str(old).unwrap();
        assert!(p.display.minimap);
        let text = toml_edit::ser::to_string(&p).unwrap();
        assert!(!text.contains("[git]") && !text.contains("git_changes") && !text.contains("git_blame") && !text.contains("history_diff"), "{text}");
    }
}
