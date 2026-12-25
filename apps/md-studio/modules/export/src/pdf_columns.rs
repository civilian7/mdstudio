//! PDF 들여오기 9차 H — 기하만으로 두 단 찾기(원본 kordoc `src/pdf/two-column.ts` `detectColumnGutter`·
//! `detectPersistentColumnGutter`).
//!
//! kordoc 은 pdf.js TextItem(보통 한 줄 조각)을 받는다. 여기 글 조각은 낱말 단위라 같은 줄에서 0.8em 안으로 붙은 조각을 먼저
//! 구절로 묶어(`phrases`) 같은 꼴로 만든 뒤 규칙을 건다:
//! - 내용 폭 300pt 이상, 폭 55% 넘는 구절(전폭 제목·표 머리)은 훑기에서 뺀다.
//! - 가운데 30~70% 를 2pt(최대 400칸) 간격으로 훑어 덮는 구절 높이 합이 가장 작은 x — 그 합이 전체의 6% 를 넘으면 두 단 아님.
//! - 양쪽 구절 5개 이상, 높이 합 비 0.3 이상, 양쪽 세로 범위가 합친 범위의 45% 이상, 좌우 폭 대칭 0.5 이상.
//! - 줄 가드: 양쪽 글 줄이 12줄 이상, 같은 줄의 왼끝~오른시작이 12pt 안인 줄 1개까지(낱말 틈을 뚫은 골), 양쪽에 함께 있는 줄이
//!   적은 쪽의 65% 이하(라벨 | 값 짝 표).
//! - 되풀이(`detectPersistentColumnGutter`): 위 80%·위 60% 띠 또는 아래 80%·아래 60% 띠 두 곳에서 10pt 안의 같은 골.

/// 구절 사각형(y 는 기준선, 아래가 원점).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

const GUTTER_SCAN_LO: f64 = 0.3;
const GUTTER_SCAN_HI: f64 = 0.7;
const GUTTER_MAX_SAMPLES: f64 = 400.0;
const WIDE_RECT_RATIO: f64 = 0.55;
const GUTTER_MAX_COVER_RATIO: f64 = 0.06;
const SIDE_MIN_COUNT: usize = 5;
const SIDE_MIN_HEIGHT_RATIO: f64 = 0.3;
const SIDE_MIN_VSPAN_RATIO: f64 = 0.45;
const SIDE_MIN_WIDTH_SYMMETRY: f64 = 0.5;
const MIN_CONTENT_SPAN: f64 = 300.0;
const TEXT_RECT_MAX_H: f64 = 20.0;
const ROW_Y_TOL: f64 = 2.0;
const SIDE_MIN_TEXT_ROWS: usize = 12;
const CROSS_ROW_TINY_GAP: f64 = 12.0;
const MAX_TINY_GAP_ROWS: usize = 1;
const MAX_BOTH_SIDE_ROW_RATIO: f64 = 0.65;
const BLOCK_DOMINANT_TEXT_RECTS: usize = 10;

/// 한 줄 조각들(x 순서 아님) → 0.8em 안으로 붙은 것끼리 묶은 구절.
pub(crate) fn phrases(row: &[(f64, f64, f64, f64)]) -> Vec<Rect> {
    let mut v: Vec<(f64, f64, f64, f64)> = row.to_vec();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Rect> = Vec::new();
    for (x, y, w, size) in v {
        if let Some(last) = out.last_mut()
            && x - (last.x + last.w) <= size.max(last.h) * 0.8
        {
            last.w = (x + w - last.x).max(last.w);
            last.h = last.h.max(size);
            continue;
        }
        out.push(Rect { x, y, w, h: size });
    }
    out
}

/// `detectColumnGutter`.
pub(crate) fn detect_column_gutter(rects: &[Rect]) -> Option<f64> {
    if rects.len() < 8 {
        return None;
    }
    let (min_x, max_x) = rects.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| (a.min(r.x), b.max(r.x + r.w)));
    let span = max_x - min_x;
    if !span.is_finite() || span < MIN_CONTENT_SPAN {
        return None;
    }
    let narrow: Vec<Rect> = rects.iter().copied().filter(|r| r.w < span * WIDE_RECT_RATIO && r.w > 0.0 && r.h > 0.0).collect();
    if narrow.len() < SIDE_MIN_COUNT * 2 {
        return None;
    }
    let total_h: f64 = narrow.iter().map(|r| r.h).sum();
    if total_h <= 0.0 {
        return None;
    }
    let (lo, hi) = (min_x + span * GUTTER_SCAN_LO, min_x + span * GUTTER_SCAN_HI);
    let step = 2f64.max((hi - lo) / GUTTER_MAX_SAMPLES);
    let (mut gx, mut best) = (0.0, f64::INFINITY);
    let mut x = lo;
    while x <= hi {
        let cover: f64 = narrow.iter().filter(|r| r.x < x && r.x + r.w > x).map(|r| r.h).sum();
        if cover < best {
            best = cover;
            gx = x;
        }
        x += step;
    }
    if best > total_h * GUTTER_MAX_COVER_RATIO {
        return None;
    }
    let left: Vec<Rect> = narrow.iter().copied().filter(|r| r.x + r.w <= gx).collect();
    let right: Vec<Rect> = narrow.iter().copied().filter(|r| r.x >= gx).collect();
    if left.len() < SIDE_MIN_COUNT || right.len() < SIDE_MIN_COUNT {
        return None;
    }
    let stats = |side: &[Rect]| {
        let (mut x1, mut x2, mut y1, mut y2, mut hs) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, 0.0);
        for r in side {
            x1 = x1.min(r.x);
            x2 = x2.max(r.x + r.w);
            y1 = y1.min(r.y);
            y2 = y2.max(r.y + r.h);
            hs += r.h;
        }
        (x2 - x1, y2 - y1, y1, y2, hs)
    };
    let (lw, lv, ly1, ly2, lh) = stats(&left);
    let (rw, rv, ry1, ry2, rh) = stats(&right);
    if lh.min(rh) / lh.max(rh) < SIDE_MIN_HEIGHT_RATIO {
        return None;
    }
    let union = ly2.max(ry2) - ly1.min(ry1);
    if union <= 0.0 || lv / union < SIDE_MIN_VSPAN_RATIO || rv / union < SIDE_MIN_VSPAN_RATIO {
        return None;
    }
    if lw.min(rw) / lw.max(rw) < SIDE_MIN_WIDTH_SYMMETRY {
        return None;
    }
    let lt: Vec<&Rect> = left.iter().filter(|r| r.h <= TEXT_RECT_MAX_H).collect();
    let rt: Vec<&Rect> = right.iter().filter(|r| r.h <= TEXT_RECT_MAX_H).collect();
    if lt.len() + rt.len() >= BLOCK_DOMINANT_TEXT_RECTS {
        // 줄마다 (왼쪽 단 줄 머리, 왼쪽 단 줄 끝, 오른쪽 단 줄 머리)
        let mut rows: std::collections::BTreeMap<i64, (f64, f64, f64)> = Default::default();
        let key = |y: f64| (y / ROW_Y_TOL).round() as i64;
        for r in &lt {
            let e = rows.entry(key(r.y)).or_insert((f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY));
            e.0 = e.0.min(r.x);
            e.1 = e.1.max(r.x + r.w);
        }
        let l_rows = rows.len();
        for r in &rt {
            let e = rows.entry(key(r.y)).or_insert((f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY));
            e.2 = e.2.min(r.x);
        }
        let r_rows = rows.values().filter(|e| e.2 < f64::INFINITY).count();
        let both: Vec<&(f64, f64, f64)> = rows.values().filter(|e| e.1 > f64::NEG_INFINITY && e.2 < f64::INFINITY).collect();
        let tiny = both.iter().filter(|e| e.2 - e.1 < CROSS_ROW_TINY_GAP).count();
        if l_rows < SIDE_MIN_TEXT_ROWS || r_rows < SIDE_MIN_TEXT_ROWS || tiny > MAX_TINY_GAP_ROWS {
            return None;
        }
        if both.len() as f64 / l_rows.min(r_rows) as f64 > MAX_BOTH_SIDE_ROW_RATIO && !same_indent_columns(&rows, lw, rw) {
            return None;
        }
        // (kordoc 4.22.8) 거터를 가로지르는 전폭 글줄이 적은 쪽 단의 줄 수만큼 있으면 한 단 본문이다 — 전폭 줄을 빼고 남은 낱말 조각만으로
        // 거터가 보였다
        let (lo_y, hi_y) = (ly1.max(ry1), ly2.min(ry2));
        let wide_cross: std::collections::BTreeSet<i64> = rects
            .iter()
            .filter(|r| r.h <= TEXT_RECT_MAX_H && r.w >= span * WIDE_RECT_RATIO && r.x < gx && r.x + r.w > gx && r.y >= lo_y && r.y <= hi_y)
            .map(|r| key(r.y))
            .collect();
        if wide_cross.len() >= l_rows.min(r_rows) {
            return None;
        }
    }
    Some(gx)
}

/// 같은 줄 격자에 맞춘 두 단(kordoc 4.24.32 `sameIndentColumns` — 시험지: 문항 머리 0pt · 선지 8pt 들여쓰기가 양 단에 같다): 양 단 줄
/// 머리 들여쓰기 자리(2pt 안 줄 머리를 한 자리로 묶어 두 줄 이상 쓰인 자리, 가장 왼쪽 자리 기준, 6곳 이하)가 적은 쪽 2곳 이상 모두 다른
/// 쪽 자리와 2pt 안으로 맞고 단 폭이 거의 같으면, 좌우 동시 줄이 많아도 단이다.
fn same_indent_columns(rows: &std::collections::BTreeMap<i64, (f64, f64, f64)>, lw: f64, rw: f64) -> bool {
    if lw.min(rw) / lw.max(rw) < 0.9 {
        return false;
    }
    let stops = |starts: Vec<f64>| -> Vec<f64> {
        let mut xs: Vec<f64> = starts.into_iter().filter(|x| x.is_finite()).collect();
        xs.sort_by(f64::total_cmp);
        let mut groups: Vec<Vec<f64>> = Vec::new();
        for x in xs {
            match groups.last_mut() {
                Some(g) if x - g[g.len() - 1] <= 2.0 => g.push(x),
                _ => groups.push(vec![x]),
            }
        }
        let kept: Vec<f64> = groups.iter().filter(|g| g.len() >= 2).map(|g| g.iter().sum::<f64>() / g.len() as f64).collect();
        kept.iter().map(|x| x - kept[0]).collect()
    };
    let l = stops(rows.values().map(|e| e.0).collect());
    let r = stops(rows.values().map(|e| e.2).collect());
    let (few, many) = if l.len() <= r.len() { (l, r) } else { (r, l) };
    few.len() >= 2 && many.len() <= 6 && few.iter().all(|o| many.iter().any(|m| (o - m).abs() <= 2.0))
}

/// `detectPersistentColumnGutter`.
pub(crate) fn persistent_column_gutter(rects: &[Rect]) -> Option<f64> {
    if rects.len() < 24 {
        return None;
    }
    let (min_y, max_y) = rects.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| (a.min(r.y), b.max(r.y)));
    let span = max_y - min_y;
    if !span.is_finite() || span < 200.0 {
        return None;
    }
    let pick = |keep: &dyn Fn(f64) -> bool| rects.iter().copied().filter(|r| keep(r.y)).collect::<Vec<_>>();
    // (kordoc 4.24.32) 두 띠 거터가 10pt 넘게 떨어져도 좁은 띠 안에서 그 사이를 지나는 글 상자가 없으면 같은 빈 띠 안이다
    let same = |a: f64, b: f64, band: &[Rect]| (a - b).abs() <= 10.0 || !band.iter().any(|r| r.x < a.max(b) && r.x + r.w > a.min(b));
    let (up80, up60) = (pick(&|y| y >= min_y + span * 0.2), pick(&|y| y >= min_y + span * 0.4));
    if let Some(a) = detect_column_gutter(&up80)
        && let Some(b) = detect_column_gutter(&up60)
        && same(a, b, &up60)
    {
        return Some((a + b) / 2.0);
    }
    let (low80, low60) = (pick(&|y| y <= max_y - span * 0.2), pick(&|y| y <= max_y - span * 0.4));
    let a = detect_column_gutter(&low80)?;
    let b = detect_column_gutter(&low60)?;
    same(a, b, &low60).then_some((a + b) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_columns_under_a_full_width_title() {
        // 전폭 제목 3줄 + 두 단 본문 20줄(단 사이 30pt)
        let mut rects = Vec::new();
        for k in 0..3 {
            rects.extend(phrases(&[(50.0, 800.0 - k as f64 * 14.0, 500.0, 10.0)]));
        }
        for k in 0..20 {
            let y = 740.0 - k as f64 * 12.0;
            // 두 단은 따로 조판돼 기준선이 어긋난다(같은 줄 짝이 아님)
            rects.extend(phrases(&[(50.0, y, 120.0, 10.0), (172.0, y, 113.0, 10.0)]));
            rects.extend(phrases(&[(315.0, y - 5.0, 235.0, 10.0)]));
        }
        let g = detect_column_gutter(&rects).expect("두 단");
        assert!(g > 285.0 && g < 315.0, "{g}");
        // 한 단 글(줄마다 전폭)은 아님
        let one: Vec<Rect> = (0..30).flat_map(|k| phrases(&[(50.0, 800.0 - k as f64 * 12.0, 500.0, 10.0)])).collect();
        assert!(detect_column_gutter(&one).is_none());
        // 라벨 | 값 짝(모든 줄이 양쪽) — 표지 두 단 아님
        let pairs: Vec<Rect> = (0..30).flat_map(|k| phrases(&[(50.0, 800.0 - k as f64 * 12.0, 200.0, 10.0), (330.0, 800.0 - k as f64 * 12.0, 200.0, 10.0)])).collect();
        assert!(detect_column_gutter(&pairs).is_none());
    }

    /// kordoc 4.24.32 같은 줄 격자 두 단(시험지 문항 0pt·선지 8pt) · 4.22.8 전폭 글줄이 가로지르는 한 단.
    #[test]
    fn upstream_same_indent_columns_and_wide_cross_rows() {
        // 양 단이 같은 줄 격자 + 같은 들여쓰기 자리 두 곳 — 좌우 동시 줄이 많아도 두 단
        let exam: Vec<Rect> = (0..30)
            .flat_map(|k| {
                let (y, ind) = (800.0 - k as f64 * 12.0, if k % 3 == 0 { 0.0 } else { 8.0 });
                phrases(&[(50.0 + ind, y, 200.0 - ind, 10.0), (330.0 + ind, y, 200.0 - ind, 10.0)])
            })
            .collect();
        let g = detect_column_gutter(&exam).expect("시험지 두 단");
        assert!((250.0..330.0).contains(&g), "{g}");
        // 따로 조판된 두 단이라도 전폭 글줄이 적은 쪽 단 줄 수만큼 가로지르면 한 단
        let mut rects: Vec<Rect> = Vec::new();
        for k in 0..15 {
            let y = 800.0 - k as f64 * 24.0;
            rects.extend(phrases(&[(50.0, y, 200.0, 10.0)]));
            rects.extend(phrases(&[(330.0, y - 6.0, 200.0, 10.0)]));
        }
        assert!(detect_column_gutter(&rects).is_some());
        // 두 단이 함께 있는 높이(464~804) 안의 전폭 줄 15개
        for k in 0..15 {
            rects.extend(phrases(&[(50.0, 790.0 - k as f64 * 22.0, 480.0, 10.0)]));
        }
        assert!(detect_column_gutter(&rects).is_none());
    }
}
