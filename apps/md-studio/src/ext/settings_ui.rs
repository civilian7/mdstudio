//! 도구 > 설정...(`app.settings`, Ctrl+Alt+S) 대화상자. 원본 `LumiMD.Settings.Ui`(설정 창)를 쪽 일곱으로 줄였다:
//!
//! | 쪽 | 칸 | 설정 키 |
//! |---|---|---|
//! | 일반 | 사용자 정보(이름·소속·이메일, 서식 토큰), UI·편집기 글꼴 크기 | `[user]`, `[appearance]` |
//! | 문서 | 저장 BOM·줄 끝, 탭 폭, 자동 저장 간격·바깥 변경·세션 복원(묶음 C 설정 칸) | `[document]`, `[workspace]` |
//! | 보기 | 미리보기, 자동 줄 바꿈(새 탭부터) | `[view]` |
//! | 편집기 | UI·편집기 글꼴 이름([글꼴 선택...] = 설치 글꼴 목록 창, `src/font_picker.rs`), 줄 번호·접기 여백·들여쓰기 안내선(열린 탭에 바로, 묶음 I) | `[appearance]`, `[editor]` |
//! | AI | 제공자 프리셋 8개 등록·기본·작업별 모델·키(OS 키 저장소, 파일에 안 씀)·연결 시험(`src/ai_providers.rs`) | `[ai]` |
//! | MCP | 서버 켜기·포트·쓰기 도구 허용 | `[mcp]` |
//! | 업데이트 | 시작할 때 확인, 릴리스 저장소 | `[update]` |
//! | 네트워크 | 프록시(시스템·없음·직접 지정, 암호는 키 저장소)(6차 A, `src/system_prefs.rs`) | `[network]` |
//! | 파일 연결 | `.md·.txt·.json·.jsonl·.xml`·`lumimd://` 등록/해제([적용] = 즉시 레지스트리), 시작할 때 묻기(`src/file_assoc.rs`) — 패키지 밖 실행만(스토어 판은 없음, `package::desktop_integration`) | `[files] assoc_prompt_off` |
//! | 외부 도구 | Pandoc 사용·찾은 자리·판·경로, 다운로드·새 버전 확인·제거(즉시), kordoc 표시(`src/external_tools.rs`) | `[tools]` |
//! | 단축키 | 모든 명령의 키 찾기·정렬·범주·키 지정·겹침 확인(즉시 `keymap.toml`, `src/manage/keymap_ui.rs`) | `keymap.toml` |
//! | 터미널 | 셸·스크롤백·글꼴 크기·커서 깜빡임·붙여넣기 확인·문서 폴더에서 시작·`LUMI_DOC`(새 터미널부터, `src/terminal.rs`) | `[terminal]` |
//!
//! 6차 A 가 다른 쪽에 더한 칸: 일반 = 확대 상한·기억(셸 `[appearance]`), 편집기 = 미니 도구 모음·나누기 손잡이, 파일·그림·인쇄 › 진단 = 미니덤프·
//! 기록/크래시 폴더(`[crash]`), MCP = 토큰·Claude Desktop 등록·연결할 앱 조각(`src/mcp_connect.rs`).
//!
//! **[저장]·[취소] 방식**(2026-11-05 사용자 결정, 공용 틀 `settings_dialog::transactional`): 값은 열려 있는 동안 메모리에서 바로 바뀌어
//! 화면에 미리 보이지만(글꼴·편집기 모양 …) **디스크 저장은 [저장]·Enter 에서만** 한다. [취소]·Esc·× 는 열 때의 값으로 되돌린다
//! (화면 반영 훅도 다시 건다, [`reapply_all`]). 틀린 칸이 있으면 [저장]·Enter 는 열린 채 오류를 보인다. 바깥 누르기로 닫지 않는다.
//! **되돌릴 수 없는 명시 동작**은 틀 밖이다: API 키 저장소 쓰기([키 저장]·[키 지우기])와 업데이트 설치는 누르는 즉시 일어난다.
//! 「파일 연결」 [적용](레지스트리 쓰기)과 「외부 도구」 [다운로드]·[제거]도 같다 — 두 쪽은 그 사실을 쪽 안에 한 줄로 알린다
//! (2026-11-07, 예전 도구 메뉴의 별도 대화상자 둘을 쪽으로 옮김. 명령 `tools.file_assoc`·`tools.external`은 이 대화상자를 그 쪽으로 연다).
//! (SQLStudio·eGovStudio 설정은 지금 즉시 저장 방식 그대로 — 켜려면 `form_dialog` 를 `settings_dialog::transactional` 로 감싸고
//! 단추 줄을 `save_cancel_row` 로 바꾼다.)

use std::collections::BTreeMap;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use lumi_shell::settings_dialog::{self, Category, SettingsFrame};

use crate::ext::ext_prefs::{ext, update_ext};
use crate::prefs::{BomSetting, EolSetting, Prefs};

/// 쪽.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    General,
    Document,
    View,
    /// 편집기(글꼴 이름·줄 번호·접기 여백·들여쓰기 안내선, 묶음 I).
    Editor,
    /// 단축키(`src/manage/keymap_ui.rs`, 예전 도구 > 단축키 설정... 대화상자).
    Keymap,
    /// 파일·그림·인쇄(묶음 K, `src/media_prefs.rs`).
    Media,
    /// 미리보기·완성·편집기 모양(묶음 N, `src/look_prefs.rs`).
    Look,
    /// 구문·제목 색(9차 G, `src/source_colors.rs`).
    Colors,
    Ai,
    Mcp,
    Update,
    /// 네트워크(프록시)(6차 A, `src/system_prefs.rs`).
    Network,
    /// 파일 연결(`src/file_assoc.rs`, 예전 도구 > 파일 연결...).
    FileAssoc,
    /// 외부 도구(Pandoc, `src/external_tools.rs`, 예전 도구 > 외부 도구...).
    ExternalTools,
    /// 터미널(`src/terminal.rs`, `[terminal]`).
    Terminal,
}

impl Page {
    /// 설정 창에 보이는 쪽: 「업데이트」는 앱 안 업데이트를 쓰는 실행(패키지 밖)에서만 보인다. 「파일 연결」은 따로 쪽을 두지 않고
    /// 「문서」 쪽 끝에 넣었다(2026-11-13 사용자, Windows 에서만 보인다).
    pub fn all() -> Vec<Page> {
        // 탭 통합(2026-11-13 사용자): 「보기」(체크 둘뿐)는 「편집기」로, 「외부 도구」는 「시스템」(네트워크 + 외부 도구 + 진단)으로 —
        // 그 쪽들은 목록에 나오지 않는다(열라는 요청은 합쳐 들어간 쪽으로 간다, [`Page::shown`])
        // 「파일·그림」(그림·폴더 묶음뿐)도 「문서」 쪽으로 들어갔다
        let update = crate::package::updater_enabled();
        Self::ALL
            .into_iter()
            .filter(|p| !matches!(p, Page::FileAssoc | Page::View | Page::ExternalTools | Page::Media))
            .filter(|p| update || *p != Page::Update)
            .collect()
    }

    /// 이 쪽을 열라고 하면 실제로 보일 쪽(합쳐 들어간 쪽).
    pub(crate) fn shown(self) -> Page {
        match self {
            Page::View => Page::Editor,
            Page::ExternalTools => Page::Network,
            Page::FileAssoc | Page::Media => Page::Document,
            p => p,
        }
    }

    pub const ALL: [Page; 15] = [
        Page::General,
        Page::Document,
        Page::View,
        Page::Editor,
        Page::Keymap,
        Page::Look,
        Page::Colors,
        Page::Media,
        Page::Ai,
        Page::Mcp,
        Page::Update,
        Page::Network,
        Page::FileAssoc,
        Page::ExternalTools,
        Page::Terminal,
    ];
    /// 범주 기억 키·시험 선택자(`lumi-settings-cat-<key>`)로도 쓴다.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Page::General => "mdset.page.general",
            Page::Document => "mdset.page.document",
            Page::View => "mdset.page.view",
            Page::Editor => "mdset.page.editor",
            Page::Keymap => "mdkm.page",
            Page::Media => "mdmedia.page",
            Page::Look => "mdlook.page",
            Page::Colors => "mdcolor.page",
            Page::Ai => "mdset.page.ai",
            Page::Mcp => "mdset.page.mcp",
            Page::Update => "mdset.page.update",
            Page::Network => "mdsys.page",
            Page::FileAssoc => "mdassoc.title",
            Page::ExternalTools => "mdtools.title",
            Page::Terminal => "mdterm.page",
        }
    }
}

/// 글 칸.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Name,
    Org,
    Email,
    UiSize,
    EditorSize,
    UiFont,
    EditorFont,
    TabWidth,
    Autosave,
    McpPort,
    /// 업데이트 칸들은 패키지 밖 실행에서만 만든다(`package::updater_enabled`).
    UpdateRepo,
    /// 릴리스 서명 공개 키(묶음 L).
    UpdateKey,
}

/// 탭 폭 범위.
pub(crate) const TAB_WIDTH_RANGE: std::ops::RangeInclusive<usize> = 1..=16;
/// 자동 저장 간격 범위(초, 0 = 끔).
pub(crate) const AUTOSAVE_RANGE: std::ops::RangeInclusive<u32> = 0..=3600;
/// 최대 토큰 범위.
pub(crate) const MAX_TOKENS_RANGE: std::ops::RangeInclusive<u32> = 256..=64_000;
/// MCP 포트 범위(잘 알려진 포트 제외).
pub(crate) const PORT_RANGE: std::ops::RangeInclusive<u16> = 1024..=65_535;

/// 범위 있는 정수 칸 → 값. 틀리면 문구.
pub(crate) fn parse_in<T>(text: &str, range: std::ops::RangeInclusive<T>, field: &str) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy,
{
    text.trim()
        .parse::<T>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| t!("mdset.range_invalid", field = t!(field), min = range.start().to_string(), max = range.end().to_string()))
}

/// 이메일 칸: 비었거나 `@` 앞뒤가 있는 글(엄격 검사는 안 한다 — 문서에 적을 값일 뿐).
pub(crate) fn valid_email(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !t.contains(char::is_whitespace))
}

/// AI 주소 칸: 비었거나 http(s) 주소. `user:pw@` 는 거절(비밀이 설정 파일에 남는다).
pub(crate) fn valid_ai_url(text: &str) -> Result<(), String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(());
    }
    let rest = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).ok_or_else(|| t!("mdset.ai.url_invalid"))?;
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.contains('@') {
        return Err(t!("mdset.ai.url_invalid"));
    }
    Ok(())
}

/// 범주 기억 키(`lumi_shell::settings_dialog`).
const FRAME_KEY: &str = "md-studio";

pub(crate) struct SettingsDialog {
    page: Page,
    /// 공용 설정 틀(왼쪽 범주 목록 + 오른쪽 패널, 크기 고정).
    pub(crate) frame: SettingsFrame,
    inputs: BTreeMap<Field, Entity<InputState>>,
    errors: BTreeMap<Field, String>,
    close: dialog_kit::FormSubmit,
    /// 「AI」 쪽(제 입력란을 따로 쥔다, 묶음 M).
    ai: Entity<crate::ext::ai_providers::AiPage>,
    /// 「파일·그림·인쇄」 쪽(제 입력란을 따로 쥔다).
    media: Entity<crate::media_prefs::MediaPage>,
    /// 「미리보기·완성」 쪽(묶음 N).
    look: Entity<crate::look_prefs::LookPage>,
    /// 「네트워크」 쪽(6차 A).
    system: Entity<crate::system_prefs::SystemPage>,
    /// 「구문 색」 쪽(9차 G).
    colors: Entity<crate::source_colors::SourceColorsPage>,
    /// 「파일 연결」 쪽 — 처음 보일 때 만든다(레지스트리 읽기를 설정 창마다 하지 않게). 패키지 밖 실행만(스토어 판은 없다).
    assoc: Option<Entity<crate::file_assoc::AssocView>>,
    /// 「외부 도구」 쪽 — 처음 보일 때 만든다(`pandoc --version` 을 설정 창마다 돌리지 않게).
    tools: Option<Entity<crate::external_tools::ToolsView>>,
    /// 「터미널」 쪽 — 처음 보일 때 만든다.
    terminal: Option<Entity<crate::terminal::TerminalPage>>,
    /// 「단축키」 쪽 — 처음 보일 때 만든다(명령 수백 개의 줄을 설정 창마다 만들지 않게).
    keymap: Option<Entity<crate::manage::keymap_ui::KeymapPage>>,
    /// 「도구 모음·단추」 쪽 — 처음 보일 때 만든다.
    _subs: Vec<Subscription>,
}

fn prefs(cx: &App) -> Prefs {
    lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default()
}

fn update(cx: &mut App, f: impl FnMut(&mut Prefs)) {
    lumi_shell::update_app_prefs::<Prefs>(cx, f);
}

/// MCP 허용 폴더에 더한다(같은 폴더 — 대소문자만 다른 것 포함 — 는 한 번만). 절대 경로만.
pub(crate) fn add_allowed_folder(p: std::path::PathBuf, cx: &mut App) {
    if !p.is_absolute() {
        return;
    }
    let s = p.display().to_string();
    let same = |x: &String| if cfg!(windows) { x.eq_ignore_ascii_case(&s) } else { *x == s };
    if ext(cx).mcp.allowed_folders.iter().any(same) {
        return;
    }
    let s2 = s.clone();
    update_ext(cx, move |e| e.mcp.allowed_folders.push(s2.clone()));
}

/// 설정 대화상자를 연다(`lumi_shell::set_settings_opener` 로 건다).
/// 마지막으로 본 범주로 연다(처음이면 「일반」).
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let page = settings_dialog::remembered(FRAME_KEY, cx).and_then(|id| Page::all().into_iter().find(|p| p.key() == id.as_ref())).unwrap_or(Page::General);
    open_page(page, window, cx);
}

pub(crate) fn open_page(page: Page, window: &mut Window, cx: &mut App) {
    open_page_view(page, window, cx);
}

/// 설정을 「단축키」 쪽으로 연다(도구 > 단축키 설정...). `select` 를 주면 그 명령을 찾기 칸에 넣고 고른 채로(매크로 관리 등에서).
pub(crate) fn open_keymap(select: Option<String>, window: &mut Window, cx: &mut App) {
    let view = open_page_view(Page::Keymap, window, cx);
    let page = view.update(cx, |d, cx| d.keymap_page(window, cx));
    if let Some(id) = select {
        page.update(cx, |p, cx| p.search_and_select(&id, window, cx));
    }
}

fn open_page_view(page: Page, window: &mut Window, cx: &mut App) -> Entity<SettingsDialog> {
    // MCP 쪽에서 보기로 읽은 토큰은 대화상자를 열 때마다 잊는다
    crate::mcp_connect::forget(cx);
    // 합쳐 들어간 쪽(보기 → 편집기, 외부 도구 → 시스템, 파일 연결 → 문서)을 열라고 하면 그 쪽으로
    let view = cx.new(|cx| SettingsDialog::new(page.shown(), window, cx));
    #[cfg(test)]
    cx.set_global(SettingsDialogHandle(view.downgrade()));
    // 처음 초점: 왼쪽 범주 목록(↑/↓ 로 범주를 옮긴다, 공용 틀). 어느 쪽으로 열어도 F1·Esc 가 대화상자에 닿는다.
    let focus = view.read(cx).frame.nav_focus();
    let submit = view.downgrade();
    // [저장]·[취소]: 열 때 설정 전체를 사본으로 잡고 저장을 미룬다. 취소하면 사본으로 되돌리고 화면 반영을 다시 건다
    let form = settings_dialog::transactional(
        settings_dialog::form_dialog("HelpSettings", || t!("mdset.title").into()).initial_focus(focus),
        move |cx| submit.upgrade().is_none_or(|v| v.read(cx).errors.is_empty()),
        reapply_all,
        cx,
    );
    let close = form.submitter();
    view.update(cx, |v, _| v.close = close);
    let shown = view.clone();
    form.open(window, cx, move |d, _, _| d.child(shown.clone()));
    view
}

/// [취소]로 값이 되돌려진 뒤: 열려 있는 동안 걸었던 화면 반영을 되돌린 값으로 다시 건다(글꼴·편집기 모양·미리보기·색·네트워크·MCP 서버).
fn reapply_all(cx: &mut App) {
    lumi_shell::apply_font_sizes(cx);
    crate::manage::editor_prefs::apply_all(cx);
    crate::preview_more::refresh_all(cx);
    crate::source_colors::refresh_all(cx);
    crate::system_prefs::apply_network(cx);
    crate::ext::mcp_ui::apply_prefs(cx);
    // 외부 도구(Pandoc 경로·사용)는 실행 중 값이 따로 있다 — 되돌린 설정으로 다시 걸고 내보내기 메뉴가 다시 판단하게
    crate::external_tools::apply_prefs(cx);
    cx.defer(lumi_shell::refresh_menus);
}

impl SettingsDialog {
    fn new(page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = prefs(cx);
        let e = p.ext.clone();
        let (ui, editor) = lumi_shell::shell_prefs(cx).appearance.font_sizes();
        let num = |v: f32| if v.fract() == 0.0 { format!("{v:.0}") } else { v.to_string() };
        let mut values: Vec<(Field, String, Option<String>)> = vec![
            (Field::Name, e.user.name.clone(), Some(md_studio_files::tokens::UserInfo::default().author())),
            (Field::Org, e.user.org.clone(), None),
            (Field::Email, e.user.email.clone(), Some("name@example.com".into())),
            (Field::UiSize, num(ui), None),
            (Field::EditorSize, num(editor), None),
            (Field::UiFont, lumi_shell::shell_prefs(cx).appearance.ui_font_family.clone(), Some(cx.theme().font_family.to_string())),
            (Field::EditorFont, lumi_shell::shell_prefs(cx).appearance.editor_font_family.clone(), Some(cx.theme().mono_font_family.to_string())),
            (Field::TabWidth, p.document.tab_width.to_string(), None),
            (Field::Autosave, p.workspace.autosave_secs.to_string(), None),
            (Field::McpPort, e.mcp.port.to_string(), None),
        ];
        if crate::package::updater_enabled() {
            values.extend([
                (Field::UpdateRepo, e.update.github_repo.clone(), Some(crate::ext::update_ui::DEFAULT_GITHUB_REPO.into())),
                (Field::UpdateKey, e.update.public_key.clone(), Some("base64".into())),
            ]);
        }
        let mut inputs = BTreeMap::new();
        let mut subs = Vec::new();
        for (field, value, placeholder) in values {
            let input = cx.new(|cx| {
                let mut s = InputState::new(window, cx);
                if let Some(ph) = placeholder {
                    s = s.placeholder(ph);
                }
                s.set_value(value, window, cx);
                s
            });
            subs.push(cx.subscribe(&input, move |this: &mut Self, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.apply(field, &text, cx);
                }
            }));
            inputs.insert(field, input);
        }
        let media = cx.new(|cx| crate::media_prefs::MediaPage::new(window, cx));
        let look = cx.new(|cx| crate::look_prefs::LookPage::new(window, cx));
        let ai = cx.new(|cx| crate::ext::ai_providers::AiPage::new(window, cx));
        let system = cx.new(|cx| crate::system_prefs::SystemPage::new(window, cx));
        let colors = cx.new(|cx| crate::source_colors::SourceColorsPage::new(window, cx));
        let frame = SettingsFrame::new(FRAME_KEY, cx).grouped();
        Self {
            page,
            frame,
            inputs,
            errors: BTreeMap::new(),
            close: dialog_kit::FormSubmit::default(),
            ai,
            media,
            look,
            system,
            colors,
            assoc: None,
            tools: None,
            terminal: None,
            keymap: None,
            _subs: subs,
        }
    }

    /// 「단축키」 쪽(없으면 만든다).
    fn keymap_page(&mut self, window: &mut Window, cx: &mut App) -> Entity<crate::manage::keymap_ui::KeymapPage> {
        match &self.keymap {
            Some(k) => k.clone(),
            None => self.keymap.insert(crate::manage::keymap_ui::new_page(window, cx)).clone(),
        }
    }

    /// 칸 글을 검사해 맞으면 바로 저장한다.
    fn apply(&mut self, field: Field, text: &str, cx: &mut Context<Self>) {
        let v = text.trim().to_string();
        let result: Result<(), String> = match field {
            Field::Name => {
                update_ext(cx, move |e| e.user.name = v.clone());
                Ok(())
            }
            Field::Org => {
                update_ext(cx, move |e| e.user.org = v.clone());
                Ok(())
            }
            Field::Email => {
                if valid_email(&v) {
                    update_ext(cx, move |e| e.user.email = v.clone());
                    Ok(())
                } else {
                    Err(t!("mdset.user.email_invalid"))
                }
            }
            Field::UiSize | Field::EditorSize => {
                // 편집기 크기는 문서 확대 범위(VS Code 기준 23~516%)까지, UI 크기는 예전 범위
                let (min, max) = if field == Field::EditorSize { lumi_shell::editor_font_range() } else { (lumi_shell::FONT_SIZE_MIN, lumi_shell::FONT_SIZE_MAX) };
                match v.parse::<f32>().ok().filter(|x| x.is_finite() && (min..=max).contains(x)) {
                    Some(size) => {
                        lumi_shell::update_shell_prefs(cx, |p| {
                            if field == Field::UiSize {
                                p.appearance.ui_font_size = size
                            } else {
                                p.appearance.editor_font_size = size
                            }
                            // 직접 정한 크기가 새 기준(확대 비율 기억을 끈 경우의 확대 전 크기는 버린다)
                            p.appearance.zoom_home = None;
                        });
                        lumi_shell::apply_font_sizes(cx);
                        Ok(())
                    }
                    None => {
                        let key = if field == Field::UiSize { "mdset.font.ui_size" } else { "mdset.font.editor_size" };
                        Err(t!("mdset.range_invalid", field = t!(key), min = format!("{min:.0}"), max = format!("{max:.0}")))
                    }
                }
            }
            Field::UiFont | Field::EditorFont => {
                let ui_field = field == Field::UiFont;
                lumi_shell::update_shell_prefs(cx, |p| {
                    if ui_field { p.appearance.ui_font_family = v.clone() } else { p.appearance.editor_font_family = v.clone() }
                });
                let a = lumi_shell::shell_prefs(cx).appearance.clone();
                lumi_theme::set_font_families(cx, Some(&a.ui_font_family), Some(&a.editor_font_family));
                // 없는 글꼴은 저장은 하되 알린다(기본 글꼴로 그린다)
                if v.is_empty() || lumi_theme::is_installed_font(cx, &v) { Ok(()) } else { Err(t!("mdset.editor.font_missing", name = v.clone())) }
            }
            Field::TabWidth => parse_in(&v, TAB_WIDTH_RANGE, "mdset.doc.tab_width").map(|n| update(cx, move |p| p.document.tab_width = n)),
            Field::Autosave => parse_in(&v, AUTOSAVE_RANGE, "mdset.doc.autosave").map(|n| update(cx, move |p| p.workspace.autosave_secs = n)),
            Field::McpPort => parse_in(&v, PORT_RANGE, "mdset.mcp.port").map(|n| update_ext(cx, move |e| e.mcp.port = n)),
            Field::UpdateRepo => {
                if v.is_empty() || lumi_update::github::validate_repo(&v).is_ok() {
                    update_ext(cx, move |e| e.update.github_repo = v.clone());
                    Ok(())
                } else {
                    Err(t!("mdset.update.repo_invalid"))
                }
            }
            Field::UpdateKey => {
                if v.is_empty() || lumi_update::PublicKey::parse_list(&v).is_ok() {
                    update_ext(cx, move |e| e.update.public_key = v.clone());
                    Ok(())
                } else {
                    Err(t!("updl-key_invalid"))
                }
            }
        };
        match result {
            Ok(()) => {
                self.errors.remove(&field);
            }
            Err(e) => {
                self.errors.insert(field, e);
            }
        }
        cx.notify();
    }

    fn input(&self, field: Field) -> Input {
        Input::new(&self.inputs[&field]).small()
    }

    fn text_row(&self, label: SharedString, field: Field, cx: &App) -> Div {
        dialog_kit::field_row(label, LabelWidth::Long, self.input(field), cx)
    }

    /// 글꼴 이름 칸 + [글꼴 선택...](설치 글꼴 목록 창, `src/font_picker.rs`). 직접 입력도 그대로 된다.
    fn font_row(&self, label: SharedString, field: Field, cx: &mut Context<Self>) -> Div {
        let (id, kind) = if field == Field::UiFont {
            ("mdset-ui-font-pick", crate::font_picker::FontKind::Ui)
        } else {
            ("mdset-editor-font-pick", crate::font_picker::FontKind::Editor)
        };
        let pick = div().debug_selector(move || id.into()).child(Button::new(id).small().outline().label(t!("mdset.fontpick.open")).on_click(cx.listener(
            move |d, _, window, cx| {
                let current = d.inputs[&field].read(cx).value().to_string();
                let weak = cx.weak_entity();
                crate::font_picker::open(kind, current, window, cx, move |name, window, cx| {
                    let _ = weak.update(cx, |d, cx| d.pick_font(field, name, window, cx));
                });
            },
        )));
        dialog_kit::field_row(
            label,
            LabelWidth::Long,
            h_flex().gap(dialog_kit::row_gap(cx)).items_center().child(div().flex_1().min_w_0().child(self.input(field))).child(pick),
            cx,
        )
    }

    /// 글꼴 고르기 창에서 고른 이름을 칸에 넣고 바로 반영한다(빈 이름 = 기본 글꼴).
    fn pick_font(&mut self, field: Field, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.inputs[&field].update(cx, |s, cx| s.set_value(name.clone(), window, cx));
        self.apply(field, &name, cx);
    }

    /// 글꼴 크기 줄: 흔한 크기 목록에서 고른다(2026-11-13 사용자 — 자유 입력 대신 드롭다운). 지금 값이 목록에 없으면(확대·축소로
    /// 바뀐 크기, 설정 파일에 손으로 적은 값) 그 값도 목록에 끼워 보인다. 고르면 글꼴 이름 고르기와 같이 바로 미리 보인다.
    fn size_row(&self, label: SharedString, field: Field, cx: &mut Context<Self>) -> Div {
        const SIZES: [u32; 13] = [10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28];
        let (ui, editor) = lumi_shell::shell_prefs(cx).appearance.font_sizes();
        let current = (if field == Field::UiSize { ui } else { editor }).round() as u32;
        let (min, max) = if field == Field::EditorSize { lumi_shell::editor_font_range() } else { (lumi_shell::FONT_SIZE_MIN, lumi_shell::FONT_SIZE_MAX) };
        let mut sizes: Vec<u32> = SIZES.into_iter().filter(|n| (min..=max).contains(&(*n as f32))).collect();
        if !sizes.contains(&current) {
            sizes.push(current);
            sizes.sort_unstable();
        }
        let choices: Vec<(u32, SharedString)> = sizes.into_iter().map(|n| (n, SharedString::from(n.to_string()))).collect();
        let view = cx.weak_entity();
        let id = if field == Field::UiSize { "mdset-ui-size" } else { "mdset-editor-size" };
        let pick = pick_dropdown(
            id,
            current,
            choices,
            move |n: u32, window, cx| {
                if let Some(v) = view.upgrade() {
                    v.update(cx, |d, cx| d.pick_font(field, n.to_string(), window, cx));
                }
            },
            cx,
        );
        dialog_kit::field_row(label, LabelWidth::Long, pick, cx)
    }

    fn number_row(&self, label: SharedString, field: Field, hint: Option<SharedString>, cx: &App) -> Div {
        dialog_kit::field_row(
            label,
            LabelWidth::Long,
            h_flex()
                .gap(dialog_kit::row_gap(cx))
                .items_center()
                .child(div().w(LabelWidth::Short.px(cx)).flex_none().child(self.input(field)))
                .when_some(hint, |r, h| r.child(dialog_kit::hint_text(h, cx))),
            cx,
        )
    }

    fn general_page(&self, cx: &mut Context<Self>) -> Div {
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first(t!("mdset.user.section"), cx))
            .child(self.text_row(t!("mdset.user.name").into(), Field::Name, cx))
            .child(self.text_row(t!("mdset.user.org").into(), Field::Org, cx))
            .child(self.text_row(t!("mdset.user.email").into(), Field::Email, cx))
            .child(dialog_kit::hint_text(t!("mdset.user.hint"), cx))
            // 글꼴은 여기 한 곳: UI 글꼴·크기, 편집기 글꼴·크기, 확대 상한(예전에는 편집기 쪽에도 글꼴 이름 칸이 따로 있었다)
            .child(dialog_kit::group(t!("mdset.font.section"), cx))
            .child(self.font_row(t!("mdset.editor.ui_font").into(), Field::UiFont, cx))
            .child(self.size_row(t!("mdset.font.ui_size").into(), Field::UiSize, cx))
            .child(self.font_row(t!("mdset.editor.editor_font").into(), Field::EditorFont, cx))
            .child(self.size_row(t!("mdset.font.editor_size").into(), Field::EditorSize, cx))
            .child(crate::system_prefs::zoom_rows(cx))
            .child(dialog_kit::group(t!("mdp15.start.section"), cx))
            // 창 위치·크기 기억(원본 `rememberWindowPos`, 셸 `[window] remember`): 끄면 다음 시작부터 가운데 기본 크기, 저장 값은 남긴다
            .child(
                div().debug_selector(|| "mdset-remember-window".into()).child(Checkbox::new("mdset-remember-window")
                    .small()
                    .label(t!("mdp15.start.remember_window"))
                    .checked(lumi_shell::shell_prefs(cx).window.remember)
                    .tooltip(t!("mdp15.start.remember_window_hint"))
                    .on_click(|on: &bool, window, cx| {
                        let on = *on;
                        lumi_shell::update_shell_prefs(cx, move |p| p.window.remember = on);
                        window.refresh();
                    })),
            )
            // 문서를 미리보기로 열기(원본 `startInPreview`)
            .child(
                div().debug_selector(|| "mdset-start-preview".into()).child(Checkbox::new("mdset-start-preview")
                    .small()
                    .label(t!("mdp15.start.in_preview"))
                    .checked(prefs(cx).view.start_in_preview)
                    .tooltip(t!("mdp15.start.in_preview_hint"))
                    .on_click(|on: &bool, window, cx| {
                        let on = *on;
                        lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.view.start_in_preview = on);
                        window.refresh();
                    })),
            )
            // 시작할 때 홈 탭 열기(`[home] open_at_start`, 기본 켬 — src/home.rs)
            .child(
                div().debug_selector(|| "mdset-open-home".into()).child(Checkbox::new("mdset-open-home")
                    .small()
                    .label(t!("home.pref.open_at_start"))
                    .checked(prefs(cx).home.open_at_start)
                    .tooltip(t!("home.pref.open_at_start_hint"))
                    .on_click(|on: &bool, window, cx| {
                        let on = *on;
                        lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.home.open_at_start = on);
                        window.refresh();
                    })),
            )
    }

    fn document_page(&self, cx: &mut Context<Self>) -> Div {
        let d = prefs(cx).document;
        let w = prefs(cx).workspace;
        let weak = cx.weak_entity();
        let bom = choice(
            "mdset-bom",
            d.save_bom,
            vec![
                (BomSetting::Keep, t!("mdset.doc.keep").into()),
                (BomSetting::Never, t!("mdset.doc.bom_never").into()),
                (BomSetting::Always, t!("mdset.doc.bom_always").into()),
            ],
            weak.clone(),
            |_, v, cx| update(cx, move |p| p.document.save_bom = v),
            cx,
        );
        let eol = choice(
            "mdset-eol",
            d.save_eol,
            vec![(EolSetting::Keep, t!("mdset.doc.keep").into()), (EolSetting::Crlf, "CRLF".into()), (EolSetting::Lf, "LF".into())],
            weak.clone(),
            |_, v, cx| update(cx, move |p| p.document.save_eol = v),
            cx,
        );
        use md_studio_files::external::ExternalPolicy;
        let external = choice(
            "mdset-external",
            w.external_change,
            vec![
                (ExternalPolicy::Ask, t!("mdset.doc.external_ask").into()),
                (ExternalPolicy::Reload, t!("mdset.doc.external_reload").into()),
                (ExternalPolicy::Ignore, t!("mdset.doc.external_ignore").into()),
            ],
            weak.clone(),
            |_, v, cx| update(cx, move |p| p.workspace.external_change = v),
            cx,
        );
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first(t!("mdset.doc.section"), cx))
            .child(dialog_kit::field_row(t!("mdset.doc.bom"), LabelWidth::Long, bom, cx))
            .child(dialog_kit::field_row(t!("mdset.doc.eol"), LabelWidth::Long, eol, cx))
            .child(self.number_row(t!("mdset.doc.tab_width").into(), Field::TabWidth, Some(t!("mdset.next_tab").into()), cx))
            .child(self.number_row(t!("mdset.doc.autosave").into(), Field::Autosave, Some(t!("mdset.doc.autosave_hint").into()), cx))
            .child(dialog_kit::field_row(t!("mdset.doc.external"), LabelWidth::Long, external, cx))
    }

    /// 「시스템」 쪽의 찾기 묶음: 찾기 도구 창의 이름 찾기 색인(SQLStudio 설정 > 편집기 'Everything' 칸과 같은 값, docs/44).
    /// 전에는 「문서」 쪽에 있었다 — 문서 설정이 아니라 이 PC 의 색인 도구를 쓰느냐라서 옮겼다(2026-11-13).
    fn find_rows(&self, cx: &mut Context<Self>) -> Div {
        use crate::ext::ext_prefs::EverythingIndex;
        let everything = choice(
            "mdset-everything",
            crate::ext::ext_prefs::everything_index(cx),
            vec![
                (EverythingIndex::Off, t!("findx.settings.everything_off").into()),
                (EverythingIndex::Auto, t!("findx.settings.everything_auto").into()),
            ],
            cx.weak_entity(),
            |_, v, cx| crate::ext::ext_prefs::set_everything_index(cx, v),
            cx,
        );
        v_flex().gap(dialog_kit::row_gap(cx)).child(dialog_kit::group(t!("findx.settings.section"), cx)).child(
            div()
                .id("mdset-everything-tip")
                .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("findx.settings.everything_tip")).build(window, cx))
                .child(dialog_kit::field_row(t!("findx.settings.everything"), LabelWidth::Long, everything, cx)),
        )
    }

    /// 편집기 쪽(묶음 I): 원본 「소스 편집기 › 글자와 여백 · 표시」 중 이 편집기가 할 수 있는 칸.
    fn editor_page(&self, cx: &mut Context<Self>) -> Div {
        let e = crate::manage::editor_prefs::current(cx);
        let check = |id: &'static str, key: &'static str, on: bool, set: fn(&mut crate::manage::editor_prefs::EditorPrefs, bool), cx: &mut Context<Self>| {
            Checkbox::new(id).small().label(t!(key)).checked(on).on_click(cx.listener(move |_, v: &bool, _, cx| {
                let v = *v;
                update(cx, move |p| set(&mut p.editor, v));
                crate::manage::editor_prefs::apply_all(cx);
                cx.notify();
            }))
        };
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first(t!("mdset.editor.display_section"), cx))
            .child(check("mdset-ed-lines", "mdset.editor.line_numbers", e.line_numbers, |p, v| p.line_numbers = v, cx))
            .child(check("mdset-ed-fold", "mdset.editor.folding", e.folding, |p, v| p.folding = v, cx))
            .child(check("mdset-ed-guides", "mdset.editor.indent_guides", e.indent_guides, |p, v| p.indent_guides = v, cx))
            // 자동 줄 바꿈(전에는 「보기」 쪽 — 새로 여는 탭부터)
            .child(Checkbox::new("mdset-wrap").small().label(t!("mdset.view.soft_wrap")).checked(prefs(cx).view.soft_wrap).on_click(cx.listener(
                |_, on: &bool, _, cx| {
                    let on = *on;
                    update(cx, move |p| p.view.soft_wrap = on);
                    cx.notify();
                },
            )))
            .child(crate::system_prefs::editor_rows(cx))
    }

    fn mcp_page(&self, cx: &mut Context<Self>) -> Div {
        // 토큰의 일부만 보인 글을 준비한다(이 쪽을 처음 그릴 때 한 번)
        crate::mcp_connect::load_peek(cx);
        let m = ext(cx).mcp;
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            // 시험 선택자: 따라하기 45-tut-agents 시나리오가 사람처럼 누른다
            .child(div().debug_selector(|| "mdset-mcp-on".into()).child(Checkbox::new("mdset-mcp-on").small().label(t!("mdset.mcp.enabled")).checked(m.enabled).on_click(cx.listener(
                |_, on: &bool, _, cx| {
                    let on = *on;
                    update_ext(cx, move |e| e.mcp.enabled = on);
                    crate::ext::mcp_ui::apply_prefs(cx);
                    cx.notify();
                },
            ))))
            .child(self.number_row(t!("mdset.mcp.port").into(), Field::McpPort, None, cx))
            .child(div().debug_selector(|| "mdset-mcp-write".into()).child(Checkbox::new("mdset-mcp-write").small().label(t!("mdset.mcp.allow_write")).checked(m.allow_write).on_click(cx.listener(
                |_, on: &bool, _, cx| {
                    let on = *on;
                    update_ext(cx, move |e| e.mcp.allow_write = on);
                    // 켜져 있는 서버는 그대로 두고 쓰기 도구만 넣고 뺀다(연결된 세션에 tools/list_changed)
                    crate::ext::mcp_ui::apply_prefs(cx);
                    cx.notify();
                },
            ))))
            // 사용자 정보(이름·소속·이메일)를 AI 앱에 주는가(`get_user_info`, 기본 끔 — docs/93)
            .child(Checkbox::new("mdset-mcp-user").small().label(t!("mdset.mcp.share_user")).checked(m.share_user_info).on_click(cx.listener(
                |_, on: &bool, _, cx| {
                    let on = *on;
                    update_ext(cx, move |e| e.mcp.share_user_info = on);
                    cx.notify();
                },
            )))
            .child(self.mcp_folder_rows(cx))
            .child(crate::mcp_connect::rows(cx))
    }

    /// MCP 파일 도구의 허용 폴더(2026-11-13): 사용자가 더한 폴더 목록 + [폴더 추가...]. 탐색기에서 연 폴더·열린 문서의 폴더는
    /// 적지 않아도 허용된다(안내 문구). 바꾸면 곧바로 다음 호출부터 적용된다(서버를 다시 열지 않는다).
    fn mcp_folder_rows(&self, cx: &mut Context<Self>) -> Div {
        let folders = ext(cx).mcp.allowed_folders;
        let list = if folders.is_empty() {
            v_flex().child(dialog_kit::hint_text(t!("mdset.mcp.folders_empty"), cx))
        } else {
            v_flex().gap_1().children(folders.into_iter().enumerate().map(|(ix, f)| {
                let shown = f.clone();
                h_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .items_center()
                    .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(shown))
                    .child(Button::new(("mdset-mcp-folder-remove", ix)).small().outline().label(t!("mdset.mcp.folders_remove")).on_click(cx.listener(
                        move |_, _, _, cx| {
                            let f = f.clone();
                            update_ext(cx, move |e| e.mcp.allowed_folders.retain(|x| *x != f));
                            cx.notify();
                        },
                    )))
            }))
        };
        let weak = cx.weak_entity();
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group(t!("mdset.mcp.folders"), cx))
            .child(dialog_kit::hint_text(t!("mdset.mcp.folders_hint"), cx))
            .child(div().id("mdset-mcp-folders").max_h(rems(8.)).overflow_y_scrollbar().child(list))
            .child(h_flex().child(Button::new("mdset-mcp-folder-add").small().outline().label(t!("mdset.mcp.folders_add")).on_click(move |_, _, cx| {
                let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("mdset.mcp.folders_pick").into()) });
                let weak = weak.clone();
                cx.spawn(async move |cx| {
                    if let Ok(Ok(Some(paths))) = rx.await
                        && let Some(p) = paths.into_iter().next()
                    {
                        let _ = weak.update(cx, |_, cx| {
                            add_allowed_folder(p, cx);
                            cx.notify();
                        });
                    }
                })
                .detach();
            })))
    }

    fn update_page(&self, cx: &mut Context<Self>) -> Div {
        let u = ext(cx).update;
        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .child(Checkbox::new("mdset-update-auto").small().label(t!("mdset.update.auto")).checked(u.auto_check).on_click(cx.listener(
                |_, on: &bool, _, cx| {
                    let on = *on;
                    update_ext(cx, move |e| e.update.auto_check = on);
                    cx.notify();
                },
            )))
            .child(self.text_row(t!("mdset.update.repo").into(), Field::UpdateRepo, cx))
            .child(self.text_row(t!("updl-key").into(), Field::UpdateKey, cx))
            .child(dialog_kit::hint_text(t!("mdset.update.hint"), cx))
    }

    /// 시험용: UI 글꼴·편집기 글꼴 칸의 지금 글.
    #[cfg(test)]
    pub(crate) fn font_fields_for_test(&self, cx: &App) -> (String, String) {
        let v = |f: Field| self.inputs[&f].read(cx).value().to_string();
        (v(Field::UiFont), v(Field::EditorFont))
    }

    #[cfg(test)]
    pub fn error_count(&self) -> usize {
        self.errors.len()
    }

    #[cfg(test)]
    pub(crate) fn page_for_test(&self) -> Page {
        self.page
    }

    /// 시험용: 탭 폭 칸에 글을 쳤을 때와 같다(검사 → 맞으면 반영, 틀리면 오류).
    #[cfg(test)]
    pub(crate) fn type_tab_width_for_test(&mut self, text: &str, cx: &mut Context<Self>) {
        self.apply(Field::TabWidth, text, cx);
    }
}

/// 시험용: 지금 열린 설정 대화상자.
#[cfg(test)]
pub(crate) struct SettingsDialogHandle(pub WeakEntity<SettingsDialog>);
#[cfg(test)]
impl Global for SettingsDialogHandle {}

/// 고르기 단추(드롭다운): 지금 값 이름이 단추 글.
fn choice<T: Copy + PartialEq + 'static>(
    id: &'static str,
    current: T,
    choices: Vec<(T, SharedString)>,
    weak: WeakEntity<SettingsDialog>,
    on_pick: impl Fn(&mut SettingsDialog, T, &mut Context<SettingsDialog>) + 'static,
    cx: &App,
) -> impl IntoElement {
    pick_dropdown(
        id,
        current,
        choices,
        move |v, _, cx| {
            let _ = weak.update(cx, |d, cx| {
                on_pick(d, v, cx);
                cx.notify();
            });
        },
        cx,
    )
}

/// 설정 화면 공용 고르기 드롭다운(지금 값 이름이 단추 글, 메뉴에서 고른 값에 체크). 설정 창의 여러 쪽(일반·파일·그림·인쇄·시스템)이
/// 같은 모양을 쓴다 — 「고른 것만 색을 채운 단추 묶음」 대신(2026-11-13 화면 간 UI 정리).
pub(crate) fn pick_dropdown<T: Copy + PartialEq + 'static>(
    id: impl Into<ElementId>,
    current: T,
    choices: Vec<(T, SharedString)>,
    on_pick: impl Fn(T, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let label = choices.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    let on_pick = std::rc::Rc::new(on_pick);
    div().w(LabelWidth::Long.px(cx)).flex_none().child(Button::new(id).small().outline().w_full().label(label).dropdown_caret(true).dropdown_menu(move |mut m, _, _| {
        for (v, text) in choices.clone() {
            let f = on_pick.clone();
            m = m.item(PopupMenuItem::new(text).checked(v == current).on_click(move |_, window, cx| f(v, window, cx)));
        }
        m
    }))
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = self.close.clone();
        let selected = Page::all().iter().position(|p| *p == self.page).unwrap_or(0);
        let body = match self.page {
            Page::General => self.general_page(cx),
            // 문서 쪽 끝에 「파일 연결」(2026-11-13 사용자: 따로 있던 쪽을 여기로 — Windows 에서만). 패키지(스토어) 판은
            // 이 묶음이 없다 — 파일 연결은 MSIX 매니페스트가 맡는다(`package::desktop_integration`)
            Page::Document | Page::Media => {
                self.media.update(cx, |m, _| m.diag_only = false);
                let page = self.document_page(cx).child(self.media.clone());
                if crate::file_assoc::available() {
                    let assoc = self.assoc.get_or_insert_with(|| crate::file_assoc::new_page(cx)).clone();
                    page.child(dialog_kit::group(t!("mdassoc.title"), cx)).child(assoc)
                } else {
                    page
                }
            }
            // 편집기 = 표시 + 소스 편집기 모양 + 자동 완성(뒤 둘은 `LookPage` 의 편집기 몫)
            Page::View | Page::Editor => {
                self.look.update(cx, |l, _| l.preview_only = false);
                self.editor_page(cx).child(self.look.clone())
            }
            Page::Keymap => {
                // 쪽이 패널 높이를 꽉 채우고 목록만 스크롤한다(패널 스크롤과 겹치지 않게): 패널 높이 − 위아래 여백
                let page = self.keymap_page(window, cx);
                let pad = dialog_kit::group_gap(cx);
                let panel = self.frame.body_bounds().map(|b| b.size.height).unwrap_or_else(|| settings_dialog::frame_height(window, cx) - px(1.));
                v_flex().child(div().w_full().min_w_0().h((panel - pad * 2. - px(1.)).max(px(0.))).child(page))
            }
            // 미리보기 = `LookPage` 의 미리보기 몫
            Page::Look => {
                self.look.update(cx, |l, _| l.preview_only = true);
                v_flex().child(self.look.clone())
            }
            // 패널이 세로로 스크롤하므로 쪽 안 스크롤은 두지 않는다(공용 틀)
            Page::Colors => v_flex().child(div().id("mdcolor-page").child(self.colors.clone())),
            Page::Ai => v_flex().child(self.ai.clone()),

            Page::Mcp => self.mcp_page(cx),
            // 패키지(스토어) 판: 업데이트 쪽은 비어 있다(목록에도 나오지 않는다 — `Page::all`)
            Page::Update if crate::package::updater_enabled() => self.update_page(cx),
            Page::Update => v_flex(),
            // 시스템 = 네트워크(프록시) + 외부 도구(Pandoc) + 진단(로그·크래시 덤프 — `MediaPage` 의 진단 몫)
            Page::Network | Page::ExternalTools => {
                let tools = match &self.tools {
                    Some(t) => t.clone(),
                    None => self.tools.insert(crate::external_tools::new_page(window, cx)).clone(),
                };
                self.media.update(cx, |m, _| m.diag_only = true);
                v_flex()
                    .gap(dialog_kit::row_gap(cx))
                    .child(self.system.clone())
                    .child(dialog_kit::group(t!("mdtools.title"), cx))
                    .child(tools)
                    .child(self.find_rows(cx))
                    .child(self.media.clone())
            }
            Page::FileAssoc if crate::file_assoc::available() => {
                v_flex().child(self.assoc.get_or_insert_with(|| crate::file_assoc::new_page(cx)).clone())
            }
            // 패키지(스토어) 판: 파일 연결 쪽은 비어 있다(목록에도 나오지 않고 열 명령도 없다)
            Page::FileAssoc => v_flex(),
            Page::Terminal => {
                let page = match &self.terminal {
                    Some(t) => t.clone(),
                    None => self.terminal.insert(cx.new(|cx| crate::terminal::TerminalPage::new(window, cx))).clone(),
                };
                v_flex().child(page)
            }
        };
        let cats: Vec<Category> = Page::all().iter().map(|p| Category::new(p.key(), t!(p.key()))).collect();
        let weak = cx.weak_entity();
        // 다른 쪽 칸의 오류도 보인다(Enter 가 닫히지 않는 까닭). 틀 안(패널 아래)이라 대화상자 크기는 그대로다.
        let errors = self.errors.values().map(|e| dialog_kit::error_text(e.clone(), cx).into_any_element()).collect();
        let frame = self.frame.render(
            &cats,
            selected,
            move |i, _, cx| {
                let _ = weak.update(cx, |d, cx| {
                    let pages = Page::all();
                    d.page = pages[i.min(pages.len() - 1)];
                    // 단축키 녹화 중에 쪽을 옮기면 녹화를 푼다(키를 가로채지 않게)
                    if let Some(k) = &d.keymap {
                        k.update(cx, |k, cx| k.cancel_recording(cx));
                    }
                    cx.notify();
                });
            },
            body,
            errors,
            window,
            cx,
        );
        v_flex().child(frame).child(settings_dialog::save_cancel_row(
            &close,
            Button::new("mdset-open-file").outline().label(t!("mdset.open_file")).on_click(|_, _, cx| lumi_shell::open_settings_file(cx)),
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn validators() {
        crate::load_catalogs().unwrap();
        assert_eq!(parse_in(" 4 ", TAB_WIDTH_RANGE, "mdset.doc.tab_width"), Ok(4));
        assert!(parse_in("0", TAB_WIDTH_RANGE, "mdset.doc.tab_width").is_err_and(|e| e.contains("16")));
        assert!(parse_in("80", PORT_RANGE, "mdset.mcp.port").is_err());
        assert_eq!(parse_in("7710", PORT_RANGE, "mdset.mcp.port"), Ok(7710));
        assert!(valid_email("") && valid_email("a@b") && !valid_email("a@") && !valid_email("ab") && !valid_email("a b@c"));
        assert!(valid_ai_url("").is_ok() && valid_ai_url("http://127.0.0.1:11434/v1").is_ok());
        assert!(valid_ai_url("ftp://x").is_err() && valid_ai_url("https://user:pw@host/v1").is_err());
    }
}
