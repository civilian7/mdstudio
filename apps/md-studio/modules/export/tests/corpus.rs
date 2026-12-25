//! 견고성 실행: 실제 .md 모음을 앱의 문서 처리 경로 전체(열기·저장 왕복 → 미리보기 → 구조 → 내보내기)에 태워
//! panic·멈춤·비정상적으로 느린 파일을 찾는다. 판정 시험이 아니라 **측정**이다(`#[ignore]`, 환경 변수가 없으면 바로 끝난다).
//!
//! 이 파일이 내보내기 모듈에 있는 까닭: 여러 모듈을 한꺼번에 부를 수 있으면서(문서·편집·구조·미리보기·내보내기) GPUI 를 끌어오지
//! 않는 가장 위 크레이트다. 앱 크레이트의 시험은 화면 툴킷까지 다시 빌드한다.
//!
//! 쓰는 법(릴리스로 — 디버그는 파싱이 몇 배 느리다):
//!
//! ```text
//! $env:MDSTUDIO_CORPUS = 'E:\works\PROJECTS'          # 폴더(아래를 모두 훑는다) 또는 파일 하나(재현)
//! $env:MDSTUDIO_CORPUS_OUT = 'D:\tmp\corpus'           # 결과 폴더(없으면 임시 폴더 아래 mdstudio-corpus)
//! cargo test --release -p md-studio-export --test corpus -- --ignored --nocapture
//! ```
//!
//! 고를 수 있는 것:
//! - `MDSTUDIO_CORPUS_SAMPLE=N` — 경로 해시로 1/N 만(결정적 표본). 기본 1(전부)
//! - `MDSTUDIO_CORPUS_JOBS=N` — 동시에 도는 파일 수. 기본은 CPU 절반
//! - `MDSTUDIO_CORPUS_DEADLINE_S=N` — 단계 하나의 기한(초). 기본 60. 넘으면 「멈춤」으로 적고 그 스레드는 버린다(누수 감수)
//! - `MDSTUDIO_CORPUS_STACK_KB=N` — 단계를 돌리는 스레드의 스택. 기본 1024(Windows 주 스레드와 같은 가장 작은 값)
//! - `MDSTUDIO_CORPUS_HEAVY=N` — PDF·DOCX 를 돌릴 비율의 분모. 기본 100(1%), 1 이면 전부, 0 이면 끔
//! - `MDSTUDIO_CORPUS_SKIP=목록 파일` — 한 줄에 경로 하나. 그 파일은 건너뛴다(프로세스를 죽인 파일)
//! - `MDSTUDIO_CORPUS_RESUME=1` — 결과 폴더의 `corpus-files.tsv` 에 이미 있는 파일은 건너뛰고 이어 적는다
//!
//! 결과(결과 폴더):
//! - `corpus-files.tsv` — 파일마다 한 줄: 경로, 바이트, 단계별 걸린 시간(µs; `P` = panic, `H` = 멈춤, `-` = 안 돌림)
//! - `corpus-events.tsv` — 일마다 한 줄: 종류, 단계, 갈래, 경로, 설명(panic·멈춤·느림·왕복 차이·자동 수정 이상 …)
//! - `corpus-summary.txt` — 위 둘을 모은 요약(이어 돌린 판까지 합친다)
//! - `corpus-progress-<n>.txt` — 일꾼 n 이 **지금** 돌리는 단계와 파일. 스택 넘침은 `catch_unwind` 로 못 잡고 프로세스가 죽는다 —
//!   죽은 뒤 이 파일들에 남은 경로가 용의자다. 하나씩 `MDSTUDIO_CORPUS=<파일>` 로 돌려 범인을 찾고 `MDSTUDIO_CORPUS_SKIP` 목록에
//!   적은 뒤 `MDSTUDIO_CORPUS_RESUME=1` 로 이어 돌린다.
//!
//! 원본 파일은 읽기만 한다. 저장 왕복은 결과 폴더의 `tmp` 아래에 쓰고 원본 바이트와 견준다.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use md_studio_document::{Document, Options};
use md_studio_preview::segment::SegmentIndex;

/// 단계 이름(TSV 열 차례).
const STAGES: [&str; 16] =
    ["열기", "저장왕복", "깊이검사", "파싱", "블록지도", "구간각주", "구간표", "구간계획", "실시간스캔", "소스색", "목차", "린트", "자동수정", "HTML", "PDF", "DOCX"];
/// 「느림」으로 적는 문턱.
const SLOW: Duration = Duration::from_secs(2);
/// 미리보기·실시간 미리보기가 한 화면으로 치는 줄 수(어림).
const ROWS: usize = 60;

/// 단계가 남기는 일(요약의 갈래별 셈).
struct Note {
    kind: &'static str,
    cat: String,
    detail: String,
}

fn note(kind: &'static str, cat: impl Into<String>, detail: impl Into<String>) -> Note {
    Note { kind, cat: cat.into(), detail: detail.into() }
}

thread_local! {
    /// 이 스레드의 마지막 panic(글 + 자리).
    static LAST_PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
    /// `safe::guard` 가 가둔 panic(앱은 죽지 않지만 결과가 비거나 대비책으로 간다).
    static CONTAINED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let line = format!("{} @ {at}", msg.replace(['\n', '\t', '\r'], " "));
        if md_studio_preview::safe::contained_panic() {
            CONTAINED.with(|c| c.borrow_mut().push(line));
        } else {
            LAST_PANIC.with(|c| *c.borrow_mut() = Some(line));
        }
    }));
}

type Job = Box<dyn FnOnce(&mut Vec<Note>) + Send>;

enum Outcome {
    Done(Duration, Vec<Note>),
    Panic(String, Vec<Note>),
    Hang,
}

/// 단계를 돌리는 스레드 하나. 기한을 넘기면 버리고 새로 만든다.
struct Runner {
    tx: Sender<Job>,
    rx: Receiver<Outcome>,
    stack: usize,
}

impl Runner {
    fn new(stack: usize) -> Self {
        let (tx, job_rx) = channel::<Job>();
        let (out_tx, rx) = channel::<Outcome>();
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn(move || {
                for job in job_rx {
                    let mut notes = Vec::new();
                    CONTAINED.with(|c| c.borrow_mut().clear());
                    LAST_PANIC.with(|c| *c.borrow_mut() = None);
                    let t = Instant::now();
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut notes)));
                    let took = t.elapsed();
                    notes.extend(CONTAINED.with(|c| std::mem::take(&mut *c.borrow_mut())).into_iter().map(|m| {
                        let cat = m.split(" @ ").next().unwrap_or("").chars().take(60).collect::<String>();
                        note("가둔panic", cat, m)
                    }));
                    let out = match r {
                        Ok(()) => Outcome::Done(took, notes),
                        Err(_) => Outcome::Panic(LAST_PANIC.with(|c| c.borrow_mut().take()).unwrap_or_default(), notes),
                    };
                    if out_tx.send(out).is_err() {
                        break;
                    }
                }
            })
            .expect("단계 스레드");
        Self { tx, rx, stack }
    }

    fn run(&mut self, deadline: Duration, job: Job) -> Outcome {
        if self.tx.send(job).is_err() {
            *self = Self::new(self.stack);
            return Outcome::Panic("단계 스레드가 죽어 있었다".into(), Vec::new());
        }
        match self.rx.recv_timeout(deadline) {
            Ok(o) => o,
            Err(RecvTimeoutError::Timeout) => {
                // 돌고 있는 스레드는 버린다(멈출 방법이 없다)
                *self = Self::new(self.stack);
                Outcome::Hang
            }
            Err(RecvTimeoutError::Disconnected) => {
                *self = Self::new(self.stack);
                Outcome::Panic("단계 스레드가 끊겼다".into(), Vec::new())
            }
        }
    }
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// 경로의 결정적 해시(FNV-1a, 소문자 — 표본이 판마다 같게).
fn path_hash(p: &Path) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in p.to_string_lossy().to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn collect(root: &Path) -> Vec<PathBuf> {
    if root.is_file() {
        return vec![root.to_path_buf()];
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !p.file_name().is_some_and(|f| f == "target" || f == ".git" || f == "node_modules") {
                    stack.push(p);
                }
            } else if ft.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md") || x.eq_ignore_ascii_case("markdown")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// 함께 쓰는 출력(줄마다 바로 쓴다 — 프로세스가 죽어도 남게).
struct Sink {
    files: Mutex<fs::File>,
    events: Mutex<fs::File>,
}

impl Sink {
    fn event(&self, kind: &str, stage: &str, cat: &str, path: &Path, detail: &str) {
        let line = format!("{kind}\t{stage}\t{}\t{}\t{}\n", clean(cat), path.display(), clean(detail));
        if let Ok(mut f) = self.events.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

fn clean(s: &str) -> String {
    let mut t: String = s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect();
    if t.len() > 400 {
        let cut = (0..=400).rev().find(|&i| t.is_char_boundary(i)).unwrap_or(0);
        t.truncate(cut);
        t.push('…');
    }
    t
}

/// 파일 하나의 단계들이 나눠 쓰는 것.
#[derive(Default)]
struct Shared {
    text: OnceLock<Arc<String>>,
    index: OnceLock<Arc<SegmentIndex>>,
}

struct Ctx {
    sink: Sink,
    deadline: Duration,
    heavy: usize,
    tmp: PathBuf,
    fonts: OnceLock<Option<md_studio_export::pdf::FontSet>>,
}

fn lines_of(text: &str) -> Vec<&str> {
    md_studio_editing::edits::line_spans(text).into_iter().map(|(r, _)| &text[r]).collect()
}

/// 자동 수정 한 판(앱 `run_autofix` 와 같은 차례): 찾기 → 고치기 → 편집 목록 → 적용. 돌려주는 것: (새 글, 고친 수).
fn fix_once(text: &str, dir: Option<&Path>) -> (String, usize) {
    use md_studio_editing::autofix::{Issue, auto_fix, detect};
    let lines = lines_of(text);
    let mut issues = detect(&lines);
    issues.extend(md_studio_structure::lint::report_with_files(text, dir, |p| p.exists()).into_iter().map(|r| Issue { rule: r.rule, line: r.line }));
    let result = auto_fix(&lines, &issues);
    if result.report.fixed == 0 {
        return (text.to_string(), 0);
    }
    let edits = md_studio_editing::edits::edits_from_lines(text, &result.lines);
    (md_studio_editing::edits::apply(text, &edits), result.report.fixed)
}

/// 둘째 판에서도 고쳐지는 규칙(규칙 하나씩 따로 돌려 본다).
fn refixed_rules(text: &str) -> Vec<&'static str> {
    use md_studio_editing::autofix::{Issue, RULES, auto_fix, detect};
    let lines = lines_of(text);
    let issues = detect(&lines);
    RULES
        .iter()
        .copied()
        .filter(|rule| {
            let only: Vec<Issue> = issues.iter().filter(|i| i.rule == *rule).cloned().collect();
            !only.is_empty() && auto_fix(&lines, &only).report.fixed > 0
        })
        .collect()
}

/// 저장 왕복: 열고 → 임시 파일에 저장하고 → 원본 바이트와 견준다. 다르면 까닭을 갈래로.
fn round_trip(path: &Path, tmp: &Path, notes: &mut Vec<Note>) {
    let Ok(orig) = fs::read(path) else { return };
    let opts = Options::default();
    let Ok(mut doc) = Document::open(path, &opts) else { return };
    let (damaged, converted, mixed, bom, crlf) = (doc.read_damaged(), doc.converted_from(), doc.mixed_eol(), doc.has_bom(), doc.used_crlf());
    if let Err(e) = doc.save_as(tmp, &opts) {
        notes.push(note("왕복", "저장 실패", e.to_string()));
        return;
    }
    let Ok(back) = fs::read(tmp) else {
        notes.push(note("왕복", "저장한 파일을 읽지 못함", ""));
        return;
    };
    if back == orig {
        return;
    }
    let lone_cr = orig.iter().enumerate().any(|(i, &c)| c == b'\r' && orig.get(i + 1) != Some(&b'\n'));
    // 까닭이 여럿이면 가장 센 것 하나로(손상 > 인코딩 변환 > 섞인 줄 끝 > 홀로 선 CR)
    let cat = if damaged {
        "손상(대체 문자로 굳음)".to_string()
    } else if let Some(enc) = converted {
        format!("인코딩 변환 {enc} → UTF-8")
    } else if mixed {
        "섞인 줄 끝 통일".to_string()
    } else if lone_cr {
        "홀로 선 CR → 줄 끝".to_string()
    } else {
        "기타".to_string()
    };
    let at = orig.iter().zip(&back).position(|(a, b)| a != b).unwrap_or(orig.len().min(back.len()));
    notes.push(note("왕복", cat, format!("원본 {}바이트 → {}바이트, 처음 다른 자리 {at}, BOM={bom} CRLF={crlf} 섞임={mixed}", orig.len(), back.len())));
}

/// 파일 하나를 모든 단계에 태운다. 돌려주는 것: 단계별 칸(TSV).
fn process(path: &Path, worker: usize, runner: &mut Runner, progress: &mut fs::File, ctx: &Arc<Ctx>) -> Vec<String> {
    let mut cells = vec!["-".to_string(); STAGES.len()];
    let shared = Arc::new(Shared::default());
    let dir = path.parent().map(Path::to_path_buf);
    let heavy = ctx.heavy > 0 && (path_hash(path) >> 32) as usize % ctx.heavy == 0;
    let tmp = ctx.tmp.join(format!("w{worker}.md"));
    let mut dead = false;

    let mut stage = |ix: usize, job: Job| {
        if dead {
            return;
        }
        let name = STAGES[ix];
        let _ = progress.seek(SeekFrom::Start(0));
        let line = format!("{name}\t{}\n", path.display());
        let _ = progress.write_all(line.as_bytes());
        let _ = progress.set_len(line.len() as u64);
        let (cell, notes) = match runner.run(ctx.deadline, job) {
            Outcome::Done(took, notes) => {
                if took >= SLOW {
                    ctx.sink.event("느림", name, "", path, &format!("{:.2}초", took.as_secs_f64()));
                }
                (took.as_micros().to_string(), notes)
            }
            Outcome::Panic(msg, notes) => {
                let cat = msg.split(" @ ").next().unwrap_or("").chars().take(60).collect::<String>();
                ctx.sink.event("panic", name, &cat, path, &msg);
                ("P".to_string(), notes)
            }
            Outcome::Hang => {
                ctx.sink.event("멈춤", name, "", path, &format!("{}초 넘김 — 이 파일의 남은 단계는 건너뜀", ctx.deadline.as_secs()));
                dead = true;
                ("H".to_string(), Vec::new())
            }
        };
        for n in notes {
            ctx.sink.event(n.kind, name, &n.cat, path, &n.detail);
        }
        cells[ix] = cell;
    };

    // ── 열기: 인코딩·손상·줄 끝 판정
    {
        let (p, s) = (path.to_path_buf(), shared.clone());
        stage(
            0,
            Box::new(move |notes| match Document::open(&p, &Options::default()) {
                Ok(doc) => {
                    if doc.read_damaged() {
                        notes.push(note("열기", "손상 판정", ""));
                    }
                    if let Some(enc) = doc.converted_from() {
                        notes.push(note("열기", format!("인코딩 {enc}"), ""));
                    }
                    if doc.mixed_eol() {
                        notes.push(note("열기", "섞인 줄 끝", ""));
                    }
                    if doc.text().contains('\0') {
                        notes.push(note("열기", "NUL 문자 있음", ""));
                    }
                    let _ = s.text.set(Arc::new(doc.text().to_string()));
                }
                Err(e) => notes.push(note("열기", "열기 실패", e.to_string())),
            }),
        );
    }
    let Some(text) = shared.text.get().cloned() else {
        drop(stage);
        return cells;
    };

    // ── 저장 왕복
    {
        let (p, t) = (path.to_path_buf(), tmp.clone());
        stage(1, Box::new(move |notes| round_trip(&p, &t, notes)));
    }

    // ── 미리보기 쪽
    {
        let t = text.clone();
        stage(
            2,
            Box::new(move |notes| {
                if md_studio_preview::depth::too_deep(&t) {
                    notes.push(note("깊이", "원문 보기로 떨어짐", ""));
                }
            }),
        );
        let t = text.clone();
        stage(
            3,
            Box::new(move |notes| {
                if md_studio_preview::safe::parse(&t).is_none() {
                    notes.push(note("파싱", "결과 없음", ""));
                }
            }),
        );
        let t = text.clone();
        stage(
            4,
            Box::new(move |_| {
                let (notes_, map) = md_studio_preview::build_side(&t);
                std::hint::black_box((notes_.len(), map.len()));
            }),
        );
        let (t, s) = (text.clone(), shared.clone());
        stage(
            6,
            Box::new(move |_| {
                let _ = s.index.set(Arc::new(SegmentIndex::new(&t)));
            }),
        );
    }
    if let Some(index) = shared.index.get().cloned() {
        // 큰 문서만 앱이 구간 각주로 간다(`view_window::wants_window`)
        if md_studio_preview::view_window::wants_window(&text) {
            let (t, i) = (text.clone(), index.clone());
            stage(
                5,
                Box::new(move |_| {
                    let mut cache = md_studio_preview::footnote::SegCache::new();
                    let cancel = AtomicBool::new(false);
                    let r = md_studio_preview::footnote::Footnotes::build_segmented(&t, &i, md_studio_preview::footnote::SEGMENT_BYTES, &mut cache, &cancel);
                    std::hint::black_box(r.map(|f| f.len()));
                }),
            );
        }
        let (t, i) = (text.clone(), index.clone());
        stage(
            7,
            Box::new(move |notes| {
                let top = i.line_count() / 2;
                let plan = md_studio_preview::view_window::plan_around(&t, &i, top, ROWS, md_studio_preview::view_window::DEFAULT_PX_PER_LINE);
                if md_studio_preview::safe::parse(&plan.text).is_none() {
                    notes.push(note("파싱", "구간 결과 없음", ""));
                }
            }),
        );
        let (t, i) = (text.clone(), index.clone());
        stage(
            8,
            Box::new(move |_| {
                let n = i.line_count();
                let top = n / 2;
                // 앱 `live_window::margin_for` 와 같은 값(화면 두 개 분량, 40~400)
                let seg = i.segment_for(top..(top + ROWS).min(n.max(top + 1)), (ROWS * 2).clamp(40, 400));
                let scan = md_studio_preview::segment::scan_segment(&t, &i, &seg);
                std::hint::black_box(scan.marks.len());
            }),
        );
    }
    {
        let t = text.clone();
        stage(
            9,
            Box::new(move |_| {
                std::hint::black_box(md_studio_preview::srccolor::color_spans(&t).len());
            }),
        );
    }

    // ── 구조
    {
        let t = text.clone();
        stage(
            10,
            Box::new(move |_| {
                std::hint::black_box(md_studio_structure::outline::grouped_outline_rows(&t).len());
            }),
        );
        let (t, d) = (text.clone(), dir.clone());
        stage(
            11,
            Box::new(move |_| {
                let lines = lines_of(&t);
                let a = md_studio_editing::autofix::detect(&lines).len();
                let b = md_studio_structure::lint::report_with_files(&t, d.as_deref(), |p| p.exists()).len();
                std::hint::black_box(a + b);
            }),
        );
        let (t, d) = (text.clone(), dir.clone());
        stage(
            12,
            Box::new(move |notes| {
                let (first, fixed) = fix_once(&t, d.as_deref());
                if fixed == 0 {
                    return;
                }
                if first == *t {
                    notes.push(note("자동수정", "고쳤다는데 글이 같음", format!("고친 수 {fixed}")));
                    return;
                }
                if !t.trim().is_empty() && first.trim().is_empty() {
                    notes.push(note("자동수정", "문서를 비움", ""));
                }
                if first.len() * 2 < t.len() {
                    notes.push(note("자동수정", "절반 넘게 줄어듦", format!("{} → {}바이트", t.len(), first.len())));
                }
                // 수렴: 한 번 더 돌려 또 바뀌면 센다(몇 판 만에 멎는지도)
                let (mut cur, mut again) = fix_once(&first, d.as_deref());
                if again == 0 {
                    return;
                }
                let rules = refixed_rules(&first).join("+");
                let mut passes = 2;
                while again > 0 && passes < 8 {
                    let (next, n) = fix_once(&cur, d.as_deref());
                    if n > 0 && next == cur {
                        break;
                    }
                    cur = next;
                    again = n;
                    passes += 1;
                }
                let tail = if again == 0 { format!("{passes}판째에 멎음") } else { format!("{passes}판에도 멎지 않음") };
                notes.push(note("자동수정", format!("수렴 안 함 {rules}"), tail));
            }),
        );
    }

    // ── 내보내기
    {
        let (t, d) = (text.clone(), dir.clone());
        stage(
            13,
            Box::new(move |notes| {
                let opts = md_studio_export::html::HtmlOptions { doc_dir: d, embed_images: true, lang: "ko".into(), ..Default::default() };
                let r = md_studio_export::html::file_html(&t, &opts);
                if !r.html.contains("</html>") {
                    notes.push(note("HTML", "껍데기가 끊김", ""));
                }
            }),
        );
    }
    if heavy {
        let (t, d, c) = (text.clone(), dir.clone(), ctx.clone());
        stage(
            14,
            Box::new(move |notes| {
                let Some(fonts) = c.fonts.get_or_init(md_studio_export::pdf::FontSet::system) else {
                    notes.push(note("PDF", "글꼴 없음", ""));
                    return;
                };
                let opts = md_studio_export::pdf::PdfOptions { doc_dir: d, ..Default::default() };
                match md_studio_export::pdf::render(&t, &opts, fonts) {
                    Ok(r) => {
                        std::hint::black_box(r.bytes.len());
                    }
                    Err(e) => notes.push(note("PDF", "실패", format!("{e:?}"))),
                }
            }),
        );
        let (t, d) = (text.clone(), dir.clone());
        stage(
            15,
            Box::new(move |notes| {
                let opts = md_studio_export::docx::DocxOptions { doc_dir: d, ..Default::default() };
                match md_studio_export::docx::render(&t, &opts) {
                    Ok(r) => {
                        std::hint::black_box(r.bytes.len());
                    }
                    Err(e) => notes.push(note("DOCX", "실패", e.to_string())),
                }
            }),
        );
    }
    drop(stage);
    cells
}

/// `corpus-files.tsv`·`corpus-events.tsv` 를 읽어 요약 글로.
fn summarize(out: &Path, header: &str) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(s, "{header}");
    let files = fs::read_to_string(out.join("corpus-files.tsv")).unwrap_or_default();
    struct St {
        ran: usize,
        panic: usize,
        hang: usize,
        slow: usize,
        total: u128,
        worst: (u128, String),
    }
    let mut st: Vec<St> = STAGES.iter().map(|_| St { ran: 0, panic: 0, hang: 0, slow: 0, total: 0, worst: (0, String::new()) }).collect();
    let (mut n, mut bytes) = (0usize, 0u64);
    for line in files.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 2 + STAGES.len() {
            continue;
        }
        n += 1;
        bytes += cols[1].parse::<u64>().unwrap_or(0);
        for (i, cell) in cols[2..2 + STAGES.len()].iter().enumerate() {
            match *cell {
                "-" => {}
                "P" => {
                    st[i].ran += 1;
                    st[i].panic += 1;
                }
                "H" => {
                    st[i].ran += 1;
                    st[i].hang += 1;
                }
                us => {
                    let us: u128 = us.parse().unwrap_or(0);
                    st[i].ran += 1;
                    st[i].total += us;
                    if us >= SLOW.as_micros() {
                        st[i].slow += 1;
                    }
                    if us > st[i].worst.0 {
                        st[i].worst = (us, cols[0].to_string());
                    }
                }
            }
        }
    }
    let _ = writeln!(s, "처리한 파일 {n}개, {:.1} MB\n", bytes as f64 / 1_048_576.0);
    let _ = writeln!(s, "단계\t돌린 수\tpanic\t멈춤\t2초 초과\t합계(초)\t가장 느린 시간(초)\t가장 느린 파일");
    for (i, name) in STAGES.iter().enumerate() {
        let t = &st[i];
        let _ = writeln!(s, "{name}\t{}\t{}\t{}\t{}\t{:.1}\t{:.3}\t{}", t.ran, t.panic, t.hang, t.slow, t.total as f64 / 1e6, t.worst.0 as f64 / 1e6, t.worst.1);
    }
    // 일: (종류, 단계, 갈래) 별 셈과 본보기 셋
    let events = fs::read_to_string(out.join("corpus-events.tsv")).unwrap_or_default();
    let mut groups: BTreeMap<(String, String, String), (usize, Vec<String>)> = BTreeMap::new();
    for line in events.lines().skip(1) {
        let c: Vec<&str> = line.splitn(5, '\t').collect();
        if c.len() < 5 {
            continue;
        }
        let e = groups.entry((c[0].to_string(), c[1].to_string(), c[2].to_string())).or_default();
        e.0 += 1;
        if e.1.len() < 3 {
            e.1.push(format!("{}  {}", c[3], c[4]));
        }
    }
    let _ = writeln!(s, "\n일(종류 / 단계 / 갈래 — 수, 본보기 셋까지)");
    for ((kind, stage, cat), (count, samples)) in &groups {
        let _ = writeln!(s, "{kind} / {stage} / {cat} — {count}");
        for x in samples {
            let _ = writeln!(s, "    {x}");
        }
    }
    s
}

#[test]
#[ignore]
fn corpus_robustness() {
    let Ok(root) = std::env::var("MDSTUDIO_CORPUS") else { return };
    let out = std::env::var("MDSTUDIO_CORPUS_OUT").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("mdstudio-corpus"));
    let tmp = out.join("tmp");
    fs::create_dir_all(&tmp).expect("결과 폴더");
    let sample = env_usize("MDSTUDIO_CORPUS_SAMPLE", 1).max(1);
    let jobs = env_usize("MDSTUDIO_CORPUS_JOBS", (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).max(1)).max(1);
    let deadline = Duration::from_secs(env_usize("MDSTUDIO_CORPUS_DEADLINE_S", 60) as u64);
    let stack = env_usize("MDSTUDIO_CORPUS_STACK_KB", 1024) * 1024;
    let heavy = env_usize("MDSTUDIO_CORPUS_HEAVY", 100);
    let resume = std::env::var("MDSTUDIO_CORPUS_RESUME").is_ok_and(|v| v == "1");

    let mut skip: HashSet<String> = HashSet::new();
    if let Ok(list) = std::env::var("MDSTUDIO_CORPUS_SKIP") {
        skip.extend(fs::read_to_string(&list).unwrap_or_default().lines().map(|l| l.trim().trim_start_matches('\u{feff}').to_lowercase()).filter(|l| !l.is_empty()));
    }
    let listed = skip.len();
    let files_path = out.join("corpus-files.tsv");
    if resume {
        skip.extend(fs::read_to_string(&files_path).unwrap_or_default().lines().skip(1).filter_map(|l| l.split('\t').next()).map(str::to_lowercase));
    }

    let walk = Instant::now();
    let all = collect(Path::new(&root));
    let found = all.len();
    let todo: Vec<PathBuf> =
        all.into_iter().filter(|p| (path_hash(p) & 0xffff_ffff) as usize % sample == 0).filter(|p| !skip.contains(&p.display().to_string().to_lowercase())).collect();
    println!("찾은 .md {found}개({:.1}초), 돌릴 것 {}개(표본 1/{sample}, 건너뜀 목록 {listed}줄, 이어 돌리기 {resume}), 일꾼 {jobs}", walk.elapsed().as_secs_f64(), todo.len());

    let open = |p: &Path, head: &str| {
        let fresh = !resume || !p.exists();
        if fresh {
            fs::write(p, head).expect("결과 파일 머리");
        }
        fs::OpenOptions::new().append(true).open(p).expect("결과 파일")
    };
    let files_head = format!("경로\t바이트\t{}\n", STAGES.join("\t"));
    let ctx = Arc::new(Ctx {
        sink: Sink { files: Mutex::new(open(&files_path, &files_head)), events: Mutex::new(open(&out.join("corpus-events.tsv"), "종류\t단계\t갈래\t경로\t설명\n")) },
        deadline,
        heavy,
        tmp,
        fonts: OnceLock::new(),
    });
    install_panic_hook();

    let todo = Arc::new(todo);
    let next = Arc::new(AtomicUsize::new(0));
    let started = Instant::now();
    let workers: Vec<_> = (0..jobs)
        .map(|w| {
            let (todo, next, ctx, out) = (todo.clone(), next.clone(), ctx.clone(), out.clone());
            std::thread::spawn(move || {
                let mut runner = Runner::new(stack);
                let mut progress = fs::OpenOptions::new().create(true).write(true).truncate(true).open(out.join(format!("corpus-progress-{w}.txt"))).expect("진행 파일");
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = todo.get(i) else { break };
                    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                    let cells = process(path, w, &mut runner, &mut progress, &ctx);
                    let line = format!("{}\t{size}\t{}\n", path.display(), cells.join("\t"));
                    if let Ok(mut f) = ctx.sink.files.lock() {
                        let _ = f.write_all(line.as_bytes());
                    }
                    if (i + 1) % 5000 == 0 {
                        println!("{} / {} ({:.0}초)", i + 1, todo.len(), started.elapsed().as_secs_f64());
                    }
                }
                // 끝까지 갔다 — 용의자 없음
                let _ = progress.set_len(0);
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    let took = started.elapsed();
    let header = format!(
        "MDStudio 코퍼스 견고성 실행(실측)\n코퍼스 {root}\n찾은 .md {found}개, 이번 판에 돌린 것 {}개(표본 1/{sample}), 일꾼 {jobs}, 걸린 시간 {:.0}초, 단계 기한 {}초, 단계 스택 {}KB, PDF·DOCX 1/{heavy}\n",
        todo.len(),
        took.as_secs_f64(),
        deadline.as_secs(),
        stack / 1024
    );
    let summary = summarize(&out, &header);
    fs::write(out.join("corpus-summary.txt"), &summary).expect("요약 쓰기");
    println!("{summary}");
}
