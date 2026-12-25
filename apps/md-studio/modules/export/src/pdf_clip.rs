//! PDF 들여오기 9차 H — 칸 클립 사각형 → 표 격자(원본 kordoc `src/pdf/clip-cells.ts` `buildClipCellGrids`·`dropGridsInside` 핵심).
//!
//! 한컴 PDF 는 표 칸마다 `W n`(클립 + 경로 끝) 사각형을 깔고 그 안에 글을 찍는다. 테두리 「없음」 칸이 대부분인 서식 표는
//! 괘선 격자로 못 잡지만 클립은 병합 칸까지 실제 칸 모양을 그대로 담는다. pdf-extract 는 클립을 넘기지 않아
//! `pdf_fix::rewrite_paint_ops` 가 `W n` 을 표지 색 채움으로 바꿔 `PageGeom::add_clip` 이 받는다.
//!
//! 옮긴 규칙(이름은 원본):
//! - 걸러 내기: 폭 4pt·높이 2pt 미만, 쪽 넓이 75% 이상(본문 영역 클립), 같은 사각형(1.5pt) 되풀이(칸 안 문단마다 다시 깐 클립).
//! - 층(`parent`): 자기를 품는 가장 작은 사각형. 다른 클립과 **걸쳐 겹치는**(품지도 않고 10~90% 겹침) 사각형은 부모가 못 된다(표 위 그림·글상자).
//! - 표 겉 클립(`tableClip`): 자식 클립을 합친 테두리와 0.3pt 안에서 같은 부모 — 칸이 아니라 표 겉이라 뺀다.
//! - 이웃(`adjacent`): 변 사이 0.15pt 안, 맞댄 변의 겹침 1.5pt 넘게, 직각 변 하나가 0.3pt 안에서 같다. 같은 부모끼리만 한 무리.
//! - 무리(칸 둘 이상)마다 경계 좌표를 0.3pt 로 뭉치고(`clusterCoords`), 바깥 끝 1pt 미만 칸은 없앤다(`dropSliverGaps`).
//!   칸은 가까운 경계(`nearestIndex`)로 행·열 범위를 정하고, 겹치는 클립은 먼저 온 것만, 안 덮인 자리는 1×1 빈 칸.
//! - 클립 격자 안에 든 괘선 격자는 버린다(`dropGridsInside`) — 칸 클립이 칸 모양을 더 바르게 안다.
//!
//! 마크다운 표는 병합·중첩을 적지 못해 병합 칸은 왼쪽 위 칸에 글(괘선 격자와 같은 `Grid::anchors`), 안쪽 표는 따로 낸다
//! (호출 측이 넓이 작은 격자부터 글을 가져간다).
//!
//! 안 옮긴 것(근거): 괘선 틈 사이 이웃(`findRuledGaps`·`closeGaps` — 셀 간격 표, 실측 PDF 없음), 쪽 넘김 칸 이어짐
//! (`continues`·`ClipPage` — 마크다운이 칸 하나를 두 쪽에 걸쳐 적지 못하고, 표 이음은 `pdf_import` 의 쪽 사이 표 잇기가 맡는다),
//! 1칸 틀(`loneFrame` — 마크다운 1×1 표는 쓸모가 없어 글로 둔다), 가장자리 좁은 채움 칸(`addNarrowEdgeCols`).

use crate::pdf_geom::{ClipRect, Grid, Seg};

const CLIP_EDGE_TOL: f64 = 1.5;
const CLIP_ADJ_GAP: f64 = 0.15;
const CLIP_MIN_GROUP: usize = 2;
const CLIP_MAX_PAGE_FRAC: f64 = 0.75;
const STRADDLE_MIN: f64 = 0.1;
const CLIP_MIN_W: f64 = 4.0;
const CLIP_MIN_H: f64 = 2.0;
const CLIP_COORD_TOL: f64 = 0.3;
/// 한 쪽 클립 상한 — 넘으면(무늬) 보지 않는다.
const MAX_CLIPS: usize = 6_000;

fn overlap(a1: f64, a2: f64, b1: f64, b2: f64) -> f64 {
    a2.min(b2) - a1.max(b1)
}

fn adjacent(a: &ClipRect, b: &ClipRect) -> bool {
    let al = |u: f64, v: f64| (u - v).abs() <= CLIP_COORD_TOL;
    if ((a.x2 - b.x1).abs() <= CLIP_ADJ_GAP || (b.x2 - a.x1).abs() <= CLIP_ADJ_GAP) && overlap(a.y1, a.y2, b.y1, b.y2) > CLIP_EDGE_TOL && (al(a.y1, b.y1) || al(a.y2, b.y2)) {
        return true;
    }
    ((a.y2 - b.y1).abs() <= CLIP_ADJ_GAP || (b.y2 - a.y1).abs() <= CLIP_ADJ_GAP) && overlap(a.x1, a.x2, b.x1, b.x2) > CLIP_EDGE_TOL && (al(a.x1, b.x1) || al(a.x2, b.x2))
}

/// a 가 b 를 품는가.
fn contains(a: &ClipRect, b: &ClipRect) -> bool {
    b.x1 >= a.x1 - CLIP_EDGE_TOL
        && b.x2 <= a.x2 + CLIP_EDGE_TOL
        && b.y1 >= a.y1 - CLIP_EDGE_TOL
        && b.y2 <= a.y2 + CLIP_EDGE_TOL
        && (b.w() < a.w() - CLIP_EDGE_TOL || b.h() < a.h() - CLIP_EDGE_TOL)
}

fn same_rect(a: &ClipRect, b: &ClipRect) -> bool {
    (a.x1 - b.x1).abs() <= CLIP_EDGE_TOL && (a.x2 - b.x2).abs() <= CLIP_EDGE_TOL && (a.y1 - b.y1).abs() <= CLIP_EDGE_TOL && (a.y2 - b.y2).abs() <= CLIP_EDGE_TOL
}

/// 오름차순으로 0.3pt 안은 평균으로.
fn cluster_coords(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    let mut run: Vec<f64> = Vec::new();
    for x in v {
        if let Some(last) = run.last()
            && x - last > CLIP_COORD_TOL
        {
            out.push(run.iter().sum::<f64>() / run.len() as f64);
            run.clear();
        }
        run.push(x);
    }
    if !run.is_empty() {
        out.push(run.iter().sum::<f64>() / run.len() as f64);
    }
    out
}

fn drop_sliver_gaps(mut c: Vec<f64>) -> Vec<f64> {
    if c.len() > 2 && c[1] - c[0] < 1.0 {
        let m = (c[0] + c[1]) / 2.0;
        c.splice(0..2, [m]);
    }
    let n = c.len();
    if n > 2 && c[n - 1] - c[n - 2] < 1.0 {
        let m = (c[n - 2] + c[n - 1]) / 2.0;
        c.splice(n - 2..n, [m]);
    }
    c
}

fn nearest(coords: &[f64], v: f64) -> usize {
    let mut best = 0;
    for i in 1..coords.len() {
        if (coords[i] - v).abs() < (coords[best] - v).abs() {
            best = i;
        }
    }
    best
}

fn find(p: &mut [usize], mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}

/// 칸 하나의 네 변 → 벽 선분.
fn walls(r: &ClipRect, hs: &mut Vec<Seg>, vs: &mut Vec<Seg>) {
    hs.push(Seg { horiz: true, pos: r.y1, a: r.x1, b: r.x2 });
    hs.push(Seg { horiz: true, pos: r.y2, a: r.x1, b: r.x2 });
    vs.push(Seg { horiz: false, pos: r.x1, a: r.y1, b: r.y2 });
    vs.push(Seg { horiz: false, pos: r.x2, a: r.y1, b: r.y2 });
}

/// 칸 클립 → 표 격자들(넓이 작은 것부터 — 안쪽 표가 글을 먼저 가져간다).
pub(crate) fn clip_grids(rects: &[ClipRect], page_w: f64, page_h: f64) -> Vec<Grid> {
    if rects.len() > MAX_CLIPS {
        return Vec::new();
    }
    let page_area = page_w * page_h;
    let mut cells: Vec<ClipRect> = Vec::new();
    for r in rects {
        if r.w() < CLIP_MIN_W || r.h() < CLIP_MIN_H {
            continue;
        }
        if page_area > 0.0 && r.area() >= page_area * CLIP_MAX_PAGE_FRAC {
            continue;
        }
        if cells.iter().any(|c| same_rect(c, r)) {
            continue;
        }
        cells.push(*r);
    }
    let n = cells.len();
    if n < CLIP_MIN_GROUP {
        return Vec::new();
    }
    // 층
    let straddles = |a: &ClipRect, b: &ClipRect| {
        let (ix, iy) = (overlap(a.x1, a.x2, b.x1, b.x2), overlap(a.y1, a.y2, b.y1, b.y2));
        if ix <= CLIP_EDGE_TOL || iy <= CLIP_EDGE_TOL || contains(a, b) || contains(b, a) {
            return false;
        }
        let inside = ix * iy / b.area();
        inside > STRADDLE_MIN && inside < 1.0 - STRADDLE_MIN
    };
    let can_parent: Vec<bool> = (0..n).map(|i| !(0..n).any(|j| i != j && straddles(&cells[i], &cells[j]))).collect();
    let mut parent: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        for j in 0..n {
            if i == j || !can_parent[j] || cells[j].area() <= cells[i].area() || !contains(&cells[j], &cells[i]) {
                continue;
            }
            match parent[i] {
                Some(cur) if !contains(&cells[cur], &cells[j]) => {}
                _ => parent[i] = Some(j),
            }
        }
    }
    let is_container: Vec<bool> = (0..n).map(|p| parent.contains(&Some(p))).collect();
    // 표 겉 클립
    let mut tile_parent = vec![false; n];
    for p in 0..n {
        if !is_container[p] {
            continue;
        }
        let kids: Vec<&ClipRect> = (0..n).filter(|&i| parent[i] == Some(p)).map(|i| &cells[i]).collect();
        if kids.len() < CLIP_MIN_GROUP {
            continue;
        }
        let x1 = kids.iter().map(|k| k.x1).fold(f64::INFINITY, f64::min);
        let y1 = kids.iter().map(|k| k.y1).fold(f64::INFINITY, f64::min);
        let x2 = kids.iter().map(|k| k.x2).fold(f64::NEG_INFINITY, f64::max);
        let y2 = kids.iter().map(|k| k.y2).fold(f64::NEG_INFINITY, f64::max);
        let c = &cells[p];
        if (x1 - c.x1).abs().max((x2 - c.x2).abs()).max((y1 - c.y1).abs()).max((y2 - c.y2).abs()) <= CLIP_COORD_TOL {
            tile_parent[p] = true;
        }
    }
    let table_clip: Vec<bool> = (0..n).map(|p| tile_parent[p] && !(0..n).any(|i| i != p && parent[i] == parent[p] && !tile_parent[i] && adjacent(&cells[i], &cells[p]))).collect();
    // 이웃 무리(같은 부모끼리)
    let mut root: Vec<usize> = (0..n).collect();
    for i in 0..n {
        if table_clip[i] {
            continue;
        }
        for j in (i + 1)..n {
            if table_clip[j] || parent[i] != parent[j] || !adjacent(&cells[i], &cells[j]) {
                continue;
            }
            let (a, b) = (find(&mut root, i), find(&mut root, j));
            if a != b {
                root[a] = b;
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut gi: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in 0..n {
        if table_clip[i] {
            continue;
        }
        let r = find(&mut root, i);
        let k = *gi.entry(r).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[k].push(i);
    }
    let mut grids: Vec<(f64, Grid)> = Vec::new();
    for idxs in groups {
        if idxs.len() < CLIP_MIN_GROUP {
            continue;
        }
        let members: Vec<ClipRect> = idxs.iter().map(|&i| cells[i]).collect();
        let cols = drop_sliver_gaps(cluster_coords(members.iter().flat_map(|r| [r.x1, r.x2]).collect()));
        let mut rows = cluster_coords(members.iter().flat_map(|r| [r.y1, r.y2]).collect());
        rows.reverse();
        if rows.len() < 2 || cols.len() < 2 {
            continue;
        }
        let (nr, nc) = (rows.len() - 1, cols.len() - 1);
        let mut occupied = vec![false; nr * nc];
        let (mut hs, mut vs) = (Vec::new(), Vec::new());
        let mut placed = 0usize;
        for r in &members {
            let (c0, c1) = (nearest(&cols, r.x1), nearest(&cols, r.x2));
            let (r0, r1) = (nearest(&rows, r.y2), nearest(&rows, r.y1));
            if c1 <= c0 || r1 <= r0 {
                continue;
            }
            if (r0..r1).any(|rr| (c0..c1).any(|cc| occupied[rr * nc + cc])) {
                continue;
            }
            for rr in r0..r1 {
                for cc in c0..c1 {
                    occupied[rr * nc + cc] = true;
                }
            }
            placed += 1;
            walls(&ClipRect { x1: cols[c0], x2: cols[c1], y1: rows[r1], y2: rows[r0] }, &mut hs, &mut vs);
        }
        if placed < CLIP_MIN_GROUP {
            continue;
        }
        for rr in 0..nr {
            for cc in 0..nc {
                if !occupied[rr * nc + cc] {
                    walls(&ClipRect { x1: cols[cc], x2: cols[cc + 1], y1: rows[rr + 1], y2: rows[rr] }, &mut hs, &mut vs);
                }
            }
        }
        let area = (cols[nc] - cols[0]) * (rows[0] - rows[nr]);
        grids.push((area, Grid::from_parts(rows, cols, hs, vs)));
    }
    grids.sort_by(|a, b| a.0.total_cmp(&b.0));
    grids.into_iter().map(|(_, g)| g).collect()
}

/// 클립 격자 안에 든 괘선 격자를 버린다(`dropGridsInside`).
pub(crate) fn drop_line_grids_inside(line: Vec<Grid>, clip: &[Grid]) -> Vec<Grid> {
    line.into_iter()
        .filter(|g| {
            !clip.iter().any(|c| g.left() >= c.left() - CLIP_EDGE_TOL && g.right() <= c.right() + CLIP_EDGE_TOL && g.top() <= c.top() + CLIP_EDGE_TOL && g.bottom() >= c.bottom() - CLIP_EDGE_TOL)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x1: f64, y1: f64, x2: f64, y2: f64) -> ClipRect {
        ClipRect { x1, y1, x2, y2 }
    }

    #[test]
    fn borderless_form_cells_make_a_grid_with_merged_cell() {
        // 2행 × 3열, 위 행 첫 두 칸은 한 클립(병합). 같은 칸을 문단마다 다시 깐 클립 하나는 지운다
        let rects = vec![
            r(0.0, 50.0, 200.0, 100.0),
            r(200.0, 50.0, 300.0, 100.0),
            r(0.0, 0.0, 100.0, 50.0),
            r(100.0, 0.0, 200.0, 50.0),
            r(200.0, 0.0, 300.0, 50.0),
            r(200.2, 0.1, 300.0, 50.0),
        ];
        let g = clip_grids(&rects, 600.0, 800.0);
        assert_eq!(g.len(), 1);
        let g = &g[0];
        assert_eq!(g.rows.len(), 3);
        assert_eq!(g.cols.len(), 4);
        assert_eq!(g.anchors(), vec![0, 0, 2, 3, 4, 5]);
    }

    #[test]
    fn lone_box_page_frame_and_table_clip_are_not_cells() {
        // 홀로 선 글상자, 쪽 거의 전체 클립, 표 겉 클립(자식 테두리와 같음)
        let rects = vec![r(10.0, 10.0, 590.0, 790.0), r(400.0, 700.0, 500.0, 720.0)];
        assert!(clip_grids(&rects, 600.0, 800.0).is_empty());
        let rects = vec![r(0.0, 0.0, 200.0, 100.0), r(0.0, 50.0, 100.0, 100.0), r(100.0, 50.0, 200.0, 100.0), r(0.0, 0.0, 200.0, 50.0)];
        let g = clip_grids(&rects, 600.0, 800.0);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].rows.len(), g[0].cols.len()), (3, 3));
    }

    #[test]
    fn nested_table_is_its_own_grid_smallest_first() {
        // 바깥 2×1 표의 아래 칸 안에 2×2 표
        let rects = vec![
            r(0.0, 100.0, 300.0, 150.0),
            r(0.0, 0.0, 300.0, 100.0),
            r(10.0, 50.0, 150.0, 90.0),
            r(150.0, 50.0, 290.0, 90.0),
            r(10.0, 10.0, 150.0, 50.0),
            r(150.0, 10.0, 290.0, 50.0),
        ];
        let g = clip_grids(&rects, 600.0, 800.0);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].left(), 10.0);
        assert_eq!(g[1].left(), 0.0);
        let line = vec![g[0].clone()];
        assert!(drop_line_grids_inside(line, &g[1..]).is_empty());
    }
}
