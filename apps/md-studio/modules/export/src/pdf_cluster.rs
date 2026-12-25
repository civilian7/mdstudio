//! PDF 들여오기 9차 H — 괘선 없는 표(글 정렬 무리) 찾기. 원본 kordoc `src/pdf/cluster-detector.ts`
//! (Apache-2.0 ODL `ClusterTableConsumer` 를 kordoc 이 다시 짠 것)의 `detectClusterTables` 핵심을 옮겼다.
//!
//! 순서(이름은 원본 함수):
//! 1. `mergeEvenSpacedClusters`: 한글·숫자 한 글자 조각이 셋 이상 고른 간격(최대/최소 ≤ 3)으로 이어지면 한 낱말로.
//! 2. `groupByBaseline`(3pt) → `mergeOverlappingRows`(첨자 조각 줄을 본문 줄에).
//! 3. `detectHeaderRow`: 2~6조각·조각마다 8자 이내·한글 포함·글머리 기호 없음·폭이 글 범위 40% 이상·조각 사이 2.5em 틈 하나 이상이고
//!    뒤 줄 셋 이상이 머리 열 둘 이상에 맞으면 머리 행 → 머리 조각 사이 가운데를 열 경계로(`countMatchedColumnsRange`)
//!    `mergeMultiLineRows`·`findTableRegionsByHeader`.
//! 4. 머리가 없으면 `hasSuspiciousGaps`(max(2em, 20pt) 틈) 줄이 셋 이상일 때 그 줄들의 x 무리(15pt, 줄 40% 이상)를 열로
//!    `findTableRegions` → 영역 안 줄로 열을 다시 세워 더 적으면 그것으로.
//! 5. `buildClusterTable`: 한 조각 줄은 한 칸(전폭), 그 밖은 `assignRowItems`(줄 안 큰 틈 N-1 개로 나눠 가까운 열에), 빈 행이 절반 넘거나
//!    빈 열이 있으면 표 아님, 후처리 ① 한 열만 찬 줄 = 앞 행 칸에 이어 붙임 ② 번호만 있는 행 + 다음 행 합침.
//! 6. 강등: `isTwoColumnProse`(두 단 본문)·`isProseTable`(긴 문장 칸이 대부분이고 짧은 이름표 열이 없음).
//!
//! 7. `sideTabGlyphs`(쪽 옆 세로 색인 탭 글자)·`isChartTable`(벡터 차트 축 숫자 격자)도 옮겼다 — 호출 측이 탭 글자는 쪽에서 빼고(kordoc
//!    `removeSideTabs` 처럼 글 흐름에도 남기지 않는다), 차트 격자는 표로 내지 않는다.
//!
//! 8. (10차) 작은 표 셋: `detectCompactStatisticalTables`(머리 4~12칸 + 값 한 줄, 값 절반 이상 수치·칸 왼끝 맞음 — 줄이 셋 미만인
//!    영역과 다른 표를 찾은 뒤 남은 줄에서), `detectAlignedTwoColumnTables`(두 칸 줄 셋 이상이 두 x 에 맞음 + 위 제목 줄),
//!    `detectSparseTwoColumnTables`(두 칸 머리 + 첫 칸에만 짧은 값 줄 셋 이상). 원본 조각은 pdf.js 글 런(구절)이고 여기 조각은 낱말이라,
//!    낱말 틈(글자 크기 0.6배 이하)으로 이어 붙인 구절을 칸으로 센다(`phrase_cells`). 머리행 서체 규칙(`styledHeader`)은 pdf-extract 가
//!    글꼴 이름을 주지 않아 빼고 수치 규칙만.

use std::collections::HashSet;

const Y_TOL: f64 = 3.0;
const COL_CLUSTER_TOL: f64 = 15.0;
const MIN_ROWS: usize = 3;
const MIN_COLS: usize = 2;
const MIN_GAP_FACTOR: f64 = 2.0;
const MIN_GAP_ABSOLUTE: f64 = 20.0;
const MIN_COL_FILL_RATIO: f64 = 0.4;

/// 표 찾기 재료 조각(원본 글 조각 번호 묶음).
#[derive(Clone, Debug)]
pub(crate) struct CItem {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub size: f64,
    pub space_before: bool,
    /// 원본 조각 번호들
    pub src: Vec<usize>,
}

impl CItem {
    fn right(&self) -> f64 {
        self.x + self.w
    }
    fn len(&self) -> usize {
        self.text.chars().count()
    }
}

#[derive(Clone, Debug)]
struct Row {
    y: f64,
    items: Vec<CItem>,
}

#[derive(Clone, Copy, Debug)]
struct Col {
    x: f64,
    count: usize,
}

/// 찾은 표: 칸 글(행마다), 쓴 조각 번호, 상자(x1, 아래 y, x2, 위 y).
#[derive(Debug)]
pub(crate) struct ClusterTable {
    pub cells: Vec<Vec<String>>,
    pub used: Vec<usize>,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

fn single_kor_digit(t: &str) -> bool {
    let mut c = t.chars();
    matches!((c.next(), c.next()), (Some(x), None) if ('가'..='힣').contains(&x) || x.is_ascii_digit())
}

fn group_by_baseline(items: Vec<CItem>) -> Vec<Row> {
    let mut sorted = items;
    sorted.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Row> = Vec::new();
    for it in sorted {
        match rows.last_mut() {
            Some(r) if (it.y - r.y).abs() <= Y_TOL => r.items.push(it),
            _ => rows.push(Row { y: it.y, items: vec![it] }),
        }
    }
    rows
}

fn merge_even_spaced(items: Vec<CItem>) -> Vec<CItem> {
    let mut out = Vec::new();
    for row in group_by_baseline(items) {
        let mut s = row.items;
        s.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut i = 0;
        while i < s.len() {
            if single_kor_digit(&s[i].text) {
                let mut end = i + 1;
                while end < s.len() && single_kor_digit(&s[end].text) {
                    if s[end].space_before {
                        break;
                    }
                    let gap = s[end].x - s[end - 1].right();
                    let fs = s[end].size;
                    if gap < fs * 0.1 || gap > fs * 3.0 {
                        break;
                    }
                    end += 1;
                }
                if end - i >= 3 {
                    let gaps: Vec<f64> = (i + 1..end).map(|g| s[g].x - s[g - 1].right()).collect();
                    let (mn, mx) = gaps.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), g| (a.min(*g), b.max(*g)));
                    if mn > 0.0 && mx / mn <= 3.0 {
                        let run = &s[i..end];
                        out.push(CItem {
                            text: run.iter().map(|r| r.text.as_str()).collect(),
                            x: run[0].x,
                            y: run[0].y,
                            w: run[run.len() - 1].right() - run[0].x,
                            size: run[0].size,
                            space_before: run[0].space_before,
                            src: run.iter().flat_map(|r| r.src.iter().copied()).collect(),
                        });
                        i = end;
                        continue;
                    }
                }
            }
            out.push(s[i].clone());
            i += 1;
        }
    }
    out
}

fn row_band(r: &Row) -> (f64, f64, f64) {
    let bottom = r.items.iter().map(|i| i.y).fold(f64::INFINITY, f64::min);
    let top = r.items.iter().map(|i| i.y + i.size).fold(f64::NEG_INFINITY, f64::max);
    (bottom, top, top - bottom)
}

fn is_fragment_row(r: &Row) -> bool {
    r.items.iter().all(|i| i.len() <= 8) && r.items.len() <= 3
}

fn merge_overlapping_rows(rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for cur in rows {
        if let Some(prev) = out.last_mut() {
            let (ab, at, ah) = row_band(prev);
            let (bb, bt, bh) = row_band(&cur);
            let ov = at.min(bt) - ab.max(bb);
            let prev_frag = is_fragment_row(prev) && ah <= bh * 0.8 && ov >= ah * 0.5;
            let cur_frag = is_fragment_row(&cur) && bh <= ah * 0.8 && ov >= bh * 0.5;
            if prev_frag || cur_frag {
                let y = if prev_frag { cur.y } else { prev.y };
                prev.items.extend(cur.items);
                prev.y = y;
                continue;
            }
        }
        out.push(cur);
    }
    out
}

fn sorted_items(r: &Row) -> Vec<CItem> {
    let mut v = r.items.clone();
    v.sort_by(|a, b| a.x.total_cmp(&b.x));
    v
}

fn has_suspicious_gaps(r: &Row) -> bool {
    if r.items.len() < 2 {
        return false;
    }
    let s = sorted_items(r);
    if s.len() == 2 && s[1].len() > 20 {
        return false;
    }
    let avg = s.iter().map(|i| i.size).sum::<f64>() / s.len() as f64;
    let min_gap = (avg * MIN_GAP_FACTOR).max(MIN_GAP_ABSOLUTE);
    (1..s.len()).any(|i| s[i].x - s[i - 1].right() >= min_gap)
}

fn extract_columns(rows: &[&Row]) -> Vec<Col> {
    let mut xs: Vec<f64> = rows.iter().flat_map(|r| r.items.iter().map(|i| i.x)).collect();
    if xs.is_empty() {
        return Vec::new();
    }
    xs.sort_by(f64::total_cmp);
    let mut cl = Vec::new();
    let mut start = 0;
    for i in 1..=xs.len() {
        if i == xs.len() || xs[i] - xs[i - 1] > COL_CLUSTER_TOL {
            let sl = &xs[start..i];
            cl.push(Col { x: (sl.iter().sum::<f64>() / sl.len() as f64).round(), count: sl.len() });
            start = i;
        }
    }
    let min_count = 2usize.max((rows.len() as f64 * MIN_COL_FILL_RATIO).floor() as usize);
    cl.retain(|c| c.count >= min_count);
    cl
}

fn count_matched(r: &Row, cols: &[Col]) -> usize {
    let mut m = HashSet::new();
    for it in &r.items {
        if let Some(ci) = cols.iter().position(|c| (it.x - c.x).abs() <= COL_CLUSTER_TOL * 2.0) {
            m.insert(ci);
        }
    }
    m.len()
}

fn count_matched_range(r: &Row, head: &[CItem]) -> usize {
    let bounds: Vec<(f64, f64)> = (0..head.len())
        .map(|ci| {
            let left = if ci == 0 { 0.0 } else { (head[ci - 1].right() + head[ci].x) / 2.0 };
            let right = if ci == head.len() - 1 { f64::INFINITY } else { (head[ci].right() + head[ci + 1].x) / 2.0 };
            (left, right)
        })
        .collect();
    let mut m = HashSet::new();
    for it in &r.items {
        if let Some(ci) = bounds.iter().position(|(l, rr)| it.x >= *l && it.x < *rr) {
            m.insert(ci);
        }
    }
    m.len()
}

fn detect_header(rows: &[Row]) -> Option<(Vec<Col>, usize)> {
    let all = rows.iter().flat_map(|r| &r.items);
    let (minx, maxx) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), i| (a.min(i.x), b.max(i.right())));
    let span = maxx - minx;
    if span <= 0.0 || !span.is_finite() {
        return None;
    }
    for (ri, row) in rows.iter().enumerate() {
        if row.items.len() < MIN_COLS || row.items.len() > 6 || row.items.iter().any(|i| i.len() > 8) {
            continue;
        }
        if !row.items.iter().any(|i| i.text.chars().any(|c| ('가'..='힣').contains(&c))) {
            continue;
        }
        if row.items.iter().any(|i| i.text.starts_with(['□', '■', '○', '●', '·', '※', '▶', '▷', '◆', '◇', '-'])) {
            continue;
        }
        let s = sorted_items(row);
        let xspan = s[s.len() - 1].right() - s[0].x;
        if xspan / span < 0.4 {
            continue;
        }
        let avg = s.iter().map(|i| i.size).sum::<f64>() / s.len() as f64;
        if !(1..s.len()).any(|i| s[i].x - s[i - 1].right() >= avg * 2.5) {
            continue;
        }
        let cols: Vec<Col> = s.iter().map(|i| Col { x: i.x, count: 0 }).collect();
        // (kordoc 4.24.31) 맞은 행이 모두 열 틈(1.5em) 없는 줄이면 낱말 아이템이 폭을 덮은 본문이다 — 고시안 머리 "○○고시 제 호" 아래
        // 본문이 3열 표가 됐다
        let (mut matched, mut gapped) = (0, 0);
        for r in rows.iter().skip(ri + 1) {
            if matched >= MIN_ROWS + 2 && gapped > 0 {
                break;
            }
            if count_matched_range(r, &s) < MIN_COLS {
                continue;
            }
            matched += 1;
            let line = sorted_items(r);
            if (1..line.len()).any(|k| line[k].x - line[k - 1].right() >= line[k].size.max(line[k - 1].size) * 1.5) {
                gapped += 1;
            }
        }
        if matched < MIN_ROWS || gapped == 0 {
            continue;
        }
        return Some((cols, ri));
    }
    None
}

fn col_of(cols: &[Col], x: f64) -> Option<usize> {
    let mut ci = None;
    for (c, col) in cols.iter().enumerate() {
        if col.x <= x + COL_CLUSTER_TOL {
            ci = Some(c);
        }
    }
    ci
}

fn starts_new_record(prev: &Row, cur: &Row, cols: &[Col]) -> bool {
    let pc: HashSet<Option<usize>> = prev.items.iter().map(|p| col_of(cols, p.x)).collect();
    if pc.len() < 2 {
        return false;
    }
    cur.items.iter().any(|it| {
        let Some(ci) = col_of(cols, it.x) else { return false };
        if ci + 1 >= cols.len() || it.right() <= cols[ci + 1].x + COL_CLUSTER_TOL {
            return false;
        }
        prev.items.iter().any(|p| col_of(cols, p.x) == Some(ci))
    })
}

fn merge_multi_line_rows(rows: &[Row], cols: &[Col]) -> Vec<Row> {
    if rows.len() <= 1 {
        return rows.to_vec();
    }
    let sizes: Vec<f64> = rows.iter().flat_map(|r| r.items.iter().map(|i| i.size)).collect();
    let avg = if sizes.is_empty() { 12.0 } else { sizes.iter().sum::<f64>() / sizes.len() as f64 };
    let mut out = vec![rows[0].clone()];
    for cur in &rows[1..] {
        let prev = out.last().unwrap();
        let gap = (prev.y - cur.y).abs();
        let m = count_matched(cur, cols);
        if gap < avg * 1.8 && cur.items.len() <= 2 && (m < MIN_COLS || cur.items.len() == 1) && !starts_new_record(prev, cur, cols) {
            out.last_mut().unwrap().items.extend(cur.items.iter().cloned());
        } else {
            out.push(cur.clone());
        }
    }
    out
}

fn is_prose_line(r: &Row, cols: &[Col]) -> bool {
    let text = r.items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join(" ");
    let text = text.trim();
    if text.chars().count() < 40 {
        return false;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let lower = words.iter().filter(|w| w.starts_with(|c: char| c.is_ascii_lowercase())).count();
    let sentence = text.ends_with(['.', '!', '?', ':']) || text.ends_with('다') || text.ends_with("다.") || lower as f64 >= words.len() as f64 * 0.5;
    if !sentence {
        return false;
    }
    let left = r.items.iter().map(|i| i.x).fold(f64::INFINITY, f64::min);
    let right = r.items.iter().map(|i| i.right()).fold(f64::NEG_INFINITY, f64::max);
    cols.iter().filter(|c| c.x > left + COL_CLUSTER_TOL && c.x < right - COL_CLUSTER_TOL).count() >= 2
}

/// 낱말마다 조각으로 찍힌 고정폭 글줄(kordoc 4.24.5 `isWordLine` — HWP 3.x 한컴 PDF 는 고정폭 글꼴 낱말을 하나하나 따로 찍어 산문
/// 줄의 낱말 시작이 열 x 에 우연히 걸린다): 조각 넷 이상 사이 틈(붙은 조각의 0 틈은 뺌)이 모두 같은 빈칸 하나 폭이면 칸 사이 틈이 없는
/// 글줄이다. 비례 글꼴 표 머리는 낱말 틈과 열 틈이 달라 걸리지 않는다.
fn is_word_line(r: &Row) -> bool {
    const MIN_ITEMS: usize = 4;
    if r.items.len() < MIN_ITEMS {
        return false;
    }
    let s = sorted_items(r);
    let fs = s[0].size;
    let gaps: Vec<f64> = (1..s.len()).map(|k| s[k].x - s[k - 1].right()).filter(|&g| g > fs * 0.05).collect();
    if gaps.len() < MIN_ITEMS - 1 {
        return false;
    }
    let (lo, hi) = gaps.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &g| (a.min(g), b.max(g)));
    hi < fs * 0.75 && hi - lo <= fs * 0.05
}

fn regions_by_header(rows: &[Row], cols: &[Col], head: &[CItem]) -> Vec<Vec<Row>> {
    let mut out = Vec::new();
    let mut cur: Vec<Row> = Vec::new();
    let mut miss = 0;
    let trim = |cur: &mut Vec<Row>| {
        while let Some(last) = cur.last() {
            if count_matched_range(last, head) >= MIN_COLS {
                break;
            }
            cur.pop();
        }
    };
    for row in rows {
        if count_matched_range(row, head) >= MIN_COLS && !is_word_line(row) {
            cur.push(row.clone());
            miss = 0;
        } else if !cur.is_empty() && (row.items.len() <= 2 || miss == 0) && !is_prose_line(row, cols) {
            cur.push(row.clone());
            miss += 1;
        } else {
            trim(&mut cur);
            if cur.len() >= MIN_ROWS {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            miss = 0;
        }
    }
    trim(&mut cur);
    if cur.len() >= MIN_ROWS {
        out.push(cur);
    }
    out
}

fn regions(rows: &[Row], cols: &[Col]) -> Vec<Vec<Row>> {
    let mut out = Vec::new();
    let mut cur: Vec<Row> = Vec::new();
    for row in rows {
        if count_matched(row, cols) >= MIN_COLS && !is_word_line(row) {
            cur.push(row.clone());
        } else if row.items.len() == 1 && !is_prose_line(row, cols) {
            if !cur.is_empty() {
                cur.push(row.clone());
            }
        } else {
            if cur.len() >= MIN_ROWS {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
    }
    if cur.len() >= MIN_ROWS {
        out.push(cur);
    }
    out
}

fn assign_row_items(items: &[CItem], cols: &[Col]) -> Vec<(usize, Vec<CItem>)> {
    if items.is_empty() {
        return Vec::new();
    }
    let nc = cols.len();
    let mut s = items.to_vec();
    s.sort_by(|a, b| a.x.total_cmp(&b.x));
    let gaps: Vec<(usize, f64)> = (1..s.len()).map(|i| (i, s[i].x - s[i - 1].right())).collect();
    let mut sizes: Vec<f64> = gaps.iter().map(|g| g.1).collect();
    sizes.sort_by(f64::total_cmp);
    let median = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
    let thr = if s.len() <= nc + 1 { 12.0 } else { (median * 2.5).max(12.0) };
    let mut sig: Vec<(usize, f64)> = gaps.into_iter().filter(|g| g.1 >= thr).collect();
    sig.sort_by(|a, b| b.1.total_cmp(&a.1));
    sig.truncate(nc.saturating_sub(1));
    sig.sort_by_key(|g| g.0);
    let mut groups: Vec<Vec<CItem>> = Vec::new();
    let mut start = 0;
    for (idx, _) in &sig {
        groups.push(s[start..*idx].to_vec());
        start = *idx;
    }
    groups.push(s[start..].to_vec());
    let centers: Vec<f64> = groups
        .iter()
        .map(|g| {
            let mn = g.iter().map(|i| i.x).fold(f64::INFINITY, f64::min);
            let mx = g.iter().map(|i| i.right()).fold(f64::NEG_INFINITY, f64::max);
            (mn + mx) / 2.0
        })
        .collect();
    let mut cand: Vec<(usize, usize, f64)> = Vec::new();
    for (gi, c) in centers.iter().enumerate() {
        for (ci, col) in cols.iter().enumerate() {
            cand.push((gi, ci, (c - col.x).abs()));
        }
    }
    cand.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut used_g = vec![false; groups.len()];
    let mut used_c = vec![false; nc];
    let mut out: Vec<(usize, Vec<CItem>)> = Vec::new();
    for (gi, ci, _) in cand {
        if used_g[gi] || used_c[ci] {
            continue;
        }
        used_g[gi] = true;
        used_c[ci] = true;
        out.push((ci, groups[gi].clone()));
    }
    for gi in 0..groups.len() {
        if used_g[gi] {
            continue;
        }
        let best = (0..nc).min_by(|&a, &b| (centers[gi] - cols[a].x).abs().total_cmp(&(centers[gi] - cols[b].x).abs())).unwrap_or(0);
        out.push((best, groups[gi].clone()));
    }
    out
}

/// 칸 글 만들기: 조각 번호 묶음 → 글(호출 측이 줄 묶기·이음 규칙을 건다).
pub(crate) type CellText<'a> = &'a dyn Fn(&[usize]) -> String;

fn build_table(rows: &[Row], cols: &[Col], cell_text: CellText) -> Option<ClusterTable> {
    let (nr, nc) = (rows.len(), cols.len());
    if nr < MIN_ROWS || nc < MIN_COLS {
        return None;
    }
    // 칸마다 조각 번호, 한 조각 줄은 전폭(첫 칸)
    let mut srcs: Vec<Vec<Vec<usize>>> = vec![vec![Vec::new(); nc]; nr];
    let mut full = vec![false; nr];
    let mut used = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        if row.items.len() == 1 && nc > 1 {
            srcs[r][0] = row.items[0].src.clone();
            full[r] = true;
            used.extend(row.items[0].src.iter().copied());
            continue;
        }
        for (c, items) in assign_row_items(&row.items, cols) {
            for i in &items {
                srcs[r][c].extend(i.src.iter().copied());
                used.extend(i.src.iter().copied());
            }
        }
    }
    let mut cells: Vec<Vec<String>> = srcs.iter().map(|row| row.iter().map(|s| if s.is_empty() { String::new() } else { cell_text(s) }).collect()).collect();
    let empty_rows = cells.iter().filter(|r| r.iter().all(|c| c.is_empty())).count();
    if empty_rows * 2 > nr {
        return None;
    }
    if (0..nc).any(|c| cells.iter().all(|r| r[c].is_empty())) {
        return None;
    }
    // 후처리 1: 한 열만 찬 줄(첫 칸 빔) → 위 행 칸에 이어 붙임
    for r in (1..nr).rev() {
        let filled: Vec<usize> = (0..nc).filter(|&c| !cells[r][c].trim().is_empty()).collect();
        if filled.len() != 1 || !cells[r][0].trim().is_empty() {
            continue;
        }
        let content = cells[r][filled[0]].trim().to_string();
        if content.starts_with(['○', '●', '▶', '-', '·']) {
            continue;
        }
        if let Some(pr) = (0..r).rev().find(|&pr| cells[pr].iter().any(|c| !c.trim().is_empty())) {
            if full[pr] {
                continue;
            }
            for c in 0..nc {
                if cells[r][c].trim().is_empty() {
                    continue;
                }
                let moved = std::mem::take(&mut srcs[r][c]);
                srcs[pr][c].extend(moved);
                cells[pr][c] = cell_text(&srcs[pr][c]);
            }
            for c in cells[r].iter_mut() {
                c.clear();
            }
        }
    }
    // 후처리 2: 번호만 있는 행(첫·끝 칸만) + 다음 행
    for r in 0..cells.len().saturating_sub(1) {
        let has0 = !cells[r][0].trim().is_empty();
        let has_last = nc > 1 && !cells[r][nc - 1].trim().is_empty();
        let mid_empty = (1..nc.saturating_sub(1)).all(|c| cells[r][c].trim().is_empty());
        if has0 && has_last && mid_empty && cells[r + 1][0].trim().is_empty() && cells[r + 1].iter().any(|c| !c.trim().is_empty()) {
            for c in 1..nc {
                let cur = cells[r + 1][c].trim().to_string();
                if !cur.is_empty() {
                    let t = cells[r][c].trim().to_string();
                    cells[r][c] = if t.is_empty() { cur } else { format!("{t} {cur}") };
                }
            }
            for c in cells[r + 1].iter_mut() {
                c.clear();
            }
        }
    }
    let cells: Vec<Vec<String>> = cells.into_iter().filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect();
    if cells.len() < MIN_ROWS {
        return None;
    }
    let all = rows.iter().flat_map(|r| &r.items);
    let (x1, y1, x2, y2) = all.fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |(a, b, c, d), i| (a.min(i.x), b.min(i.y), c.max(i.right()), d.max(i.y + i.size)));
    Some(ClusterTable { cells, used, x1, y1, x2, y2 })
}

/// 두 단 본문의 단 사이 x(`findTwoColumnProseCutX`) — 아니면 None. 호출 측은 두 단이면 단마다 따로 표를 찾는다(kordoc `page-blocks`).
pub(crate) fn two_column_prose_cut(items: &[CItem]) -> Option<f64> {
    let lines = group_by_baseline(items.to_vec());
    if lines.len() < 8 {
        return None;
    }
    let (minx, maxx) = items.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), i| (a.min(i.x), b.max(i.right())));
    if !(maxx - minx).is_finite() || maxx - minx < 100.0 {
        return None;
    }
    let (lo, hi) = (minx + (maxx - minx) * 0.3, minx + (maxx - minx) * 0.7);
    let step = 2f64.max((hi - lo) / 400.0);
    let (mut cut, mut best) = (0.0, usize::MAX);
    let mut x = lo;
    while x <= hi {
        let cover = lines.iter().filter(|l| l.items.iter().any(|i| i.x < x && i.right() > x)).count();
        if cover < best {
            best = cover;
            cut = x;
        }
        x += step;
    }
    if best as f64 / lines.len() as f64 > 0.15 {
        return None;
    }
    let (mut left, mut right): (Vec<&CItem>, Vec<&CItem>) = (Vec::new(), Vec::new());
    let mut two = 0;
    for l in &lines {
        let lv: Vec<&CItem> = l.items.iter().filter(|i| i.right() <= cut).collect();
        let rv: Vec<&CItem> = l.items.iter().filter(|i| i.x >= cut).collect();
        if !lv.is_empty() && !rv.is_empty() {
            two += 1;
            left.extend(lv);
            right.extend(rv);
        }
    }
    if (two as f64) / (lines.len() as f64) < 0.55 || left.len() < 5 || right.len() < 5 {
        return None;
    }
    let all: String = items.iter().flat_map(|i| i.text.chars()).filter(|c| !c.is_whitespace()).collect();
    let digits = all.chars().filter(|c| c.is_ascii_digit() || ",.%△—-".contains(*c)).count();
    if all.is_empty() || digits as f64 / all.chars().count() as f64 > 0.15 {
        return None;
    }
    let stats: Vec<(f64, f64, f64, f64)> = [left, right]
        .iter()
        .map(|side| {
            let mut ends: std::collections::BTreeMap<i64, f64> = Default::default();
            let mut lens: std::collections::BTreeMap<i64, usize> = Default::default();
            let mut first: std::collections::BTreeMap<i64, &CItem> = Default::default();
            let (mut sminx, mut smaxr, mut fs) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
            for i in side {
                sminx = sminx.min(i.x);
                smaxr = smaxr.max(i.right());
                fs += i.size;
                let k = (i.y / 4.0).round() as i64;
                let e = ends.entry(k).or_insert(f64::NEG_INFINITY);
                *e = e.max(i.right());
                *lens.entry(k).or_default() += i.text.chars().filter(|c| !c.is_whitespace()).count();
                let f = first.entry(k).or_insert(i);
                if i.x < f.x {
                    *f = i;
                }
            }
            let mut ev: Vec<f64> = ends.values().copied().collect();
            ev.sort_by(f64::total_cmp);
            let p85 = ev.get((ev.len() as f64 * 0.85).floor() as usize).copied().unwrap_or(smaxr);
            let fs = fs / side.len() as f64;
            let justified = ev.iter().filter(|e| (*e - p85).abs() <= fs).count() as f64 / ev.len() as f64;
            let avg_len = lens.values().sum::<usize>() as f64 / lens.len().max(1) as f64;
            let markers = first.values().filter(|i| i.text.starts_with(['•', '▪', '◦', '‣', '∙', '·', '-', '–', '—', '□', '■', '◇', '◆', '▶', '※', '*'])).count();
            (smaxr - sminx, justified, avg_len, markers as f64 / first.len().max(1) as f64)
        })
        .collect();
    if stats.iter().any(|s| s.2 < 12.0 || s.3 > 0.1) {
        return None;
    }
    let sym = stats[0].0.min(stats[1].0) / stats[0].0.max(stats[1].0);
    if sym < 0.6 || stats[0].1.min(stats[1].1) < 0.55 {
        return None;
    }
    Some(cut)
}

fn is_two_column_prose(t: &ClusterTable, items: &[CItem]) -> bool {
    let rows = t.cells.len();
    if rows < 8 {
        return false;
    }
    let nc = t.cells[0].len();
    let dense: Vec<usize> = (0..nc).filter(|&c| t.cells.iter().filter(|r| !r[c].trim().is_empty()).count() as f64 / rows as f64 >= 0.3).collect();
    if dense.len() != 2 {
        return false;
    }
    for &c in &dense {
        let lens: Vec<usize> = t.cells.iter().map(|r| r[c].chars().filter(|ch| !ch.is_whitespace()).count()).filter(|n| *n > 0).collect();
        if (lens.iter().sum::<usize>() as f64) / (lens.len().max(1) as f64) < 12.0 {
            return false;
        }
    }
    let used: HashSet<usize> = t.used.iter().copied().collect();
    let mine: Vec<CItem> = items.iter().filter(|i| i.src.iter().any(|s| used.contains(s))).cloned().collect();
    two_column_prose_cut(&mine).is_some()
}

fn tick(t: &str) -> Option<f64> {
    static TICK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^-?[\d,]+(?:\.\d+)?%?$").unwrap());
    TICK.is_match(t).then(|| t.replace([',', '%'], "").parse().ok()).flatten()
}

fn quantity(t: &str) -> Option<f64> {
    static Q: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^[-−–]?[\d,]*\.?\d+%?$").unwrap());
    Q.is_match(t).then(|| t.replace(['−', '–'], "-").replace([',', '%'], "").parse().ok()).flatten()
}

/// 일정한 간격으로 넷 이상 떨어지는 가장 긴 구간 (시작, 길이, 간격)(`fallingRun`).
fn falling_run(v: &[f64]) -> Option<(usize, usize, f64)> {
    let mut best: Option<(usize, usize, f64)> = None;
    for start in 0..v.len().saturating_sub(3) {
        let step = v[start] - v[start + 1];
        if step <= 0.0 {
            continue;
        }
        let mut run = 2;
        while start + run < v.len() && (v[start + run - 1] - v[start + run] - step).abs() <= step * 1e-6 {
            run += 1;
        }
        if run >= 4 && best.is_none_or(|b| run > b.1) {
            best = Some((start, run, step));
        }
    }
    best
}

/// 값 축 열(`isValueAxisColumn`): 그 열 숫자(또는 줄마다 첫 숫자)가 80% 넘게 한 간격으로 떨어지고 다른 칸 값이 그 눈금 안에 있다.
fn value_axis_column(cells: &[Vec<String>], c: usize) -> bool {
    let lines: Vec<Vec<&str>> = cells.iter().flat_map(|r| r.get(c).map_or("", String::as_str).split('\n').map(|l| l.split_whitespace().collect()).collect::<Vec<_>>()).collect();
    let others: Vec<f64> = cells
        .iter()
        .flat_map(|r| r.iter().enumerate().filter(|(k, _)| *k != c).map(|(_, t)| t.split_whitespace().collect::<Vec<_>>()))
        .filter(|toks| toks.iter().all(|t| quantity(t).is_some()))
        .flatten()
        .filter_map(quantity)
        .filter(|v| !(v.fract() == 0.0 && (1900.0..=2100.0).contains(v)))
        .collect();
    let all: Vec<f64> = lines.iter().flatten().filter_map(|t| tick(t)).collect();
    let firsts: Vec<f64> = lines.iter().filter_map(|l| l.first().and_then(|t| tick(t))).collect();
    for ticks in [all, firsts] {
        let Some((start, len, step)) = falling_run(&ticks) else { continue };
        if (len as f64) < ticks.len() as f64 * 0.8 {
            continue;
        }
        let (hi, lo) = (ticks[start] + step, ticks[start + len - 1] - step);
        if others.iter().filter(|v| **v >= lo && **v <= hi).count() as f64 >= others.len() as f64 * 0.8 {
            return true;
        }
    }
    false
}

/// 벡터 차트를 표로 읽은 것(`isChartTable`, 글층 판): 칸 절반 넘게 숫자이고 값 축 열이 있거나, 빈 칸이 55% 넘고 값이 흩어져 있다.
pub(crate) fn is_chart_table(cells: &[Vec<String>]) -> bool {
    static NUMERIC: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[\s\d.,%()+\-–−$€£¥]*\d[\s\d.,%()+\-–−$€£¥]*$").unwrap());
    let texts: Vec<&str> = cells.iter().flatten().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
    let nc = cells.iter().map(Vec::len).max().unwrap_or(0);
    if cells.len() < 3 || texts.is_empty() {
        return false;
    }
    let numeric = texts.iter().filter(|t| NUMERIC.is_match(t)).count();
    if (numeric as f64) < texts.len() as f64 * 0.5 {
        return false;
    }
    if (0..nc).any(|c| value_axis_column(cells, c)) {
        return true;
    }
    let values = texts.iter().filter(|t| t.split_whitespace().all(|tok| quantity(tok).is_some())).count();
    let total = cells.len() * nc;
    let aligned = {
        let mut run = 0;
        cells.iter().any(|r| {
            run = if r.iter().filter(|t| !t.trim().is_empty()).count() >= 3 { run + 1 } else { 0 };
            run >= 3
        })
    };
    (total - texts.len()) as f64 >= total as f64 * 0.55 && values as f64 >= texts.len() as f64 * 0.8 && !aligned
}

/// `isProseTable`(table-roles): 80자 넘는 칸이 글의 절반 이상·그런 행이 40% 이상이고 짧은 이름표 열이 없다.
fn is_prose_table(t: &ClusterTable) -> bool {
    let (mut total, mut long, mut rows, mut long_rows) = (0usize, 0usize, 0usize, 0usize);
    for row in &t.cells {
        let lens: Vec<usize> = row.iter().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ").chars().count()).collect();
        if lens.iter().any(|l| *l > 0) {
            rows += 1;
        }
        if lens.iter().any(|l| *l >= 80) {
            long_rows += 1;
        }
        for l in lens {
            total += l;
            if l >= 80 {
                long += l;
            }
        }
    }
    if !(long > 0 && long * 2 >= total && long_rows as f64 >= rows as f64 * 0.4) {
        return false;
    }
    let nc = t.cells.first().map_or(0, Vec::len);
    for c in 0..nc {
        let filled: Vec<&str> = t.cells.iter().map(|r| r[c].trim()).filter(|s| !s.is_empty()).collect();
        if filled.len() >= 3 && filled.len() as f64 >= rows as f64 * 0.6 && filled.iter().all(|s| s.chars().count() <= 30 && s.chars().filter(|c| c.is_alphabetic()).count() >= 2) {
            return false;
        }
    }
    true
}

const SIDE_TAB_MIN: usize = 6;

/// 쪽 옆 세로 색인 탭 글자(`sideTabGlyphs`): 책자형 문서가 쪽 바깥 띠에 한 자씩 세로로 찍은 장·책 이름("조⏎기⏎유⏎방⏎암").
/// 같은 x 의 한 글자 조각이 6개 이상(바로 붙은 기둥은 한 띠), 글자 높이 3배 안 간격, 쪽의 다른 글이 모두 한쪽으로 글자 하나 이상
/// 떨어져 있고, 기둥 글자의 40% 이상이 제 줄에 혼자 선다. 돌려주는 값은 그 조각 번호(`src`).
pub(crate) fn side_tab_glyphs(items: &[CItem]) -> HashSet<usize> {
    let mut found = HashSet::new();
    let singles: Vec<usize> = (0..items.len()).filter(|&k| items[k].size > 0.0 && items[k].text.trim().chars().count() == 1).collect();
    if singles.len() < SIDE_TAB_MIN {
        return found;
    }
    let mut sorted = singles.clone();
    sorted.sort_by(|&a, &b| items[a].x.total_cmp(&items[b].x));
    let mut cols: Vec<Vec<usize>> = Vec::new();
    for k in sorted {
        let it = &items[k];
        if let Some(c) = cols.iter_mut().find(|c| (items[c[0]].x - it.x).abs() <= (it.size * 0.25).max(1.5)) {
            c.push(k);
        } else {
            cols.push(vec![k]);
        }
    }
    // (기둥 토막, 글자 크기 가운데값, 같은 x 기둥 전체가 탭인가)
    // 10차: 한 x 기둥에 장 이름이 여러 번 세로로 찍히면(KBCS 「유방암 … 조기유방암 … 유방암」) 토막 사이 틈이 글자 높이 3배를 넘는다 —
    // 예전엔 기둥째 버려 표 후보 칸에 섞였다. 틈마다 토막으로 자르고, 같은 x 의 한 글자가 모두 SIDE_TAB_MIN 개 이상이고 토막이 둘 이상이면
    // 짧은 토막(한 자 포함)도 탭으로 본다. 나머지 검사(쪽 다른 글이 한쪽으로 떨어짐·혼자 선 줄)는 토막마다 그대로.
    let mut cands: Vec<(Vec<usize>, f64, bool)> = Vec::new();
    for mut col in cols {
        if col.len() < 2 {
            continue;
        }
        let letters = col.iter().filter(|&&k| items[k].text.chars().any(|c| c.is_alphanumeric())).count();
        if (letters as f64) < col.len() as f64 * 0.8 {
            continue;
        }
        col.sort_by(|&a, &b| items[b].y.total_cmp(&items[a].y));
        let mut fs: Vec<f64> = col.iter().map(|&k| items[k].size).collect();
        fs.sort_by(f64::total_cmp);
        let fs = fs[fs.len() / 2];
        let mut runs: Vec<Vec<usize>> = vec![Vec::new()];
        for (n, &k) in col.iter().enumerate() {
            if n > 0 && items[col[n - 1]].y - items[k].y > fs * 3.0 {
                runs.push(Vec::new());
            }
            runs.last_mut().unwrap().push(k);
        }
        let repeated = runs.len() >= 2 && col.len() >= SIDE_TAB_MIN;
        for run in runs {
            if run.len() >= 2 || repeated {
                cands.push((run, fs, repeated));
            }
        }
    }
    cands.sort_by(|a, b| items[a.0[0]].x.total_cmp(&items[b.0[0]].x));
    // (기둥, 크기, 긴 기둥 하나 이상)
    let mut bands: Vec<(Vec<usize>, f64, bool, bool)> = Vec::new();
    for (col, fs, repeated) in cands {
        if let Some(last) = bands.last_mut() {
            let lr = last.0.iter().map(|&k| items[k].right()).fold(f64::NEG_INFINITY, f64::max);
            let gap = col.iter().map(|&k| items[k].x).fold(f64::INFINITY, f64::min) - lr;
            let (lt, lb) = last.0.iter().fold((f64::NEG_INFINITY, f64::INFINITY), |(t, b), &k| (t.max(items[k].y), b.min(items[k].y)));
            let (ct, cb) = (items[col[0]].y, items[col[col.len() - 1]].y);
            if gap <= last.1.max(fs) * 1.5 && lt.min(ct) >= lb.max(cb) {
                last.2 |= col.len() >= SIDE_TAB_MIN || repeated;
                last.3 |= repeated;
                last.0.extend(col);
                last.1 = last.1.max(fs);
                continue;
            }
        }
        let anchored = col.len() >= SIDE_TAB_MIN || repeated;
        bands.push((col, fs, anchored, repeated));
    }
    for (mut col, fs, anchored, repeated) in bands {
        if !anchored {
            continue;
        }
        col.sort_by(|&a, &b| items[b].y.total_cmp(&items[a].y));
        let mut members: HashSet<usize> = col.iter().copied().collect();
        // 같은 x 기둥의 다른 토막(10차) — 경쟁 글이 아니다
        if repeated {
            let x0 = items[col[0]].x;
            members.extend(singles.iter().copied().filter(|&k| (items[k].x - x0).abs() <= (items[k].size * 0.25).max(1.5)));
        }
        let top = items[col[0]].y + fs;
        let bottom = items[col[col.len() - 1]].y - fs;
        let others: Vec<&CItem> = (0..items.len()).filter(|k| !members.contains(k)).map(|k| &items[k]).filter(|i| !i.text.trim().is_empty() && i.y <= top && i.y >= bottom).collect();
        if others.is_empty() && !repeated {
            continue;
        }
        let left = col.iter().map(|&k| items[k].x).fold(f64::INFINITY, f64::min);
        let right = col.iter().map(|&k| items[k].right()).fold(f64::NEG_INFINITY, f64::max);
        let rest: Vec<&CItem> = (0..items.len()).filter(|k| !members.contains(k)).map(|k| &items[k]).filter(|i| !i.text.trim().is_empty()).collect();
        // 기둥 바로 위 짧은 머리 표지는 경쟁 열로 세지 않는다
        let cap = |i: &CItem| i.y > top && i.y - top <= fs * 3.0 && i.w <= fs * 3.0 && i.size <= fs * 3.0 && i.text.trim().chars().count() <= 3 && (i.x + i.w / 2.0 - (left + right) / 2.0).abs() <= fs * 0.5;
        let body: Vec<&&CItem> = rest.iter().filter(|i| !cap(i)).collect();
        let outside = body.iter().all(|i| i.x >= right + fs) || body.iter().all(|i| i.right() <= left - fs);
        if !outside {
            continue;
        }
        let alone = col.iter().filter(|&&g| !others.iter().any(|i| (i.y - items[g].y).abs() <= Y_TOL)).count();
        if (alone as f64) < col.len() as f64 * 0.4 {
            continue;
        }
        for g in col {
            found.extend(items[g].src.iter().copied());
        }
    }
    found
}

/// 줄 → 칸 구절(10차): 낱말 틈(큰 글자 크기의 0.6배 이하)으로 붙은 조각을 하나로(kordoc 조각 = pdf.js 글 런).
fn phrase_cells(r: &Row) -> Vec<CItem> {
    let mut out: Vec<CItem> = Vec::new();
    for it in sorted_items(r) {
        if let Some(last) = out.last_mut()
            && it.x - last.right() <= it.size.max(last.size) * 0.6
        {
            let space = if it.space_before || it.x - last.right() > it.size * 0.15 { " " } else { "" };
            last.text = format!("{}{space}{}", last.text, it.text);
            last.w = it.right() - last.x;
            last.src.extend(it.src.iter().copied());
            continue;
        }
        out.push(it);
    }
    out
}

fn table_of(rows: Vec<Vec<CItem>>, cell_text: CellText) -> ClusterTable {
    let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| if c.src.is_empty() { String::new() } else { cell_text(&c.src) }).collect()).collect();
    let all: Vec<&CItem> = rows.iter().flatten().filter(|c| !c.src.is_empty()).collect();
    let (x1, y1, x2, y2) = all.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |(a, b, c, d), i| (a.min(i.x), b.min(i.y), c.max(i.right()), d.max(i.y + i.size)));
    ClusterTable { cells, used: all.iter().flat_map(|c| c.src.iter().copied()).collect(), x1, y1, x2, y2 }
}

fn blank_cell() -> CItem {
    CItem { text: String::new(), x: 0.0, y: 0.0, w: 0.0, size: 0.0, space_before: false, src: Vec::new() }
}

/// `detectCompactStatisticalTables`: 머리 4~12칸 + 같은 칸 수 값 한 줄(값 절반 이상 수치, 칸 왼끝이 머리에 맞음).
fn compact_tables(rows: &[&Row], cell_text: CellText) -> Vec<ClusterTable> {
    static NUM_ITEM: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\d+[.)]$").unwrap());
    let mut found = Vec::new();
    let mut r = 0;
    while r + 1 < rows.len() {
        let (header, values) = (phrase_cells(rows[r]), phrase_cells(rows[r + 1]));
        let ok = (4..=12).contains(&header.len())
            && values.len() == header.len()
            && !(NUM_ITEM.is_match(header[0].text.trim()) && NUM_ITEM.is_match(values[0].text.trim()))
            && header.iter().all(|c| !c.text.trim().is_empty() && c.len() <= 32)
            && values.iter().all(|c| !c.text.trim().is_empty() && c.len() <= 16)
            && rows[r].y - rows[r + 1].y <= 25f64.max(header[0].size * 3.0);
        let numeric = ok && values.iter().filter(|c| c.text.chars().any(|ch| ch.is_ascii_digit()) && !c.text.chars().any(char::is_alphabetic)).count() >= values.len().div_ceil(2);
        let aligned = numeric
            && (0..header.len()).all(|c| {
                let gap = if c + 1 < header.len() { header[c + 1].x - header[c].x } else { f64::INFINITY };
                gap >= 4f64.max(header[c].size * 0.4) && (values[c].x - header[c].x).abs() <= 14f64.max(gap * 0.3)
            });
        if aligned {
            found.push(table_of(vec![header, values], cell_text));
            r += 2;
        } else {
            r += 1;
        }
    }
    found
}

/// `detectAlignedTwoColumnTables`: 두 칸 줄 셋 이상이 같은 두 x(±5pt)에 서고 줄 사이가 가깝다. 바로 위 한 칸 줄은 제목 행.
fn aligned_two_column_tables(rows: &[Row], cell_text: CellText) -> Vec<ClusterTable> {
    let short = |c: &[CItem]| c.len() == 2 && c.iter().all(|x| !x.text.trim().is_empty() && x.len() <= 48);
    let mut found = Vec::new();
    let mut i = 0;
    while i + 2 < rows.len() {
        let first = phrase_cells(&rows[i]);
        if !short(&first) || first[1].x - first[0].x < 45.0 || first[1].x - first[0].x > 260.0 || first[0].text.trim_end().ends_with(['.', '!', '?']) {
            i += 1;
            continue;
        }
        let mut body: Vec<(usize, Vec<CItem>)> = Vec::new();
        let mut j = i;
        while j < rows.len() {
            let cells = phrase_cells(&rows[j]);
            let far = body.last().is_some_and(|(p, _)| rows[*p].y - rows[j].y > 24f64.max(first[0].size * 2.8));
            if !short(&cells) || (cells[0].x - first[0].x).abs() > 5.0 || (cells[1].x - first[1].x).abs() > 5.0 || far {
                break;
            }
            body.push((j, cells));
            j += 1;
        }
        if body.len() < 3 {
            i += 1;
            continue;
        }
        let mut table: Vec<Vec<CItem>> = Vec::new();
        if i > 0 {
            let top = phrase_cells(&rows[i - 1]);
            if top.len() == 1 && (top[0].x - first[0].x).abs() <= 5.0 && top[0].len() <= 65 && rows[i - 1].y - first[0].y <= 24f64.max(first[0].size * 2.8) {
                table.push(vec![top[0].clone(), blank_cell()]);
            }
        }
        table.extend(body.into_iter().map(|(_, c)| c));
        found.push(table_of(table, cell_text));
        i = j;
    }
    found
}

/// `detectSparseTwoColumnTables`: 두 칸 머리(글자 포함, 80자 이하) 아래 첫 칸 x(±4pt)에만 짧은(20자 이하) 값이 선 줄 셋 이상.
fn sparse_two_column_tables(rows: &[Row], cell_text: CellText) -> Vec<ClusterTable> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + 3 < rows.len() {
        let header = phrase_cells(&rows[i]);
        let ok = header.len() == 2
            && header.iter().all(|c| c.text.chars().any(|ch| ch.is_ascii_alphabetic() || ('가'..='힣').contains(&ch)) && c.len() <= 80)
            && header[1].x - header[0].right() >= 5.0
            && !header[0].text.trim_end().ends_with(['.', '!', '?']);
        if !ok {
            i += 1;
            continue;
        }
        let mut data: Vec<Vec<CItem>> = Vec::new();
        for j in i + 1..rows.len() {
            let cells = phrase_cells(&rows[j]);
            if cells.len() != 1 || cells[0].len() > 20 || cells[0].text.trim().is_empty() || (cells[0].x - header[0].x).abs() > 4.0 || rows[j - 1].y - rows[j].y > 24f64.max(cells[0].size * 2.8) {
                break;
            }
            data.push(vec![cells[0].clone(), blank_cell()]);
        }
        if data.len() < 3 {
            i += 1;
            continue;
        }
        let n = data.len();
        let mut table = vec![header];
        table.extend(data);
        found.push(table_of(table, cell_text));
        i += n + 1;
    }
    found
}

/// 괘선 없는 표들. `items` 의 `src` 는 호출 측 조각 번호.
pub(crate) fn detect(items: Vec<CItem>, cell_text: CellText) -> Vec<ClusterTable> {
    if items.len() < MIN_ROWS * MIN_COLS || items.len() > 20_000 {
        return Vec::new();
    }
    let merged = merge_even_spaced(items);
    let rows = merge_overlapping_rows(group_by_baseline(merged.clone()));
    if rows.len() < MIN_ROWS {
        let rr: Vec<&Row> = rows.iter().collect();
        return compact_tables(&rr, cell_text);
    }
    let mut out: Vec<ClusterTable> = Vec::new();
    if let Some((cols, hi)) = detect_header(&rows) {
        let head = sorted_items(&rows[hi]);
        let below = &rows[hi..];
        let mrows = merge_multi_line_rows(below, &cols);
        for reg in regions_by_header(&mrows, &cols, &head) {
            out.extend(build_table(&reg, &cols, cell_text));
        }
    }
    if out.is_empty() {
        let sus: Vec<&Row> = rows.iter().filter(|r| has_suspicious_gaps(r)).collect();
        if sus.len() >= MIN_ROWS {
            let cols = extract_columns(&sus);
            if cols.len() >= MIN_COLS {
                for reg in regions(&rows, &cols) {
                    let own_rows: Vec<&Row> = reg.iter().filter(|r| has_suspicious_gaps(r)).collect();
                    let own = extract_columns(&own_rows);
                    let own_table = if own.len() >= MIN_COLS && own.len() < cols.len() { build_table(&merge_multi_line_rows(&reg, &own), &own, cell_text) } else { None };
                    let ok = own_table.as_ref().is_some_and(|t| {
                        let nc = t.cells[0].len();
                        t.cells.iter().enumerate().all(|(r, row)| {
                            row.iter().all(|c| (r == 0 || c.trim().chars().count() <= 30 || nc == 1) && !c.chars().any(|ch| ('\u{E000}'..='\u{F8FF}').contains(&ch)))
                        })
                    });
                    let t = if ok { own_table } else { build_table(&merge_multi_line_rows(&reg, &cols), &cols, cell_text) };
                    out.extend(t);
                }
            }
        }
    }
    if out.is_empty() {
        out.extend(aligned_two_column_tables(&rows, cell_text));
    }
    if out.is_empty() {
        out.extend(sparse_two_column_tables(&rows, cell_text));
    }
    {
        // 다른 표가 찾아진 쪽도 남은 줄에서 두 줄 표를(표 사이 문장 뒤 작은 표)
        let taken: HashSet<usize> = out.iter().flat_map(|t| t.used.iter().copied()).collect();
        let rest: Vec<&Row> = rows.iter().filter(|r| !r.items.iter().any(|i| i.src.iter().any(|s| taken.contains(s)))).collect();
        out.extend(compact_tables(&rest, cell_text));
    }
    // 행 사이에 표 폭을 거의 다 덮는 글 문단(10글자 넘게, 폭 80%)을 품은 후보는 한 표가 아니다(kordoc page-blocks 거름)
    let paragraph_inside = |t: &ClusterTable| {
        let w = t.x2 - t.x1;
        rows.iter().any(|r| {
            r.y >= t.y1 - 2.0
                && r.y <= t.y2 + 2.0
                && r.items.len() == 1
                && r.items[0].w >= 0.8 * w
                && r.items[0].text.chars().filter(|c| c.is_alphabetic()).count() >= 10
        })
    };
    // (lumiStudio 추가) 200자 넘는 칸 = 여러 줄 문단을 한 칸에 흡수한 것 — 글 정렬로 찾은 표의 칸은 짧다(원본은 그 전에 단을 갈라 이 꼴이 덜 생긴다)
    let long_cell = |t: &ClusterTable| t.cells.iter().flatten().any(|c| c.chars().count() > 200);
    out.retain(|t| !(is_two_column_prose(t, &merged) || is_prose_table(t) || is_chart_table(&t.cells) || paragraph_inside(t) || long_cell(t)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(n: usize, t: &str, x: f64, y: f64) -> CItem {
        CItem { text: t.into(), x, y, w: t.chars().count() as f64 * 10.0, size: 10.0, space_before: false, src: vec![n] }
    }

    #[test]
    fn header_row_table_without_rules() {
        let mut v = Vec::new();
        let mut n = 0;
        let mut push = |t: &str, x: f64, y: f64, v: &mut Vec<CItem>| {
            v.push(it(n, t, x, y));
            n += 1;
        };
        push("구분", 50.0, 700.0, &mut v);
        push("인원", 200.0, 700.0, &mut v);
        push("비율", 350.0, 700.0, &mut v);
        for (k, (a, b, c)) in [("서울", "120", "30%"), ("부산", "80", "20%"), ("대구", "60", "15%"), ("기타", "140", "35%")].iter().enumerate() {
            let y = 680.0 - k as f64 * 20.0;
            push(a, 50.0, y, &mut v);
            push(b, 200.0, y, &mut v);
            push(c, 350.0, y, &mut v);
        }
        let all = v.clone();
        let text = |src: &[usize]| src.iter().map(|s| all[*s].text.clone()).collect::<Vec<_>>().join(" ");
        let t = detect(v, &text);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].cells.len(), 5);
        assert_eq!(t[0].cells[0], ["구분", "인원", "비율"]);
        assert_eq!(t[0].cells[2], ["부산", "80", "20%"]);
        assert_eq!(t[0].used.len(), 15);
    }

    /// kordoc 4.24.5 `isWordLine`·4.24.31 머리 아래 열 틈 — 낱말마다 찍은 고정폭 산문 줄은 표 행이 아니다(PORTING 17차).
    #[test]
    fn upstream_word_lines_are_not_table_rows() {
        // 고정폭 낱말 조각(폭 = 글자 수 × 10, 틈 5pt 고르게)
        let words = |y: f64, ws: &[&str]| {
            let mut x = 50.0;
            ws.iter()
                .map(|w| {
                    let c = it(0, w, x, y);
                    x += c.w + 5.0;
                    c
                })
                .collect::<Vec<_>>()
        };
        let row = |items: Vec<CItem>| Row { y: items[0].y, items };
        assert!(is_word_line(&row(words(700.0, &["기정", "변수명은", "아래", "설명을", "따른다"]))));
        // 열 틈이 넓은 표 줄은 아니다
        assert!(!is_word_line(&row(vec![it(0, "서울", 50.0, 700.0), it(1, "120", 200.0, 700.0), it(2, "30%", 350.0, 700.0), it(3, "비고", 450.0, 700.0)])));
        // 머리 행(열 틈 있음) 뒤 맞는 행이 모두 낱말 줄이면 머리 행으로 받지 않는다
        let mut rows = vec![row(vec![it(0, "기정", 50.0, 720.0), it(1, "변수명", 110.0, 720.0), it(2, "설 명", 200.0, 720.0)])];
        for k in 0..5 {
            rows.push(row(words(700.0 - k as f64 * 14.0, &["가가", "나나나", "다다다", "라라", "마마마"])));
        }
        // 낱말 줄은 머리 열에 맞는다(4.21.31 판정으로는 머리 행이 됐다)
        assert!((1..rows.len()).all(|k| count_matched_range(&rows[k], &sorted_items(&rows[0])) >= MIN_COLS));
        assert!(detect_header(&rows).is_none());
    }

    #[test]
    fn plain_paragraph_is_not_a_table() {
        let v: Vec<CItem> = (0..10).map(|k| it(k, "이 줄은 그냥 본문 문장이 이어지는 긴 문단의 한 줄입니다", 50.0, 700.0 - k as f64 * 14.0)).collect();
        let all = v.clone();
        let text = |src: &[usize]| src.iter().map(|s| all[*s].text.clone()).collect::<String>();
        assert!(detect(v, &text).is_empty());
    }

    #[test]
    fn side_tab_column_is_found() {
        let mut v: Vec<CItem> = "조기유방암제이장".chars().enumerate().map(|(k, c)| it(k, &c.to_string(), 560.0, 700.0 - k as f64 * 30.0)).collect();
        // 본문은 모두 왼쪽(탭보다 글자 하나 넘게 떨어짐), 탭 글자 줄과 기준선이 어긋난다
        for k in 0..20 {
            v.push(it(100 + k, "본문 글 줄입니다", 60.0, 712.0 - k as f64 * 14.0));
        }
        let tabs = side_tab_glyphs(&v);
        assert_eq!(tabs.len(), 8);
        // 표의 번호 열(줄마다 옆 칸이 있음)은 탭이 아니다
        let mut t: Vec<CItem> = (0..8).map(|k| it(k, &(k + 1).to_string(), 50.0, 700.0 - k as f64 * 20.0)).collect();
        t.extend((0..8).map(|k| it(20 + k, "이름 칸", 120.0, 700.0 - k as f64 * 20.0)));
        assert!(side_tab_glyphs(&t).is_empty());
    }

    /// 10차: 같은 x 기둥에 장 이름이 여러 토막으로(쪽 위 「유방암」, 가운데 「조기유방암」, 아래 「유」·「유방암」 — KBCS 41쪽) 찍히면
    /// 토막 사이 틈이 커도 모두 탭이다. 토막이 하나뿐인 짧은 기둥(한 낱말 세로 쓰기 5자 미만)은 예전처럼 탭이 아니다.
    #[test]
    fn side_tab_column_in_several_runs_is_found() {
        let mut v = Vec::new();
        let mut k = 0;
        for (word, top) in [("유방암", 634.0), ("조기유방암", 470.0), ("유", 105.0), ("유방암", 81.0)] {
            for (n, c) in word.chars().enumerate() {
                v.push(it(k, &c.to_string(), 519.0, top - n as f64 * 7.0));
                k += 1;
            }
        }
        let glyphs = k;
        for n in 0..30 {
            v.push(it(100 + n, "본문 글 줄입니다", 57.0, 600.0 - n as f64 * 16.5));
        }
        assert_eq!(side_tab_glyphs(&v).len(), glyphs);
        // 토막 하나(셋)뿐이면 탭으로 보지 않는다
        let mut short: Vec<CItem> = "유방암".chars().enumerate().map(|(n, c)| it(n, &c.to_string(), 519.0, 634.0 - n as f64 * 7.0)).collect();
        short.extend((0..10).map(|n| it(100 + n, "본문 글 줄입니다", 57.0, 600.0 - n as f64 * 16.5)));
        assert!(side_tab_glyphs(&short).is_empty());
    }

    /// 10차 작은 표 셋(kordoc detectCompactStatisticalTables·detectAlignedTwoColumnTables·detectSparseTwoColumnTables).
    #[test]
    fn small_tables_two_rows_two_columns_and_sparse() {
        let text_of = |v: &[CItem]| {
            let all = v.to_vec();
            move |src: &[usize]| src.iter().map(|s| all.iter().find(|i| i.src[0] == *s).unwrap().text.clone()).collect::<Vec<_>>().join(" ")
        };
        // 머리 5칸 + 수치 값 한 줄(두 줄뿐 — 일반 찾기는 줄이 셋 미만이라 건너뛴다)
        let mut v = Vec::new();
        for (k, (h, val)) in [("연도", "합계"), ("2019", "120"), ("2020", "135"), ("2021", "150"), ("2022", "171")].iter().enumerate() {
            v.push(it(k, h, 60.0 + k as f64 * 70.0, 700.0));
            v.push(it(10 + k, val, 60.0 + k as f64 * 70.0, 686.0));
        }
        let f = text_of(&v);
        let t = detect(v.clone(), &f);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].cells, vec![vec!["연도", "2019", "2020", "2021", "2022"], vec!["합계", "120", "135", "150", "171"]]);
        // 값이 글이면(수치 절반 미만) 표가 아니다
        let words: Vec<CItem> = v.iter().map(|i| if i.y < 690.0 { CItem { text: "가나".into(), ..i.clone() } } else { i.clone() }).collect();
        let f = text_of(&words);
        assert!(detect(words.clone(), &f).is_empty());
        // 두 칸 줄 넷이 같은 두 x + 위 제목 줄(칸 사이 틈 15pt — 일반 찾기의 「의심 틈」 20pt 보다 좁다)
        let mut v = vec![it(0, "연락처", 60.0, 700.0)];
        for (k, (a, b)) in [("전화번호", "031-787-7099"), ("팩스번호", "031-787-4055"), ("전자우편", "brca@example.com"), ("우편주소", "성남시 분당구")].iter().enumerate() {
            v.push(it(1 + k * 2, a, 60.0, 686.0 - k as f64 * 14.0));
            v.push(it(2 + k * 2, b, 115.0, 686.0 - k as f64 * 14.0));
        }
        let f = text_of(&v);
        let t = detect(v.clone(), &f);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(t[0].cells[0], vec!["연락처", ""]);
        assert_eq!(t[0].cells[2], vec!["팩스번호", "031-787-4055"]);
        // 두 칸 머리 + 첫 칸에만 짧은 값
        let mut v = vec![it(0, "항목", 60.0, 700.0), it(1, "비고", 200.0, 700.0)];
        for (k, w) in ["가계도", "유전상담", "검사", "추적"].iter().enumerate() {
            v.push(it(2 + k, w, 60.0, 686.0 - k as f64 * 14.0));
        }
        let f = text_of(&v);
        let t = detect(v.clone(), &f);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(t[0].cells, vec![vec!["항목", "비고"], vec!["가계도", ""], vec!["유전상담", ""], vec!["검사", ""], vec!["추적", ""]]);
    }

    #[test]
    fn chart_axis_grid_is_not_a_table() {
        let s = |v: &[&str]| v.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let chart = vec![s(&["100", "", ""]), s(&["90", "84", ""]), s(&["80", "", "76"]), s(&["70", "64", ""]), s(&["60", "", "60"])];
        assert!(is_chart_table(&chart));
        let data = vec![s(&["구분", "2007", "2009"]), s(&["서울", "120", "130"]), s(&["부산", "80", "75"]), s(&["대구", "60", "66"])];
        assert!(!is_chart_table(&data));
    }

    #[test]
    fn even_spaced_letters_merge_into_one_word() {
        let v = vec![it(0, "합", 50.0, 700.0), it(1, "계", 65.0, 700.0), it(2, "액", 80.0, 700.0)];
        let m = merge_even_spaced(v);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].text, "합계액");
        assert_eq!(m[0].src, vec![0, 1, 2]);
    }
}
