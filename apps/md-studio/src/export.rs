//! 내보내기·가져오기·인쇄(원본 `LumiMD.ExportController`·`ExportForm`·`Pandoc`·`HwpExport`·`ClipboardHtml`·
//! `HtmlToMarkdown`·`WebArticle`, 명령 `mdcShareCopy`·`mdcExport*`·`mdcPrint`·`mdcOpenUrl`).
//! 규칙은 툴킷 독립 `md_studio_export`, 여기서는 명령·대화상자·파일/클립보드/네트워크만 한다.
//!
//! 원본에서 가져온 동작 규칙:
//! - 파일 갈래와 붙여넣을 자리를 **한 창**(파일 > 내보내기...)에서 고르고, 결과를 먼저 보여 준 뒤 낸다.
//! - 내보낼 파일의 기본 이름 = 문서 이름의 확장자만 바꾼 것. 저장 위치는 문서 폴더.
//! - Pandoc 은 설치돼 있을 때만 메뉴·목록에 나온다(없으면 「눌러도 안 되는 항목」이 되므로).
//! - 붙여넣기용 HTML 은 클립보드 「HTML Format」 + 글자 판을 함께 넣는다(받는 쪽이 HTML 을 모를 때 대비).
//! - 웹 주소 가져오기는 사용자가 연 그때만 네트워크를 쓰고, 사설·루프백 주소는 `lumi-rest` NetGuard 가 막는다.
//! - 인쇄: 원본은 페이지 인쇄였다. 여기는 PDF 를 임시 폴더에 지어 **기본 PDF 뷰어로 연다**(뷰어의 인쇄를 쓴다).

mod clip;
mod dialog;
pub(crate) use dialog::HANCOM_EXPORT;
#[cfg(test)]
pub(crate) use dialog::OfferHancomExport;
#[cfg(test)]
pub(crate) use dialog::open_with_kind;
#[cfg(test)]
pub(crate) use dialog::{ExportForm, entry_kinds, export_form};
mod target_path;
pub(crate) mod web;

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_export::targets::ExportKind;

use crate::area::AreaHandle;

/// 갈래별 내보내기 명령의 메뉴 자리(메뉴 막대에서는 `menu_layout::trim_menu_bar` 가 뺀다 — 파일 > 내보내기... 창이 같은 형식을 모두 고른다).
pub(crate) const EXPORT_MENU: &str = "file/export";

gpui_kit::actions!(md_export, [ShowExport, ExportPdf, ExportHtml, ExportHwpx, ExportDocx, ExportPandoc, OpenUrl]);

fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

/// Pandoc 실행 파일 자리를 바꿔 끼운다(앱 전역 — 시험이 가짜 실행 파일로 인수·결과를 확인할 때).
/// 없으면 [`pandoc`] 규칙 그대로(제품은 걸지 않는다). 「Pandoc 사용」을 끄면 이것도 없는 것으로 친다.
pub(crate) struct PandocExe(pub PathBuf);
impl Global for PandocExe {}

/// OS 기본 앱으로 파일 열기를 바꿔 끼운다(앱 전역 — 시험은 바깥 창을 띄우지 않고 경로만 받는다).
/// 없으면 `App::open_with_system`(제품). SQLStudio `tools_menu::FolderOpener` 와 같은 방식.
#[derive(Clone)]
pub(crate) struct SystemOpener(pub std::rc::Rc<dyn Fn(&Path, &mut App)>);
impl Global for SystemOpener {}

pub(crate) fn open_with_system(path: &Path, cx: &mut App) {
    match cx.try_global::<SystemOpener>().cloned() {
        Some(SystemOpener(f)) => f(path, cx),
        None => cx.open_with_system(path),
    }
}

/// 내보내기 명령이 쓸 Pandoc(바꿔 끼운 자리 → [`pandoc`]).
pub(crate) fn pandoc_in(cx: &App) -> Option<PathBuf> {
    match cx.try_global::<PandocExe>() {
        Some(p) => crate::external_tools::pandoc_enabled().then(|| p.0.clone()),
        None => pandoc(),
    }
}

/// 이 기계의 Pandoc(처음 물을 때 한 번 찾아 기억한다 — 메뉴를 세울 때마다 디스크를 뒤지지 않는다).
pub(crate) fn pandoc() -> Option<PathBuf> {
    // 「Pandoc 사용」을 끈 사람에게는 없는 것으로 친다(원본 FindPandoc — PATH 에 있어도)
    if !crate::external_tools::pandoc_enabled() {
        return None;
    }
    static FOUND: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    // 설정 > 외부 도구에서 정한 경로가 먼저(묶음 K)
    crate::external_tools::pandoc_override().or_else(|| FOUND.get_or_init(md_studio_export::pandoc::find).clone())
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(EXPORT_MENU, 520)?;
    reg.register(ActionSpec::new("file.export", ShowExport).icon(Lucide::Share2).key("secondary-e").menu(menus::FILE, 330).enabled_when(has_doc))?;
    let sub = |spec: ActionSpec, order: u32| spec.menu(EXPORT_MENU, order).enabled_when(has_doc);
    reg.register(sub(ActionSpec::new("file.export_pdf", ExportPdf).icon(Lucide::FileText), 100))?;
    reg.register(sub(ActionSpec::new("file.export_html", ExportHtml).icon(Lucide::Globe), 110))?;
    // 아래한글 내보내기는 숨긴 동안 명령째 등록하지 않는다(메뉴·명령 팔레트·단축키 설정·MCP 어디에도 없다 — `dialog::HANCOM_EXPORT`)
    if HANCOM_EXPORT {
        reg.register(sub(ActionSpec::new("file.export_hwpx", ExportHwpx).icon(Lucide::FileType), 120))?;
    }
    // Word(.docx): Pandoc 없이 직접 짓는다 — 메뉴 막대에는 없고(파일 > 내보내기... 창이 고른다) 명령 팔레트에서 찾는다
    reg.register(sub(ActionSpec::new("file.export_docx", ExportDocx).icon(Lucide::FileType), 125))?;
    reg.register(
        ActionSpec::new("file.export_pandoc", ExportPandoc)
            .menu(EXPORT_MENU, 130)
            .enabled_when(|cx| has_doc(cx) && pandoc_in(cx).is_some()),
    )?;
    reg.register(ActionSpec::new("file.open_url", OpenUrl).icon(Lucide::Globe).key("secondary-alt-u").menu(menus::FILE, 210))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ShowExport, cx| crate::with_window(cx, dialog::open));
    cx.on_action(|_: &ExportPdf, cx| crate::with_window(cx, |w, cx| dialog::open_with_kind(ExportKind::Pdf, w, cx)));
    cx.on_action(|_: &ExportHtml, cx| crate::with_window(cx, |w, cx| dialog::open_with_kind(ExportKind::HtmlFile, w, cx)));
    cx.on_action(|_: &ExportHwpx, cx| crate::with_window(cx, |w, cx| dialog::open_with_kind(ExportKind::Hwpx, w, cx)));
    cx.on_action(|_: &ExportDocx, cx| crate::with_window(cx, |w, cx| dialog::open_with_kind(ExportKind::Docx, w, cx)));
    cx.on_action(|_: &ExportPandoc, cx| crate::with_window(cx, |w, cx| dialog::open_with_kind(ExportKind::Pandoc, w, cx)));
    cx.on_action(|_: &OpenUrl, cx| crate::with_window(cx, web::open_dialog));
}

// ───────────────────────── 지금 문서 ─────────────────────────

/// 내보낼 문서 하나의 사본(백그라운드로 넘긴다).
#[derive(Clone)]
pub(crate) struct DocSnapshot {
    pub text: String,
    pub title: String,
    pub path: Option<PathBuf>,
    /// 수식 내보내기 모양(9차 G, 설정 `[export] math`).
    pub math: md_studio_export::math_bake::MathMode,
    /// 문서 속성 작성자(설정 > 사용자 정보의 이름, 비면 적지 않는다 — Word 내보내기).
    pub author: String,
}

impl DocSnapshot {
    pub fn dir(&self) -> Option<PathBuf> {
        self.path.as_deref().and_then(Path::parent).map(Path::to_path_buf)
    }

    /// 확장자만 바꾼 기본 이름.
    pub fn file_name(&self, ext: &str) -> String {
        let name = self.path.as_deref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.title.clone());
        md_studio_export::base_name(&name, ext, &t!("export.default_name"))
    }
}

pub(crate) fn snapshot(cx: &App) -> Option<DocSnapshot> {
    let tab = AreaHandle::get(cx)?.read(cx).active_tab()?;
    let tab = tab.read(cx);
    // 편집기 글이 문서보다 앞설 수 있다(입력 직후) — 편집기 글을 쓴다
    let text = md_studio_document::normalize_to_lf(tab.editor().read(cx).value().as_ref());
    Some(DocSnapshot { text, title: tab.title(), path: tab.path().map(Path::to_path_buf), math: crate::media_prefs::export_math(cx), author: author(cx) })
}

/// 내보낼 문서의 작성자: 설정 > 사용자 정보의 이름만(OS 계정 이름은 문서에 넣지 않는다).
pub(crate) fn author(cx: &App) -> String {
    crate::ext::ext_prefs::ext(cx).user.name.trim().to_string()
}

fn notify(window: &mut Window, cx: &mut App, n: Notification) {
    window.push_notification(n, cx);
}

// ───────────────────────── 파일로 내보내기 ─────────────────────────

/// 내보낸 HTML 의 기본 언어(`<html lang>`·상자 기본 제목) = 화면 언어의 앞마디(`ko`·`en`). 문서 앞맺음에 `lang:` 이 있으면 그쪽이
/// 이긴다(`md_studio_export::html::file_html`).
fn html_lang() -> String {
    lumi_i18n::global().locale().split('-').next().unwrap_or("ko").to_string()
}

/// 갈래에 맞는 파일을 지어 바이트로. 블로킹(백그라운드에서 부른다). 알림 꼬리말을 함께 준다.
pub(crate) fn build_file(kind: ExportKind, doc: &DocSnapshot) -> Result<(Vec<u8>, Option<String>), String> {
    md_studio_export::contained(|| build_file_inner(kind, doc))?
}

fn build_file_inner(kind: ExportKind, doc: &DocSnapshot) -> Result<(Vec<u8>, Option<String>), String> {
    match kind {
        ExportKind::HtmlFile | ExportKind::PlainHtml => {
            let r = md_studio_export::html::file_html(
                &doc.text,
                &md_studio_export::html::HtmlOptions { doc_dir: doc.dir(), embed_images: true, math: doc.math, lang: html_lang(), ..Default::default() },
            );
            let mut notes = Vec::new();
            if r.missing > 0 {
                notes.push(t!("export.note_missing_images", count = r.missing as i64));
            }
            if r.math.failed > 0 {
                notes.push(t!("export.note_math_failed", count = r.math.failed as i64));
            }
            let note = (!notes.is_empty()).then(|| notes.join(" "));
            Ok((r.html.into_bytes(), note))
        }
        ExportKind::Pdf => {
            let fonts = md_studio_export::pdf::FontSet::system_with(&crate::font_install::bundled_bytes()).ok_or_else(|| t!("export.err_no_font"))?;
            let opts = md_studio_export::pdf::PdfOptions { doc_dir: doc.dir(), math: doc.math, ..Default::default() };
            let r = md_studio_export::pdf::render(&doc.text, &opts, &fonts).map_err(|e| t!("export.err_pdf", message = format!("{e:?}")))?;
            let mut notes = Vec::new();
            if r.missing_images > 0 {
                notes.push(t!("export.note_missing_images", count = r.missing_images as i64));
            }
            if r.math_failed > 0 {
                notes.push(t!("export.note_math_failed", count = r.math_failed as i64));
            }
            let note = (!notes.is_empty()).then(|| notes.join(" "));
            Ok((r.bytes, note))
        }
        ExportKind::Hwpx | ExportKind::Hwp => {
            // 묶음 N: 문서 폴더 안 그림은 그림 개체로, 수식은 한글 수식 개체로(.hwp 도 같은 규칙 — md_studio_export::hwp5)
            let r = if kind == ExportKind::Hwp {
                md_studio_export::hwp5::render_in(&doc.text, "", doc.dir().as_deref())
            } else {
                md_studio_export::hwpx::render_in(&doc.text, "", doc.dir().as_deref())
            }
            .map_err(|e| e.to_string())?;
            let notes: Vec<String> = [
                (r.images_as_text > 0).then(|| t!("export.note_hwpx_images", count = r.images_as_text as i64)),
                (r.math_as_text > 0).then(|| t!("export.note_hwpx_math", count = r.math_as_text as i64)),
            ]
            .into_iter()
            .flatten()
            .collect();
            let note = (!notes.is_empty()).then(|| notes.join(" "));
            Ok((r.bytes, note))
        }
        ExportKind::Docx => {
            let opts = md_studio_export::docx::DocxOptions { title: String::new(), author: doc.author.clone(), doc_dir: doc.dir(), math: doc.math };
            let r = md_studio_export::docx::render(&doc.text, &opts).map_err(|e| e.to_string())?;
            let notes: Vec<String> = [
                (r.images_as_text > 0).then(|| t!("export.note_docx_images", count = r.images_as_text as i64)),
                (r.math_as_text > 0).then(|| t!("export.note_math_failed", count = r.math_as_text as i64)),
            ]
            .into_iter()
            .flatten()
            .collect();
            let note = (!notes.is_empty()).then(|| notes.join(" "));
            Ok((r.bytes, note))
        }
        // TextPack 은 문서 탭에서 짓고(`bundle_save::export_textpack_to`), Pandoc 은 실행 파일이, 인라인 HTML 은 클립보드가 한다
        ExportKind::Pandoc | ExportKind::InlineHtml | ExportKind::TextPack => Err(String::new()),
    }
}

/// 정한 자리에 바로 쓴다(배경 작업, 끝나면 알림). open_after = 성공하면 OS 기본 앱으로 연다(실행 파일 확장자는 열지 않는다).
pub(crate) fn write_export(kind: ExportKind, doc: DocSnapshot, path: PathBuf, open_after: bool, window: &mut Window, cx: &mut App) {
    if kind == ExportKind::TextPack {
        crate::bundle_save::export_textpack_to(path, window, cx);
        return;
    }
    notify(window, cx, Notification::info(t!("export.working")));
    let exe = (kind == ExportKind::Pandoc).then(|| pandoc_in(cx)).flatten();
    let task = cx.background_spawn({
        let path = path.clone();
        async move {
            if kind == ExportKind::Pandoc {
                let exe = exe.ok_or_else(|| t!("export.err_no_pandoc"))?;
                return md_studio_export::pandoc::export(&exe, &doc.text, &path, doc.dir().as_deref())
                    .map(|_| None)
                    .map_err(|e| pandoc_error(&e));
            }
            let (bytes, note) = build_file(kind, &doc)?;
            write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
            Ok(note)
        }
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| match result {
                Ok(note) => {
                    let mut msg = t!("export.saved", path = path.display().to_string());
                    if let Some(n) = note {
                        msg = format!("{msg}\n{n}");
                    }
                    notify(window, cx, Notification::success(msg));
                    if open_after && target_path::safe_to_open(&path) {
                        open_with_system(&path, cx);
                    }
                }
                Err(e) => notify(window, cx, Notification::error(t!("export.failed", message = e))),
            });
        })
        .detach();
}

pub(crate) fn pandoc_error(e: &md_studio_export::pandoc::PandocError) -> String {
    use md_studio_export::pandoc::PandocError as P;
    match e {
        P::UnknownFormat => t!("export.pandoc_unknown_format"),
        P::Spawn(m) | P::Failed(m) | P::Io(m) => m.clone(),
        P::Timeout => t!("export.pandoc_timeout"),
        P::TooOld => t!("export.pandoc_too_old"),
    }
}

/// 옆 이름에 쓰고 바꿔 끼운다(실패해도 기존 파일을 깨뜨리지 않는다).
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    lumi_atomic::atomic_write(path, bytes)
}

// ───────────────────────── 클립보드 ─────────────────────────

/// 갈래별 붙여넣기용 HTML(인라인 = 조각, 순수 = 온전한 문서)과 자리 표시자로 바꾼 그림 수.
/// 내보내기 창 미리보기용: [`clipboard_html`]과 같되 그림을 인라인으로 넣지 않는다(그림 파일을 읽어 base64 로 바꾸는 비용이 크다).
/// 창 스레드에서 부른다 — 엔진 패닉은 오류 글로.
pub(crate) fn clipboard_preview_html(kind: ExportKind, doc: &DocSnapshot) -> Result<(String, usize), String> {
    md_studio_export::contained(|| preview_html_inner(kind, doc))
}

pub(crate) fn clipboard_html(kind: ExportKind, doc: &DocSnapshot) -> Result<(String, usize), String> {
    md_studio_export::contained(|| clipboard_html_inner(kind, doc))
}

fn preview_html_inner(kind: ExportKind, doc: &DocSnapshot) -> (String, usize) {
    match kind {
        ExportKind::PlainHtml => {
            let r = md_studio_export::html::file_html(&doc.text, &md_studio_export::html::HtmlOptions { doc_dir: doc.dir(), embed_images: false, math: doc.math, lang: html_lang(), ..Default::default() });
            (r.html, 0)
        }
        _ => clipboard_html_inner(kind, doc),
    }
}

fn clipboard_html_inner(kind: ExportKind, doc: &DocSnapshot) -> (String, usize) {
    match kind {
        ExportKind::PlainHtml => {
            let r = md_studio_export::html::file_html(&doc.text, &md_studio_export::html::HtmlOptions { doc_dir: doc.dir(), embed_images: true, math: doc.math, lang: html_lang(), ..Default::default() });
            (r.html, 0)
        }
        _ => {
            let r = md_studio_export::inline::inline_html(&doc.text);
            (r.html, r.image_count)
        }
    }
}

pub(crate) fn put_html(html: &str, plain: &str, images: usize, window: &mut Window, cx: &mut App) {
    match clip::set_html(&md_studio_export::cf_html::build(html), plain) {
        Ok(()) => {
            let msg = if images > 0 { t!("export.copied_images", count = images as i64) } else { t!("export.copied") };
            notify(window, cx, Notification::info(msg));
        }
        Err(e) => {
            // 서식 형식을 못 넣는 곳(Windows 밖)에서는 HTML 글자라도 넣는다
            cx.write_to_clipboard(ClipboardItem::new_string(html.to_string()));
            notify(window, cx, Notification::warning(t!("export.copied_as_text", message = e)));
        }
    }
}
