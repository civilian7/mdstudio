//! PDF 들여오기 8차 F — 괘선 표 격자·그림 뽑기(원본 kordoc `src/pdf/line-extract.ts`·`table-grid.ts`·`cell-extract.ts`·
//! `image-regions.ts` 의 핵심 규칙을 옮김).
//!
//! - **괘선**(`extractLines`·`classifyAndAdd`): 획(`S`) 경로의 선분·사각형 변, 채움(`f`) 경로는 **경로 전체 상자의 짧은 변이 1.5pt
//!   이하**일 때만(얇은 채움 괘선, kordoc `THIN_FILL_MAX`·`thickPath`) 긴 변 가운데 선 하나. 길이 15pt 미만(`MIN_LINE_LENGTH`)은 버리고,
//!   기울기 허용 2pt(`ORIENTATION_TOL`). 같은 자리(1pt 안) 겹치거나 맞닿은 조각은 한 선으로(`mergeParallelLines` 의 단순판).
//! - **격자**(`buildTableGrids`): 가로·세로 선이 5pt 안에서 만나면 한 무리(`groupConnectedLines`, `CONNECT_TOL`), 무리마다 행 경계 =
//!   가로선 y, 열 경계 = 세로선 x 를 8pt 로 뭉치고(`clusterCoordinates`, `MIN_COORD_MERGE_TOL`), 6pt 보다 낮은 행·15pt 보다 좁은 열은
//!   이웃과 합친다(`enforceMinHeight`·`enforceMinWidth`).
//! - **병합 칸**(`cell-extract` `hasVerticalLine`): 두 칸 사이 경계선이 칸 높이(너비)의 75% 를 덮지 않으면 한 칸. 마크다운 표는 병합을
//!   못 적어 **왼쪽 위 칸에 글**을 두고 나머지는 빈 칸.
//! - **그림**: 쪽 내용 흐름을 직접 훑어 `cm`·`q`/`Q` 로 놓인 자리를 따라가며 그림 XObject(`Do`)를 찾는다(폼 XObject 는 3단계까지).
//!   `DCTDecode` 는 JPEG 그대로, `JPXDecode` 는 JP2 그대로, 압축 없음·`FlateDecode` 8비트 회색/RGB/CMYK 는 PNG 로 굽는다.
//!   놓인 크기 24pt 미만·픽셀 16 미만(장식·글머리표)·쪽 85% 이상(배경·스캔 바탕)·같은 그림이 세 쪽 넘게(로고) 나오면 뺀다.
//! - (9차 H) **짧은 괘선 사슬**(`chainShortSegments`): 15pt 미만 획 조각과 긴 획이 같은 좌표(0.5pt)에서 끝이 맞닿으면(0.2pt) 한 선으로
//!   — 조각이 하나라도 끼어야 잇는다. 얇은 채움 괘선끼리는 늘, 획 조각은 칸 클립 격자가 없는 쪽에서만.
//! - (9차 H) **적층 표 나누기**(`splitStackedGroup`)·**중첩 상자 떼기**(`splitNestedBoxes`)·**붙은 격자 잇기**(`mergeAdjacentGrids`).
//! - (9차 H) 칸 클립(`W n`)·채움 사각형은 [`PageGeom`] 이 모으고 `pdf_clip` 이 격자로 만든다(`clip-cells`).
//! - 안 옮긴 것: 색인 색·마스크 그림.

use std::collections::HashMap;

use pdf_extract as lopdf;
use pdf_extract::{Path, PathOp, Transform};

const MIN_RULE: f64 = 15.0;
const ORIENT_TOL: f64 = 2.0;
const THIN_FILL_MAX: f64 = 1.5;
const CONNECT_TOL: f64 = 5.0;
const COORD_MERGE: f64 = 8.0;
const MIN_COL_W: f64 = 15.0;
const MIN_ROW_H: f64 = 6.0;
const WALL_TOL: f64 = 3.0;
const WALL_COVER: f64 = 0.75;
/// 쪽 하나의 괘선 상한 — 넘으면(무늬·그래프) 표를 찾지 않는다.
pub(crate) const MAX_SEGS: usize = 4_000;

/// 축 정렬 괘선. 가로면 `pos` = y, `a..b` = x 범위. 세로면 반대.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seg {
    pub horiz: bool,
    pub pos: f64,
    pub a: f64,
    pub b: f64,
}

#[cfg(test)]
fn classify(out: &mut Vec<Seg>, p: (f64, f64), q: (f64, f64)) {
    classify_into(out, None, p, q);
}

/// `classifyAndAdd`: 15pt 이상은 괘선, 그보다 짧은 축 정렬 조각은 `short` 가 있으면 사슬 후보로.
fn classify_into(out: &mut Vec<Seg>, short: Option<&mut Vec<Seg>>, (x1, y1): (f64, f64), (x2, y2): (f64, f64)) {
    let (dx, dy) = ((x2 - x1).abs(), (y2 - y1).abs());
    let len = dx.hypot(dy);
    if len < MIN_RULE {
        if let Some(sh) = short
            && len > 0.0
        {
            if dy <= ORIENT_TOL && dx > dy {
                sh.push(Seg { horiz: true, pos: (y1 + y2) / 2.0, a: x1.min(x2), b: x1.max(x2) });
            } else if dx <= ORIENT_TOL && dy > dx {
                sh.push(Seg { horiz: false, pos: (x1 + x2) / 2.0, a: y1.min(y2), b: y1.max(y2) });
            }
        }
        return;
    }
    if dy <= ORIENT_TOL {
        out.push(Seg { horiz: true, pos: (y1 + y2) / 2.0, a: x1.min(x2), b: x1.max(x2) });
    } else if dx <= ORIENT_TOL {
        out.push(Seg { horiz: false, pos: (x1 + x2) / 2.0, a: y1.min(y2), b: y1.max(y2) });
    }
}

/// 획·채움 경로 하나에서 괘선을 뽑는다(쪽 좌표).
#[cfg(test)]
pub(crate) fn add_path(out: &mut Vec<Seg>, ctm: &Transform, path: &Path, fill: bool) {
    add_path_inner(out, None, ctm, path, fill);
}

fn add_path_inner(out: &mut Vec<Seg>, mut short: Option<&mut Vec<Seg>>, ctm: &Transform, path: &Path, fill: bool) {
    if out.len() > MAX_SEGS {
        return;
    }
    let tp = |x: f64, y: f64| (x * ctm.m11 + y * ctm.m21 + ctm.m31, x * ctm.m12 + y * ctm.m22 + ctm.m32);
    let mut edges: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut rects: Vec<[(f64, f64); 4]> = Vec::new();
    let (mut start, mut cur) = (None, None);
    let mut curved = false;
    for op in &path.ops {
        match *op {
            PathOp::MoveTo(x, y) => {
                let p = tp(x, y);
                start = Some(p);
                cur = Some(p);
            }
            PathOp::LineTo(x, y) => {
                let p = tp(x, y);
                if let Some(c) = cur {
                    edges.push((c, p));
                }
                cur = Some(p);
            }
            PathOp::CurveTo(_, _, _, _, x, y) => {
                curved = true;
                cur = Some(tp(x, y));
            }
            PathOp::Close => {
                if let (Some(c), Some(s)) = (cur, start) {
                    edges.push((c, s));
                    cur = Some(s);
                }
            }
            PathOp::Rect(x, y, w, h) => rects.push([tp(x, y), tp(x + w, y), tp(x + w, y + h), tp(x, y + h)]),
        }
    }
    let bbox = |pts: &mut dyn Iterator<Item = (f64, f64)>| {
        pts.fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |(a, b, c, d), (x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)))
    };
    let thin_line = |out: &mut Vec<Seg>, short: Option<&mut Vec<Seg>>, (x1, y1, x2, y2): (f64, f64, f64, f64)| {
        let (w, h) = (x2 - x1, y2 - y1);
        if w.min(h) <= THIN_FILL_MAX {
            if w >= h {
                classify_into(out, short, (x1, (y1 + y2) / 2.0), (x2, (y1 + y2) / 2.0));
            } else {
                classify_into(out, short, ((x1 + x2) / 2.0, y1), ((x1 + x2) / 2.0, y2));
            }
        }
    };
    if fill {
        // 채움: 사각형마다(Word 는 칸 테두리를 변 조각마다 얇은 채움 사각형으로 긋는다), 선분 경로는 전체 상자가 얇을 때만
        for r in &rects {
            thin_line(out, short.as_deref_mut(), bbox(&mut r.iter().copied()));
        }
        if !edges.is_empty() && !curved {
            thin_line(out, short.as_deref_mut(), bbox(&mut edges.iter().flat_map(|(a, b)| [*a, *b])));
        }
    } else {
        for r in &rects {
            for k in 0..4 {
                classify_into(out, short.as_deref_mut(), r[k], r[(k + 1) % 4]);
            }
        }
        for (a, b) in edges {
            classify_into(out, short.as_deref_mut(), a, b);
        }
    }
}

/// 축 정렬 사각형(쪽 좌표, y 위쪽이 큼): 칸 클립·채움 사각형.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipRect {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl ClipRect {
    pub fn w(&self) -> f64 {
        self.x2 - self.x1
    }
    pub fn h(&self) -> f64 {
        self.y2 - self.y1
    }
    pub fn area(&self) -> f64 {
        self.w() * self.h()
    }
}

const SHORT_CHAIN_POS_TOL: f64 = 0.5;
const SHORT_CHAIN_GAP: f64 = 0.2;
const CLIP_MIN_W: f64 = 4.0;
const CLIP_MIN_H: f64 = 2.0;

/// 쪽 하나의 그림 요소(9차 H): 괘선(긴 것·짧은 조각·얇은 채움 표시)·칸 클립·채움 사각형.
#[derive(Default, Debug)]
pub(crate) struct PageGeom {
    pub segs: Vec<Seg>,
    /// `segs` 와 같은 차례 — 얇은 채움 사각형으로 그은 괘선인가(kordoc `thinFill`)
    pub seg_thin: Vec<bool>,
    /// 15pt 미만 획 조각(`shortH`·`shortV`)
    pub short: Vec<Seg>,
    /// 15pt 미만 얇은 채움 조각(`thinShortH`·`thinShortV`)
    pub thin_short: Vec<Seg>,
    pub clips: Vec<ClipRect>,
    pub fills: Vec<ClipRect>,
}

fn tpoint(ctm: &Transform, x: f64, y: f64) -> (f64, f64) {
    (x * ctm.m11 + y * ctm.m21 + ctm.m31, x * ctm.m12 + y * ctm.m22 + ctm.m32)
}

type Edge = ((f64, f64), (f64, f64));

/// 경로의 선분(사각형은 네 변) — 곡선이 있으면 `None`.
fn path_edges(ctm: &Transform, path: &Path) -> Option<Vec<Edge>> {
    let mut edges = Vec::new();
    let (mut start, mut cur) = (None, None);
    for op in &path.ops {
        match *op {
            PathOp::MoveTo(x, y) => {
                let p = tpoint(ctm, x, y);
                start = Some(p);
                cur = Some(p);
            }
            PathOp::LineTo(x, y) => {
                let p = tpoint(ctm, x, y);
                if let Some(c) = cur {
                    edges.push((c, p));
                }
                cur = Some(p);
            }
            PathOp::CurveTo(..) => return None,
            PathOp::Close => {
                if let (Some(c), Some(s)) = (cur, start)
                    && c != s
                {
                    edges.push((c, s));
                    cur = Some(s);
                }
            }
            PathOp::Rect(x, y, w, h) => {
                let r = [tpoint(ctm, x, y), tpoint(ctm, x + w, y), tpoint(ctm, x + w, y + h), tpoint(ctm, x, y + h)];
                for k in 0..4 {
                    edges.push((r[k], r[(k + 1) % 4]));
                }
            }
        }
    }
    Some(edges)
}

/// `captureClipRect`: 축 정렬 사각형(변 3~5개) 경로의 상자.
fn rect_of(ctm: &Transform, path: &Path, min_w: f64, min_h: f64) -> Option<ClipRect> {
    let edges = path_edges(ctm, path)?;
    if edges.len() < 3 || edges.len() > 5 {
        return None;
    }
    let (mut x1, mut y1, mut x2, mut y2) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for ((ax, ay), (bx, by)) in edges {
        if (bx - ax).abs() > ORIENT_TOL && (by - ay).abs() > ORIENT_TOL {
            return None;
        }
        x1 = x1.min(ax).min(bx);
        x2 = x2.max(ax).max(bx);
        y1 = y1.min(ay).min(by);
        y2 = y2.max(ay).max(by);
    }
    (x2 - x1 >= min_w && y2 - y1 >= min_h).then_some(ClipRect { x1, y1, x2, y2 })
}

impl PageGeom {
    /// 클립 경로(`W n`) — 축 정렬 사각형이면 칸 클립으로.
    pub fn add_clip(&mut self, ctm: &Transform, path: &Path) {
        if self.clips.len() < MAX_SEGS * 4
            && let Some(r) = rect_of(ctm, path, CLIP_MIN_W, CLIP_MIN_H)
        {
            self.clips.push(r);
        }
    }

    /// 획·채움 경로 하나(`extractLines` `flushPath`).
    pub fn add_path(&mut self, ctm: &Transform, path: &Path, fill: bool) {
        if self.segs.len() > MAX_SEGS {
            return;
        }
        if fill {
            // 채움 사각형 — clip-cells 의 가장자리 채움 칸·음영 판정 재료
            for op in &path.ops {
                if let PathOp::Rect(x, y, w, h) = *op {
                    let (a, b) = (tpoint(ctm, x, y), tpoint(ctm, x + w, y + h));
                    if self.fills.len() < MAX_SEGS {
                        self.fills.push(ClipRect { x1: a.0.min(b.0), y1: a.1.min(b.1), x2: a.0.max(b.0), y2: a.1.max(b.1) });
                    }
                }
            }
            add_path_inner(&mut self.segs, Some(&mut self.thin_short), ctm, path, true);
            self.seg_thin.resize(self.segs.len(), true);
        } else {
            add_path_inner(&mut self.segs, Some(&mut self.short), ctm, path, false);
            self.seg_thin.resize(self.segs.len(), false);
        }
    }

    /// 쪽 끝: 얇은 채움 괘선 사슬은 늘, 획 조각 사슬은 `chain_strokes` 일 때만(칸 클립 격자가 없는 쪽).
    pub fn finish_segs(&self, chain_strokes: bool) -> Vec<Seg> {
        let mut out = Vec::new();
        for horiz in [true, false] {
            let pick = |thin: bool| -> Vec<Seg> { self.segs.iter().zip(&self.seg_thin).filter(|(s, t)| **t == thin && s.horiz == horiz).map(|(s, _)| *s).collect() };
            let shorts = |v: &[Seg]| -> Vec<Seg> { v.iter().copied().filter(|s| s.horiz == horiz).collect() };
            out.extend(chain_short_segments(&pick(true), &shorts(&self.thin_short)));
            if chain_strokes {
                out.extend(chain_short_segments(&pick(false), &shorts(&self.short)));
            } else {
                out.extend(pick(false));
            }
        }
        out
    }
}

/// `chainShortSegments`: 같은 좌표(0.5pt)에서 끝이 맞닿은(0.2pt) 조각 사슬에 짧은 조각이 하나라도 끼면 한 선으로. 이어도 15pt 미만이면 버린다.
pub(crate) fn chain_short_segments(longs: &[Seg], shorts: &[Seg]) -> Vec<Seg> {
    if shorts.is_empty() {
        return longs.to_vec();
    }
    // (선, 짧은가)
    let mut all: Vec<(Seg, bool)> = longs.iter().map(|s| (*s, false)).chain(shorts.iter().map(|s| (*s, true))).collect();
    all.sort_by(|a, b| a.0.pos.total_cmp(&b.0.pos).then(a.0.a.total_cmp(&b.0.a)));
    let mut absorbed = vec![false; all.len()];
    let mut chained: Vec<Seg> = Vec::new();
    let flush = |chain: &[usize], all: &[(Seg, bool)], absorbed: &mut [bool], chained: &mut Vec<Seg>| {
        if !chain.iter().any(|&k| all[k].1) {
            return;
        }
        let s = chain.iter().map(|&k| all[k].0.a).fold(f64::INFINITY, f64::min);
        let e = chain.iter().map(|&k| all[k].0.b).fold(f64::NEG_INFINITY, f64::max);
        if e - s < MIN_RULE {
            return;
        }
        let p = chain.iter().map(|&k| all[k].0.pos).sum::<f64>() / chain.len() as f64;
        for &k in chain {
            absorbed[k] = true;
        }
        chained.push(Seg { horiz: all[chain[0]].0.horiz, pos: p, a: s, b: e });
    };
    let mut i = 0;
    while i < all.len() {
        let mut j = i + 1;
        while j < all.len() && all[j].0.pos - all[i].0.pos <= SHORT_CHAIN_POS_TOL {
            j += 1;
        }
        let mut band: Vec<usize> = (i..j).collect();
        band.sort_by(|&a, &b| all[a].0.a.total_cmp(&all[b].0.a));
        let mut chain: Vec<usize> = Vec::new();
        let mut end = f64::NEG_INFINITY;
        for k in band {
            if !chain.is_empty() && all[k].0.a > end + SHORT_CHAIN_GAP {
                flush(&chain, &all, &mut absorbed, &mut chained);
                chain.clear();
            }
            end = if chain.is_empty() { all[k].0.b } else { end.max(all[k].0.b) };
            chain.push(k);
        }
        if !chain.is_empty() {
            flush(&chain, &all, &mut absorbed, &mut chained);
        }
        i = j;
    }
    let mut out: Vec<Seg> = all.iter().zip(&absorbed).filter(|((_, short), ab)| !*short && !**ab).map(|((s, _), _)| *s).collect();
    out.extend(chained);
    out
}

/// 같은 자리(1pt 안)의 겹치거나 맞닿은 조각을 한 선으로.
fn merge_segs(v: &[Seg], horiz: bool) -> Vec<Seg> {
    let mut s: Vec<Seg> = v.iter().copied().filter(|s| s.horiz == horiz).collect();
    s.sort_by(|a, b| a.pos.total_cmp(&b.pos));
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let mut j = i + 1;
        while j < s.len() && s[j].pos - s[j - 1].pos <= 1.0 {
            j += 1;
        }
        let mut grp: Vec<Seg> = s[i..j].to_vec();
        let pos = grp.iter().map(|g| g.pos).sum::<f64>() / grp.len() as f64;
        grp.sort_by(|a, b| a.a.total_cmp(&b.a));
        let mut cur = grp[0];
        for g in &grp[1..] {
            if g.a <= cur.b + 1.0 {
                cur.b = cur.b.max(g.b);
            } else {
                out.push(Seg { pos, ..cur });
                cur = *g;
            }
        }
        out.push(Seg { pos, ..cur });
        i = j;
    }
    out
}

fn cluster(mut v: Vec<f64>, tol: f64) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    let mut cl: Vec<(f64, usize)> = Vec::new();
    for x in v {
        match cl.last_mut() {
            Some((sum, n)) if (x - *sum / *n as f64).abs() <= tol => {
                *sum += x;
                *n += 1;
            }
            _ => cl.push((x, 1)),
        }
    }
    cl.into_iter().map(|(s, n)| s / n as f64).collect()
}

/// 너무 좁은 간격은 다음 경계와 합친다(마지막 경계는 남긴다). `v` 는 오름차순.
fn enforce_min(v: Vec<f64>, min: f64) -> Vec<f64> {
    if v.len() <= 2 {
        return v;
    }
    let mut out = vec![v[0]];
    for (i, &x) in v.iter().enumerate().skip(1) {
        if x - out[out.len() - 1] < min && i < v.len() - 1 {
            continue;
        }
        out.push(x);
    }
    out
}

/// 격자 하나: `rows` 는 위 → 아래(y 내림차순), `cols` 는 왼쪽 → 오른쪽.
#[derive(Clone, Debug)]
pub(crate) struct Grid {
    pub rows: Vec<f64>,
    pub cols: Vec<f64>,
    hs: Vec<Seg>,
    vs: Vec<Seg>,
}

impl Grid {
    pub fn top(&self) -> f64 {
        self.rows[0]
    }
    pub fn left(&self) -> f64 {
        self.cols[0]
    }
    pub fn width(&self) -> f64 {
        self.cols[self.cols.len() - 1] - self.cols[0]
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.cols[0] - 1.0 && x <= self.cols[self.cols.len() - 1] + 1.0 && y <= self.rows[0] + 1.0 && y >= self.rows[self.rows.len() - 1] - 1.0
    }
    /// 칸 (r, c) 오른쪽 경계(열 경계 c+1)에 세로선이 칸 높이의 75% 이상 있나.
    fn vwall(&self, r: usize, c: usize) -> bool {
        let (x, y1, y2) = (self.cols[c + 1], self.rows[r + 1], self.rows[r]);
        let need = (y2 - y1) * WALL_COVER;
        self.vs.iter().any(|s| (s.pos - x).abs() <= WALL_TOL && (s.b.min(y2) - s.a.max(y1)) >= need)
    }
    /// 칸 (r, c) 아래 경계(행 경계 r+1)에 가로선이 칸 너비의 75% 이상 있나.
    fn hwall(&self, r: usize, c: usize) -> bool {
        let (y, x1, x2) = (self.rows[r + 1], self.cols[c], self.cols[c + 1]);
        let need = (x2 - x1) * WALL_COVER;
        self.hs.iter().any(|s| (s.pos - y).abs() <= WALL_TOL && (s.b.min(x2) - s.a.max(x1)) >= need)
    }
    /// 칸마다 병합 무리의 대표(왼쪽 위) 칸 번호(`r * 열 수 + c`).
    pub fn anchors(&self) -> Vec<usize> {
        let (nr, nc) = (self.rows.len() - 1, self.cols.len() - 1);
        let mut parent: Vec<usize> = (0..nr * nc).collect();
        fn find(p: &mut [usize], mut x: usize) -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        }
        let union = |p: &mut Vec<usize>, a: usize, b: usize| {
            let (ra, rb) = (find(p, a), find(p, b));
            if ra != rb {
                p[ra.max(rb)] = ra.min(rb);
            }
        };
        for r in 0..nr {
            for c in 0..nc {
                if c + 1 < nc && !self.vwall(r, c) {
                    union(&mut parent, r * nc + c, r * nc + c + 1);
                }
                if r + 1 < nr && !self.hwall(r, c) {
                    union(&mut parent, r * nc + c, (r + 1) * nc + c);
                }
            }
        }
        (0..nr * nc).map(|i| find(&mut parent, i)).collect()
    }
    /// 점이 든 칸 (행, 열).
    pub fn cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let r = (0..self.rows.len() - 1).find(|&r| y <= self.rows[r] + 1.0 && y >= self.rows[r + 1] - 1.0)?;
        let c = (0..self.cols.len() - 1).find(|&c| x >= self.cols[c] - 1.0 && x <= self.cols[c + 1] + 1.0)?;
        Some((r, c))
    }
}

impl Grid {
    /// 격자를 직접 만든다(칸 클립 격자 — 벽은 칸 변으로, 9차 H). `rows` 위 → 아래, `cols` 왼쪽 → 오른쪽.
    pub(crate) fn from_parts(rows: Vec<f64>, cols: Vec<f64>, hs: Vec<Seg>, vs: Vec<Seg>) -> Grid {
        Grid { rows, cols, hs, vs }
    }
    pub fn bottom(&self) -> f64 {
        self.rows[self.rows.len() - 1]
    }
    pub fn right(&self) -> f64 {
        self.cols[self.cols.len() - 1]
    }
}

fn uf_find(p: &mut [usize], mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}

/// 가로·세로선을 `tol` 안에서 만나는 것끼리 묶는다(`groupConnectedLines`).
fn connected(hs: &[Seg], vs: &[Seg], tol: f64) -> Vec<(Vec<Seg>, Vec<Seg>)> {
    let n = hs.len() + vs.len();
    let mut parent: Vec<usize> = (0..n).collect();
    for (i, h) in hs.iter().enumerate() {
        for (j, v) in vs.iter().enumerate() {
            let meet = v.pos >= h.a - tol && v.pos <= h.b + tol && h.pos >= v.a - tol && h.pos <= v.b + tol;
            if meet {
                let (a, b) = (uf_find(&mut parent, i), uf_find(&mut parent, hs.len() + j));
                if a != b {
                    parent[a] = b;
                }
            }
        }
    }
    let mut order: Vec<usize> = Vec::new();
    let mut groups: HashMap<usize, (Vec<Seg>, Vec<Seg>)> = HashMap::new();
    for i in 0..n {
        let r = uf_find(&mut parent, i);
        if !groups.contains_key(&r) {
            order.push(r);
        }
        let g = groups.entry(r).or_default();
        if i < hs.len() {
            g.0.push(hs[i]);
        } else {
            g.1.push(vs[i - hs.len()]);
        }
    }
    order.into_iter().filter_map(|r| groups.remove(&r)).collect()
}

const CUT_FULLWIDTH_RATIO: f64 = 0.9;
const CUT_CROSS_EPS: f64 = 2.0;
const CUT_MIN_SIDE_VERTICALS: usize = 2;
const CUT_EDGE_MARGIN: f64 = 12.0;
const CUT_INTERIOR_MATCH_TOL: f64 = 8.0;
const CUT_MAX_INTERIOR_OVERLAP: f64 = 0.5;
const CUT_VCHAIN_X_TOL: f64 = 1.5;
const CUT_VCHAIN_GAP: f64 = 1.0;
const NEST_STRICT_TOL: f64 = 0.5;
const NEST_MIN_GAP: f64 = 0.8;
const NEST_EDGE_COVER: f64 = 0.95;
const NEST_DOUBLE_RULE_GAP: f64 = 6.0;

/// 같은 x 의 맞닿은 세로 조각을 논리 세로선 하나로(`chainVerticals`, 판정 전용).
fn chain_verticals(vs: &[Seg]) -> Vec<(f64, f64)> {
    let mut sorted: Vec<Seg> = vs.to_vec();
    sorted.sort_by(|a, b| a.pos.total_cmp(&b.pos).then(a.a.total_cmp(&b.a)));
    let mut rules = Vec::new();
    let mut start = 0;
    for i in 1..=sorted.len() {
        if i == sorted.len() || sorted[i].pos - sorted[start].pos > CUT_VCHAIN_X_TOL {
            let mut band: Vec<Seg> = sorted[start..i].to_vec();
            band.sort_by(|a, b| a.a.total_cmp(&b.a));
            let mut cur = (band[0].a, band[0].b);
            for s in &band[1..] {
                if s.a - cur.1 <= CUT_VCHAIN_GAP {
                    cur.1 = cur.1.max(s.b);
                } else {
                    rules.push(cur);
                    cur = (s.a, s.b);
                }
            }
            rules.push(cur);
            start = i;
        }
    }
    rules
}

/// 적층 표 나누기(`splitStackedGroup`): 경계 가로선 하나를 나눠 쓰는 위아래 별개 표를 세로 띠로 가른다.
fn split_stacked(hs: Vec<Seg>, vs: Vec<Seg>) -> Vec<(Vec<Seg>, Vec<Seg>)> {
    if hs.len() < 3 || vs.len() < 4 {
        return vec![(hs, vs)];
    }
    let gx1 = hs.iter().map(|h| h.a).chain(vs.iter().map(|v| v.pos)).fold(f64::INFINITY, f64::min);
    let gx2 = hs.iter().map(|h| h.b).chain(vs.iter().map(|v| v.pos)).fold(f64::NEG_INFINITY, f64::max);
    let gw = gx2 - gx1;
    if gw <= 0.0 {
        return vec![(hs, vs)];
    }
    let interior = |v: &Seg| v.pos > gx1 + CUT_EDGE_MARGIN && v.pos < gx2 - CUT_EDGE_MARGIN;
    let chained = chain_verticals(&vs);
    let mut cuts: Vec<f64> = Vec::new();
    for h in &hs {
        let y = h.pos;
        if h.b - h.a < gw * CUT_FULLWIDTH_RATIO || cuts.iter().any(|c| (c - y).abs() <= CUT_CROSS_EPS) {
            continue;
        }
        if chained.iter().any(|(a, b)| *a < y - CUT_CROSS_EPS && *b > y + CUT_CROSS_EPS) {
            continue;
        }
        let above: Vec<&Seg> = vs.iter().filter(|v| v.a >= y - CUT_CROSS_EPS).collect();
        let below: Vec<&Seg> = vs.iter().filter(|v| v.b <= y + CUT_CROSS_EPS).collect();
        if above.len() < CUT_MIN_SIDE_VERTICALS || below.len() < CUT_MIN_SIDE_VERTICALS {
            continue;
        }
        let ia: Vec<&&Seg> = above.iter().filter(|v| interior(v)).collect();
        let ib: Vec<&&Seg> = below.iter().filter(|v| interior(v)).collect();
        if ia.is_empty() || ib.is_empty() {
            continue;
        }
        let matched = ia.iter().filter(|a| ib.iter().any(|b| (a.pos - b.pos).abs() <= CUT_INTERIOR_MATCH_TOL)).count();
        if matched as f64 / ia.len().min(ib.len()) as f64 > CUT_MAX_INTERIOR_OVERLAP {
            continue;
        }
        cuts.push(y);
    }
    if cuts.is_empty() {
        return vec![(hs, vs)];
    }
    cuts.sort_by(|a, b| b.total_cmp(a));
    let band_of = |y: f64| cuts.iter().take_while(|c| y < **c).count();
    let mut bands: Vec<(Vec<Seg>, Vec<Seg>)> = vec![(Vec::new(), Vec::new()); cuts.len() + 1];
    for v in vs {
        bands[band_of((v.a + v.b) / 2.0)].1.push(v);
    }
    for h in hs {
        if let Some(k) = cuts.iter().position(|c| (h.pos - c).abs() <= CUT_CROSS_EPS) {
            bands[k].0.push(h);
            bands[k + 1].0.push(h);
        } else {
            bands[band_of(h.pos)].0.push(h);
        }
    }
    bands.into_iter().filter(|(h, v)| !h.is_empty() || !v.is_empty()).collect()
}

/// 중첩 상자 떼기(`splitNestedBoxes`): 칸 안에 떠 있는 닫힌 표(바깥 괘선과 5pt 안이라 한 무리로 묶인 것)를 따로.
fn split_nested(hs: Vec<Seg>, vs: Vec<Seg>) -> (Vec<Seg>, Vec<Seg>, Vec<(Vec<Seg>, Vec<Seg>)>) {
    let comps = connected(&hs, &vs, NEST_STRICT_TOL);
    if comps.len() < 2 {
        return (hs, vs, Vec::new());
    }
    let ext = |(h, v): &(Vec<Seg>, Vec<Seg>)| {
        let xs = h.iter().flat_map(|s| [s.a, s.b]).chain(v.iter().map(|s| s.pos));
        let ys = v.iter().flat_map(|s| [s.a, s.b]).chain(h.iter().map(|s| s.pos));
        let (x1, x2) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        let (y1, y2) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
        (x1, y1, x2, y2)
    };
    let boxes: Vec<Option<(f64, f64, f64, f64)>> = comps
        .iter()
        .map(|(h, v)| {
            if h.len() < 2 || v.len() < 2 {
                return None;
            }
            let x1 = v.iter().map(|s| s.pos).fold(f64::INFINITY, f64::min);
            let x2 = v.iter().map(|s| s.pos).fold(f64::NEG_INFINITY, f64::max);
            let y1 = h.iter().map(|s| s.pos).fold(f64::INFINITY, f64::min);
            let y2 = h.iter().map(|s| s.pos).fold(f64::NEG_INFINITY, f64::max);
            if x2 - x1 < 1.0 || y2 - y1 < 1.0 {
                return None;
            }
            let cover = |segs: Vec<(f64, f64)>, a: f64, b: f64| segs.iter().map(|(p, q)| (q.min(b) - p.max(a)).max(0.0)).sum::<f64>() >= (b - a) * NEST_EDGE_COVER;
            let edge_h = |y: f64| cover(h.iter().filter(|s| (s.pos - y).abs() <= NEST_STRICT_TOL).map(|s| (s.a, s.b)).collect(), x1, x2);
            let edge_v = |x: f64| cover(v.iter().filter(|s| (s.pos - x).abs() <= NEST_STRICT_TOL).map(|s| (s.a, s.b)).collect(), y1, y2);
            (edge_h(y1) && edge_h(y2) && edge_v(x1) && edge_v(x2)).then_some((x1, y1, x2, y2))
        })
        .collect();
    let extents: Vec<(f64, f64, f64, f64)> = comps.iter().map(ext).collect();
    let uniq = |xs: Vec<f64>| xs.iter().enumerate().filter(|(k, x)| xs.iter().position(|y| (y - **x).abs() <= NEST_STRICT_TOL) == Some(*k)).count();
    let mut nested = vec![false; comps.len()];
    for i in 0..comps.len() {
        if boxes[i].is_none() {
            continue;
        }
        let e = extents[i];
        let bare = uniq(comps[i].0.iter().map(|s| s.pos).collect()) == 2 && uniq(comps[i].1.iter().map(|s| s.pos).collect()) == 2;
        let inside = comps.iter().enumerate().any(|(j, c)| {
            if j == i || c.1.len() < 2 || c.0.is_empty() {
                return false;
            }
            let p = extents[j];
            let gaps = [e.0 - p.0, p.2 - e.2, e.1 - p.1, p.3 - e.3];
            gaps.iter().all(|g| *g >= NEST_MIN_GAP) && !(bare && gaps.iter().all(|g| *g <= NEST_DOUBLE_RULE_GAP))
        });
        if !inside {
            continue;
        }
        let crossed = comps.iter().enumerate().any(|(j, c)| {
            if j == i {
                return false;
            }
            let ej = extents[j];
            let contained = ej.0 >= e.0 && ej.2 <= e.2 && ej.1 >= e.1 && ej.3 <= e.3;
            let hit = c.0.iter().any(|l| l.pos > e.1 + NEST_MIN_GAP && l.pos < e.3 - NEST_MIN_GAP && l.b.min(e.2) - l.a.max(e.0) > NEST_MIN_GAP)
                || c.1.iter().any(|l| l.pos > e.0 + NEST_MIN_GAP && l.pos < e.2 - NEST_MIN_GAP && l.b.min(e.3) - l.a.max(e.1) > NEST_MIN_GAP);
            hit && !contained
        });
        if !crossed {
            nested[i] = true;
        }
    }
    if !nested.iter().any(|n| *n) {
        return (hs, vs, Vec::new());
    }
    let (mut oh, mut ov, mut inner) = (Vec::new(), Vec::new(), Vec::new());
    for (k, c) in comps.into_iter().enumerate() {
        if nested[k] {
            inner.push(c);
        } else {
            oh.extend(c.0);
            ov.extend(c.1);
        }
    }
    (oh, ov, inner)
}

fn grid_of(gh: Vec<Seg>, gv: Vec<Seg>) -> Option<Grid> {
    if gh.len() < 2 || gv.len() < 2 {
        return None;
    }
    let mut rows = enforce_min(cluster(gh.iter().map(|s| s.pos).collect(), COORD_MERGE), MIN_ROW_H);
    rows.reverse();
    let cols = enforce_min(cluster(gv.iter().map(|s| s.pos).collect(), COORD_MERGE), MIN_COL_W);
    if rows.len() < 2 || cols.len() < 2 || (rows.len() - 1) * (cols.len() - 1) < 2 {
        return None;
    }
    Some(Grid { rows, cols, hs: gh, vs: gv })
}

/// 같은 열 짜임으로 위아래 붙은 격자 잇기(`mergeAdjacentGrids`, 틈 −5~20pt).
fn merge_adjacent(mut grids: Vec<Grid>) -> Vec<Grid> {
    if grids.len() <= 1 {
        return grids;
    }
    grids.sort_by(|a, b| b.top().total_cmp(&a.top()));
    let mut out: Vec<Grid> = Vec::new();
    for g in grids {
        if let Some(prev) = out.last_mut()
            && prev.cols.len() == g.cols.len()
            && prev.cols.iter().zip(&g.cols).all(|(a, b)| (a - b).abs() <= 18.0)
        {
            let gap = prev.bottom() - g.top();
            if (-CONNECT_TOL..=20.0).contains(&gap) {
                let mut rows: Vec<f64> = prev.rows.iter().chain(&g.rows).copied().collect();
                rows.sort_by(|a, b| b.total_cmp(a));
                rows.dedup_by(|a, b| (*a - *b).abs() < 0.01);
                prev.rows = rows;
                prev.hs.extend(g.hs);
                prev.vs.extend(g.vs);
                continue;
            }
        }
        out.push(g);
    }
    out
}

/// 쪽 괘선 → 표 격자들(칸이 둘 이상인 것만). 중첩 상자는 뒤에(먼저 뽑히도록 호출 측이 넓이 순으로 다룬다).
pub(crate) fn build_grids(segs: &[Seg]) -> Vec<Grid> {
    if segs.len() > MAX_SEGS {
        return Vec::new();
    }
    let hs = merge_segs(segs, true);
    let vs = merge_segs(segs, false);
    if hs.len() < 2 || vs.len() < 2 {
        return Vec::new();
    }
    let mut grids: Vec<Grid> = Vec::new();
    let mut nested_grids: Vec<Grid> = Vec::new();
    for (gh, gv) in connected(&hs, &vs, CONNECT_TOL) {
        if gh.len() < 2 || gv.len() < 2 {
            continue;
        }
        let (oh, ov, nested) = split_nested(gh, gv);
        for (nh, nv) in nested {
            nested_grids.extend(grid_of(nh, nv));
        }
        for (bh, bv) in split_stacked(oh, ov) {
            grids.extend(grid_of(bh, bv));
        }
    }
    let mut grids = merge_adjacent(grids);
    grids.extend(nested_grids);
    grids.sort_by(|a, b| b.top().total_cmp(&a.top()));
    grids
}

// ───────────────────────── 그림 ─────────────────────────

/// 쪽에 놓인 그림 하나(쪽 좌표 위 끝·왼쪽·폭, 파일 바이트·확장자, 원본 객체 번호).
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub top: f64,
    pub x: f64,
    pub w: f64,
    pub h: f64,
    pub bytes: Vec<u8>,
    pub ext: &'static str,
    pub id: (u32, u16),
}

type M = [f64; 6];
fn mul(a: &M, b: &M) -> M {
    // a 를 먼저, 그 다음 b(PDF `cm`: 새 CTM = cm × CTM)
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn num(o: &lopdf::Object) -> Option<f64> {
    o.as_float().ok().map(f64::from).or_else(|| o.as_i64().ok().map(|i| i as f64))
}

fn png_bytes(data: &[u8], w: u32, h: u32, color: png::ColorType) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(data).ok()?;
        wr.finish().ok()?;
    }
    Some(buf)
}

/// 그림 스트림 → (바이트, 확장자). 못 굽는 꼴이면 None.
fn image_file(doc: &lopdf::Document, s: &lopdf::Stream) -> Option<(Vec<u8>, &'static str)> {
    let d = &s.dict;
    let filters: Vec<Vec<u8>> = match d.get(b"Filter").ok().map(|o| doc.dereference(o).map(|x| x.1)) {
        Some(Ok(lopdf::Object::Name(n))) => vec![n.clone()],
        Some(Ok(lopdf::Object::Array(a))) => a.iter().filter_map(|o| o.as_name().ok().map(<[u8]>::to_vec)).collect(),
        _ => Vec::new(),
    };
    let last = filters.last().map(Vec::as_slice);
    match last {
        Some(b"DCTDecode") if filters.len() == 1 => return Some((s.content.clone(), "jpg")),
        Some(b"JPXDecode") if filters.len() == 1 => return Some((s.content.clone(), "jp2")),
        None | Some(b"FlateDecode") => {}
        _ => return None,
    }
    if d.get(b"ImageMask").ok().and_then(|o| o.as_bool().ok()) == Some(true) {
        return None;
    }
    let w = d.get(b"Width").ok().and_then(num)? as u32;
    let h = d.get(b"Height").ok().and_then(num)? as u32;
    let bpc = d.get(b"BitsPerComponent").ok().and_then(num).unwrap_or(8.0) as u32;
    if bpc != 8 || w == 0 || h == 0 || u64::from(w) * u64::from(h) > 40_000_000 {
        return None;
    }
    let cs = d.get(b"ColorSpace").ok().and_then(|o| doc.dereference(o).ok()).map(|x| x.1);
    let comps = match cs {
        Some(lopdf::Object::Name(n)) => match n.as_slice() {
            b"DeviceGray" | b"CalGray" => 1,
            b"DeviceRGB" | b"CalRGB" => 3,
            b"DeviceCMYK" => 4,
            _ => return None,
        },
        Some(lopdf::Object::Array(a)) if a.first().and_then(|o| o.as_name().ok()) == Some(b"ICCBased") => {
            let icc = a.get(1).and_then(|o| doc.dereference(o).ok()).and_then(|x| x.1.as_stream().ok())?;
            icc.dict.get(b"N").ok().and_then(num)? as usize
        }
        _ => return None,
    };
    let raw = if filters.is_empty() { s.content.clone() } else { s.decompressed_content().ok()? };
    let px = w as usize * h as usize;
    if raw.len() < px * comps {
        return None;
    }
    let raw = &raw[..px * comps];
    match comps {
        1 => png_bytes(raw, w, h, png::ColorType::Grayscale).map(|b| (b, "png")),
        3 => png_bytes(raw, w, h, png::ColorType::Rgb).map(|b| (b, "png")),
        4 => {
            let rgb: Vec<u8> = raw
                .chunks_exact(4)
                .flat_map(|p| {
                    let k = 255 - u16::from(p[3]);
                    [p[0], p[1], p[2]].map(|c| ((255 - u16::from(c)) * k / 255) as u8)
                })
                .collect();
            png_bytes(&rgb, w, h, png::ColorType::Rgb).map(|b| (b, "png"))
        }
        _ => None,
    }
}

fn walk(doc: &lopdf::Document, content: &[u8], res: Option<&lopdf::Dictionary>, base: M, depth: u8, out: &mut Vec<Placed>) {
    let Ok(ops) = lopdf::content::Content::decode(content) else { return };
    let mut stack: Vec<M> = Vec::new();
    let mut ctm = base;
    for op in ops.operations {
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => ctm = stack.pop().unwrap_or(base),
            "cm" if op.operands.len() == 6 => {
                let m: Vec<f64> = op.operands.iter().filter_map(num).collect();
                if m.len() == 6 {
                    ctm = mul(&[m[0], m[1], m[2], m[3], m[4], m[5]], &ctm);
                }
            }
            "Do" => {
                let Some(name) = op.operands.first().and_then(|o| o.as_name().ok()) else { continue };
                let Some(xo) = res.and_then(|r| r.get(b"XObject").ok()).and_then(|o| doc.dereference(o).ok()).and_then(|x| x.1.as_dict().ok()) else { continue };
                let Ok(obj) = xo.get(name) else { continue };
                let id = obj.as_reference().ok();
                let Ok((_, target)) = doc.dereference(obj) else { continue };
                let Ok(st) = target.as_stream() else { continue };
                match st.dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) {
                    Some(b"Image") => {
                        // 단위 정사각형이 놓인 상자
                        let pts = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y): (f64, f64)| (x * ctm[0] + y * ctm[2] + ctm[4], x * ctm[1] + y * ctm[3] + ctm[5]));
                        let (x1, x2) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
                        let (y1, y2) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.1), b.max(p.1)));
                        let pw = st.dict.get(b"Width").ok().and_then(num).unwrap_or(0.0);
                        let ph = st.dict.get(b"Height").ok().and_then(num).unwrap_or(0.0);
                        if x2 - x1 < 24.0 || y2 - y1 < 24.0 || pw < 16.0 || ph < 16.0 {
                            continue;
                        }
                        if let Some((bytes, ext)) = image_file(doc, st) {
                            out.push(Placed { top: y2, x: x1, w: x2 - x1, h: y2 - y1, bytes, ext, id: id.unwrap_or((0, 0)) });
                        }
                    }
                    Some(b"Form") if depth < 3 => {
                        let fm: Vec<f64> = st.dict.get(b"Matrix").ok().and_then(|o| o.as_array().ok()).map(|a| a.iter().filter_map(num).collect()).unwrap_or_default();
                        let m = if fm.len() == 6 { mul(&[fm[0], fm[1], fm[2], fm[3], fm[4], fm[5]], &ctm) } else { ctm };
                        let fres = st.dict.get(b"Resources").ok().and_then(|o| doc.dereference(o).ok()).and_then(|x| x.1.as_dict().ok()).or(res);
                        if let Ok(c) = st.decompressed_content() {
                            walk(doc, &c, fres, m, depth + 1, out);
                        } else {
                            walk(doc, &st.content, fres, m, depth + 1, out);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// 쪽 하나의 그림들(놓인 차례).
pub(crate) fn page_images(doc: &lopdf::Document, page: lopdf::ObjectId, page_area: f64) -> Vec<Placed> {
    let Ok(content) = doc.get_page_content(page) else { return Vec::new() };
    let res = doc.get_page_resources(page).ok().and_then(|(d, ids)| d.or_else(|| ids.first().and_then(|id| doc.get_dictionary(*id).ok())));
    let mut out = Vec::new();
    walk(doc, &content, res, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut out);
    out.retain(|p| page_area <= 0.0 || p.w * p.h < page_area * 0.85);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(y: f64, a: f64, b: f64) -> Seg {
        Seg { horiz: true, pos: y, a, b }
    }
    fn v(x: f64, a: f64, b: f64) -> Seg {
        Seg { horiz: false, pos: x, a, b }
    }

    #[test]
    fn grid_from_ruled_box_and_merged_cell() {
        // 3열 × 2행, 아래 행의 첫 두 칸은 세로선이 없어 한 칸(병합)
        let mut s = vec![h(100.0, 0.0, 300.0), h(80.0, 0.0, 300.0), h(60.0, 0.0, 300.0)];
        s.push(v(0.0, 60.0, 100.0));
        s.push(v(100.0, 80.0, 100.0));
        s.push(v(200.0, 60.0, 100.0));
        s.push(v(300.0, 60.0, 100.0));
        // 이중선(0.5pt 떨어진 같은 선)은 하나로
        s.push(h(100.4, 0.0, 300.0));
        let g = build_grids(&s);
        assert_eq!(g.len(), 1);
        let g = &g[0];
        assert_eq!(g.rows.len(), 3);
        assert_eq!(g.cols.len(), 4);
        let a = g.anchors();
        assert_eq!(a, vec![0, 1, 2, 3, 3, 5]);
        assert_eq!(g.cell_at(150.0, 90.0), Some((0, 1)));
    }

    #[test]
    fn single_box_and_short_marks_are_not_tables() {
        let s = vec![h(100.0, 0.0, 300.0), h(60.0, 0.0, 300.0), v(0.0, 60.0, 100.0), v(300.0, 60.0, 100.0)];
        assert!(build_grids(&s).is_empty());
        let mut out = Vec::new();
        classify(&mut out, (0.0, 0.0), (10.0, 0.0));
        assert!(out.is_empty());
    }

    #[test]
    fn thin_filled_rect_is_a_rule_thick_is_not() {
        let id = Transform::identity();
        let thin = Path { ops: vec![PathOp::Rect(10.0, 10.0, 100.0, 0.8)] };
        let thick = Path { ops: vec![PathOp::Rect(10.0, 10.0, 100.0, 20.0)] };
        let mut out = Vec::new();
        add_path(&mut out, &id, &thin, true);
        add_path(&mut out, &id, &thick, true);
        assert_eq!(out.len(), 1);
        assert!(out[0].horiz && (out[0].pos - 10.4).abs() < 1e-9);
        // 획 사각형은 네 변(짧은 변 15pt 미만은 버림)
        let mut st = Vec::new();
        add_path(&mut st, &id, &thick, false);
        assert_eq!(st.len(), 4);
    }
}
