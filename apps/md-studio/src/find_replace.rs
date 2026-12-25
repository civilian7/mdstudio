//! 찾기 결과 바꾸기: 미리 보기 → 적용(묶음 J). 원본 `FindResultList` 는 읽기 전용이라 MDStudio 에서 더한 기능이다.
//!
//! - 미리 보기는 결과 파일마다 바뀌는 줄의 전·후를 보인다. 줄·파일 체크를 끄면 그 줄은 바꾸지 않는다.
//! - 글은 열린 탭이면 탭의 지금 글(저장 안 한 편집 포함), 아니면 디스크 **원문**(BOM 을 뗀 UTF-8, 줄 끝 그대로)이다.
//!   열린 탭인지는 경로 글자가 아니라 **같은 파일인가**로 본다([`OpenTabs`], 재점검 4 2026-11-15): 찾기 결과의 경로는 뿌리를 풀어 낸
//!   실제 경로이고 탭 경로는 연 그대로라, 대소문자·짧은 이름·연결 폴더로 표기가 다를 수 있다(이 PC 는 `E:\works` 로 열지만 폴더는
//!   `E:\Works` 다). 글자 그대로 견주던 때는 탭을 못 찾아, 저장 안 한 편집을 무시하고 열린 문서 밑의 파일을 디스크에 썼다.
//!   파일 읽기와 계획은 **배경 스레드**에서 한다(예전에는 최대 300개 파일을 UI 스레드에서 읽었다, docs/94 속도 1).
//! - 적용은 둘로 갈린다(2026-11-15):
//!   - **열려 있는 탭**은 편집기 편집 한 번으로 넣는다 — 탭마다 Ctrl+Z 한 번에 되돌리고, 저장은 사람이 한다.
//!     미리 본 뒤 탭의 글이 바뀌었으면(편집기·글 판이 다르다, [`TabAt`]) 그 탭은 바꾸지 않고 건너뛴 수에 넣는다 — 줄이 밀리면
//!     미리 본 줄 번호가 다른 줄(체크를 끈 줄)을 가리킨다(재점검 4). 미리 보기 창은 모달이 아니고 계획은 배경에서 세운다.
//!   - **열려 있지 않은 파일**은 탭을 열지 않고 디스크에 바로 쓴다(원자적 쓰기). 원문에서 **바뀌는 범위만** 갈아 끼운다 — 그 밖의
//!     바이트(BOM·줄 끝·섞인 줄 끝)는 그대로다([`read_raw`]). 예전에는 문서 모듈로 읽고 써서, 한 줄만 바꿔도 섞인 줄 끝이 많은
//!     쪽으로 통일되고 설정(「항상 CRLF」「BOM 항상」)이 파일 전체에 적용됐다(실행 취소도 없이, 재점검 4).
//!     실행 취소가 안 되므로 미리 보기 창이 그 사실을 적용 전에 알린다. 미리 본 뒤 바깥에서 바뀐 파일은 쓰지 않는다(표식이 다르다).
//!     예전에는 대상 파일을 모두 탭으로 열었고, 늦게 열리는 파일(4MB 이상·330ms 초과)은 말없이 빠졌다.
//! - 못 바꾼 파일은 세어 알린다: 읽기 실패, 읽기 전용 탭, 손상된 문서, UTF-8 이 아닌 문서(쓰면 인코딩이 UTF-8 로 바뀐다 —
//!   탭으로 열어 고치면 저장 때 알린다), 그새 바뀐 파일, 쓰기 실패.
//! - 줄 조건(`line:`·`-낱말`)은 찾기와 같게 지킨다. 한 번에 다루는 파일은 300개까지.
//! - 미리 보기 목록은 보이는 줄만 그린다(`uniform_list`) — 줄 수 상한이 없다(예전에는 2,000줄까지만 보였다).

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::TextRoleExt as _;
use md_studio_document::DiskStamp;
use md_studio_nav::query::Query;
use md_studio_nav::replace::{self, FilePlan, Matcher};

use crate::area::AreaHandle;
use crate::tab::MdTab;

const MAX_FILES: usize = 300;
/// 미리 보기 목록의 높이 상한.
const LIST_MAX_H: f32 = 420.;

/// 바꾸기 요청.
pub(crate) struct Spec {
    pub pattern: String,
    pub with: String,
    pub case: bool,
    pub word: bool,
    /// 읽는 법(그대로·와일드카드·정규식, 원본 `TMdSearchMode`).
    pub mode: replace::SearchMode,
    pub query: Query,
    /// (경로, 보일 이름). 경로가 비면 지금 탭(문서 안 찾기).
    pub files: Vec<(PathBuf, String)>,
}

// ───────────────────────── 계획·쓰기(배경 스레드, 화면 없음) ─────────────────────────

/// 바꿀 규칙(배경 스레드로 넘긴다).
#[derive(Clone)]
struct Rule {
    matcher: Matcher,
    with: String,
    query: Query,
    case: bool,
}

impl Rule {
    fn plan(&self, text: &str, only: Option<&BTreeSet<usize>>) -> FilePlan {
        replace::plan(text, &self.matcher, &self.with, |l| self.query.line_matches(l, self.case), only)
    }
}

/// 미리 본 탭 글의 자리: 어느 편집기의 몇째 글 판인가. 적용 때 다르면 그새 글이 바뀐 것이다(닫았다 다시 연 탭은 편집기가 다르다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TabAt {
    editor: EntityId,
    revision: u64,
}

/// 미리 보기 글의 출처.
enum Source {
    /// 열린 탭의 지금 글.
    Tab(String, TabAt),
    Disk,
}

/// 적용할 곳.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// 열린 탭의 편집기(실행 취소 가능) — 미리 볼 때의 글 판.
    Tab(TabAt),
    /// 디스크 파일 — 미리 볼 때의 표식(적용 때 다르면 그새 바뀐 것이다).
    Disk(DiskStamp),
}

struct Entry {
    path: PathBuf,
    label: String,
    plan: FilePlan,
    off: BTreeSet<usize>,
    target: Target,
}

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// 디스크 파일의 원문: BOM 을 뗀 글. 줄 끝(`\r\n`·`\n`·홀로 선 `\r`, 섞여 있어도)은 디스크에 있는 그대로다.
struct Raw {
    bom: bool,
    text: String,
}

impl Raw {
    /// 디스크에 쓸 바이트: 있던 BOM + 글.
    fn bytes(bom: bool, text: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len() + BOM.len());
        if bom {
            out.extend_from_slice(&BOM);
        }
        out.extend_from_slice(text.as_bytes());
        out
    }
}

/// 디스크에 바로 써도 되는 파일만 읽는다: UTF-8(BOM 이 있든 없든)로 온전히 풀리는 글. 그 밖 — 읽기 실패, 너무 큰 파일, 손상된
/// 문서(BOM 뒤 깨진 UTF-8), UTF-8 이 아닌 문서(CP949·UTF-16: 쓰면 인코딩이 바뀐다) — 은 `None`(문서 모듈 `decode_bytes` 가
/// 「변환 없음·손상 없음」으로 푸는 것과 같은 집합이다).
///
/// 문서 모듈(`Document::open`)을 쓰지 않는 까닭: 그쪽은 줄 끝을 LF 로 맞춰 읽고 저장 때 한 가지로 되돌린다 — 편집기에는 맞지만
/// 여기서는 미리 보기에 없는 줄의 줄 끝까지 바뀐다. 원문을 그대로 계획하면(`replace::plan` 은 세 가지 줄 끝을 모두 줄 끝으로 센다)
/// 편집 범위가 곧 원문 바이트 범위다.
fn read_raw(path: &Path) -> Option<Raw> {
    if std::fs::metadata(path).ok()?.len() > md_studio_document::MAX_OPEN_BYTES {
        return None;
    }
    let mut bytes = std::fs::read(path).ok()?;
    let bom = bytes.starts_with(&BOM);
    if bom {
        bytes.drain(..BOM.len());
    }
    String::from_utf8(bytes).ok().map(|text| Raw { bom, text })
}

/// 파일마다 계획을 세운다. 돌려주는 것은 (바꿀 것이 있는 파일들, 뺀 파일 수 — 읽기 실패·손상·UTF-8 아님).
fn plan_files(inputs: Vec<(PathBuf, String, Source)>, rule: &Rule) -> (Vec<Entry>, usize) {
    let mut entries = Vec::new();
    let mut left_out = 0;
    for (path, label, source) in inputs {
        let (plan, target) = match source {
            Source::Tab(text, at) => (rule.plan(&text, None), Target::Tab(at)),
            Source::Disk => {
                // 표식은 읽기 **전에** 뜬다: 읽는 사이에 바뀌면 적용 때 표식이 달라 건너뛴다(안전한 쪽으로 틀린다)
                let stamp = DiskStamp::of(&path);
                match read_raw(&path) {
                    Some(raw) => (rule.plan(&raw.text, None), Target::Disk(stamp)),
                    None => {
                        left_out += 1;
                        continue;
                    }
                }
            }
        };
        if !plan.is_empty() {
            entries.push(Entry { path, label, plan, off: BTreeSet::new(), target });
        }
    }
    (entries, left_out)
}

/// 디스크에 바로 쓸 파일 하나.
struct DiskJob {
    path: PathBuf,
    /// 바꿀 줄(미리 보기에서 켜 둔 것).
    lines: BTreeSet<usize>,
    stamp: DiskStamp,
}

/// 디스크 적용 결과.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Outcome {
    files: usize,
    count: usize,
    skipped: usize,
}

/// 열려 있지 않은 파일을 디스크에서 고친다(탭을 열지 않는다). 파일 하나가 실패해도 나머지는 계속한다.
fn apply_disk(jobs: Vec<DiskJob>, rule: &Rule) -> Outcome {
    let mut out = Outcome::default();
    for job in jobs {
        match apply_one(&job, rule) {
            Some(0) => {}
            Some(n) => {
                out.files += 1;
                out.count += n;
            }
            None => out.skipped += 1,
        }
    }
    out
}

/// 파일 하나: 바꾼 수. 건너뛰었으면 `None`.
fn apply_one(job: &DiskJob, rule: &Rule) -> Option<usize> {
    // 미리 볼 때의 표식과 다르면 그새 바뀌었다(줄 번호가 엉뚱한 줄을 가리킬 수 있다). 읽기 앞뒤로 본다 — 읽는 사이의 쓰기도 잡는다
    let unchanged = || DiskStamp::of(&job.path) == job.stamp;
    if !unchanged() {
        return None;
    }
    let raw = read_raw(&job.path)?;
    if !unchanged() {
        return None;
    }
    let plan = rule.plan(&raw.text, Some(&job.lines));
    if plan.is_empty() {
        return Some(0);
    }
    // 원문에서 바뀌는 범위만 갈아 끼운다 — 그 밖의 바이트(BOM·줄 끝)는 그대로
    let bytes = Raw::bytes(raw.bom, &replace::apply(&raw.text, &plan));
    // 쓰기 직전에 한 번 더(읽고 계획하는 사이의 바깥 쓰기를 덮지 않는다)
    if !unchanged() {
        return None;
    }
    // 원자적 쓰기(임시 파일 → fsync → 이름 바꾸기)
    lumi_atomic::atomic_write(&job.path, &bytes).ok()?;
    Some(plan.count())
}

// ───────────────────────── 미리 보기 창 ─────────────────────────

/// 미리 보기 목록의 한 줄(모두 같은 높이 — 보이는 줄만 그린다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// 파일 머리(항목 번호).
    File(usize),
    /// 바뀌기 전(항목 번호, 그 파일의 바뀌는 줄 번호) — 체크가 여기 달린다.
    Before(usize, usize),
    /// 바뀐 뒤.
    After(usize, usize),
}

fn rows_of(entries: &[Entry]) -> Vec<Row> {
    let mut rows = Vec::with_capacity(entries.iter().map(|e| 1 + e.plan.changes.len() * 2).sum());
    for (ei, e) in entries.iter().enumerate() {
        rows.push(Row::File(ei));
        for ci in 0..e.plan.changes.len() {
            rows.push(Row::Before(ei, ci));
            rows.push(Row::After(ei, ci));
        }
    }
    rows
}

struct Preview {
    rule: Rule,
    entries: Vec<Entry>,
    rows: Vec<Row>,
    /// 미리 볼 때 뺀 파일 수(읽기 실패·손상·UTF-8 아님).
    left_out: usize,
    scroll: UniformListScrollHandle,
}

/// 경로 하나의 견줄 값: 절대 경로 글자(Windows 는 소문자로 — 대소문자를 가리지 않는다)와, 있으면 풀어 낸 실제 경로.
struct PathKey {
    plain: String,
    real: Option<PathBuf>,
}

impl PathKey {
    fn plain_of(path: &Path) -> String {
        let s = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).display().to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    }

    fn of(path: &Path) -> Self {
        Self { plain: Self::plain_of(path), real: std::fs::canonicalize(path).ok() }
    }

    /// `path` 가 같은 파일인가(문서 모듈 `same_target` 과 같은 규칙): 글자가 같거나, 둘 다 풀리고 풀어 낸 경로가 같다(짧은 이름·
    /// 연결 폴더·`\\?\` 표기). `real` 은 글자가 다를 때만 푼다(파일마다 한 번).
    fn is(&self, plain: &str, real: &mut Option<Option<PathBuf>>, path: &Path) -> bool {
        if self.plain == plain {
            return true;
        }
        let Some(mine) = &self.real else { return false };
        real.get_or_insert_with(|| std::fs::canonicalize(path).ok()).as_ref() == Some(mine)
    }
}

/// 열린 탭들을 경로로 찾는 표(재점검 4, 2026-11-15). 한 번 만들어 파일 300개를 견준다(탭마다 경로를 한 번만 푼다).
struct OpenTabs {
    tabs: Vec<(Entity<MdTab>, PathKey)>,
    active: Option<Entity<MdTab>>,
}

impl OpenTabs {
    fn collect(cx: &App) -> Self {
        let Some(area) = AreaHandle::get(cx) else { return Self { tabs: Vec::new(), active: None } };
        let a = area.read(cx);
        let tabs = a.tabs().iter().filter_map(|t| Some((t.clone(), PathKey::of(t.read(cx).path()?)))).collect();
        Self { tabs, active: a.active_tab() }
    }

    /// 그 파일을 연 탭. 경로가 비면 지금 탭(문서 안 찾기).
    fn find(&self, path: &Path) -> Option<Entity<MdTab>> {
        if path.as_os_str().is_empty() {
            return self.active.clone();
        }
        let plain = PathKey::plain_of(path);
        let mut real = None;
        self.tabs.iter().find(|(_, key)| key.is(&plain, &mut real, path)).map(|(t, _)| t.clone())
    }
}

/// 탭 주 칸(문서 기록을 쥔 편집기)의 지금 글 판.
fn tab_at(tab: &Entity<MdTab>, cx: &App) -> TabAt {
    let editor = tab.read(cx).primary_editor();
    TabAt { editor: editor.entity_id(), revision: editor.read(cx).text_revision() }
}

/// 미리 보기를 연다. 파일 읽기·계획은 배경에서 하고, 끝나면 창을 띄운다.
pub(crate) fn open(spec: Spec, window: &mut Window, cx: &mut App) {
    let matcher = match Matcher::with_mode(&spec.pattern, spec.case, spec.word, spec.mode) {
        Ok(m) => m,
        Err(e) => {
            window.push_notification(Notification::error(t!("nav.find.bad_pattern", message = e)), cx);
            return;
        }
    };
    if spec.files.len() > MAX_FILES {
        window.push_notification(Notification::warning(t!("nav.find.too_many", max = MAX_FILES)), cx);
        return;
    }
    let rule = Rule { matcher, with: spec.with, query: spec.query, case: spec.case };
    // 열린 탭의 글만 UI 스레드에서 뜬다(Rope → 글 한 번, 그때의 글 판과 함께). 나머지는 경로만 넘겨 배경에서 읽는다
    let open_tabs = OpenTabs::collect(cx);
    let inputs: Vec<(PathBuf, String, Source)> = spec
        .files
        .into_iter()
        .map(|(path, label)| {
            let source = match open_tabs.find(&path) {
                Some(t) => Source::Tab(t.read(cx).primary_editor().read(cx).text().to_string(), tab_at(&t, cx)),
                None => Source::Disk,
            };
            (path, label, source)
        })
        .collect();
    let task = cx.background_spawn({
        let rule = rule.clone();
        async move { plan_files(inputs, &rule) }
    });
    window
        .spawn(cx, async move |cx| {
            let (entries, left_out) = task.await;
            let _ = cx.update(|window, cx| show(rule, entries, left_out, window, cx));
        })
        .detach();
}

fn show(rule: Rule, entries: Vec<Entry>, left_out: usize, window: &mut Window, cx: &mut App) {
    if entries.is_empty() {
        let note = if left_out > 0 {
            Notification::warning(format!("{} {}", t!("nav.find.nothing_to_replace"), t!("nav.find.replace_left_out", count = left_out)))
        } else {
            Notification::info(t!("nav.find.nothing_to_replace"))
        };
        window.push_notification(note, cx);
        return;
    }
    let rows = rows_of(&entries);
    let view = cx.new(|_| Preview { rule, entries, rows, left_out, scroll: UniformListScrollHandle::default() });
    #[cfg(test)]
    cx.set_global(LastPreview(Some(view.downgrade())));
    let target = view.downgrade();
    let form = lumi_shell::dialog_kit::form_dialog("HelpFiles", || t!("nav.find.replace_title").into())
        .width(lumi_shell::dialog_kit::DialogWidth::Xl)
        .enter_submits(false)
        .on_submit(move |window, cx| {
            if let Some(v) = target.upgrade() {
                apply(&v, window, cx);
            }
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(lumi_shell::dialog_kit::row_gap(cx))
                .child(view.clone())
                .child(
                    lumi_shell::dialog_kit::button_row(cx)
                        .ok(submit.button("md-replace-ok", t!("common.ok")))
                        .cancel(lumi_shell::dialog_kit::cancel_button("md-replace-cancel")),
                ),
        )
    });
}

/// 켜 둔 줄로 본 수.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    /// 바뀌는 파일 수.
    files: usize,
    /// 바뀌는 곳.
    places: usize,
    /// 그 가운데 열린 탭.
    tabs: usize,
    /// 그 가운데 디스크에 바로 쓰는 파일.
    disk: usize,
}

impl Preview {
    fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for e in &self.entries {
            let k: usize = e.plan.changes.iter().filter(|c| !e.off.contains(&c.line)).map(|c| c.count).sum();
            if k > 0 {
                c.files += 1;
                c.places += k;
                match e.target {
                    Target::Tab(_) => c.tabs += 1,
                    Target::Disk(_) => c.disk += 1,
                }
            }
        }
        c
    }

    fn render_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let (muted, del, add) = (theme.muted_foreground, theme.danger, theme.success);
        let row_h = lumi_theme::layout::row_h(cx);
        range
            .filter_map(|ix| {
                let row = *self.rows.get(ix)?;
                let line = h_flex().w_full().min_w_0().h(row_h).gap_1().items_center().text_ui();
                Some(match row {
                    Row::File(ei) => {
                        let e = self.entries.get(ei)?;
                        line.child(Checkbox::new(("md-rep-file", ei)).small().checked(e.off.is_empty()).on_click(cx.listener(
                            move |this: &mut Self, on: &bool, _, cx| {
                                let Some(e) = this.entries.get_mut(ei) else { return };
                                if *on {
                                    e.off.clear();
                                } else {
                                    e.off = e.plan.changes.iter().map(|c| c.line).collect();
                                }
                                cx.notify();
                            },
                        )))
                        .child(div().min_w_0().font_weight(FontWeight::SEMIBOLD).truncate().child(e.label.clone()))
                        .into_any_element()
                    }
                    Row::Before(ei, ci) => {
                        let e = self.entries.get(ei)?;
                        let c = e.plan.changes.get(ci)?;
                        let ln = c.line;
                        line.pl_4()
                            .child(Checkbox::new(SharedString::from(format!("md-rep-{ei}-{ln}"))).small().checked(!e.off.contains(&ln)).on_click(cx.listener(
                                move |this: &mut Self, on: &bool, _, cx| {
                                    let Some(e) = this.entries.get_mut(ei) else { return };
                                    if *on {
                                        e.off.remove(&ln);
                                    } else {
                                        e.off.insert(ln);
                                    }
                                    cx.notify();
                                },
                            )))
                            .child(div().flex_none().w(px(44.)).text_color(muted).child(format!("{}", ln + 1)))
                            .child(div().min_w_0().flex_1().truncate().text_color(del).child(format!("- {}", c.before.trim())))
                            .into_any_element()
                    }
                    Row::After(ei, ci) => {
                        let c = self.entries.get(ei)?.plan.changes.get(ci)?;
                        // 체크 상자·줄 번호 자리만큼 들인다(위 줄의 글과 머리를 맞춘다)
                        line.pl_4()
                            .child(div().flex_none().w(px(16.)))
                            .child(div().flex_none().w(px(44.)))
                            .child(div().min_w_0().flex_1().truncate().text_color(add).child(format!("+ {}", c.after.trim())))
                            .into_any_element()
                    }
                })
            })
            .collect()
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.counts();
        let row_h = f32::from(lumi_theme::layout::row_h(cx));
        // 줄이 적으면 그만큼만, 많으면 상한까지(나머지는 굴린다)
        let list_h = (self.rows.len() as f32 * row_h).min(LIST_MAX_H);
        let list = div()
            .id("md-replace-list")
            .debug_selector(|| "md-replace-list".into())
            .relative()
            .w_full()
            .h(px(list_h))
            .child(uniform_list("md-replace-rows", self.rows.len(), cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full())
            .vertical_scrollbar(&self.scroll);
        let mut body = v_flex().gap_1().child(lumi_shell::dialog_kit::hint_text(t!("nav.find.replace_summary", files = c.files, count = c.places), cx)).child(list);
        if c.tabs > 0 {
            body = body.child(lumi_shell::dialog_kit::hint_text(t!("nav.find.replace_tab_note", files = c.tabs), cx));
        }
        // 디스크에 바로 쓰는 바꾸기는 실행 취소가 안 된다 — 적용 전에 알린다
        if c.disk > 0 {
            body = body.child(lumi_shell::dialog_kit::warn_text(t!("nav.find.replace_disk_note", files = c.disk), cx).debug_selector(|| "md-replace-disk-note".into()));
        }
        if self.left_out > 0 {
            body = body.child(lumi_shell::dialog_kit::hint_text(t!("nav.find.replace_left_out", count = self.left_out), cx));
        }
        body
    }
}

/// 고른 줄을 바꾼다: 열린 탭은 편집기 편집 한 번씩, 열려 있지 않은 파일은 배경에서 디스크에 바로.
fn apply(view: &Entity<Preview>, window: &mut Window, cx: &mut App) {
    let (rule, jobs) = {
        let v = view.read(cx);
        let jobs: Vec<(PathBuf, BTreeSet<usize>, Target)> = v
            .entries
            .iter()
            .map(|e| (e.path.clone(), e.plan.changes.iter().map(|c| c.line).filter(|l| !e.off.contains(l)).collect::<BTreeSet<usize>>(), e.target))
            .filter(|(_, lines, _)| !lines.is_empty())
            .collect();
        (v.rule.clone(), jobs)
    };
    // 미리 볼 때 뺀 파일도 건너뛴 수에 든다
    let mut skipped = view.read(cx).left_out;
    let (mut tabs, mut total) = (0, 0);
    let mut disk = Vec::new();
    let open_tabs = OpenTabs::collect(cx);
    for (path, lines, target) in jobs {
        // 미리 본 뒤 탭으로 열렸으면 탭 쪽으로(열린 문서 밑의 파일을 몰래 바꾸지 않는다)
        let Some(tab) = open_tabs.find(&path) else {
            match target {
                Target::Disk(stamp) => disk.push(DiskJob { path, lines, stamp }),
                // 미리 본 탭이 그새 닫혔다
                Target::Tab(_) => skipped += 1,
            }
            continue;
        };
        let editor = tab.read(cx).primary_editor().clone();
        // 읽기 전용 탭은 고치지 않는다 — 말없이 지나가지 않고 센다
        if !editor.read(cx).is_editable() {
            skipped += 1;
            continue;
        }
        // 탭의 글이 미리 본 글 그대로인가. 다르면 줄이 밀렸을 수 있다 — 미리 본 줄 번호를 지금 글에 쓰면 체크를 끈 줄이 바뀐다
        let same_text = match target {
            Target::Tab(at) => at == tab_at(&tab, cx),
            // 미리 본 뒤 탭으로 열렸다: 연 뒤 고치지 않았고 파일도 미리 볼 때 그대로면 탭의 글이 곧 미리 본 글이다
            Target::Disk(stamp) => !tab.read(cx).is_dirty() && DiskStamp::of(&path) == stamp,
        };
        if !same_text {
            skipped += 1;
            continue;
        }
        let text = editor.read(cx).text().to_string();
        let plan = rule.plan(&text, Some(&lines));
        if plan.is_empty() {
            continue;
        }
        tabs += 1;
        total += plan.count();
        editor.update(cx, |e, cx| crate::tab_flags::guarded_edits(e, plan.edits, window, cx));
    }
    if disk.is_empty() {
        report(tabs, 0, total, skipped, window, cx);
        return;
    }
    let task = cx.background_spawn(async move { apply_disk(disk, &rule) });

    window
        .spawn(cx, async move |cx| {
            let out = task.await;
            let _ = cx.update(|window, cx| report(tabs, out.files, total + out.count, skipped + out.skipped, window, cx));
        })
        .detach();
}

/// 결과 알림: 바꾼 수와, 있으면 건너뛴 파일 수.
fn report(tabs: usize, disk: usize, count: usize, skipped: usize, window: &mut Window, cx: &mut App) {
    let done = if disk == 0 {
        t!("nav.find.replaced", files = tabs, count = count)
    } else {
        t!("nav.find.replaced_disk", files = tabs + disk, count = count, disk = disk, tabs = tabs)
    };
    #[cfg(test)]
    cx.set_global(LastReport(Some((tabs, disk, count, skipped))));
    if skipped > 0 {
        window.push_notification(Notification::warning(format!("{done} {}", t!("nav.find.replace_skipped", count = skipped))), cx);
    } else {
        window.push_notification(Notification::success(done), cx);
    }
}

// ───────────────────────── 시험 손잡이 ─────────────────────────

/// 마지막으로 띄운 미리 보기(시험).
#[cfg(test)]
#[derive(Default)]
struct LastPreview(Option<WeakEntity<Preview>>);
#[cfg(test)]
impl Global for LastPreview {}

/// 마지막 결과 알림의 수(시험): (열린 탭, 디스크 파일, 바꾼 곳, 건너뛴 파일).
#[cfg(test)]
#[derive(Default)]
struct LastReport(Option<(usize, usize, usize, usize)>);
#[cfg(test)]
impl Global for LastReport {}

/// 미리 보기 창의 수(시험): (목록 줄 수, 열린 탭 파일, 디스크 파일, 뺀 파일). 아직 안 떴으면 `None`.
#[cfg(test)]
pub(crate) fn preview_for_test(cx: &App) -> Option<(usize, usize, usize, usize)> {
    let v = cx.try_global::<LastPreview>()?.0.as_ref()?.upgrade()?;
    let v = v.read(cx);
    let c = v.counts();
    Some((v.rows.len(), c.tabs, c.disk, v.left_out))
}

/// 미리 보기 창의 [확인]과 같은 일(시험): 적용하고 창을 닫는다.
#[cfg(test)]
pub(crate) fn submit_for_test(window: &mut Window, cx: &mut App) {
    let Some(v) = cx.try_global::<LastPreview>().and_then(|l| l.0.as_ref()?.upgrade()) else { return };
    apply(&v, window, cx);
    window.close_dialog(cx);
}

/// 미리 보기에서 그 파일의 줄 하나를 끈다(시험 — 체크 상자를 끈 것과 같다).
#[cfg(test)]
pub(crate) fn uncheck_for_test(file: usize, line: usize, cx: &mut App) {
    let Some(v) = cx.try_global::<LastPreview>().and_then(|l| l.0.as_ref()?.upgrade()) else { return };
    v.update(cx, |v, cx| {
        if let Some(e) = v.entries.get_mut(file) {
            e.off.insert(line);
        }
        cx.notify();
    });
}

/// 마지막 결과 알림의 수(시험).
#[cfg(test)]
pub(crate) fn report_for_test(cx: &App) -> Option<(usize, usize, usize, usize)> {
    cx.try_global::<LastReport>()?.0
}

#[cfg(test)]
mod tests {
    // `super::*` 는 쓰지 않는다 — `gpui_kit::*` 의 `test` 속성이 딸려 와 `#[test]` 가 그쪽으로 풀린다
    use std::path::{Path, PathBuf};

    use md_studio_nav::query::Query;
    use md_studio_nav::replace::{Matcher, SearchMode};

    use super::{DiskJob, Entry, Outcome, PathKey, Row, Rule, Source, TabAt, Target, apply_disk, plan_files, rows_of};

    /// 시험용 탭 자리(편집기 없이).
    fn at(revision: u64) -> TabAt {
        TabAt { editor: gpui_kit::EntityId::from(1u64), revision }
    }

    fn rule(pattern: &str, with: &str) -> Rule {
        Rule { matcher: Matcher::with_mode(pattern, true, false, SearchMode::Plain).unwrap(), with: with.into(), query: Query::default(), case: true }
    }

    fn disk(path: &Path) -> (PathBuf, String, Source) {
        (path.to_path_buf(), path.file_name().unwrap().to_string_lossy().into_owned(), Source::Disk)
    }

    fn jobs(entries: &[Entry]) -> Vec<DiskJob> {
        entries
            .iter()
            .map(|e| {
                let Target::Disk(stamp) = e.target else { panic!("디스크 파일이어야 한다") };
                DiskJob { path: e.path.clone(), lines: e.plan.changes.iter().map(|c| c.line).collect(), stamp }
            })
            .collect()
    }

    /// 재점검 4(2026-11-15): 디스크 바꾸기는 원문에서 바뀌는 범위만 갈아 끼운다 — 미리 보기에 없는 줄의 줄 끝(섞인 CRLF·LF·홀로 선
    /// CR)·BOM·탭은 바이트 그대로다. 예전에는 문서 모듈로 읽고 써서 줄 끝이 많은 쪽 하나로 통일됐다(홀로 선 CR 은 LF 로).
    #[test]
    fn disk_apply_changes_only_the_replaced_bytes() {
        let t = tempfile::tempdir().unwrap();
        let (mixed, bom, lf_bom) = (t.path().join("mixed.md"), t.path().join("bom.md"), t.path().join("lf.md"));
        // CRLF 둘·LF 셋·홀로 선 CR 하나·끝 줄 바꿈 없음·탭
        let before = "old 1\r\n그대로\nold\t3\rold 4\r\n\n끝 old";
        std::fs::write(&mixed, before).unwrap();
        // BOM + LF 가 많은 글에 CRLF 한 줄
        std::fs::write(&bom, "\u{FEFF}a\nb\nold\r\nc\n").unwrap();
        std::fs::write(&lf_bom, "x\nold\n").unwrap();
        let r = rule("old", "새것");
        let (entries, left_out) = plan_files(vec![disk(&mixed), disk(&bom), disk(&lf_bom)], &r);
        assert_eq!((entries.len(), left_out), (3, 0));
        // 줄 번호는 세 가지 줄 끝을 모두 센다(편집기와 같다): 0·2·3·5
        assert_eq!(entries[0].plan.changes.iter().map(|c| c.line).collect::<Vec<_>>(), [0, 2, 3, 5]);
        assert_eq!(entries[0].plan.changes[1].before, "old\t3", "미리 보기 줄에는 줄 끝 글자가 없다");
        // 셋째 줄(번호 2)은 끈다
        let mut j = jobs(&entries);
        j[0].lines.remove(&2);
        assert_eq!(apply_disk(j, &r), Outcome { files: 3, count: 5, skipped: 0 });
        assert_eq!(std::fs::read(&mixed).unwrap(), "새것 1\r\n그대로\nold\t3\r새것 4\r\n\n끝 새것".as_bytes());
        assert_eq!(std::fs::read(&bom).unwrap(), "\u{FEFF}a\nb\n새것\r\nc\n".as_bytes());
        assert_eq!(std::fs::read(&lf_bom).unwrap(), "x\n새것\n".as_bytes());
        // 바뀐 곳을 되돌리면 원문과 바이트가 같다
        let back = rule("새것", "old");
        let (entries, _) = plan_files(vec![disk(&mixed)], &back);
        apply_disk(jobs(&entries), &back);
        assert_eq!(std::fs::read(&mixed).unwrap(), before.as_bytes());
    }

    /// 재점검 4(2026-11-15): 열린 탭은 경로 글자가 아니라 같은 파일인가로 찾는다 — 대소문자(Windows)·`..`·`\\?\` 표기·연결 폴더.
    #[test]
    fn path_keys_match_other_spellings_of_the_same_file() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("Docs");
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("Note.md");
        std::fs::write(&file, "x").unwrap();
        std::fs::write(dir.join("Other.md"), "x").unwrap();
        let same = |tab: &std::path::Path, found: &std::path::Path| {
            let key = PathKey::of(tab);
            key.is(&PathKey::plain_of(found), &mut None, found)
        };
        assert!(same(&file, &file));
        assert!(same(&file, &dir.join("..").join("Docs").join("Note.md")));
        // 풀어 낸 실제 경로(Windows 는 `\\?\` 가 붙는다 — 글자로는 다르다)
        let real = std::fs::canonicalize(&file).unwrap();
        assert!(same(&file, &real) && same(&real, &file));
        assert!(!same(&file, &dir.join("Other.md")));
        // 없는 파일은 글자로만 견준다
        assert!(same(&dir.join("없음.md"), &dir.join("없음.md")));
        assert!(!same(&dir.join("없음.md"), &file));
        #[cfg(windows)]
        {
            // 대소문자: 이 PC 의 `E:\works` ↔ `E:\Works`
            let shouted = std::path::PathBuf::from(file.to_string_lossy().to_uppercase());
            assert_ne!(shouted, file);
            assert!(same(&shouted, &file) && same(&file, &shouted) && same(&shouted, &real));
            // 연결 폴더(글자로는 전혀 다른 경로) — 만들 수 없는 환경이면 건너뛴다
            let link = t.path().join("Link");
            let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&dir).output().is_ok_and(|o| o.status.success());
            if made {
                assert!(same(&link.join("Note.md"), &file) && same(&file, &link.join("NOTE.MD")));
                assert!(!same(&link.join("Other.md"), &file));
            }
        }
    }

    /// 열려 있지 않은 파일은 디스크에 바로 쓴다 — BOM·CRLF·한글이 그대로 남는다.
    #[test]
    fn disk_apply_keeps_bom_and_line_endings() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, c) = (t.path().join("a.md"), t.path().join("b.md"), t.path().join("c.md"));
        std::fs::write(&a, b"\xEF\xBB\xBF# \xEC\xA0\x9C\xEB\xAA\xA9\r\nold \xEA\xB8\x80 old\r\n\xEB\x81\x9D\r\n").unwrap();
        std::fs::write(&b, "old\n둘째 줄 old\n").unwrap();
        std::fs::write(&c, "바꿀 것 없음\n").unwrap();
        let r = rule("old", "새것");
        let (entries, left_out) = plan_files(vec![disk(&a), disk(&b), disk(&c)], &r);
        assert_eq!((entries.len(), left_out), (2, 0), "바꿀 것이 없는 파일은 목록에 없다");
        assert_eq!(entries[0].plan.changes[0].before, "old 글 old", "미리 보기 줄에는 줄 끝 글자가 없다");
        let out = apply_disk(jobs(&entries), &r);
        assert_eq!(out, Outcome { files: 2, count: 4, skipped: 0 });
        assert_eq!(std::fs::read(&a).unwrap(), "\u{FEFF}# 제목\r\n새것 글 새것\r\n끝\r\n".as_bytes());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "새것\n둘째 줄 새것\n");
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "바꿀 것 없음\n");
        // 임시 파일이 남지 않는다(원자적 쓰기)
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 3);
    }

    /// 미리 보기에서 끈 줄은 바꾸지 않는다.
    #[test]
    fn disk_apply_only_touches_checked_lines() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a.md");
        std::fs::write(&a, "old 1\nold 2\nold 3\n").unwrap();
        let r = rule("old", "new");
        let (entries, _) = plan_files(vec![disk(&a)], &r);
        let mut j = jobs(&entries);
        j[0].lines.remove(&1);
        assert_eq!(apply_disk(j, &r), Outcome { files: 1, count: 2, skipped: 0 });
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new 1\nold 2\nnew 3\n");
    }

    /// 미리 본 뒤 바깥에서 바뀐 파일은 쓰지 않고 센다 — 나머지는 계속 바꾼다.
    #[test]
    fn files_changed_since_the_preview_are_skipped_and_counted() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, gone) = (t.path().join("a.md"), t.path().join("b.md"), t.path().join("gone.md"));
        for p in [&a, &b, &gone] {
            std::fs::write(p, "old\n").unwrap();
        }
        let r = rule("old", "new");
        let (entries, _) = plan_files(vec![disk(&a), disk(&b), disk(&gone)], &r);
        assert_eq!(entries.len(), 3);
        // 바깥 편집(크기가 달라진다)·지움
        std::fs::write(&a, "바깥에서 고친 줄\nold\n").unwrap();
        std::fs::remove_file(&gone).unwrap();
        assert_eq!(apply_disk(jobs(&entries), &r), Outcome { files: 1, count: 1, skipped: 2 });
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "바깥에서 고친 줄\nold\n", "그새 바뀐 파일은 그대로");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "new\n");
        assert!(!gone.exists(), "지워진 파일을 되살리지 않는다");
    }

    /// 읽지 못한 파일·손상된 문서·UTF-8 이 아닌 문서는 목록에서 빼고 센다(디스크에 쓰면 저장이 막히거나 인코딩이 바뀐다).
    #[test]
    fn unreadable_damaged_and_legacy_files_are_left_out() {
        let t = tempfile::tempdir().unwrap();
        let (ok, missing, damaged, cp949, utf16) =
            (t.path().join("ok.md"), t.path().join("missing.md"), t.path().join("damaged.md"), t.path().join("cp949.md"), t.path().join("utf16.md"));
        std::fs::write(&ok, "old\n").unwrap();
        // BOM 뒤 깨진 UTF-8 = 손상, 「한글 old」의 CP949 바이트, UTF-16 LE
        std::fs::write(&damaged, b"\xEF\xBB\xBFold \xFF\xFE\xFD\n").unwrap();
        std::fs::write(&cp949, b"\xC7\xD1\xB1\xDB old\n").unwrap();
        std::fs::write(&utf16, b"\xFF\xFEo\0l\0d\0\n\0").unwrap();
        let before: Vec<Vec<u8>> = [&damaged, &cp949, &utf16].iter().map(|p| std::fs::read(p).unwrap()).collect();
        let r = rule("old", "new");
        let (entries, left_out) = plan_files(vec![disk(&ok), disk(&missing), disk(&damaged), disk(&cp949), disk(&utf16)], &r);
        assert_eq!((entries.len(), left_out), (1, 4));
        assert_eq!(apply_disk(jobs(&entries), &r), Outcome { files: 1, count: 1, skipped: 0 });
        let after: Vec<Vec<u8>> = [&damaged, &cp949, &utf16].iter().map(|p| std::fs::read(p).unwrap()).collect();
        assert_eq!(before, after, "뺀 파일의 바이트는 그대로");
    }

    /// 열린 탭의 글은 탭에서 온 글로 계획한다(디스크를 읽지 않는다 — 저장 안 한 편집이 기준).
    #[test]
    fn tab_sources_plan_from_the_given_text() {
        let r = rule("old", "new");
        let inputs = vec![(PathBuf::from("없는 경로.md"), "탭".to_string(), Source::Tab("old 한 줄\n".into(), at(7)))];
        let (entries, left_out) = plan_files(inputs, &r);
        assert_eq!((entries.len(), left_out), (1, 0));
        // 미리 볼 때의 글 판을 대상이 기억한다(적용 때 다르면 건너뛴다)
        assert_eq!(entries[0].target, Target::Tab(at(7)));
        assert_ne!(entries[0].target, Target::Tab(at(8)));
    }

    /// 목록 줄: 파일 머리 하나 + 바뀌는 줄마다 전·후 두 줄(2,000줄 상한 없이 모두 — 보이는 것만 그린다).
    #[test]
    fn rows_cover_every_change() {
        let r = rule("x", "y");
        let text = "x\n".repeat(5_000);
        let inputs = vec![(PathBuf::new(), "a".to_string(), Source::Tab(text.clone(), at(1))), (PathBuf::new(), "b".to_string(), Source::Tab("x\n".into(), at(1)))];
        let (entries, _) = plan_files(inputs, &r);

        let rows = rows_of(&entries);
        assert_eq!(rows.len(), 1 + 5_000 * 2 + 1 + 2);
        assert_eq!(rows[0], Row::File(0));
        assert_eq!((rows[1], rows[2]), (Row::Before(0, 0), Row::After(0, 0)));
        assert_eq!(rows[rows.len() - 3], Row::File(1));
    }
}
