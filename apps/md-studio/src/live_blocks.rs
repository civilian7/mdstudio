//! 실시간 미리보기의 소스 편집기 안 위젯(7차 D, 원본 `LumiMD.LivePreview`·`LiveScan`·`LiveTable`): 보기 > 편집기 표시 >
//! 실시간 미리보기를 켜면 늘(원본과 같이 — 따로 끄는 `[display] live_preview_blocks` 는 2026-11-08 없앴다).
//!
//! - 자리는 `md_studio_preview::liveblock`(툴킷 독립, 미리보기와 같은 파서). 자리마다 포크 편집기 블록(`EditorBlock`)을 둔다:
//!   - **제목**(1~6단계, 원본 `MdLiveHeadingScale` 1.6·1.45·1.3·1.18·1.08·1.0): 원문 줄을 **덮지 않고** 포크 **글자 배율**
//!     (`with_text_scale`)로 키운다 — 줄 높이 = 글꼴 크기만큼, 표기 `#` 는 감추기(`live_preview.rs`)가 맡고 안쪽 굵게·링크 꾸밈은
//!     그대로 보인다(예전에는 덮어 그린 큰 글씨가 꾸밈을 잃었다). 캐럿이 와도 줄 높이가 그대로라 아래 줄이 흔들리지 않는다(원본 결정).
//!     긴 제목도 배율을 건다(9차 H: 포크가 배율 줄을 `너비 ÷ 배율`로 끊는다 — 예전 48칸 상한은 없앴다). setext 제목은 글 줄에 배율,
//!     밑줄(`===`·`---`) 줄은 덮어 가는 선 하나로.
//!   - **수평선**(`---`·`***`·`___`, 2026-11-06): 원문 줄을 덮고 가운데 1px 선(원본 `RULE_HEIGHT_96`). 캐럿이 오면 원문.
//!   - **표**: 원문 줄을 덮고 칸 격자로 그린다(머리글은 머리 줄 + 구분 줄 두 줄 높이, 열 정렬·폭은 칸 글 길이 비율).
//!   - **블록 수식**: RaTeX 그림(미리보기와 같은 엔진, 배경에서 굽는다). 그림 높이만큼(8차 E: 줄 단위로 올리지 않고 화소 그대로) 빈 칸을 두어, 캐럿이 밖이면 원문 +
//!     빈 칸 전체에 그림을, 캐럿이 안이면 원문 아래 빈 칸에 그림(보면서 고치기)을 그린다.
//!   - **그림**(`![](…)` 한 줄): 원문은 덮지 않고 아래 빈 칸 여섯 줄에 그림(문서 폴더 안 로컬 파일만 — 미리보기와 같은 규칙).
//! - 캐럿·선택·IME 가 닿은 위젯은 포크가 같은 프레임에 원문을 드러낸다. 위젯 누르기 = 그 줄로 캐럿.
//! - (8차 E) **문장 속 수식** `$…$`: 원문 범위를 그림 폭만큼의 줄 안 칸으로 바꾸고(포크 `InlineBox` — 표시만, 기록·값 그대로) 그 칸에
//!   RaTeX 그림(행 높이에 맞춰 줄임)을 그린다. 캐럿·선택이 닿은 줄은 원문. 칸 누르기는 그 줄로(캐럿이 범위 가장자리 → 원문).
//! - (8차 E) **표 위젯 안에서 칸 바로 고치기**: 칸을 누르면 그 칸 자리에 입력란이 뜨고(글 전체 선택), Enter·초점이 떠나면 원문 표 줄의
//!   그 칸만 다시 쓴다(`md_studio_insert::table::rewrite_cell` — 다른 칸·테두리 그대로, 실행 취소 한 번). 고치는 사이 그 줄이 바뀌었으면
//!   쓰지 않는다. 읽기 전용 문서는 예전처럼 원문 줄로 캐럿.
//! - (2026-11-06) **다이어그램 울타리**(```` ```mermaid ````·```` ```dot ````)·```` ```math ````: 미리보기 창과 같은 엔진
//!   (`md_studio_render::diagram_png`·`math_png`)으로 **배경에서** 굽고, 다 구우면 블록 수식처럼 울타리 줄까지 덮어 그림을 그린다
//!   (「코드 편집」 상태면 원문 + 아래 빈 칸에 그림). 굽는 중·실패면 원문을 그대로 두고 아래 한 줄에 「그리는 중…」·오류 문구.
//! - (2026-11-12) **다이어그램·블록 수식은 늘 그림만**: 다 구운 블록은 붙박은 덮개(포크 `pinned`)라 캐럿이 와도 원문이 보이지
//!   않는다. 코드는 「코드 편집」 상태일 때만 드러난다 — 그림 두 번 누르기, 또는 캐럿이 블록 안에 있는 채 글이 바뀌었을 때(치는 중),
//!   또는 밀어낼 줄이 없을 때. 글 변경 없이 캐럿이 들어오면(화살표·한 번 누르기) 블록을 건너뛴 반대편으로 민다([`guard_caret`]).
//!   캐럿이 블록 밖으로 나가면 편집 상태가 끝난다.
//!   그림 기억은 수식과 함께 [`PIC_CACHE_MAX`] 개까지(넘으면 먼저 구운 것부터 버린다).
//! - (2026-11-08) **표 도구 단추**(원본 `TMdLivePreview.PaintTableZone`·`PaintBlockButtons`): 마우스가 표 위에 있을 때만 표 오른쪽
//!   위·머리글 행 높이에 아이콘 단추 줄(2026-11-08 사용자 「표 영역 위에」 — 원본은 편집기 오른쪽 끝, 표에서 단추로 가는 동안 사라졌다) — [표 맞추기] [TSV 복사] [이미지로 복사] [표 편집](읽기 전용이면 맞추기·편집 없음), 단추 줄 뒤에
//!   바탕 한 겹(머리글 글자와 겹쳐 읽히지 않게). 툴팁은 셸 명령과 같다. 누르면 캐럿을 표 머리글 줄로 옮기고 그 셸 명령을 부른다(원본
//!   `IMdLiveHost.LiveTableCommand` — 표 명령은 캐럿이 있는 표에 걸린다). 이미지로 복사는 미리보기 표와 같은 그리개(`preview_table.rs`).
//! - 구간 파싱: 위젯 자리도 화면에 보이는 줄 둘레만 배경에서 파싱한 결과(`live_window.rs`)를 쓴다 — 예전 512 KiB 상한이 없다.
//!   보이는 구간 밖에서 위젯이 생기거나 없어지면 스크롤 막대 길이가 바뀔 수 있다(포크 `set_blocks` 가 보이는 첫 줄을 붙잡는다).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::input::{BlockContext, BlockRenderer, EditorBlock, InlineBox, RopeExt as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{self, EditorState, Input, InputEvent, InputState};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use md_studio_insert::table::{Align, Table};
use md_studio_preview::liveblock::LiveKind;

use crate::area::AreaHandle;
use crate::live_window::Status;

const DEBOUNCE: Duration = Duration::from_millis(150);
/// 그림 높이 상한(논리 px — 원래 비율 그대로, 넘으면 줄인다).
const IMAGE_MAX_H: f32 = 360.0;
/// 그림 줄 블록 상한(한 번 계산에 — 구간 파싱이라 화면 둘레만 센다). 넘는 그림 줄은 그리지 않는다.
const MAX_IMAGE_BLOCKS: usize = 48;
/// 크기를 재 볼 그림 파일 상한(바이트) — 넘으면 「열지 못함」.
const IMAGE_MAX_BYTES: u64 = 64 * 1024 * 1024;
/// 그림 화소 상한(가로 × 세로) — 넘으면 「열지 못함」(디코드 메모리 예산).
const IMAGE_MAX_PIXELS: u64 = 40_000_000;
/// 크기 기억 상한(경로 수).
const IMG_CACHE_MAX: usize = 512;
/// 수식 그림 높이 상한(논리 px — 넘으면 비율 지켜 줄인다).
const MATH_MAX_H: f32 = 240.0;
/// 수식 굽는 글자 크기.
const MATH_FONT_PX: f32 = 18.0;
/// 문장 속 수식 그림이 행 높이에서 차지하는 비율(넘치면 줄인다).
const INLINE_MATH_FILL: f32 = 0.95;

/// 그릴 위젯 하나(블록 표지 → 내용).
#[derive(Clone)]
enum Item {
    /// setext 제목 밑줄 줄(덮어 가는 선 하나 — 1단계는 진하게).
    SetextRule(u8),
    /// 수평선 줄(`---`, 4단계 — 덮어 가는 선 하나).
    Rule,
    /// 표: 보일 칸 글(표기를 감춘 — 원본 `MdLiveTableCellText`, 칸 고치기·표 명령은 원문 줄을 다시 읽는다), 첫 줄 앞 컨테이너 표식
    /// 길이(9차 G: 목록·인용 안 표), 배치(칸 단위), 한 칸 폭(px).
    Table(Rc<TableShown>),
    Math(u64),
    /// 다이어그램 그림(그림 기억 열쇠).
    Diagram(u64),
    /// 굽는 중(`None`)·실패 문구 — 아래 빈 칸 한 줄.
    Note(Option<String>),
    /// 코드 블록 여는 울타리 줄 덮개(언어 꼬리표 + 마우스를 올리면 [복사]): 언어, 안쪽 글.
    CodeHead(String, String),
    /// 한 줄 그림들(원래 비율, 최대 높이 [`IMAGE_MAX_H`]).
    Images(Vec<Pic>),
}

/// 표 위젯 하나를 그릴 재료([`Item::Table`]).
struct TableShown {
    shown: Table,
    indent: usize,
    layout: md_studio_preview::livetable::TableLayout,
    cell_w: f32,
    /// 열 폭(px) — 행 높이(접힌 줄 수)를 이 폭으로 쟀다. 그릴 때도 이 폭을 쓴다(쓸 폭을 넘을 때만 줄인다).
    widths: Vec<f32>,
}

/// 열 폭(px). 제 폭 = 열의 가장 긴 칸 글(칸 수, 1~58) × 글자 폭 + 실제 안쪽 여백·괘선(예전에는 여백을 「2칸」으로만 셈해 실제
/// 여백보다 좁아 마지막 글자 하나가 다음 줄로 넘어갔다 — 2026-11-12). 쓸 폭(`room`)을 넘으면 **넓은 열부터** 같은 폭으로 깎되 열의
/// 가장 긴 낱말 폭 아래로는 줄이지 않는다(2026-12-09 — 예전에는 모든 열을 같은 비율로 줄여 좁은 열의 짧은 낱말까지 「불필 / 요」로
/// 끊겼다). 낱말 폭 합으로도 넘치면 그때만 낱말 폭을 비율대로 줄인다.
fn table_widths(shown: &Table, cell_w: f32, room: f32) -> Vec<f32> {
    use md_studio_preview::livetable::text_cells;
    let extra = TABLE_CELL_PAD * 2. + 3.;
    let cols = shown.rows.iter().map(Vec::len).max().unwrap_or(0);
    let column = |c: usize| shown.rows.iter().filter_map(move |r| r.get(c)).map(|s| s.trim());
    let natural: Vec<f32> = (0..cols)
        .map(|c| column(c).flat_map(str::lines).map(text_cells).max().unwrap_or(0).clamp(1, 58) as f32 * cell_w + extra)
        .collect();
    let floor: Vec<f32> = (0..cols)
        .map(|c| {
            let word = column(c).flat_map(str::split_whitespace).map(text_cells).max().unwrap_or(0).max(1);
            (word as f32 * cell_w + extra).min(natural[c])
        })
        .collect();
    fit_widths(&natural, &floor, room.max(40.))
}

/// 제 폭(`natural`)의 합이 `room` 을 넘으면 넓은 열부터 같은 상한으로 깎는다(열마다 `floor` 아래로는 아니다). 바닥 합으로도 넘치면
/// 바닥 폭을 비율대로 줄인다.
fn fit_widths(natural: &[f32], floor: &[f32], room: f32) -> Vec<f32> {
    let sum = |v: &[f32]| v.iter().sum::<f32>();
    if sum(natural) <= room {
        return natural.to_vec();
    }
    if sum(floor) >= room {
        let k = room / sum(floor).max(1.);
        return floor.iter().map(|w| w * k).collect();
    }
    // 상한 `cap` 을 찾는다: Σ min(제 폭, max(바닥, cap)) = room (cap 이 오르면 합이 는다)
    let at = |cap: f32| natural.iter().zip(floor).map(|(n, f)| n.min(f.max(cap))).collect::<Vec<_>>();
    let (mut lo, mut hi) = (0f32, natural.iter().copied().fold(0., f32::max));
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if sum(&at(mid)) > room { hi = mid } else { lo = mid }
    }
    at(lo)
}

/// 글꼴을 모를 때(처음 그리기 전) 행마다 접힌 줄 수 어림: 칸 글 칸 수 ÷ 열의 글 칸 수.
fn estimated_rows(shown: &Table, widths: &[f32], cell_w: f32) -> Vec<usize> {
    use md_studio_preview::livetable::text_cells;
    shown
        .rows
        .iter()
        .map(|cells| {
            widths
                .iter()
                .enumerate()
                .map(|(c, w)| {
                    let room = (((w - TABLE_CELL_PAD * 2. - 3.) / cell_w.max(1.)).floor() as usize).max(1);
                    cells.get(c).map_or(1, |s| s.trim().lines().map(|l| text_cells(l).div_ceil(room).max(1)).sum::<usize>().max(1))
                })
                .max()
                .unwrap_or(1)
                .clamp(1, md_studio_preview::livetable::MAX_ROW_LINES)
        })
        .collect()
}

/// 행마다 접힌 줄 수를 실제 글꼴로 잰다(2026-12-09 사용자: 「표 칸 글이 접히면 전체가 보이지 않는다」). 예전 행 높이는 글 칸 수 ÷ 열
/// 칸 수 어림이었는데, (1) 표가 쓸 폭보다 넓어 열 폭을 비율대로 줄이면 줄 수를 다시 세지 않았고 (2) GPUI 는 낱말 단위로 접어 어림보다
/// 줄이 많아질 수 있어 아래 줄이 칸 밖으로 잘렸다. 칸 글 폭 = 열 폭 − 좌우 여백 − 오른쪽 괘선 1px, 머리글은 굵게(그리기와 같음).
/// 글자 크기는 마지막으로 그린 크기([`Slot::table_text`]) — 모르면 어림 그대로 두고 그릴 때 다시 둔다.
fn measured_rows(shown: &Table, widths: &[f32], family: &SharedString, text_size: Pixels, cx: &App) -> Vec<usize> {
    let ts = cx.text_system().clone();
    let mut wrappers: [Option<gpui::LineWrapperHandle>; 2] = [None, None];
    shown
        .rows
        .iter()
        .enumerate()
        .map(|(r, cells)| {
            let header = r == 0;
            let wrapper = wrappers[header as usize].get_or_insert_with(|| {
                let mut f = font(family.clone());
                if header {
                    f.weight = FontWeight::SEMIBOLD;
                }
                ts.line_wrapper(f, text_size)
            });
            widths
                .iter()
                .enumerate()
                .map(|(c, w)| {
                    let text = cells.get(c).map_or("", String::as_str);
                    let wrap = px((w - TABLE_CELL_PAD * 2. - 1.).max(1.));
                    text.split('\n')
                        .map(|line| {
                            let frags = [gpui::LineFragment::text(line)];
                            1 + wrapper.wrap_line(&frags, wrap, gpui::IndentAdjustment::SameIndent).count()
                        })
                        .sum::<usize>()
                })
                .max()
                .unwrap_or(1)
                .clamp(1, md_studio_preview::livetable::MAX_ROW_LINES)
        })
        .collect()
}

/// 표 위젯 치수(원본 `TMdLivePreview` 상수, 96DPI 논리 px): 위아래 여백 · 행 위아래 여백 합 · 칸 좌우 여백.
const TABLE_MARGIN: f32 = 8.0;
const TABLE_ROW_PAD: f32 = 12.0;
const TABLE_CELL_PAD: f32 = 8.0;

/// 표 위젯 높이(px): 행마다 (접힌 줄 수 × 줄 높이 + 행 여백) + 위아래 여백(원본 `TableRange`·`TableRowHeights`).
fn table_height(layout: &md_studio_preview::livetable::TableLayout, line_height: f32) -> f32 {
    layout.rows.iter().map(|n| *n as f32 * line_height + TABLE_ROW_PAD).sum::<f32>() + 2.0 * TABLE_MARGIN
}

#[derive(Clone)]
enum MathPic {
    Ready(Arc<Image>, f32, f32),
    /// 굽지 못했다(엔진 문구).
    Failed(String),
}

/// 그림 기억 상한(수식·다이어그램 합). 넘으면 먼저 구운 것부터 버린다(다시 보이면 다시 굽는다).
pub(crate) const PIC_CACHE_MAX: usize = 256;
/// 다이어그램 그림 높이 상한(논리 px — 넘으면 비율 지켜 줄인다).
const DIAGRAM_MAX_H: f32 = 480.0;

/// 수식·다이어그램 그림 기억(글 + 색 → 그림). 탭을 오가도 다시 굽지 않는다.
#[derive(Default)]
struct MathCache {
    pics: HashMap<u64, MathPic>,
    /// 넣은 차례(상한을 넘으면 앞에서 버린다).
    order: std::collections::VecDeque<u64>,
    pending: HashSet<u64>,
    /// 그림이 들어올 때마다 오른다(블록 다시 계산 열쇠 — 상한에 닿아 개수가 그대로여도 바뀐다).
    version: u64,
}

impl MathCache {
    fn insert(&mut self, key: u64, pic: MathPic) {
        self.version += 1;
        if self.pics.insert(key, pic).is_none() {
            self.order.push_back(key);
        }
        while self.pics.len() > PIC_CACHE_MAX {
            let Some(old) = self.order.pop_front() else { break };
            self.pics.remove(&old);
        }
    }
}

impl Global for MathCache {}

struct Slot {
    editor: WeakEntity<EditorState>,
    items: Rc<RefCell<HashMap<u64, Item>>>,
    /// 코드 블록(여는 줄 ~ 닫는 줄, 덮개 블록 표지) — 마우스가 블록 어디에 있든 [복사]를 띄운다(원본 `FHotFence`).
    fences: Vec<(std::ops::Range<usize>, u64)>,
    /// (구간 결과 번호, 켜짐, 수식 기억 수, 줄 높이) — 같으면 블록을 다시 계산하지 않는다.
    last: Option<(u64, bool, usize, u32, Option<usize>)>,
    pending: Option<Task<()>>,
    /// (2026-11-12) 다이어그램·블록 수식의 「코드 편집」 상태: 그 블록의 덮는 줄(포크 블록 줄 — 편집을 따라간다). `None` 이면
    /// 그림을 다 구운 블록은 늘 그림만 보인다(캐럿이 와도 덮은 채 — [`guard_caret`] 이 캐럿을 블록 밖으로 민다).
    editing: Option<std::ops::Range<usize>>,
    /// 직전에 본 캐럿(바이트 위치) — 캐럿이 블록 안으로 들어왔을 때 어느 쪽에서 왔는지 본다.
    prev_cursor: Option<usize>,
    /// 직전에 본 글 판(`text_revision`).
    prev_rev: Option<u64>,
    /// 마지막으로 글이 바뀐 때의 (글 판, 캐럿) — 그 뒤 캐럿이 그대로인 채 그 자리에 그림 블록이 생기면(치던 울타리를 닫았다)
    /// 치던 중으로 본다.
    typed: Option<(u64, usize)>,
    /// 표 칸 글자 크기(마지막으로 그린 편집기 글자 크기) — 표 행 높이를 실제 글꼴로 잴 때 쓴다. 모르면(처음) 글 칸 수로 어림하고,
    /// 그릴 때 알게 되면 다시 둔다([`renderer`]).
    table_text: Option<Pixels>,
    _sub: Subscription,
    _release: Subscription,
}

#[derive(Default)]
struct Slots(HashMap<EntityId, Slot>);

impl Global for Slots {}

/// 표·수식·그림·제목 위젯이 켜져 있는가 — 원본처럼 실시간 미리보기를 켜면 늘(2026-11-08 따로 끄는 설정을 없앴다).
pub(crate) fn blocks_on(cx: &App) -> bool {
    crate::live_preview::enabled(cx)
}

fn hash_of(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// 새 편집기에 단다(`tab.rs make_editor` 에서 한 번, `live_preview::attach` 옆). `owner` = 편집기를 가진 탭.
pub(crate) fn attach(editor: &Entity<EditorState>, owner: Option<EntityId>, cx: &mut App) {
    let id = editor.entity_id();
    if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
        return;
    }
    let weak = editor.downgrade();
    // 캐럿 지키기는 바로(디바운스 없이 — 캐럿이 덮인 그림 안에 머무는 순간이 없게), 블록 다시 두기는 미뤄서
    let sub = cx.observe(editor, move |_, cx| {
        guard_caret(&weak, cx);
        schedule(weak.clone(), cx);
    });
    let release = cx.observe_release(editor, move |_, cx| {
        if cx.try_global::<Slots>().is_some_and(|s| s.0.contains_key(&id)) {
            cx.default_global::<Slots>().0.remove(&id);
        }
    });
    let slot = Slot {
        editor: editor.downgrade(),
        items: Rc::default(),
        fences: Vec::new(),
        last: None,
        pending: None,
        editing: None,
        prev_cursor: None,
        prev_rev: None,
        typed: None,
        table_text: None,
        _sub: sub,
        _release: release,
    };
    cx.default_global::<Slots>().0.insert(id, slot);
    crate::live_window::attach(editor, owner, cx);
    schedule(editor.downgrade(), cx);
}

/// 구간 결과가 새로 나왔다(`live_window`): 바로 다시 둔다.
pub(crate) fn on_scan(editor: &WeakEntity<EditorState>, cx: &mut App) {
    refresh_blocks(editor, cx);
}

fn schedule(editor: WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    // 꺼져 있고 이미 비웠으면(마지막 키가 「꺼짐」) 아무 일 없음 — 편집기 알림마다 타이머를 걸지 않는다
    let off = !blocks_on(cx) || !crate::live_window::on_for(id, cx);
    if off && cx.try_global::<Slots>().and_then(|s| s.0.get(&id)).is_some_and(|s| s.last.is_some_and(|k| !k.1)) {
        return;
    }
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(DEBOUNCE).await;
        let _ = cx.update(|cx| refresh_blocks(&editor, cx));
    });
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.pending = Some(task);
    }
}

/// 이 편집기 문서의 폴더(그림 주소 기준, 저장 안 한 문서는 `None`).
fn doc_dir(e: &Entity<EditorState>, cx: &App) -> Option<PathBuf> {
    AreaHandle::get(cx)
        .and_then(|a| a.read(cx).tabs().iter().find(|t| t.read(cx).editor() == e || t.read(cx).primary_editor() == e).cloned())
        .and_then(|t| t.read(cx).path().and_then(Path::parent).map(Path::to_path_buf))
}

fn math_key(tex: &str, color: [u8; 3]) -> u64 {
    hash_of(&format!("{tex}\u{1}{color:?}"))
}

fn rgb(color: Hsla) -> [u8; 3] {
    let c = Rgba::from(color);
    [(c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8]
}

/// 수식 그림 하나를 배경에서 굽는다(다 되면 그 편집기를 다시 계산 — 빈 칸 줄 수가 그림 높이를 따른다).
fn request_math(key: u64, tex: String, color: [u8; 3], display: bool, editor: WeakEntity<EditorState>, cx: &mut App) {
    let opts = md_studio_render::MathOptions { font_px: MATH_FONT_PX, display, color, scale: 2.0 };
    request_pic(key, move || md_studio_render::math_png(&tex, &opts), editor, cx);
}

/// 다이어그램 그림 하나를 배경에서 굽는다(미리보기 창과 같은 엔진·옵션).
fn request_diagram(key: u64, kind: md_studio_render::DiagramKind, source: String, dark: bool, editor: WeakEntity<EditorState>, cx: &mut App) {
    let opts = md_studio_render::DiagramOptions { dark, scale: 2.0, ..Default::default() };
    request_pic(key, move || md_studio_render::diagram_png(kind, &source, &opts), editor, cx);
}

/// 그림 하나를 배경 스레드에서 굽는다(이미 있거나 굽는 중이면 아무 일 없음). 다 되면 그 편집기를 다시 계산한다.
fn request_pic(
    key: u64,
    job: impl FnOnce() -> Result<md_studio_render::Picture, md_studio_render::RenderError> + Send + 'static,
    editor: WeakEntity<EditorState>,
    cx: &mut App,
) {
    let cache = cx.default_global::<MathCache>();
    if cache.pics.contains_key(&key) || !cache.pending.insert(key) {
        return;
    }
    cx.spawn(async move |cx| {
        let out = cx.background_spawn(async move { job() }).await;
        let _ = cx.update(|cx| {
            let pic = match out {
                Ok(p) => MathPic::Ready(Arc::new(Image::from_bytes(ImageFormat::Png, p.png)), p.width, p.height),
                Err(e) => MathPic::Failed(e.to_string()),
            };
            let c = cx.default_global::<MathCache>();
            c.pending.remove(&key);
            c.insert(key, pic);
            refresh_blocks(&editor, cx);
        });
    })
    .detach();
}

/// 다이어그램 그림 상태: `Ok((그림 폭, 높이))`·`Err(None)` 굽는 중·`Err(Some(문구))` 실패.
fn diagram_state(key: u64, cx: &App) -> Result<(f32, f32), Option<String>> {
    match cx.try_global::<MathCache>().and_then(|c| c.pics.get(&key)) {
        Some(MathPic::Ready(_, w, h)) => Ok((*w, *h)),
        Some(MathPic::Failed(m)) => Err(Some(m.clone())),
        None => Err(None),
    }
}

/// (2026-11-19) 그림을 높이 상한·글 영역 폭(`avail_w`) 안에 맞춘 배율 — 그리기([`math_el`]·[`diagram_el`])와 블록 높이가 같은 값을
/// 쓴다. 예전 블록 높이는 폭을 보지 않아 폭에 맞춰 줄여 그린 그림 위아래에 빈 띠가 남았다(docs/99 3번).
fn pic_fit(w: f32, h: f32, max_h: f32, avail_w: f32) -> f32 {
    (max_h / h.max(1.0)).min(avail_w / w.max(1.0)).min(1.0).max(0.05)
}

/// 그림 블록 높이(줄 단위 소수): 맞춘 그림 높이 + 위아래 여백 4px.
fn pic_lines(w: f32, h: f32, max_h: f32, avail_w: f32, line_height: f32) -> f32 {
    (h * pic_fit(w, h, max_h, avail_w) + 8.0) / line_height.max(1.0)
}

/// 수식 그림 블록 높이(줄 단위 소수 — 폭·높이 상한에 맞춘 그림 높이, 아직 없으면 0 — 다 구우면 다시 계산).
fn math_extra(key: u64, line_height: f32, avail_w: f32, cx: &App) -> f32 {
    match cx.try_global::<MathCache>().and_then(|c| c.pics.get(&key)) {
        Some(MathPic::Ready(_, w, h)) => pic_lines(*w, *h, MATH_MAX_H, avail_w, line_height),
        _ => 0.0,
    }
}

/// 제목 단계별 글자 배율(원본 `MdLiveHeadingScale`: 옵시디언 기본 테마에 가깝게 반올림, 6단계는 본문 크기).
pub(crate) fn heading_scale(level: u8) -> f32 {
    match level {
        1 => 1.6,
        2 => 1.45,
        3 => 1.3,
        4 => 1.18,
        5 => 1.08,
        _ => 1.0,
    }
}

/// 편집기 하나의 블록을 다시 둔다(꺼져 있으면 비운다).
fn refresh_blocks(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    // 위젯이 꺼졌으면 구간 결과를 묻지도 않는다(꾸밈 쪽이 따로 묻는다)
    let ws = if blocks_on(cx) {
        match crate::live_window::status(&e, cx) {
            Status::Ready(ws) => Some(ws),
            // 지금 글 판의 결과를 기다리는 중: 있는 블록을 그대로 둔다(포크가 편집을 따라 옮긴다)
            Status::Pending => return,
            Status::Off => None,
        }
    } else {
        None
    };
    let on = ws.is_some();
    // 캐럿·스크롤 알림마다 다시 두지 않는다: 구간 결과 번호로 키를 만든다
    let generation = ws.as_ref().map_or(0, |w| w.generation);
    let geom = e.read(cx).text_geometry();
    let line_height = geom.as_ref().map_or(20.0, |g| f32::from(g.line_height));
    // 글 영역 폭(표 칸 접기·그림 맞추기) — 칸 수와 화소
    let avail_px = geom.as_ref().map_or(640.0, |g| f32::from(g.viewport.right() - g.gutter_right) - 8.0).max(80.0);
    let avail_cells = geom.as_ref().map_or(80, |g| (avail_px / f32::from(g.cell_width).max(1.0)).floor() as usize).max(8);
    let math_count = cx.try_global::<MathCache>().map_or(0, |c| c.version as usize) + cx.try_global::<ImgCache>().map_or(0, |c| c.version as usize);
    // 「코드 편집」 상태인 수식·다이어그램 블록(첫 줄 — 2026-11-12, 예전에는 캐럿·선택이 닿은 블록): 그 블록만 덮개를 드러내고
    // 원문 줄 아래에 그림 높이만큼 빈 칸을 더 둔다(고치는 동안 그림을 온전한 크기로 본다). 나머지 블록은 붙박은 덮개(`pinned` —
    // 캐럿·선택이 닿아도 그림만)이고 그림 높이와 원문 줄 높이 중 큰 쪽만 차지한다(2026-11-10). 편집 상태가 드나들 때 그 블록 높이가 바뀐다.
    let editing = cx.try_global::<Slots>().and_then(|s| s.0.get(&id)).and_then(|s| s.editing.clone());
    let hot: Option<usize> = ws.as_ref().zip(editing).and_then(|(w, r)| {
        w.scan
            .blocks
            .iter()
            .find(|k| matches!(k.kind, LiveKind::Math(_) | LiveKind::Diagram { .. }) && k.first_line < r.end && r.start <= k.last_line)
            .map(|k| k.first_line)
    });
    let key = (generation, on, math_count, line_height.round() as u32 ^ ((avail_px.round() as u32) << 10), hot);
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) else { return };
    if slot.last == Some(key) {
        return;
    }
    slot.last = Some(key);
    slot.fences.clear();
    let items = slot.items.clone();
    let Some(ws) = ws else {
        items.borrow_mut().clear();
        if e.read(cx).has_block_renderer() {
            e.update(cx, |s, cx| s.set_block_renderer(None, cx));
        }
        // 문장 속 수식 칸 몫만 비운다(표기 그림 칸은 `live_preview` 몫, `live_boxes.rs`)
        crate::live_boxes::set(&e, crate::live_boxes::Part::Math, Vec::new(), cx);
        return;
    };
    let color = rgb(cx.theme().foreground);
    let dark = cx.theme().is_dark();
    let mono = cx.theme().mono_font_family.clone();
    let table_text = cx.try_global::<Slots>().and_then(|s| s.0.get(&id)).and_then(|s| s.table_text);
    let dir = doc_dir(&e, cx);
    let found = ws.scan.blocks.clone();
    let mut map = HashMap::new();
    let mut blocks = Vec::new();
    let mut seen: HashMap<u64, usize> = HashMap::new();
    let mut image_blocks = 0usize;
    let mut fences = Vec::new();
    for b in found {
        let base = b.key(0);
        let nth = *seen.entry(base).and_modify(|n| *n += 1).or_insert(0);
        let id = b.key(nth);
        let lines = b.first_line..b.last_line + 1;
        // (8차 E) 줄 높이는 화소 단위: 제목은 글자 배율(아래), 수식은 그림 높이만큼.
        let mut extra = 0.0;
        // (2026-11-19) 덮는 블록 전체 높이(줄 단위, 0 = 쓰지 않음 — 포크 `with_total_height`): 원문 줄이 접혀 여러 행이 되어도
        // 블록이 위젯 높이 그대로다(예전 `위젯 높이 − 원문 줄 수` 는 접힌 행만큼 빈 띠가 남았다, docs/99 2·3번)
        let mut total = 0.0;
        // 붙박은 덮개(그림을 다 구운 다이어그램·블록 수식 — 「코드 편집」 상태가 아니면 캐럿이 와도 그림만)
        let mut pinned = false;
        let (item, rows, cover) = match b.kind {
            LiveKind::Heading { level, .. } => {
                // 글 줄은 덮지 않고 배율만(6단계는 1배 — 블록이 필요 없다). setext 는 마지막 줄이 밑줄이다.
                let setext = b.last_line > b.first_line;
                let text_end = if setext { b.last_line } else { b.last_line + 1 };
                let s = heading_scale(level);
                if s != 1.0 {
                    blocks.push(EditorBlock::new(b.first_line..text_end, 0, false, id).with_text_scale(s));
                }
                if !setext {
                    continue;
                }
                let rule_id = id ^ 0x5e7e_47u64;
                map.insert(rule_id, Item::SetextRule(level));
                blocks.push(EditorBlock::new(b.last_line..b.last_line + 1, 0, true, rule_id));
                continue;
            }
            LiveKind::Table(t) => {
                // 칸 글은 표기를 감춘 보일 글(원본 `MdLiveTableCellText`), 열 수는 머리글 것(모자란 칸은 빈 글)
                let cols = t.rows.first().map_or(0, Vec::len).max(t.aligns.len());
                let shown = Table {
                    rows: t
                        .rows
                        .iter()
                        .map(|r| (0..cols).map(|c| r.get(c).map_or(String::new(), |s| md_studio_preview::livemark::visible_text(s.trim()))).collect())
                        .collect(),
                    aligns: t.aligns.clone(),
                };
                // 칸 접기: 열 폭을 칸 글 너비로 재고 모자라면 줄여 접는다. 높이는 원본처럼 행마다 줄 수 × 줄 높이 + 여백, 위아래 여백 —
                // 원문 줄보다 높은 만큼 아래 빈 칸(덮개가 함께 덮는다)
                let mut layout = md_studio_preview::livetable::table_layout(&shown, avail_cells.saturating_sub(b.indent));
                let cell_w = geom.as_ref().map_or(8.0, |g| f32::from(g.cell_width));
                let widths = table_widths(&shown, cell_w, avail_px - cell_w * b.indent as f32 - 2.0);
                layout.rows = match table_text {
                    Some(size) => measured_rows(&shown, &widths, &mono, size, cx),
                    None => estimated_rows(&shown, &widths, cell_w),
                };
                total = table_height(&layout, line_height) / line_height.max(1.0);
                (Item::Table(Rc::new(TableShown { shown, indent: b.indent, layout, cell_w, widths })), 0, true)
            }
            LiveKind::Rule => (Item::Rule, 0, true),
            LiveKind::Math(tex) => {
                let k = math_key(&tex, color);
                request_math(k, tex, color, true, editor.clone(), cx);
                let full = math_extra(k, line_height, avail_px, cx);
                // 「코드 편집」 상태는 원문 줄 아래에 그림 높이만큼, 아니면 블록 전체가 그림 높이
                if hot == Some(b.first_line) {
                    extra = full;
                } else {
                    total = full;
                }
                // 아직 굽지 않은 수식은 그리기가 `None` 이라 원문이 보인다 — 붙박아도 상관없다
                pinned = hot != Some(b.first_line);
                (Item::Math(k), 0, true)
            }
            LiveKind::Diagram { kind, source } => {
                let engine = match kind {
                    md_studio_preview::liveblock::DiagramLang::Mermaid => md_studio_render::DiagramKind::Mermaid,
                    md_studio_preview::liveblock::DiagramLang::Graphviz => md_studio_render::DiagramKind::Graphviz,
                };
                let k = hash_of(&format!("\u{3}diagram\u{3}{kind:?}\u{3}{dark}\u{3}{source}"));
                request_diagram(k, engine, source, dark, editor.clone(), cx);
                match diagram_state(k, cx) {
                    // 다 구웠으면 수식처럼 울타리 줄까지 덮고 그림 높이만큼 빈 칸
                    Ok((w, h)) => {
                        let full = pic_lines(w, h, DIAGRAM_MAX_H, avail_px, line_height);
                        if hot == Some(b.first_line) {
                            extra = full;
                        } else {
                            total = full;
                        }
                        pinned = hot != Some(b.first_line);
                        (Item::Diagram(k), 0, true)
                    }
                    // 그리지 못한 것은 아무것도 얹지 않는다 — 원문 그대로, 오류 문구도 없이(2026-11-13 사용자: 처리하지 못하는
                    // 것은 보이지 않는다)
                    Err(Some(_)) => continue,
                    // 굽는 중: 원문은 그대로, 아래 한 줄에 문구
                    Err(None) => (Item::Note(None), 1, false),
                }
            }
            // 여는 울타리 줄만 덮고, 블록 안 어디든 캐럿이 오면 드러낸다(원본 `CaretInFenceBlock` — 울타리 원문이 보인다)
            LiveKind::Code { lang, value } => {
                map.insert(id, Item::CodeHead(lang, value));
                fences.push((lines.clone(), id));
                blocks.push(EditorBlock::new(b.first_line..b.first_line + 1, 0, true, id).with_reveal_lines(lines));
                continue;
            }
            LiveKind::Images(list) => {
                // 그림 예산: 한 번에 [`MAX_IMAGE_BLOCKS`] 줄까지(구간 안), 그 뒤는 그리지 않는다
                image_blocks += 1;
                if image_blocks > MAX_IMAGE_BLOCKS {
                    continue;
                }
                let pics: Vec<Pic> = list
                    .into_iter()
                    .map(|i| {
                        let name = i.url.clone();
                        let state = match crate::preview::image_path(&i.url, dir.as_deref()) {
                            Some(p) => {
                                let st = request_image_info(&p, editor.clone(), cx);
                                (Some(p), st)
                            }
                            // 문서 폴더 밖·원격·저장 안 한 문서
                            None => (None, ImgInfo::Missing),
                        };
                        Pic { path: state.0, info: state.1, name }
                    })
                    .collect();
                let h = images_height(&pics, avail_px, line_height);
                extra = h / line_height.max(1.0);
                (Item::Images(pics), 0, false)
            }
        };
        map.insert(id, item);
        blocks.push(EditorBlock::new(lines, rows, cover, id).with_extra_below(extra).with_total_height(total).with_pinned(pinned));
    }
    *items.borrow_mut() = map;
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.fences = fences;
    }
    // (8차 E ④) 문장 속 `$…$`: 원문 범위를 그림 폭만큼의 줄 안 칸으로(포크 `InlineBox`), 캐럿 줄은 원문. 그림이 아직 없으면 원문.
    let mut boxes = Vec::new();
    for (range, tex) in ws.scan.inline_math.iter().cloned() {
        // 표기 칸 표지 비트는 끈다(`live_boxes::SYNTAX_BIT`)
        let k = math_key(&format!("\u{2}inline\u{2}{tex}"), color) & !crate::live_boxes::SYNTAX_BIT;
        request_math(k, tex, color, false, editor.clone(), cx);
        if let Some(w) = inline_math_width(k, line_height, cx) {
            boxes.push(InlineBox::new(range, px(w), k));
        }
    }
    e.update(cx, |s, cx| {
        if !s.has_block_renderer() {
            s.set_block_renderer(Some(renderer(items.clone(), e.downgrade())), cx);
        }
        s.set_blocks(blocks, cx);
    });
    crate::live_boxes::set(&e, crate::live_boxes::Part::Math, boxes, cx);
}

/// 다이어그램·블록 수식 블록이면 `Some(그림을 다 구웠나)`(굽는 중·실패 문구 `Note` 는 거짓 — 원문이 보인다), 다른 블록은 `None`.
fn pic_ready(item: &Item, cx: &App) -> Option<bool> {
    match item {
        Item::Diagram(_) => Some(true),
        Item::Math(k) => Some(matches!(cx.try_global::<MathCache>().and_then(|c| c.pics.get(k)), Some(MathPic::Ready(..)))),
        Item::Note(_) => Some(false),
        _ => None,
    }
}

/// 그림 블록 `pics[i]` 를 `down`(아래로 지나감 — 아니면 위로) 쪽으로 건너뛴 캐럿 자리: 다음 줄 처음 / 앞 줄 끝. 바로 붙은 그림
/// 블록도 이어 건너뛴다. 그쪽에 줄이 없으면(문서 처음·끝) `None` — 밀어낼 곳이 없다.
fn skip_target(pics: &[(std::ops::Range<usize>, bool)], mut i: usize, down: bool, text: &gpui_kit::component::input::Rope) -> Option<usize> {
    for _ in 0..=pics.len() {
        let lines = &pics[i].0;
        let line = if down {
            if lines.end >= text.lines_len() {
                return None;
            }
            lines.end
        } else {
            lines.start.checked_sub(1)?
        };
        match pics.iter().position(|(l, ready)| *ready && l.contains(&line)) {
            Some(j) if j != i => i = j,
            _ => {
                let start = text.line_start_offset(line);
                return Some(if down { start } else { start + text.slice_line(line).len() });
            }
        }
    }
    None
}

/// (2026-11-12 사용자: 「캐럿이 블록 안에 있다고 코드와 그림이 함께 보이면 미리보기가 아니다」) 편집기 알림마다 바로 부른다:
/// 그림을 다 구운 다이어그램·블록 수식은 늘 그림만 보이고(붙박은 덮개), 코드는 「코드 편집」 상태일 때만 드러난다.
///
/// - 캐럿이 그림 블록 안에 있고 편집 상태인 블록이면 그대로(그 블록 줄을 따라 기억한다).
/// - 캐럿이 그 블록 안에 있는 채 글이 바뀌었으면(치는 중·붙여넣기 — 울타리를 닫아 그림이 막 구워진 때도) 편집 상태로.
/// - 글 변경 없이 접힌 캐럿이 들어왔으면(화살표로 지나가기·그림 한 번 누르기) 블록을 건너뛴 반대편으로 민다: 위에서 왔으면 다음 줄
///   처음, 아래에서 왔으면 앞 줄 끝(직전 캐럿을 모르면 다음 줄). 그쪽에 줄이 없으면 밀 곳이 없으므로 편집 상태로.
/// - 접히지 않은 선택이 블록을 걸치는 것은 막지 않는다(덮은 채).
/// - 캐럿이 블록 밖이면 편집 상태가 끝난다(다시 그림만).
///
/// 캐럿을 밀면 편집기가 다시 알린다 — 그때는 캐럿이 밖이라 아무 일도 하지 않는다(반복 없음).
fn guard_caret(editor: &WeakEntity<EditorState>, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let id = e.entity_id();
    let Some(slot) = cx.try_global::<Slots>().and_then(|s| s.0.get(&id)) else { return };
    // 위젯이 꺼졌으면(또는 아직 한 번도 두지 않았으면) 지킬 블록이 없다 — 글 판·캐럿만 따라 적는다(켜진 직후 치던 중을 알아보게)
    if !slot.last.is_some_and(|k| k.1) {
        let (rev, cursor) = {
            let s = e.read(cx);
            (s.text_revision(), s.cursor())
        };
        if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
            if slot.prev_rev.is_some_and(|r| r != rev) {
                slot.typed = Some((rev, cursor));
            } else if slot.typed.is_some_and(|t| t != (rev, cursor)) {
                slot.typed = None;
            }
            slot.prev_rev = Some(rev);
            slot.prev_cursor = Some(cursor);
            slot.editing = None;
        }
        return;
    }
    let items = slot.items.clone();
    let (old_editing, prev_cursor, prev_rev, typed) = (slot.editing.clone(), slot.prev_cursor, slot.prev_rev, slot.typed);
    let (rev, cursor, typed, editing, target) = {
        let s = e.read(cx);
        let text = s.text();
        let rev = s.text_revision();
        let cursor = s.cursor().min(text.len());
        let row = text.offset_to_point(cursor).row;
        // 글이 바뀌었다(처음 보는 편집기는 연 문서라 치던 중이 아니다)
        let typed = if prev_rev.is_some_and(|r| r != rev) { Some((rev, cursor)) } else { typed };
        let pics: Vec<(std::ops::Range<usize>, bool)> = {
            let items = items.borrow();
            s.blocks().iter().filter_map(|b| Some((b.lines.clone(), pic_ready(items.get(&b.id)?, cx)?))).collect()
        };
        let mut editing = None;
        let mut target = None;
        if let Some(i) = pics.iter().position(|(l, _)| l.contains(&row)) {
            let (lines, ready) = pics[i].clone();
            let overlaps = |r: &std::ops::Range<usize>| r.start < lines.end && lines.start < r.end;
            if old_editing.as_ref().is_some_and(overlaps) || typed == Some((rev, cursor)) {
                editing = Some(lines);
            } else if ready && s.selected_range().is_empty() {
                // 직전 캐럿이 블록 아래였으면 위로 지나가는 중
                let down = !prev_cursor.is_some_and(|p| text.offset_to_point(p.min(text.len())).row >= lines.end);
                match skip_target(&pics, i, down, text) {
                    Some(t) => target = Some(t),
                    None => editing = Some(lines),
                }
            }
        }
        (rev, cursor, typed, editing, target)
    };
    if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&id) {
        slot.editing = editing.clone();
        slot.prev_cursor = Some(target.unwrap_or(cursor));
        slot.prev_rev = Some(rev);
        // 「치던 중」은 캐럿이 움직이기 전까지만
        slot.typed = typed.filter(|t| *t == (rev, cursor) && target.is_none());
    }
    if let Some(t) = target {
        e.update(cx, |s, cx| s.set_selected_range(t..t, cx));
    }
    if old_editing.as_ref().map(|r| r.start) != editing.as_ref().map(|r| r.start) {
        apply_pins(&e, editing.as_ref(), &items, cx);
        refresh_blocks(editor, cx);
    }
}

/// 지금 포크 블록의 붙박이를 편집 상태에 맞춘다(바로 — 구간 결과를 기다리는 중이어도. 빈 칸 높이는 다음 [`refresh_blocks`] 가 맞춘다).
fn apply_pins(e: &Entity<EditorState>, editing: Option<&std::ops::Range<usize>>, items: &Rc<RefCell<HashMap<u64, Item>>>, cx: &mut App) {
    let blocks: Vec<EditorBlock> = {
        let items = items.borrow();
        e.read(cx)
            .blocks()
            .iter()
            .cloned()
            .map(|b| match items.get(&b.id) {
                Some(Item::Diagram(_) | Item::Math(_)) => {
                    let open = editing.is_some_and(|r| r.start < b.lines.end && b.lines.start < r.end);
                    b.with_pinned(!open)
                }
                _ => b,
            })
            .collect()
    };
    e.update(cx, |s, cx| s.set_blocks(blocks, cx));
}

/// 그림을 두 번 눌렀다: 그 블록을 「코드 편집」 상태로 — 캐럿을 블록 안(여는 울타리 다음 줄 처음, 한 줄 블록이면 그 줄 처음)으로
/// 옮기고 덮개를 드러낸다. 캐럿이 블록 밖으로 나가면 끝([`guard_caret`]).
fn enter_code_edit(editor: &WeakEntity<EditorState>, lines: std::ops::Range<usize>, window: &mut Window, cx: &mut App) {
    let Some(e) = editor.upgrade() else { return };
    let Some(slot) = cx.default_global::<Slots>().0.get_mut(&e.entity_id()) else { return };
    slot.editing = Some(lines.clone());
    let items = slot.items.clone();
    let off = {
        let text = e.read(cx).text();
        let line = if lines.len() >= 3 { lines.start + 1 } else { lines.start };
        text.line_start_offset(line.min(text.lines_len().saturating_sub(1)))
    };
    e.update(cx, |s, cx| {
        s.set_selected_range(off..off, cx);
        s.focus(window, cx);
    });
    apply_pins(&e, Some(&lines), &items, cx);
    refresh_blocks(editor, cx);
}

/// 시험용: 「코드 편집」 상태인 그림 블록의 덮는 줄.
#[cfg(test)]
pub(crate) fn code_editing(editor: &Entity<EditorState>, cx: &App) -> Option<std::ops::Range<usize>> {
    cx.try_global::<Slots>().and_then(|s| s.0.get(&editor.entity_id())).and_then(|s| s.editing.clone())
}

/// 시험용: 그릴 표마다 (첫 줄, 보일 칸 글 [행][열]).
#[cfg(test)]
pub(crate) fn shown_tables(editor: &Entity<EditorState>, cx: &App) -> Vec<(usize, Vec<Vec<String>>)> {
    let Some(slot) = cx.try_global::<Slots>().and_then(|s| s.0.get(&editor.entity_id())) else { return Vec::new() };
    let items = slot.items.borrow();
    let mut out: Vec<(usize, Vec<Vec<String>>)> = editor
        .read(cx)
        .blocks()
        .iter()
        .filter_map(|b| match items.get(&b.id) {
            Some(Item::Table(t)) => Some((b.lines.start, t.shown.rows.clone())),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(l, _)| *l);
    out
}

/// 문장 속 수식 그림이 줄 높이에 맞게 줄었을 때 칸 폭(그림이 없으면 `None`).
fn inline_math_width(key: u64, line_height: f32, cx: &App) -> Option<f32> {
    match cx.try_global::<MathCache>().and_then(|c| c.pics.get(&key)) {
        Some(MathPic::Ready(_, w, h)) => {
            let s = (line_height * INLINE_MATH_FILL / h.max(1.0)).min(1.0);
            Some(w * s + 2.0)
        }
        _ => None,
    }
}

/// 문장 속 수식 칸 그리기(칸 = 그림 폭 × 행 높이, 세로 가운데). `live_boxes.rs` 가 수식 칸 표지면 부른다.
pub(crate) fn inline_math_el(b: &InlineBox, size: Size<Pixels>, cx: &mut App) -> Option<AnyElement> {
    let Some(MathPic::Ready(image, w, h)) = cx.try_global::<MathCache>().and_then(|c| c.pics.get(&b.id)).cloned() else {
        return None;
    };
    let s = (f32::from(size.height) * INLINE_MATH_FILL / h.max(1.0)).min(1.0);
    Some(
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .child(img(ImageSource::Image(image)).w(px(w * s)).h(px(h * s)).object_fit(ObjectFit::Contain))
            .into_any_element(),
    )
}

/// 블록 그리기(포크가 덮을 자리·빈 칸 자리를 준다).
fn renderer(items: Rc<RefCell<HashMap<u64, Item>>>, editor: WeakEntity<EditorState>) -> BlockRenderer {
    Rc::new(move |b: &EditorBlock, ctx: &BlockContext, _: &mut Window, cx: &mut App| {
        let item = items.borrow().get(&b.id).cloned()?;
        match item {
            Item::SetextRule(level) => (!ctx.revealed).then(|| rule_el(level == 1, ctx, cx)),
            Item::Rule => (!ctx.revealed).then(|| rule_el(true, ctx, cx)),
            Item::Table(t) => {
                // 표 행 높이를 잰 글자 크기가 아니면(처음 그림·확대·축소) 실제 크기로 다시 잰다 — 이번 그림은 그대로
                if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&editor.entity_id())
                    && slot.table_text != Some(ctx.text_size)
                {
                    slot.table_text = Some(ctx.text_size);
                    slot.last = None;
                    let weak = editor.clone();
                    cx.defer(move |cx| refresh_blocks(&weak, cx));
                }
                (!ctx.revealed).then(|| table_el(&t, b, ctx, &editor, cx))
            }
            Item::Math(k) => math_el(k, b, ctx, &editor, cx),
            Item::Diagram(k) => diagram_el(k, b, ctx, &editor, cx),
            Item::Note(note) => Some(note_el(note, ctx, cx)),
            Item::CodeHead(lang, value) => (!ctx.revealed).then(|| code_head_el(lang, value, (editor.entity_id(), b.id), ctx, cx)),
            Item::Images(pics) => Some(images_el(&pics, ctx, cx)),

        }
    })
}

/// 덮은 줄 가운데 가로선 1px(setext 밑줄·수평선 — 원본 `RULE_HEIGHT_96`). `strong` 이면 본문 테두리 색, 아니면 옅게.
pub(crate) fn rule_el(strong: bool, ctx: &BlockContext, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let color = if strong { theme.border } else { theme.border.opacity(0.7) };
    let _ = ctx;
    div()
        .size_full()
        .flex()
        .items_center()
        .bg(theme.background)
        .debug_selector(|| "md-live-rule".to_string())
        .child(div().w_full().h(px(1.)).bg(color))
        .into_any_element()
}

/// 표 위젯(원본 `TMdLivePreview.DrawTable`): 위아래 여백 8px, 표 폭 = 열 폭 합(본문을 다 채우지 않는다 — 넘치면 넓은 열부터 깎아 칸
/// 안에서 접는다, `livetable::table_layout`), 행 높이 = 접힌 줄 수 × 줄 높이 + 12px, 머리글은 옅은 바탕·굵게·정렬 없으면 가운데,
/// 괘선은 행·열 경계마다 1px, 칸 글은 표기를 감춘 보일 글(편집기 글꼴).
fn table_el(t: &TableShown, b: &EditorBlock, ctx: &BlockContext, editor: &WeakEntity<EditorState>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let first_line = b.lines.start;
    let indent = t.indent;
    let layout = &t.layout;
    let line_h = ctx.line_height;
    let left = px(t.cell_w * indent as f32);
    // 열 폭(px) — 행 높이를 잰 폭(블록을 둘 때 [`table_widths`]) 그대로. 그릴 곳이 그보다 좁을 때만 비율대로 줄인다.
    let mut widths: Vec<Pixels> = t.widths.iter().map(|w| px(*w)).collect();
    let room = (ctx.size.width - left - px(2.)).max(px(40.));
    let sum: Pixels = widths.iter().copied().fold(px(0.), |a, w| a + w);
    if sum > room {
        let k = room / sum;
        widths.iter_mut().for_each(|w| *w = *w * k);
    }
    let table_w: Pixels = widths.iter().copied().fold(px(0.), |a, w| a + w);
    let editing = cx.try_global::<CellEditing>().and_then(|g| g.0.as_ref()).filter(|e| e.editor == *editor && e.first_line == first_line);
    let grid = theme.border;
    let row = |r: usize, cells: &[String], header: bool, height: Pixels| {
        h_flex().w(table_w).h(height).border_b_1().border_color(grid).when(header, |d| d.bg(theme.muted)).children(
            widths.iter().enumerate().map(|(c, w)| {
                let w = *w;
                // 정렬을 안 적은 머리글은 가운데(원본·GitHub th 기본)
                let align = match t.shown.aligns.get(c).copied().unwrap_or_default() {
                    Align::None if header => Align::Center,
                    a => a,
                };
                // (8차 E) 칸 누르기 = 그 칸을 바로 고친다(Enter·초점 떠남 = 원문 표 줄 다시 쓰기, 실행 취소 한 번)
                if let Some(e) = editing.filter(|e| e.row == r && e.col == c) {
                    return div()
                        .w(w)
                        .h_full()
                        .px(px(2.))
                        .flex()
                        .items_center()
                        .border_r_1()
                        .border_color(theme.border)
                        .debug_selector(|| "md-live-cell-input".to_string())
                        // 한 줄 입력란은 Enter 를 위로 넘긴다 — 원문 편집기가 줄을 나누지 않게 여기서 멈춘다(반영은 PressEnter 사건)
                        .on_action(|_: &input::Enter, _, cx| cx.stop_propagation())
                        .on_action(|_: &input::Escape, window, cx| {
                            cx.stop_propagation();
                            cancel_cell_edit(window, cx);
                        })
                        .child(Input::new(&e.input).xsmall().appearance(false))
                        .into_any_element();
                }
                let editor = editor.clone();
                div()
                    .id(SharedString::from(format!("md-live-cell-{first_line}-{r}-{c}")))
                    .debug_selector(move || format!("md-live-cell-{r}-{c}"))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        if start_cell_edit(&editor, first_line, indent, r, c, window, cx) {
                            cx.stop_propagation();
                        }
                    })
                    .w(w)
                    .h_full()
                    .px(px(TABLE_CELL_PAD))
                    .pt(px(TABLE_ROW_PAD / 2.0))
                    .border_r_1()
                    .border_color(grid)
                    .overflow_hidden()
                    .when(header, |d| d.font_weight(FontWeight::SEMIBOLD))
                    // 접기: 열 폭 안에서 줄을 바꾸고, 행 높이(최대 10줄)를 넘는 글은 잘린다
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .when(align == Align::Center, |d| d.text_center())
                            .when(align == Align::Right, |d| d.text_right())
                            .child(cells.get(c).cloned().unwrap_or_default()),
                    )
                    .into_any_element()
            }),
        )
    };
    let row_h = |i: usize| line_h * layout.rows.get(i).copied().unwrap_or(1) as f32 + px(TABLE_ROW_PAD);
    let body = v_flex()
        .debug_selector(|| "md-live-table-grid".to_string())
        .w(table_w)
        .font_family(theme.mono_font_family.clone())
        .text_size(ctx.text_size)
        .text_color(theme.foreground)
        .border_t_1()
        .border_l_1()
        .border_color(grid)
        .children(t.shown.rows.iter().enumerate().map(|(i, r)| row(i, r, i == 0, row_h(i))));
    // 표 도구 단추(원본 `PaintTableZone`): 마우스가 표 위에 있을 때만 — 늘 띄우면 머리글 오른쪽 칸 글자를 가린다.
    // (2026-11-08 사용자 「표 영역 위에 보여야함」) 단추 줄은 편집기 오른쪽 끝이 아니라 **표 오른쪽 위**(머리글 행 안)에 붙인다.
    // 마우스 판정 묶음(zone) = 표 + 단추 줄(단추 줄보다 좁은 표는 단추를 표 오른쪽에 붙이고 그만큼 넓힌다) — 표에서 단추로 가는 길이 늘 묶음
    // 안이다. 예전 결함: 단추 줄이 `occlude` 라 단추 위에 오면 뒤의 묶음이 '마우스 올림'이 아니게 되어 단추가 사라졌다(누르러 가는
    // 동안 사라짐) — 이제 단추 줄은 가리지 않고(누르기 전파만 멈춘다), 떠난 뒤 [`HOT_HIDE_DELAY`] 뒤에 감춘다.
    let read_only = editor.upgrade().is_none_or(|e| !e.read(cx).is_editable());
    let n = TableAction::shown(read_only).len() as f32;
    let chip = lumi_theme::layout::chip_h(cx);
    let toolbar_w = chip * n + px(TOOLBAR_GAP) * (n - 1.) + px(TOOLBAR_PAD * 2. + 2.);
    // 단추 줄이 들어가는 표는 표 안 오른쪽 위, 좁은 표는 표 오른쪽에 바로 붙여(머리글 칸을 다 가리지 않게) — 편집기 폭이 모자라면 그 안에서
    let zone_w = if table_w >= toolbar_w + px(TOOLBAR_INSET * 2.) {
        table_w
    } else {
        (table_w + toolbar_w + px(TOOLBAR_INSET * 2.)).min((ctx.size.width - left).max(table_w))
    };
    let key: HotKey = (editor.entity_id(), first_line as u64);
    let hot = is_hot(HotKind::Table, key, cx);
    let weak = editor.clone();
    let zone = div()
        .id(SharedString::from(format!("md-live-table-zone-{first_line}")))
        .debug_selector(|| "md-live-table-zone".to_string())
        .relative()
        .w(zone_w)
        .ml(left)
        .mt(px(TABLE_MARGIN))
        .on_hover(move |on, _, cx| set_hot(HotKind::Table, key, *on, &weak, cx))
        .child(body)
        .when(hot, |d| d.child(table_toolbar(&t.shown, first_line, row_h(0), read_only, editor, cx)));
    div().size_full().relative().overflow_hidden().bg(theme.background).child(zone).into_any_element()
}

/// 표 단추 줄 치수(논리 px): 단추 사이 · 바탕 판 안쪽 여백 · 표 테두리에서 떨어진 거리.
const TOOLBAR_GAP: f32 = 2.0;
const TOOLBAR_PAD: f32 = 2.0;
const TOOLBAR_INSET: f32 = 4.0;

/// 떠 있는 단추를 감추기까지 기다리는 시간(마우스가 표·코드 블록을 떠난 뒤 — 대각선으로 단추에 가는 동안 깜빡이지 않게).
const HOT_HIDE_DELAY: Duration = Duration::from_millis(300);

/// 마우스가 올라간 위젯 종류(원본 `FHotTable`·`FHotFence`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HotKind {
    Table = 0,
    Fence = 1,
}

/// (편집기, 표 첫 줄 또는 코드 블록 덮개 표지).
type HotKey = (EntityId, u64);

#[derive(Default)]
struct HotSlot {
    key: Option<HotKey>,
    editor: Option<WeakEntity<EditorState>>,
    /// 바뀔 때마다 오른다(늦게 깬 감추기 타이머를 무른다).
    seq: u64,
    hide: Option<Task<()>>,
}

/// 마우스가 올라간 표·코드 블록(종류마다 하나). 단추는 이 값이 그 위젯일 때만 그린다 — 안 보이는 단추가 누르기를 가로채지 않는다.
#[derive(Default)]
struct Hot([HotSlot; 2], [u64; 2]);

impl Global for Hot {}

/// 시험용: 감춘 횟수(표, 코드 블록) — 단추까지 가는 동안·단추 위에 머무는 동안 한 번도 감추지 않았는지 본다(한 프레임 깜빡임까지).
#[cfg(test)]
pub(crate) fn hide_counts(cx: &App) -> [u64; 2] {
    cx.try_global::<Hot>().map_or([0; 2], |h| h.1)
}

fn is_hot(kind: HotKind, key: HotKey, cx: &App) -> bool {
    cx.try_global::<Hot>().is_some_and(|h| h.0[kind as usize].key == Some(key))
}

fn notify_editor(e: Option<WeakEntity<EditorState>>, cx: &mut App) {
    if let Some(e) = e.and_then(|w| w.upgrade()) {
        e.update(cx, |_, cx| cx.notify());
    }
}

/// 마우스가 위젯 `key` 에 올라왔다(`on`)·떠났다. 올라오면 바로 보이고(감추기 대기는 무름), 떠나면 [`HOT_HIDE_DELAY`] 뒤 감춘다.
/// 다른 위젯이 이미 이어받았으면 떠남은 아무 일도 하지 않는다.
fn set_hot(kind: HotKind, key: HotKey, on: bool, editor: &WeakEntity<EditorState>, cx: &mut App) {
    let slot = &mut cx.default_global::<Hot>().0[kind as usize];
    if on {
        let was_pending = slot.hide.take().is_some();
        if slot.key == Some(key) {
            if was_pending {
                slot.seq = slot.seq.wrapping_add(1);
            }
            return;
        }
        slot.seq = slot.seq.wrapping_add(1);
        slot.key = Some(key);
        let old = slot.editor.replace(editor.clone());
        notify_editor(old, cx);
        notify_editor(Some(editor.clone()), cx);
        return;
    }
    if slot.key != Some(key) || slot.hide.is_some() {
        return;
    }
    slot.seq = slot.seq.wrapping_add(1);
    let seq = slot.seq;
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(HOT_HIDE_DELAY).await;
        let _ = cx.update(|cx| {
            let slot = &mut cx.default_global::<Hot>().0[kind as usize];
            if slot.seq != seq {
                return;
            }
            slot.key = None;
            slot.hide = None;
            let e = slot.editor.take();
            cx.default_global::<Hot>().1[kind as usize] += 1;
            notify_editor(e, cx);
        });
    });
    cx.default_global::<Hot>().0[kind as usize].hide = Some(task);
}

/// 탭이 창의 마우스 움직임마다 부른다(`tab.rs`): 마우스가 이 편집기들의 코드 블록 어느 줄(여는·닫는 울타리 포함) 위에 있으면 그 블록의
/// [복사]를 띄운다(원본 `FHotFence` — 단추는 여는 줄 오른쪽에 있어 블록 어디서든 곧장 갈 수 있다).
pub(crate) fn track_pointer(editors: &[Entity<EditorState>], position: Point<Pixels>, cx: &mut App) {
    if !blocks_on(cx) {
        return;
    }
    let found = editors.iter().find_map(|e| {
        let line = e.read(cx).text_line_at(position)?;
        let slot = cx.try_global::<Slots>()?.0.get(&e.entity_id())?;
        let id = slot.fences.iter().find(|(r, _)| r.contains(&line)).map(|(_, id)| *id)?;
        Some(((e.entity_id(), id), e.downgrade()))
    });
    match found {
        Some((key, weak)) => set_hot(HotKind::Fence, key, true, &weak, cx),
        None => {
            // 이 탭의 편집기에 걸린 것만 떠남으로(다른 탭 몫은 그 탭이 정한다)
            let cur = cx.try_global::<Hot>().and_then(|h| h.0[HotKind::Fence as usize].key);
            if let Some(key) = cur
                && let Some(e) = editors.iter().find(|e| e.entity_id() == key.0)
            {
                set_hot(HotKind::Fence, key, false, &e.downgrade(), cx);
            }
        }
    }
}

/// 탭 원문 칸 안에 두는 보이지 않는 요소: 창의 마우스 움직임(잡기 단계 — 블록·단추가 가려도 받는다)을 [`track_pointer`] 로 넘긴다.
pub(crate) fn pointer_tracker(editors: Vec<Entity<EditorState>>) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let editors = editors.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    track_pointer(&editors, ev.position, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// 표 도구 단추 하나(원본 `TMdLiveBlockAction`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TableAction {
    /// 표 맞추기(셸 `table.fit`).
    Format,
    /// TSV 로 복사(셸 `table.copy_tsv`).
    CopyTsv,
    /// 이미지로 복사(미리보기 표와 같은 그리개).
    CopyImage,
    /// 표 편집 창(셸 `table.edit`).
    Edit,
}

impl TableAction {
    /// 원본 단추 차례(왼쪽부터): 읽기 전용이면 맞추기·편집을 뺀다.
    pub(crate) fn shown(read_only: bool) -> Vec<TableAction> {
        let mut v = Vec::new();
        if !read_only {
            v.push(TableAction::Format);
        }
        v.extend([TableAction::CopyTsv, TableAction::CopyImage]);
        if !read_only {
            v.push(TableAction::Edit);
        }
        v
    }

    /// 셸 명령(툴팁·실행). 이미지로 복사는 셸 명령이 없다.
    pub(crate) fn command(self) -> Option<&'static str> {
        match self {
            TableAction::Format => Some("table.fit"),
            TableAction::CopyTsv => Some("table.copy_tsv"),
            TableAction::CopyImage => None,
            TableAction::Edit => Some("table.edit"),
        }
    }

    /// 원본 `BLOCK_ICONS`(columns·copy·image·pen) — 셸 명령과 같은 그림.
    fn icon(self) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName as I;
        match self {
            TableAction::Format => I::Columns3,
            TableAction::CopyTsv => I::Copy,
            TableAction::CopyImage => I::Image,
            TableAction::Edit => I::Pen,
        }
    }

    fn name(self) -> &'static str {
        match self {
            TableAction::Format => "format",
            TableAction::CopyTsv => "tsv",
            TableAction::CopyImage => "image",
            TableAction::Edit => "edit",
        }
    }
}

/// 표 도구 단추 줄: 표 오른쪽 위·머리글 행 높이 가운데, 뒤에 바탕 한 겹(원본 `PaintBlockButtons(AFramed)`). 마우스가 표 묶음에
/// 있을 때만 그린다([`Hot`]).
fn table_toolbar(t: &Table, first_line: usize, head_h: Pixels, read_only: bool, editor: &WeakEntity<EditorState>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let reg = lumi_shell::ActionRegistry::global(cx);
    let buttons = TableAction::shown(read_only).into_iter().map(|a| {
        let id = SharedString::from(format!("md-live-table-{}-{first_line}", a.name()));
        let b = lumi_shell::chrome::icon_chip(id, a.icon(), lumi_theme::layout::IconSize::Medium, cx)
            .debug_selector(move || format!("md-live-table-{}", a.name()));
        let b = match a.command().and_then(|c| reg.get(c).map(|spec| (c, spec.action().boxed_clone()))) {
            Some((c, action)) => b.tooltip_with_action(lumi_shell::chrome::tooltip_text(&reg.title(c, lumi_i18n::global())), action.as_ref(), None),
            None => b.tooltip(lumi_i18n::t!("prv.table.image")),
        };
        let editor = editor.clone();
        let table = t.clone();
        b.on_click(move |_, window, cx| {
            cx.stop_propagation();
            run_table_action(a, &editor, first_line, &table, window, cx);
        })
    });
    div()
        .absolute()
        .top_0()
        .right(px(TOOLBAR_INSET))
        .h(head_h)
        .flex()
        .items_center()
        .child(
            gpui_kit::component::h_flex()
                .debug_selector(|| "md-live-table-toolbar".to_string())
                // `occlude` 를 쓰지 않는다: 쓰면 단추 위에서 뒤의 표 묶음이 '마우스 올림'이 아니게 되어 단추가 사라진다
                .gap(px(TOOLBAR_GAP))
                .p(px(TOOLBAR_PAD))
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                // 아래 칸 누르기(칸 고치기)로 새지 않게
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(buttons),
        )
        .into_any_element()
}

/// 표 도구 단추를 눌렀다: 캐럿을 표 머리글 줄로 옮긴 뒤 셸 명령을 부른다(원본 `LiveTableCommand` — 표 명령은 캐럿이 있는 표에 걸린다).
/// 이미지로 복사는 원문 표를 미리보기 표와 같은 그리개로 굽는다.
pub(crate) fn run_table_action(a: TableAction, editor: &WeakEntity<EditorState>, first_line: usize, table: &Table, window: &mut Window, cx: &mut App) {
    if a == TableAction::CopyImage {
        let data = gpui_kit::component::text::TableData {
            headers: table.rows.first().cloned().unwrap_or_default(),
            rows: table.rows.iter().skip(1).cloned().collect(),
            markdown: table.to_markdown(true),
            ..Default::default()
        };
        crate::preview_table::copy_table_image(&data, window, cx);
        return;
    }
    let Some(e) = editor.upgrade() else { return };
    let Some(cmd) = a.command() else { return };
    e.update(cx, |s, cx| {
        let line = first_line.min(s.text().lines_len().saturating_sub(1));
        let pos = s.text().offset_to_position(s.text().line_start_offset(line));
        s.set_cursor_position(pos, window, cx);
        s.focus(window, cx);
    });
    // 초점·캐럿이 자리 잡은 뒤(그 탭의 편집기가 명령 대상이 된다)
    window.defer(cx, move |_, cx| {
        let _ = lumi_shell::dispatch(cx, cmd);
    });
}

/// (8차 E) 소스 안 표 위젯에서 고치는 중인 칸(원본 `LiveTable` 편집 위젯). 편집기 하나·칸 하나만.
pub(crate) struct CellEdit {
    editor: WeakEntity<EditorState>,
    /// 표 첫 줄(블록 표지 대신 — 고치는 동안 블록이 다시 계산돼도 같은 표).
    first_line: usize,
    row: usize,
    col: usize,
    /// 컨테이너 표식 길이(목록·인용 안 표, 맨 위 표는 0) — 칸 글은 표식을 뗀 줄에서 읽고 쓴다.
    indent: usize,
    /// 고치기 시작할 때의 원문 줄(그 사이 문서가 바뀌었으면 쓰지 않는다).
    source: String,
    line: usize,
    pub(crate) input: Entity<InputState>,
    _sub: Subscription,
}

#[derive(Default)]
pub(crate) struct CellEditing(pub(crate) Option<CellEdit>);

impl Global for CellEditing {}

/// 표 행(0 = 머리글) → 원문 줄(구분 줄은 건너뜀).
fn table_source_line(first_line: usize, row: usize) -> usize {
    if row == 0 { first_line } else { first_line + 1 + row }
}

/// 칸 고치기를 시작한다(읽기 전용 문서·칸 없음이면 거짓 — 그러면 예전처럼 원문 줄로 캐럿).
fn start_cell_edit(editor: &WeakEntity<EditorState>, first_line: usize, indent: usize, row: usize, col: usize, window: &mut Window, cx: &mut App) -> bool {
    let Some(e) = editor.upgrade() else { return false };
    if tab_of(&e, cx).is_some_and(|t| crate::tab_flags::is_read_only(&t, cx)) {
        return false;
    }
    let line = table_source_line(first_line, row);
    let source = {
        let s = e.read(cx);
        let text = s.text();
        if line >= text.lines_len() {
            return false;
        }
        text.slice_line(line).to_string()
    };
    let pre = md_studio_preview::liveblock::container_prefix(&source, indent, row == 0);
    let Some(initial) = md_studio_insert::table::cell_text(&source[pre..], col) else { return false };
    // 앞 칸 고치기가 남아 있으면 먼저 반영
    commit_cell_edit(window, cx);
    let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
    let sub = window.subscribe(&input, cx, |_, ev: &InputEvent, window, cx| match ev {
        InputEvent::PressEnter { .. } | InputEvent::Blur => commit_cell_edit(window, cx),
        _ => {}
    });
    input.update(cx, |s, cx| {
        let n = s.value().len();
        s.set_selected_range(0..n, cx);
        s.focus(window, cx);
    });
    cx.set_global(CellEditing(Some(CellEdit { editor: editor.clone(), first_line, row, col, indent, source, line, input, _sub: sub })));
    e.update(cx, |_, cx| cx.notify());
    true
}

/// 고치던 칸을 원문 표 줄에 다시 쓴다(바뀐 게 없으면 그대로, 실행 취소 한 번). 끝나면 위젯으로 돌아간다.
pub(crate) fn commit_cell_edit(window: &mut Window, cx: &mut App) {
    if !cx.has_global::<CellEditing>() {
        return;
    }
    let Some(edit) = cx.global_mut::<CellEditing>().0.take() else { return };
    let Some(e) = edit.editor.upgrade() else { return };
    let value = edit.input.read(cx).value().to_string();
    let found = {
        let s = e.read(cx);
        let text = s.text();
        locate_line(text, edit.line, &edit.source).map(|l| {
            let start = text.line_start_offset(l);
            (start..start + edit.source.len(), edit.source.clone())
        })
    };
    // 고치는 사이 그 줄이 바뀌었으면(찾지 못하면) 쓰지 않는다(엉뚱한 줄을 덮지 않게)
    if let Some((range, now)) = found
        && let pre = md_studio_preview::liveblock::container_prefix(&now, edit.indent, edit.row == 0)
        && let Some(new_body) = md_studio_insert::table::rewrite_cell(&now[pre..], edit.col, &value)
        && md_studio_insert::table::cell_text(&now[pre..], edit.col).as_deref() != Some(value.trim())
    {
        let new_line = format!("{}{new_body}", &now[..pre]);
        e.update(cx, |s, cx| s.apply_edits(vec![(range, new_line)], window, cx));
    }
    e.update(cx, |s, cx| {
        s.focus(window, cx);
        cx.notify();
    });
}

/// 고치던 칸을 버린다(Esc — 원문 그대로, 편집기로 초점).
fn cancel_cell_edit(window: &mut Window, cx: &mut App) {
    if !cx.has_global::<CellEditing>() {
        return;
    }
    let Some(edit) = cx.global_mut::<CellEditing>().0.take() else { return };
    if let Some(e) = edit.editor.upgrade() {
        e.update(cx, |s, cx| {
            s.focus(window, cx);
            cx.notify();
        });
    }
}

/// 원문 줄 `source` 가 지금 어느 줄인가: 처음 줄이 그대로면 그 줄, 아니면 가까운 같은 글 줄(위아래 64줄 안) — 그 사이 다른
/// 곳 편집으로 줄이 밀려도 그 표 줄을 찾는다.
fn locate_line(text: &gpui_kit::component::input::Rope, line: usize, source: &str) -> Option<usize> {
    let n = text.lines_len();
    let same = |l: usize| l < n && text.slice_line(l).to_string() == source;
    if same(line) {
        return Some(line);
    }
    (1..=64).find_map(|d| [line.checked_sub(d), Some(line + d)].into_iter().flatten().find(|&l| same(l)))
}

/// 이 편집기의 탭.
fn tab_of(e: &Entity<EditorState>, cx: &App) -> Option<Entity<crate::tab::MdTab>> {
    AreaHandle::get(cx).and_then(|a| a.read(cx).tabs().iter().find(|t| t.read(cx).editor() == e || t.read(cx).primary_editor() == e).cloned())
}

/// 원문이 드러난 동안 그림을 그릴 최소 높이(이보다 낮은 빈 칸에는 그리지 않는다 — 깨알 같은 그림이 잠깐 보이지 않게).
const REVEALED_MIN_H: f32 = 120.0;

fn math_el(key: u64, b: &EditorBlock, ctx: &BlockContext, editor: &WeakEntity<EditorState>, cx: &App) -> Option<AnyElement> {
    let Some(MathPic::Ready(image, w, h)) = cx.try_global::<MathCache>().and_then(|c| c.pics.get(&key)).cloned() else {
        return None;
    };
    let avail_h = f32::from(ctx.size.height) - 4.0;
    // 블록 높이와 같은 규칙(높이 상한·글 영역 폭, [`pic_fit`]) + 그릴 곳 높이
    let fit = pic_fit(w, h, MATH_MAX_H, f32::from(ctx.size.width) - 8.0);
    // 드러났는데 남는 빈 칸이 거의 없으면(블록 높이가 아직 안 늘었다 — 다음 계산에서 는다) 그리지 않는다
    if ctx.revealed && avail_h < (h * fit).min(REVEALED_MIN_H) {
        return None;
    }
    let scale = fit.min(avail_h / h).max(0.05);
    Some(
        pic_box(b, ctx, editor, "md-live-math")
            .flex()
            .items_center()
            .when(!ctx.revealed, |d| d.justify_center())
            .overflow_hidden()
            .child(
                img(ImageSource::Image(image))
                    .w(px(w * scale))
                    .h(px(h * scale))
                    .object_fit(ObjectFit::Contain)
                    .debug_selector(|| "md-live-math-img".to_string()),
            )
            .into_any_element(),
    )
}

/// 다이어그램·블록 수식 그림 상자(2026-11-12): 덮었을 때(그림만) 두 번 누르면 「코드 편집」 상태로 들어가고(캐럿을 블록 안으로 —
/// [`enter_code_edit`]) 툴팁으로 알린다. 한 번 누르기는 포크 덮개가 받아 그 줄로 캐럿을 옮기고 [`guard_caret`] 이 블록 밖으로 민다.
fn pic_box(b: &EditorBlock, ctx: &BlockContext, editor: &WeakEntity<EditorState>, sel: &'static str) -> Stateful<Div> {
    let el = div().id(SharedString::from(format!("{sel}-{}", b.id))).size_full().debug_selector(move || sel.to_string());
    if ctx.revealed {
        return el;
    }
    let editor = editor.clone();
    let lines = b.lines.clone();
    el.tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(lumi_i18n::t!("mdlive.diagram.edit_tip")).build(window, cx))
        .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
            if ev.click_count >= 2 {
                cx.stop_propagation();
                enter_code_edit(&editor, lines.clone(), window, cx);
            }
        })
}

/// 다이어그램 그림(덮었으면 가운데, 드러났으면 원문 아래 빈 칸 왼쪽). 높이 [`DIAGRAM_MAX_H`]·글 영역 폭 안으로 줄인다.
fn diagram_el(key: u64, b: &EditorBlock, ctx: &BlockContext, editor: &WeakEntity<EditorState>, cx: &App) -> Option<AnyElement> {
    let Some(MathPic::Ready(image, w, h)) = cx.try_global::<MathCache>().and_then(|c| c.pics.get(&key)).cloned() else {
        return None;
    };
    let avail_h = f32::from(ctx.size.height) - 4.0;
    let avail_w = f32::from(ctx.size.width) - 8.0;
    let fit = pic_fit(w, h, DIAGRAM_MAX_H, avail_w);
    // 드러났는데 남는 빈 칸이 거의 없으면(블록 높이가 아직 안 늘었다 — 다음 계산에서 는다) 그리지 않는다
    if ctx.revealed && avail_h < (h * fit).min(REVEALED_MIN_H) {
        return None;
    }
    let scale = fit.min(avail_h / h).max(0.05);
    Some(
        pic_box(b, ctx, editor, "md-live-diagram")
            .flex()
            .items_center()
            .when(!ctx.revealed, |d| d.justify_center())
            .overflow_hidden()
            .child(
                img(ImageSource::Image(image))
                    .w(px(w * scale))
                    .h(px(h * scale))
                    .object_fit(ObjectFit::Contain)
                    .debug_selector(|| "md-live-diagram-img".to_string()),
            )
            .into_any_element(),
    )
}

/// 코드 블록 여는 줄 덮개: 코드 바탕 + 흐린 언어 꼬리표 + 오른쪽 [복사](마우스가 그 코드 블록 어느 줄에 있든 보인다 — 원본
/// `PaintCodeButtons`·`FHotFence`, [`track_pointer`]. 예전에는 여는 줄 한 줄에 마우스가 있을 때만 보였다).
/// 단추 누르기는 덮개 누르기(캐럿 옮기기)보다 먼저 받아 멈춘다.
fn code_head_el(lang: String, value: String, key: HotKey, ctx: &BlockContext, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let id = key.1;
    let hot = is_hot(HotKind::Fence, key, cx);
    let copy = div()
        .id(SharedString::from(format!("md-live-code-copy-{id}")))
        .debug_selector(|| "md-live-code-copy".to_string())
        .flex()
        .items_center()
        .gap_1()
        .px(px(6.))
        .h_full()
        .rounded(theme.radius)
        .cursor_pointer()
        .text_size(ctx.text_size * 0.85)
        .text_color(theme.muted_foreground)
        .hover(|s| s.bg(theme.accent).text_color(theme.foreground))
        .child(gpui_kit::component::Icon::new(gpui_kit::assets::IconName::Copy).size(ctx.text_size * 0.9))
        .child(lumi_i18n::t!("mdlive.code.copy").to_string())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
            use gpui_kit::component::WindowExt as _;
            window.push_notification(gpui_kit::component::notification::Notification::info(lumi_i18n::t!("mdlive.code.copied")), cx);
        });
    div()
        .size_full()
        .bg(crate::live_preview::code_bg(cx))
        .flex()
        .items_center()
        .justify_between()
        .pr(px(4.))
        .text_size(ctx.text_size)
        .debug_selector(|| "md-live-code-head".to_string())
        .child(div().text_color(theme.muted_foreground).whitespace_nowrap().child(lang))
        .when(hot, |d| d.child(copy))
        .into_any_element()
}

/// 굽는 중·실패 문구 한 줄(미리보기 창과 같은 말, 실패 문구는 첫 줄만).
fn note_el(note: Option<String>, ctx: &BlockContext, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (text, color, sel) = match note {
        None => (lumi_i18n::t!("prv.diagram.rendering").to_string(), theme.muted_foreground, "md-live-diagram-pending"),
        Some(m) => {
            let first = m.lines().next().unwrap_or("").to_string();
            (lumi_i18n::t!("prv.diagram.error", message = first).to_string(), theme.danger, "md-live-diagram-error")
        }
    };
    div()
        .size_full()
        .flex()
        .items_center()
        .px(px(4.))
        .text_size(ctx.text_size * 0.9)
        .text_color(color)
        .debug_selector(move || sel.to_string())
        .child(div().whitespace_nowrap().text_ellipsis().overflow_hidden().child(text))
        .into_any_element()
}

/// 그림 크기 상태.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ImgInfo {
    /// 크기를 재는 중(배경).
    Loading,
    /// 원래 크기(논리 px로 본다).
    Ready(f32, f32),
    /// 파일이 없다·문서 폴더 밖.
    Missing,
    /// 열지 못했다(형식·크기 예산).
    Failed,
}

/// 줄 안 그림 하나.
#[derive(Clone, Debug)]
pub(crate) struct Pic {
    path: Option<PathBuf>,
    info: ImgInfo,
    /// 원문의 이름(상태 문구에).
    name: String,
}

/// 그림 크기 기억(경로 + 수정 시각 + 길이 → 크기). 상한 [`IMG_CACHE_MAX`].
#[derive(Default)]
struct ImgCache {
    map: HashMap<PathBuf, (Option<std::time::SystemTime>, u64, ImgInfo)>,
    order: std::collections::VecDeque<PathBuf>,
    pending: HashSet<PathBuf>,
    version: u64,
}

impl Global for ImgCache {}

/// 그림 크기를 배경에서 잰다(머리만 읽기 — 못 재면 파일 전체, 예산 안에서). 지금 아는 상태를 돌려준다.
fn request_image_info(path: &Path, editor: WeakEntity<EditorState>, cx: &mut App) -> ImgInfo {
    let meta = std::fs::metadata(path).ok();
    let Some(meta) = meta.filter(|m| m.is_file()) else { return ImgInfo::Missing };
    let (mtime, len) = (meta.modified().ok(), meta.len());
    let cache = cx.default_global::<ImgCache>();
    if let Some((t, l, info)) = cache.map.get(path)
        && *t == mtime
        && *l == len
    {
        return *info;
    }
    if !cache.pending.insert(path.to_path_buf()) {
        return ImgInfo::Loading;
    }
    let p = path.to_path_buf();
    cx.spawn(async move |cx| {
        let probe = p.clone();
        let info = cx.background_spawn(async move { measure_image(&probe, len) }).await;
        let _ = cx.update(|cx| {
            let c = cx.default_global::<ImgCache>();
            c.pending.remove(&p);
            if c.map.insert(p.clone(), (mtime, len, info)).is_none() {
                c.order.push_back(p);
            }
            while c.map.len() > IMG_CACHE_MAX {
                let Some(old) = c.order.pop_front() else { break };
                c.map.remove(&old);
            }
            c.version += 1;
            refresh_blocks(&editor, cx);
        });
    })
    .detach();
    ImgInfo::Loading
}

/// 그림 파일 크기 재기(배경 스레드). SVG 는 정해진 4:3 상자(크기 재기는 그리개 몫).
fn measure_image(path: &Path, len: u64) -> ImgInfo {
    if len > IMAGE_MAX_BYTES {
        return ImgInfo::Failed;
    }
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return ImgInfo::Ready(320.0, 240.0);
    }
    use std::io::Read as _;
    let Ok(mut f) = std::fs::File::open(path) else { return ImgInfo::Missing };
    // 머리만(대개 처음 256 KiB 안) — 못 재면 전체
    let mut head = Vec::new();
    let _ = (&mut f).take(256 * 1024).read_to_end(&mut head);
    let dims = md_studio_insert::image_edit::dimensions(&head).or_else(|| {
        let _ = f.read_to_end(&mut head);
        md_studio_insert::image_edit::dimensions(&head)
    });
    match dims {
        Some((w, h)) if u64::from(w) * u64::from(h) <= IMAGE_MAX_PIXELS => ImgInfo::Ready(w as f32, h as f32),
        _ => ImgInfo::Failed,
    }
}

/// 그림들을 한 줄에 놓았을 때 크기(원래 비율, 높이 최대 [`IMAGE_MAX_H`], 줄 폭 안으로 함께 줄인다)와 가장 높은 그림 높이.
fn images_sizes(pics: &[Pic], avail: f32) -> (Vec<Option<(f32, f32)>>, f32) {
    const GAP: f32 = 8.0;
    let gaps = GAP * pics.len().saturating_sub(1) as f32;
    let mut sizes: Vec<Option<(f32, f32)>> = pics
        .iter()
        .map(|p| match p.info {
            ImgInfo::Ready(w, h) if w > 0.0 && h > 0.0 => {
                let s = (IMAGE_MAX_H / h).min(1.0);
                Some((w * s, h * s))
            }
            _ => None,
        })
        .collect();
    let widths: f32 = sizes.iter().flatten().map(|(w, _)| w).sum();
    if widths + gaps > avail && widths > 0.0 {
        let s = ((avail - gaps).max(16.0) / widths).min(1.0);
        for v in sizes.iter_mut().flatten() {
            *v = (v.0 * s, v.1 * s);
        }
    }
    let h = sizes.iter().flatten().map(|(_, h)| *h).fold(0.0, f32::max);
    (sizes, h)
}

/// 그림 줄 아래 빈 칸 높이(px): 그림이 하나라도 있으면 가장 높은 그림 + 여백, 없으면 상태 문구 한 줄.
fn images_height(pics: &[Pic], avail: f32, line_height: f32) -> f32 {
    let (_, h) = images_sizes(pics, avail);
    if h > 0.0 { (h + 8.0).max(line_height) } else { line_height }
}

/// 상태 문구(불러오는 중·없음·열지 못함)와 오류인가.
fn image_note(p: &Pic) -> (String, bool) {
    match p.info {
        ImgInfo::Ready(..) | ImgInfo::Loading => (lumi_i18n::t!("mdlive.image.loading").to_string(), false),
        ImgInfo::Missing => (lumi_i18n::t!("mdlive.image.missing", name = p.name.clone()).to_string(), true),
        ImgInfo::Failed => (lumi_i18n::t!("mdlive.image.failed", name = p.name.clone()).to_string(), true),
    }
}

/// 그림 줄 아래 빈 칸: 그림들을 나란히(원래 비율), 아직·못 그린 그림은 그 자리에 상태 문구.
fn images_el(pics: &[Pic], ctx: &BlockContext, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (sizes, _) = images_sizes(pics, f32::from(ctx.size.width) - 8.0);
    h_flex()
        .size_full()
        .gap(px(8.))
        .py(px(4.))
        .items_start()
        .overflow_hidden()
        .text_size(ctx.text_size * 0.9)
        .children(pics.iter().zip(sizes).enumerate().map(|(i, (p, size))| match (size, &p.path) {
            (Some((w, h)), Some(path)) => div()
                .debug_selector(move || format!("md-live-image-{i}"))
                .child(img(crate::preview::path_source(path)).w(px(w)).h(px(h)).object_fit(ObjectFit::Contain))
                .into_any_element(),
            _ => {
                let (text, bad) = image_note(p);
                div()
                    .debug_selector(move || if bad { "md-live-image-error".to_string() } else { "md-live-image-loading".to_string() })
                    .text_color(if bad { theme.danger } else { theme.muted_foreground })
                    .whitespace_nowrap()
                    .child(text)
                    .into_any_element()
            }
        }))
        .into_any_element()
}


/// 열린 편집기 모두 다시(설정·명령이 바꾼 뒤).
pub(crate) fn refresh_all(cx: &mut App) {
    let editors: Vec<WeakEntity<EditorState>> =
        cx.try_global::<Slots>().map(|s| s.0.values().map(|v| v.editor.clone()).collect()).unwrap_or_default();
    for e in editors {
        let Some(strong) = e.upgrade() else { continue };
        if let Some(slot) = cx.default_global::<Slots>().0.get_mut(&strong.entity_id()) {
            slot.last = None;
        }
        refresh_blocks(&e, cx);
    }
}

#[cfg(test)]
mod table_width_tests {
    use super::{Align, Table, table_widths};

    fn table(rows: &[&[&str]]) -> Table {
        Table {
            rows: rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect(),
            aligns: vec![Align::None; rows[0].len()],
        }
    }

    #[test]
    fn widths_fit_as_is_when_there_is_room() {
        let t = table(&[&["a", "bb"], &["ccc", "d"]]);
        let w = table_widths(&t, 8., 1000.);
        assert_eq!(w, vec![3. * 8. + 19., 2. * 8. + 19.]);
    }

    /// 2026-12-09: 넘치면 넓은 열부터 깎고, 좁은 열(「불필요」)은 제 폭 그대로 — 예전에는 모두 같은 비율로 줄어 「불필 / 요」로 끊겼다.
    #[test]
    fn widest_columns_shrink_first_and_short_words_stay_whole() {
        let t = table(&[
            &["모듈", "64비트 조치", "메모"],
            &["CUHRFID.dll", "RFID.exe 32비트 유지 (TO-BE dproj가 이미 Win32 기준)", "불필요"],
        ]);
        let natural = table_widths(&t, 8., 10_000.);
        let room = natural.iter().sum::<f32>() - 200.;
        let w = table_widths(&t, 8., room);
        assert!((w.iter().sum::<f32>() - room).abs() < 0.5, "쓸 폭을 채운다 {w:?}");
        assert_eq!(w[2], natural[2], "좁은 열은 그대로 {w:?}");
        assert_eq!(w[0], natural[0], "좁은 열은 그대로 {w:?}");
        assert!(w[1] < natural[1], "넓은 열이 깎인다 {w:?}");
    }

    #[test]
    fn columns_never_go_below_the_longest_word_until_words_alone_overflow() {
        let t = table(&[&["MCTM_SERVICE.DLL", "아주 긴 설명 글이 여기에 들어갑니다 그리고 더 깁니다"]]);
        let word0 = 16. * 8. + 19.;
        let w = table_widths(&t, 8., 300.);
        assert!(w[0] >= word0 - 0.01, "첫 열은 낱말 폭 이상 {w:?}");
        // 낱말 폭 합으로도 넘치면 비율대로
        let tiny = table_widths(&t, 8., 100.);
        assert!((tiny.iter().sum::<f32>() - 100.).abs() < 0.5, "{tiny:?}");
    }
}
