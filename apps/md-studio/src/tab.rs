//! 문서 탭 하나: 문서 상태(`md-studio-document`) + 소스 편집기 + 미리보기. 원본 `LumiMD.DocTab`.

use std::path::{Path, PathBuf};

use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_document::{Document, Error, Options, normalize_to_lf};

use crate::preview::Preview;

// 큰 문서 저장의 배경 처리(2026-11-13)
mod save_bg;
pub(crate) use save_bg::{SaveDone, remap_chain};
#[cfg(test)]
pub(crate) use save_bg::BG_SAVE_MIN_FOR_TEST;

/// 탭이 바뀌었다(제목·수정 표식).
pub enum TabEvent {
    Changed,
}

pub struct MdTab {
    doc: Document,
    editor: Entity<EditorState>,
    preview: Entity<Preview>,
    show_preview: bool,
    /// 편집기|미리보기 스플리터 상태(탭마다).
    view_split: Entity<gpui_kit::component::resizable::ResizableState>,
    _sub: Subscription,
    /// 편집기 나누기(묶음 G, `editor_split.rs`).
    pub(crate) split: crate::editor_split::EditorSplit,
    /// 파일 상태(묶음 C: 바깥 변경 깃발·고정).
    pub files: crate::tab_files::TabFiles,
    /// 편집기 글(LF 로 맞춘 것)이 문서 기준값(마지막으로 디스크와 맞춘 글)과 다르다 — 글 판이 바뀔 때마다 복사 없이 견준다.
    dirty: bool,
    /// 문서 모델 본문(`doc.text()`)이 담은 편집기 글 판. 저장 전에 [`Self::sync_doc`] 이 맞춘다.
    synced_rev: u64,
    /// 글이 기준값보다 긴 동안 쉼 뒤에 한 번 견주는 일([`Self::recheck_dirty`]).
    dirty_check: Option<Task<()>>,
    /// 글은 작업 사본에 썼는데 묶음(TextPack) 다시 묶기가 실패했다 — 다음 저장이 성공할 때까지 수정됨으로 둔다. 기준값은 이미
    /// 새 글이라, 이 표시가 없으면 한 글자 쳤다 지우는 것만으로 「저장됨」이 되어 묻지 않고 닫힌다(2026-11-13 재검토).
    bundle_stale: bool,
    /// 플러그인 파일(`.js`·`.json`)을 연 탭이면 그 플러그인 폴더와 시험 칸(`plugin_bench.rs`, 2026-11-11): 편집기는 마크다운이
    /// 아니라 코드 모드로 만들고(전체 폭), 편집 도구 모음 자리에 플러그인 도구 줄을 놓는다.
    /// 셋째 = 고른 동작이 바뀌면 도구 줄을 다시 그리는 구독.
    plugin: Option<(PathBuf, Entity<crate::ext::plugin_bench::PluginBench>, Subscription)>,
    /// 플러그인 코드 탭의 제목(`플러그인 이름 · 파일`). 제목은 그릴 때마다 여러 곳에서 불리므로 만들 때와 저장할 때만 계산해 둔다
    /// (예전: 부를 때마다 플러그인 파일을 읽고 머리 주석을 해석했다).
    plugin_title: Option<String>,
    /// 탭 줄 이름의 기억: (글 판, 문서 제목). 탭 줄은 그릴 때마다 묻는다([`Self::tab_label`]).
    label_cache: std::cell::RefCell<Option<(u64, Option<String>)>>,
    /// 문서 종류(마크다운 / 일반 텍스트 / 코드 — `doc_kind.rs`). 탭을 만들 때 경로로 정한다.
    kind: crate::doc_kind::DocKind,
    /// 배경에서 쓰는 중인 저장(큰 문서, `tab/save_bg.rs`). 도는 동안은 수정됨으로 친다 — 묻지 않고 닫히거나 끝나지 않게.
    saving: Option<save_bg::InFlight>,
    /// 배경 저장이 도는 동안 들어온 이름 바꾸기·옮기기(옛 → 새, 일어난 차례). 저장이 끝난 뒤에 따라간다 — 쓰기는 시작 때의 경로로
    /// 나가므로 도중에 경로를 옮기면 끝날 때 옛 경로·옛 표식으로 되돌아간다(`tab_files.rs` `follow_move`, `tab/save_bg.rs`).
    pub(crate) pending_moves: Vec<(PathBuf, PathBuf)>,
}

#[cfg(test)]
thread_local! {
    /// [`same_as_lf`] 가 견준 편집기 글 바이트 수(시험).
    static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// [`same_as_lf`] 가 견준 편집기 글 바이트 수(시험).
#[cfg(test)]
pub(crate) fn compared_bytes_for_test() -> usize {
    COMPARED.with(|n| n.get())
}

/// 편집기 글(`\r\n`·홀로 선 `\r` 은 `\n` 으로 읽는다 — [`normalize_to_lf`] 와 같은 규칙)이 `base`(LF)와 같은가. 글을 복사하지 않고
/// 조각마다 견주며 처음 다른 자리에서 멈춘다. 정규화한 길이는 원래 길이보다 길 수 없으므로 더 짧으면 바로 다르다.
pub(crate) fn same_as_lf(rope: &gpui_kit::base::input::Rope, base: &str) -> bool {
    if rope.len() < base.len() {
        return false;
    }
    let b = base.as_bytes();
    let mut at = 0usize;
    let mut after_cr = false;
    for chunk in rope.chunks() {
        #[cfg(test)]
        COMPARED.with(|n| n.set(n.get() + chunk.len()));
        let mut c = chunk.as_bytes();
        if after_cr {
            // 앞 조각이 `\r` 로 끝났다: 이어지는 `\n` 은 그 `\r` 과 한 줄 끝
            if c.first() == Some(&b'\n') {
                c = &c[1..];
            }
            after_cr = false;
        }
        loop {
            match c.iter().position(|&x| x == b'\r') {
                None => {
                    if b.get(at..at + c.len()) != Some(c) {
                        return false;
                    }
                    at += c.len();
                    break;
                }
                Some(p) => {
                    if b.get(at..at + p) != Some(&c[..p]) || b.get(at + p) != Some(&b'\n') {
                        return false;
                    }
                    at += p + 1;
                    match c.get(p + 1) {
                        Some(b'\n') => c = &c[p + 2..],
                        Some(_) => c = &c[p + 1..],
                        None => {
                            after_cr = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    at == b.len()
}

impl EventEmitter<TabEvent> for MdTab {}

fn doc_dir(path: Option<&Path>) -> Option<PathBuf> {
    path.and_then(|p| p.parent()).map(Path::to_path_buf)
}

/// 한 줄이 이만큼 넘으면(축소한 JSON·로그 한 줄) 줄 바꿈을 켠다 — 줄 바꿈이 없으면 그 한 줄을 통째로 글자 모양 잡아 글자마다 1초 넘게 멈춘다
/// (20 MB 한 줄: 1.4초/글자, 2026-11-18 측정). 줄 바꿈이 켜지면 화면 둘레 행만 잡는다(포크 `layout_lines`).
const HUGE_LINE_BYTES: usize = 256 * 1024;

fn has_huge_line(text: &str) -> bool {
    text.len() >= HUGE_LINE_BYTES && text.lines().any(|l| l.len() >= HUGE_LINE_BYTES)
}

/// 열려 있는 편집기의 줄 바꿈(보기 > 줄 바꿈으로 설정을 바꿀 때): 한 줄이 아주 긴 문서는 설정과 상관없이 켠 채로 둔다 — 열 때와 같은
/// 규칙([`wrap_for`]). 전에는 설정을 끄면 그런 문서도 꺼져서, 20 MB 한 줄 문서가 1.8초 멎고 메모리가 114 → 690 MB 가 됐다(2026-11-18).
pub(crate) fn wrap_on_toggle(setting: bool, text: &gpui_kit::component::input::Rope) -> bool {
    setting || rope_has_huge_line(text)
}

/// [`has_huge_line`] 의 로프 판(글을 펴지 않고 조각을 훑는다).
fn rope_has_huge_line(text: &gpui_kit::component::input::Rope) -> bool {
    if text.len() < HUGE_LINE_BYTES {
        return false;
    }
    let mut run = 0usize;
    for chunk in text.chunks() {
        // 조각의 첫 토막은 앞 조각에서 이어진 줄이고, 그 뒤 토막은 새 줄이다
        let mut first = true;
        for part in chunk.as_bytes().split(|b| *b == 10u8) {
            run = if first { run + part.len() } else { part.len() };
            first = false;
            if run >= HUGE_LINE_BYTES {
                return true;
            }
        }
    }
    false
}

/// 이 크기 이상인 문서는 설정과 상관없이 줄 바꿈을 끄고 연다(한 줄이 아주 긴 문서는 위 규칙대로 켠다) — 줄 3~4백만 개의 줄 나눔을
/// 화면 스레드에서 계산하느라 100 MB 문서를 열 때 2초 멈췄다(2026-11-18). 보기 > 줄 바꿈으로 켜면 그때 계산한다.
const NO_WRAP_BYTES: usize = 32 * 1024 * 1024;

/// 새 편집기의 줄 바꿈: 한 줄이 아주 길면 켜고, 아주 큰 문서는 끄고, 나머지는 설정대로.
fn wrap_for(setting: bool, text: &str) -> bool {
    if has_huge_line(text) {
        true
    } else if text.len() >= NO_WRAP_BYTES {
        false
    } else {
        setting
    }
}

fn make_editor(text: &str, soft_wrap: bool, tab_width: usize, window: &mut Window, cx: &mut Context<MdTab>) -> Entity<EditorState> {
    let text = text.to_string();
    let view = crate::manage::editor_prefs::current(cx);
    // 측정용(시험 빌드만): `MD_SKIP=live,src,fence,box,blocks,lint,hangul,lang` 으로 붙는 것을 하나씩 뺀다
    #[cfg(test)]
    let skip = |k: &str| std::env::var("MD_SKIP").is_ok_and(|v| v.split(',').any(|x| x == k));
    #[cfg(not(test))]
    let skip = |_: &str| false;
    let lang = if skip("lang") { "text" } else { crate::cmd_gaps::editor_language(cx) };
    let editor = cx.new(|cx| {
        EditorState::new(window, cx)
            // 구문 강조를 끄면 강조 없는 이름(묶음 L, 보기 > 편집기 표시)
            .language(lang)
            .line_number(view.line_numbers)
            .folding(view.folding)
            .indent_guides(view.indent_guides)
            .searchable(true)
            .soft_wrap(wrap_for(soft_wrap, &text))
            .tab_size(gpui_kit::component::input::TabSize { tab_size: tab_width, hard_tabs: false })
            .default_value(text)
    });
    // 미니맵 등 만든 뒤 거는 표시(묶음 L)
    crate::cmd_gaps::setup_editor(&editor, cx);
    // 오른쪽 안내선·현재 줄·찾은 글 색(묶음 N)
    crate::manage::editor_prefs::apply_look(&editor, &view, cx);
    // 거터 너비가 탭이 처음 보일 때 바뀌지 않게 북마크 칸을 만들 때 켠다
    crate::editing::prepare_gutter(&editor, cx);
    // 실시간 미리보기 꾸밈·감추기(편집기만 보기일 때만, 2026-11-08 부활) — 사용자 색보다 먼저 만들어야 이 꾸밈이 이긴다
    if !skip("live") {
        crate::live_preview::attach(&editor, Some(cx.entity_id()), cx);
    }
    // 구문·제목 사용자 색(9차 G)
    if !skip("src") {
        crate::source_colors::attach(&editor, cx);
    }
    // 펜스 코드 블록 색(tree-sitter 문법이 없는 언어, docs/59)
    if !skip("fence") {
        crate::fence_colors::attach(&editor, Some(cx.entity_id()), cx);
    }
    // 괘선 줄 좁히기(괘선 문자가 줄 사이에서 붙게, 2026-11-10)
    if !skip("box") {
        crate::box_lines::attach(&editor, cx);
    }
    // 소스 안 위젯(실시간 미리보기, 2026-11-08 부활)
    if !skip("blocks") {
        crate::live_blocks::attach(&editor, Some(cx.entity_id()), cx);
    }
    // 마크다운 린트 → 편집기 진단(물결 밑줄·거터 표식·스크롤바 눈금·마우스 카드, 2026-11-07)
    let tab = cx.entity().downgrade();
    if !skip("lint") {
        crate::lint_marks::attach(&editor, move |cx| tab.upgrade().and_then(|t| t.read(cx).path().and_then(|p| p.parent()).map(Path::to_path_buf)), cx);
    }
    editor
}

/// 플러그인 코드 편집기: 마크다운용 꾸밈(실시간 미리보기·린트·구문 색·괘선 …)은 달지 않고, JS 편집 보조(자동 완성·마우스 설명·
/// 구문 오류, `plugin_assist.rs`)를 단다. 줄 번호·찾기·미니맵·북마크 같은 공통 설정은 문서 편집기와 같다.
fn make_code_editor(text: &str, language: &'static str, tab_width: usize, window: &mut Window, cx: &mut Context<MdTab>) -> Entity<EditorState> {
    let text = text.to_string();
    let view = crate::manage::editor_prefs::current(cx);
    let editor = cx.new(|cx| {
        EditorState::new(window, cx)
            .language(language)
            .line_number(true)
            .folding(view.folding)
            .indent_guides(true)
            .searchable(true)
            .soft_wrap(wrap_for(false, &text))
            .tab_size(gpui_kit::component::input::TabSize { tab_size: tab_width.clamp(2, 4), hard_tabs: false })
            .default_value(text)
    });
    crate::cmd_gaps::setup_editor(&editor, cx);
    crate::manage::editor_prefs::apply_look(&editor, &view, cx);
    crate::editing::prepare_gutter(&editor, cx);
    if language == "javascript" {
        crate::ext::plugin_assist::attach(&editor, cx);
        crate::ext::plugin_assist::refresh_syntax(&editor, cx);
        cx.subscribe(&editor, |_, ed, ev: &gpui_kit::component::input::InputEvent, cx| {
            if matches!(ev, gpui_kit::component::input::InputEvent::Change) {
                crate::ext::plugin_assist::refresh_syntax(&ed, cx);
            }
        })
        .detach();
    }
    editor
}

/// 나누기 둘째 칸(주 칸과 같은 설정, 글은 나누기가 넣는다).
pub(crate) fn make_pane(window: &mut Window, cx: &mut Context<MdTab>) -> Entity<EditorState> {
    let p = lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).cloned().unwrap_or_default();
    make_editor("", p.view.soft_wrap, p.document.tab_width, window, cx)
}

impl MdTab {
    fn build(doc: Document, show_preview: bool, soft_wrap: bool, tab_width: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 플러그인 폴더 안의 `.js`·`.json` 은 코드 탭
        let plugin_dir = doc.path().and_then(|p| crate::ext::plugin_bench::plugin_dir_of(p, cx));
        // 문서 종류: 플러그인 파일·소스코드·일반 텍스트는 코드 편집기(마크다운 꾸밈 없음), 그 밖은 마크다운 편집기
        let kind = match (&plugin_dir, doc.path()) {
            (Some(_), Some(p)) => crate::doc_kind::DocKind::Code(crate::ext::plugin_bench::language_of(p)),
            _ => crate::doc_kind::of(doc.path()),
        };
        let editor = if kind.is_markdown() { make_editor(doc.text(), soft_wrap, tab_width, window, cx) } else { make_code_editor(doc.text(), kind.language(), tab_width, window, cx) };
        // 문법이 앱에 없는 언어(델파이·C#·SQL·XML …)는 강조 정의로 문서 전체를 칠한다
        if kind == crate::doc_kind::DocKind::Text
            && let Some(lang) = doc.path().and_then(crate::doc_kind::fallback_language)
        {
            crate::fence_colors::attach_whole(&editor, lang, cx);
            // 접기도 강조 정의로(델파이 블록·프로시저·유닛 절, 그 밖은 괄호·들여쓰기)
            lumi_code_highlight::attach_folds(&editor, lang, cx);
        }
        let doc_path = doc.path().map(Path::to_path_buf);
        let plugin = plugin_dir.map(|d| {
            let (weak, d2) = (cx.weak_entity(), d.clone());
            let bench = cx.new(|cx| crate::ext::plugin_bench::PluginBench::new(d2, weak, window, cx));
            let sub = cx.observe(&bench, |_, _, cx| cx.notify());
            (d, bench, sub)
        });
        let dir = doc_dir(doc.path());
        let tab_id = cx.entity_id();
        // 탭이 사라지면 탭마다의 상태(읽기 전용·미리보기만)도 지운다
        cx.on_release(move |_, cx| crate::tab_flags::forget(tab_id, cx)).detach();
        let preview = cx.new(|cx| Preview::new(&editor, dir, cx).owned_by(tab_id));
        // 편집기가 본문의 정본이다: 글이 바뀌면(입력·실행 취소·붙여넣기) 수정 여부만 다시 판정한다. 문서 모델의 본문은 저장할 때
        // 맞춘다([`Self::sync_doc`]) — 글자마다 글 전체를 복사·정규화·비교하지 않게(큰 문서에서 입력이 멎던 원인).
        let mut seen = editor.read(cx).text_revision();
        let synced_rev = seen;
        let sub = cx.observe(&editor, move |this: &mut Self, editor, cx| {
            // 캐럿 이동·스크롤 알림에는 아무것도 하지 않는다
            let rev = editor.read(cx).text_revision();
            if rev == seen {
                return;
            }
            seen = rev;
            this.recheck_dirty(cx);
            cx.emit(TabEvent::Changed);
            cx.notify();
        });
        let view_split = cx.new(|_| gpui_kit::component::resizable::ResizableState::default());
        let dirty = doc.is_dirty();
        Self {
            doc,
            editor,
            preview,
            show_preview,
            view_split,
            _sub: sub,
            split: Default::default(),
            files: Default::default(),
            dirty,
            synced_rev,
            dirty_check: None,
            bundle_stale: false,
            plugin_title: plugin.as_ref().zip(doc_path.as_deref()).map(|((d, ..), p)| crate::ext::plugin_bench::tab_title(d, p)),
            label_cache: Default::default(),
            plugin,
            kind,
            saving: None,
            pending_moves: Vec::new(),
        }
    }

    pub fn new_empty(show_preview: bool, soft_wrap: bool, tab_width: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(Document::new(), show_preview, soft_wrap, tab_width, window, cx)
    }

    /// 이미 읽은 문서로 탭을 만든다(읽기는 실패할 수 있어서 `cx.new` 밖에서 먼저 한다).
    pub fn from_document(doc: Document, show_preview: bool, soft_wrap: bool, tab_width: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(doc, show_preview, soft_wrap, tab_width, window, cx)
    }

    /// 소스 편집기(기능 모듈이 선택·글·편집을 다룬다). 나뉘었으면 일하던 칸.
    pub fn editor(&self) -> &Entity<EditorState> {
        self.split.active(&self.editor)
    }

    /// 주 칸(문서 기록을 쥔 편집기 — 나뉘어도 그대로).
    pub(crate) fn primary_editor(&self) -> &Entity<EditorState> {
        &self.editor
    }

    /// 미리보기(묶음 N: 설정을 바꾼 뒤 다시 그리기).
    pub(crate) fn preview_entity(&self) -> &Entity<Preview> {
        &self.preview
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }

    pub fn path(&self) -> Option<&Path> {
        self.doc.path()
    }

    /// 수정됨(배경 저장이 아직 끝나지 않은 동안도 — 디스크에 다 써야 저장된 것이다).
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.saving.is_some()
    }

    /// 글 판이 바뀌었다: 수정 여부를 다시 판정한다(결과는 [`same_as_lf`] 와 같다). 정규화한 글은 원래 글보다 길 수 없으므로
    /// - 글이 기준값보다 짧으면 바로 「수정됨」,
    /// - 길이가 같으면 바로 견준다(`\r` 이 없을 때만 같을 수 있다 — 되돌려 원본과 같아진 때가 이 경우),
    /// - 더 길면 `\r\n` 이 있어야만 같을 수 있다: 일단 「수정됨」으로 두고 입력이 쉰 뒤 한 번 견준다(글자를 넣을 때마다 글 전체를
    ///   견주지 않게 — 끝에 넣으면 마지막까지 같아서 문서 전체를 훑었다).
    fn recheck_dirty(&mut self, cx: &mut Context<Self>) {
        const DIRTY_RECHECK: std::time::Duration = std::time::Duration::from_millis(300);
        self.dirty_check = None;
        if self.bundle_stale {
            self.dirty = true;
            return;
        }
        let (len, base) = (self.editor.read(cx).text().len(), self.doc.baseline().len());
        if len < base {
            self.dirty = true;
        } else if len == base {
            self.dirty = !same_as_lf(self.editor.read(cx).text(), self.doc.baseline());
        } else {
            self.dirty = true;
            let rev = self.editor.read(cx).text_revision();
            self.dirty_check = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(DIRTY_RECHECK).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(t) = this.dirty_check.take() {
                        // 도는 중인 자기 자신 — 버리지(취소) 말고 떼어 낸다
                        t.detach();
                    }
                    if this.editor.read(cx).text_revision() != rev || !this.dirty {
                        return;
                    }
                    if same_as_lf(this.editor.read(cx).text(), this.doc.baseline()) {
                        this.dirty = false;
                        cx.emit(TabEvent::Changed);
                        cx.notify();
                    }
                });
            }));
        }
    }

    /// 지금 본문(편집기 글을 LF 로 맞춘 것 — 줄 번호가 편집기와 같다). 글 전체를 복사하므로 자주 부르지 말 것.
    pub fn text_lf(&self, cx: &App) -> String {
        normalize_to_lf(self.editor.read(cx).value().as_ref())
    }

    /// 문서 모델 본문을 편집기 글에 맞춘다(저장 직전). 글 판이 그대로면 아무것도 하지 않는다.
    fn sync_doc(&mut self, cx: &App) {
        let rev = self.editor.read(cx).text_revision();
        if rev != self.synced_rev {
            self.doc.set_text(self.text_lf(cx));
            self.synced_rev = rev;
        }
    }

    /// 마크다운 문서인가(미리보기·목차·서식 명령은 이 탭에서만).
    pub fn is_markdown(&self) -> bool {
        self.kind.is_markdown()
    }

    /// 문서 종류(코드 탭의 편집기 언어).
    pub(crate) fn kind(&self) -> crate::doc_kind::DocKind {
        self.kind
    }

    /// 플러그인 파일을 연 코드 탭인가.
    pub fn is_plugin(&self) -> bool {
        self.plugin.is_some()
    }

    /// 코드 탭의 시험 칸.
    pub(crate) fn plugin_bench(&self) -> Option<Entity<crate::ext::plugin_bench::PluginBench>> {
        self.plugin.as_ref().map(|p| p.1.clone())
    }

    /// 탭 줄에 보일 이름(2026-11-12 사용자 「`-- title:` 을 적으면 탭 제목이 바뀌어야」): 문서 맨 앞에 제목(앞맺음 `title:` 또는 머리 줄
    /// `-- title:`)이 있으면 그것, 없으면 [`Self::title`](파일 이름). 파일 이름이 필요한 곳(저장·내보내기·복구·창 목록)은 `title` 을
    /// 그대로 쓴다 — 탭 툴팁에 경로가 있다. 마크다운 문서만. 문서 앞 4 KB 만 보고, 글 판이 같으면 기억한 값을 쓴다.
    pub fn tab_label(&self, cx: &App) -> String {
        if !self.is_markdown() || self.plugin_title.is_some() {
            return self.title();
        }
        let state = self.editor.read(cx);
        let rev = state.text_revision();
        if let Some((r, label)) = self.label_cache.borrow().as_ref()
            && *r == rev
        {
            return label.clone().unwrap_or_else(|| self.title());
        }
        let text = state.text();
        let mut end = text.len().min(4096);
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        let found = md_studio_structure::frontmatter::doc_title(&text.slice(0..end).to_string());
        *self.label_cache.borrow_mut() = Some((rev, found.clone()));
        found.unwrap_or_else(|| self.title())
    }

    pub fn title(&self) -> String {
        // 플러그인 파일은 `플러그인 이름 · 파일`(main.js 가 여럿 열려도 구분된다)
        if let Some(title) = &self.plugin_title {
            return title.clone();
        }
        // 묶음 문서는 묶음 이름(본문 파일 이름은 늘 text.md 라 쓸모가 없다)
        if let Some(name) = self.files.bundle.as_ref().and_then(|b| b.bundle.file_name()) {
            return name.to_string_lossy().into_owned();
        }
        self.doc.display_name(&t!("doc.untitled"))
    }

    pub fn set_show_preview(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show_preview != show {
            self.show_preview = show;
            cx.notify();
        }
    }

    /// 서식을 편집기에 적용한다: 편집을 한 번에 넣고(실행 취소 한 번) 새 선택을 잡는다.
    ///
    /// 읽기 전용 탭과 플러그인 코드 탭에서는 하지 않는다: 메뉴에서는 흐려지지만 **단축키는 켜짐 판정을 거치지 않고** 여기로 온다
    /// (Ctrl+B 가 읽기 전용 문서를 고치고, Alt+1 이 JS 코드 줄 앞에 `# ` 를 붙였다 — 2026-11-11 검토).
    pub fn apply_format(&mut self, format: md_studio_document::format::Format, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_markdown() || self.edit_locked() {
            return;
        }
        if crate::tab_flags::is_read_only(&cx.entity(), cx) {
            gpui_kit::component::WindowExt::push_notification(window, gpui_kit::component::notification::Notification::warning(lumi_i18n::t!("doc.read_only_refused")), cx);
            return;
        }
        let editor = self.editor().clone();
        editor.update(cx, |e, cx| {
            let text = e.value().to_string();
            let sel = e.selected_range();
            if let Some(applied) = md_studio_document::format::apply_format(&text, sel, format, "") {
                e.apply_edits(applied.edits, window, cx);
                e.set_selected_range(applied.selection, cx);
            }
        });
        self.focus(window, cx);
    }

    pub fn go_to_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.editor().update(cx, |e, cx| e.go_to_line(line, window, cx));
    }

    pub fn open_search(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.editor().update(cx, |e, cx| e.open_search(replace, cx));
    }

    /// 다음/이전 찾기. 찾을 말이 없으면 패널을 열고, 못 찾았으면 찾던 말을 돌려준다.
    pub fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) -> Option<String> {
        // 하단 찾기 패널에 찾을 글이 있으면 그 글·대소문자 옵션으로 찾는다(두 찾기 창이 따로 놀지 않게)
        let shared = crate::find_panel::shared_query(cx);
        self.editor().update(cx, |e, cx| {
            if let Some((q, case)) = shared {
                let s = e.search_session();
                if s.query != q || s.case_insensitive == case {
                    e.set_search_query(q, !case, cx);
                }
            }
            let found = e.find_from_cursor(forward, cx);
            let query = e.search_session().query.to_string();
            if query.is_empty() {
                e.open_search(false, cx);
                None
            } else if found.is_none() {
                Some(query)
            } else {
                None
            }
        })
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.editor().update(cx, |e, cx| e.focus(window, cx));
    }

    /// 지금 경로에 저장한다(경로가 없으면 `Error::NoPath`).
    pub fn save(&mut self, opts: &Options, cx: &mut Context<Self>) -> Result<(), Error> {
        // 배경 저장이 도는 동안: 지금 경로 저장(자동 저장 등)이면 거절하지 않고 쓴다(2026-11-15 검토 7 — MCP·스크립트의 저장이
        // 자동 저장과 겹쳤다고 「저장하는 중」 오류가 났다). 두 쓰기가 엇갈려 옛 글이 나중에 놓일 수 있으므로 배경 저장은 끝날 때
        // 결과를 반영하지 않고 지금 글로 한 번 더 쓴다(`save_bg.rs`). 다른 이름 저장이 도는 중이면 거절한다
        if !self.sync_save_allowed() {
            return Err(save_bg::busy_error());
        }
        self.sync_doc(cx);
        // 플러그인 파일: 실행을 허락해 둔 내 플러그인이면 저장 뒤 새 내용으로 허락을 이어 간다(여기서 고친 것은 바뀐 것으로 치지 않는다)
        // 사용자가 한 저장만이다 — 플러그인·MCP·자동 저장(`scripts_host::suppress` 안)이 한 저장은 잇지 않는다(다음 실행 때 다시 묻는다)
        let keep_trust = self.plugin.as_ref().map(|p| p.0.clone()).filter(|d| {
            !crate::ext::scripts_host::suppressed(cx)
                && !crate::ext::scripts_ui::builtin_folder().is_some_and(|b| d.starts_with(b))
                && crate::ext::plugin_bench::is_trusted(d, cx)
        });
        self.doc.save(opts)?;
        self.supersede_background();
        if let Some(dir) = keep_trust {
            crate::ext::plugin_bench::trust_now(&dir, cx);
        }
        // 플러그인 코드 탭: 저장한 머리 주석으로 제목과 도구 줄의 매니페스트를 다시 읽는다
        if let (Some((dir, bench, _)), Some(path)) = (&self.plugin, self.doc.path()) {
            self.plugin_title = Some(crate::ext::plugin_bench::tab_title(dir, path));
            bench.update(cx, |b, cx| b.reload(cx));
        }
        // 묶음(TextPack)까지 써야 저장이 끝난 것이다 — 실패하면 수정 표시를 남긴다(닫을 때 묻게)
        if let Err(e) = self.save_bundle() {
            self.bundle_stale = true;
            self.dirty = true;
            return Err(e);
        }
        self.bundle_stale = false;
        // 저장한 글(= 지금 편집기 글)이 새 기준값이다
        self.dirty = false;
        self.after_save(cx);
        self.note_saved(cx);
        Ok(())
    }

    /// 다른 이름으로 저장. 묶음(`.textbundle`·`.textpack`)과 보통 파일 사이를 오가면 그림을 옮기고 링크를 고친다
    /// (`bundle_save.rs`, 원본 `TMdDocument.SaveAs`) — 고친 본문은 편집기에도 싣는다.
    pub fn save_as(&mut self, path: &Path, opts: &Options, cx: &mut Context<Self>) -> Result<(), Error> {
        // 배경 저장이 도는 동안(docs/94 L1 — 두 쓰기가 문서 경로·기준값·묶음 출처를 두고 엇갈린다): 지금 경로 저장(자동 저장 등)이
        // 도는 중이면 거절하지 않고 쓰고, 그 배경 저장은 끝날 때 결과를 반영하지 않는다(경로·기준값은 이 저장이 옮긴 것이 남는다).
        // 다른 이름 저장이 도는 중이면 거절한다. [`Self::save`] 와 같은 규칙. 영역의 저장 창 길은 배경 길에 줄을 세운다.
        if !self.sync_save_allowed() {
            return Err(save_bg::busy_error());
        }
        self.sync_doc(cx);
        let rewritten = self.save_as_routed(path, opts)?;
        self.supersede_background();
        self.dirty = false;
        if let Some(text) = rewritten {
            self.load_rewritten(text, cx);
        }
        self.after_save(cx);
        self.note_saved(cx);
        Ok(())
    }

    /// 저장 이벤트(스크립트 `document.saved`): 자동 저장·스크립트·MCP 가 한 저장은 뺀다(`scripts_host::suppress`).
    fn note_saved(&self, cx: &mut Context<Self>) {
        // 플러그인 파일 저장은 문서 저장 이벤트가 아니다(저장할 때 도는 플러그인이 코드를 고치지 않게) — 대신 목록·메뉴를 다시 읽는다
        if self.plugin.is_some() {
            cx.defer(crate::ext::scripts_slots::refresh);
            return;
        }
        if crate::ext::scripts_host::suppressed(cx) {
            return;
        }
        let id = cx.entity_id();
        cx.defer(move |cx| crate::ext::scripts_host::document_saved(id, cx));
    }

    fn after_save(&mut self, cx: &mut Context<Self>) {
        // 손상 문서를 다른 이름으로 저장했으면 이제 보통 문서다 — 걸어 둔 읽기 전용을 푼다
        self.sync_damage_lock(cx);
        // UTF-8 이 아닌 인코딩(CP949·UTF-16)으로 연 문서가 이 저장으로 UTF-8 이 되었다: 탭마다 한 번 알린다. 모달이 아니고 저장을 막지 않는다.
        // 동기·배경·다른 이름·번들 저장이 모두 여기를 지나고, 자동 저장도 알린다(사용자가 모르는 채 바뀌지 않게 — 첫 변환 때 한 번뿐이다)
        if let Some(from) = self.doc.take_utf8_notice() {
            let note = gpui_kit::component::notification::Notification::info(t!("files.save.converted_utf8", from = from));
            crate::with_window(cx, move |window, cx| gpui_kit::component::WindowExt::push_notification(window, note, cx));
        }
        let dir = doc_dir(self.doc.path());
        self.preview.update(cx, |p, cx| p.set_dir(dir, cx));
        cx.emit(TabEvent::Changed);
        cx.notify();
    }
}

impl MdTab {
    /// 문서 상태를 고친다(바깥 변경 감시·작업 영역이 쓴다 — 편집기 글은 부르는 쪽이 맞춘다).
    pub(crate) fn document_mut(&mut self) -> &mut Document {
        &mut self.doc
    }

    /// 다시 읽어 디스크와 같아졌다: 「묶음 다시 묶기 실패」 표시를 내린다.
    pub(crate) fn clear_bundle_stale(&mut self) {
        self.bundle_stale = false;
    }

    /// 미리보기의 그림 기준 폴더를 지금 경로에 맞춘다(이름 바꾸기·옮기기 뒤).
    pub(crate) fn sync_dir(&mut self, cx: &mut Context<Self>) {
        self.after_save(cx);
    }
}

impl Render for MdTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        crate::startup_trace::mark_once(&FIRST, "MdTab first render");
        // 미리보기만(묶음 L, 원본 mdcViewPreview): 편집기를 숨기고 미리보기를 연다
        let only = self.is_markdown() && crate::cmd_gaps::preview_only(cx.entity_id(), cx);
        // 줄 간격(묶음 N, `[editor] line_spacing`)
        let spacing = crate::manage::editor_prefs::line_spacing(cx);
        // 읽기 전용(보기 > 읽기 전용): 편집기 요소가 그릴 때마다 상태에 걸어 주므로 여기서 넘긴다(넘기지 않으면 그릴 때마다 풀렸다)
        // 본문 링크를 고치는 배경 「다른 이름 저장」 동안도 잠근다(고친 본문을 실을 때 그사이 입력과 엇갈리지 않게, tab/save_bg.rs)
        let read_only = crate::tab_flags::is_read_only(&cx.entity(), cx) || self.edit_locked();
        let source = div()
            .id("md-source")
            .debug_selector(|| "md-source".into())
            .size_full()
            .min_w_0()
            .bg(cx.theme().background)
            // 앱 탐색기 패널에서 끌어다 본문에 놓은 파일·폴더도 연다(편집기가 위 칸의 놓기를 가려 영역 처리기에 닿지 않는다)
            .on_drop(cx.listener(|_t: &mut Self, d: &lumi_file_explorer::DraggedFiles, window, cx| {
                if let Some(area) = crate::area::AreaHandle::get(cx) {
                    cx.stop_propagation();
                    let items = d.items().to_vec();
                    window.defer(cx, move |window, cx| area.update(cx, |a, cx| a.drop_paths(&items, window, cx)));
                }
            }))
            // 그림 파일 끌어 놓기 → 문서 옆 .assets 로 복사해 넣기(묶음 F, image_drop.rs)
            .on_drop(cx.listener(|t: &mut Self, paths: &ExternalPaths, window, cx| {
                let doc = t.path().map(Path::to_path_buf);
                if crate::image_drop::drop_images(&t.editor, doc, paths.paths(), window, cx) {
                    cx.stop_propagation();
                } else if let Some(area) = crate::area::AreaHandle::get(cx) {
                    // 편집기 본문 위에 놓은 문서·폴더도 연다(편집기가 위 칸의 놓기를 가려 영역 처리기에 닿지 않는다)
                    cx.stop_propagation();
                    let paths_vec: Vec<PathBuf> = paths.paths().to_vec();
                    window.defer(cx, move |window, cx| {
                        let paths = ExternalPaths(paths_vec.into_iter().collect());
                        area.update(cx, |a, cx| a.drop_external(&paths, window, cx));
                    });
                }
            }))
            .relative()
            // 실시간 미리보기 코드 블록 [복사]: 마우스가 블록 어느 줄에 있든(원본 `FHotFence`, live_blocks.rs)
            .child(crate::live_blocks::pointer_tracker(self.panes()))
            .child(self.render_split(move |e| Editor::new(e).appearance(false).bordered(false).readonly(read_only).size_full().line_height(relative(spacing)).context_menu(|m, _, _| m).into_any_element(), cx))
            // 문맥 메뉴(원본 BuildEditorPopup, src/editor_menu.rs). 포크 기본 메뉴는 위에서 끈다(빈 메뉴)
            .context_menu({
                // 누른 칸·영역(거터·미니맵·스크롤바·본체)에 따라 메뉴를 고른다(src/editor_region_menu.rs)
                let panes = self.panes();
                move |m, w, cx| crate::editor_menu::fill_editor(m, &panes, w, cx)
            });
        let preview = div().size_full().min_w_0().child(self.preview.clone());
        // 보기 형태 셋: 편집기만 | 미리보기만 | 편집기+미리보기(스플리터로 폭 조절)
        // 미리보기만 보기: 도구 모음의 찾기 칸을 위해 입력란을 만들어 둔다(한 번)
        if only {
            self.preview.update(cx, |p, cx| p.ensure_find(window, cx));
        }
        // 코드 탭에는 마크다운 편집 도구 모음 대신 플러그인 도구 줄(저장·시험·실행·파일)
        let toolbar = match &self.plugin {
            Some((_, bench, _)) => Some(crate::ext::plugin_bench::toolbar(bench, cx)),
            // 일반 텍스트·소스코드: 마크다운 편집 도구 모음 대신 공통 편집 도구 모음
            None if !self.is_markdown() => crate::editor_toolbar::render(cx, crate::editor_toolbar::BarKind::Plain, None).map(|d| d.into_any_element()),
            None => {
                let kind = if only { crate::editor_toolbar::BarKind::Preview } else { crate::editor_toolbar::BarKind::Edit };
                crate::editor_toolbar::render(cx, kind, only.then_some(&self.preview)).map(|d| d.into_any_element())
            }
        };
        let body = if !self.is_markdown() {
            // 코드·텍스트 탭: 미리보기 없이 편집기를 전체 폭으로
            div().size_full().child(source).into_any_element()
        } else if only {
            div().size_full().child(preview).into_any_element()
        } else if self.show_preview {
            use gpui_kit::component::resizable::{h_resizable, resizable_panel};
            h_resizable("md-view-split")
                .with_state(&self.view_split)
                .with_handle_appearance(lumi_shell::chrome::split_line_appearance(gpui_kit::Axis::Horizontal))
                .child(resizable_panel().size_range(px(160.)..gpui_kit::Pixels::MAX).child(source))
                .child(resizable_panel().size_range(px(160.)..gpui_kit::Pixels::MAX).child(preview))
                .into_any_element()
        } else {
            div().size_full().child(source).into_any_element()
        };
        let out = match toolbar {
            Some(bar) => v_flex().size_full().child(bar).child(div().flex_1().min_h_0().w_full().child(body)).into_any_element(),
            None => body,
        };
        // 배경 저장 중 표시(본문 위 오른쪽 위에 겹친다 — 자리를 밀어 편집기가 움찔하지 않게)
        let out = match self.render_saving(cx) {
            Some(badge) => div().size_full().relative().child(out).child(badge).into_any_element(),
            None => out,
        };
        match self.plugin_bench() {
            // 코드 탭: F5 = 실행(코드 편집기에 초점이 있어도), `MdScripts` 문맥
            Some(bench) => div()
                .size_full()
                .key_context("MdScripts")
                .on_action(move |_: &crate::ext::scripts_ui::RunSelected, _, cx| bench.update(cx, |b, cx| b.run(cx)))
                .on_action(cx.listener(|_, _: &crate::ext::scripts_ui::EditHeader, window, cx| {
                    let tab = cx.entity();
                    window.defer(cx, move |window, cx| crate::ext::plugin_header::open(tab, window, cx));
                }))
                .child(out)
                .into_any_element(),
            None => out,
        }
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 보기 > 줄 바꿈을 꺼도 한 줄이 아주 긴 문서는 켠 채로 둔다(로프 판이 글 판과 같은 답).
    #[test]
    fn huge_line_keeps_wrap_on_when_the_setting_goes_off() {
        use gpui_kit::component::input::Rope;
        let long = "x".repeat(HUGE_LINE_BYTES);
        let cases = [
            (String::new(), false),
            ("짧은 줄\n".repeat(HUGE_LINE_BYTES / 4), false), // 크지만 줄은 짧다
            (format!("머리\n{long}\n꼬리"), true),             // 가운데 한 줄이 길다
            (format!("{}\n{}", &long[1..], &long[1..]), false), // 한 글자 모자란 줄 둘
            (format!("\n\n{}가", &long[3..]), true),            // 끝 줄, 여러 바이트 글자 포함
        ];
        for (text, huge) in cases {
            assert_eq!(has_huge_line(&text), huge, "글 판 ({} 바이트)", text.len());
            let rope = Rope::from(text.as_str());
            assert_eq!(rope_has_huge_line(&rope), huge, "로프 판 ({} 바이트)", text.len());
            assert_eq!(wrap_on_toggle(false, &rope), huge);
            assert!(wrap_on_toggle(true, &rope));
        }
    }

    /// 복사 없는 견주기가 「정규화한 글 == 기준값」과 같다(`\r\n`·홀로 선 `\r`·여러 조각에 걸친 글).
    #[test]
    fn same_as_lf_matches_normalized_compare() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let atoms = ["a", "가", "\n", "\r", "\r\n", "xyz", "한글 줄"];
        for round in 0..3000 {
            let n = (next() % 40) as usize + if round % 50 == 0 { 3000 } else { 0 };
            let s: String = (0..n).map(|_| atoms[(next() % atoms.len() as u64) as usize]).collect();
            let rope = gpui_kit::base::input::Rope::from_str(&s);
            let lf = normalize_to_lf(&s);
            assert!(same_as_lf(&rope, &lf), "{s:?}");
            // 한 글자 바꾼·더한·뺀 기준값
            let mut other = lf.clone();
            match next() % 3 {
                0 => other.push('a'),
                1 => {
                    other.pop();
                }
                _ => other.insert(0, 'b'),
            }
            assert_eq!(same_as_lf(&rope, &other), lf == other, "{s:?} vs {other:?}");
        }
    }
}
