//! PDF 들여오기 10차 — 쪽 아래쪽의 두 단 영역(원본 kordoc `src/pdf/local-regions.ts` `splitTrailingColumnRegion`·
//! `page-regions.ts` `noteLines`).
//!
//! 논문 첫 쪽처럼 위는 전폭(제목·저자·소속), 아래는 두 단(초록·본문)이면 쪽 전체에서는 단 골이 보이지 않는다(위 줄들이 골을 가로지른다).
//! 그래서 줄 사이 큰 틈(쪽 줄 간격 중앙값의 1.8배, 22pt 이상) 가운데 **아래에 다섯 줄 넘게 남는 마지막 틈**에서 쪽을 위·아래로 자르고,
//! 아래 영역에서 좌우 짝 줄(양쪽 다 28자 이상·틈 max(10pt, 1.25em) 이상)이 넷 이상이고 골을 가로지르는 줄이 하나 이하이며 양쪽 글 양이
//! 비슷한(0.55 이상) 세로 골을 찾는다. 찾으면 위 → 왼 단 → 오른 단(단 아래 작은 글자 각주 띠는 두 단 뒤) 차례로 읽는다 — 그대로 두면
//! 괘선 없는 표 찾기가 두 단 줄을 「두 칸 표」로 묶었다(JBC-2010 첫 쪽 초록 상자).
//!
//! 툴킷·PDF 크레이트와 무관한 기하만 둔다. 입력 줄은 위 → 아래, 줄 안 조각은 아무 차례.

/// 줄 안 조각 하나(위치·글자 수만).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seg {
    pub x: f64,
    pub w: f64,
    pub y: f64,
    pub size: f64,
    /// 공백 아닌 글자 수
    pub chars: usize,
}

impl Seg {
    fn right(&self) -> f64 {
        self.x + self.w
    }
}

/// 찾은 자름: `start` 줄부터 아래 영역, 골 x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrailingSplit {
    pub start: usize,
    pub x: f64,
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

/// `splitTrailingColumnRegion` — 위 전폭 영역 아래 두 단 영역을 찾는다.
pub(crate) fn trailing_column_split(lines: &[Vec<Seg>]) -> Option<TrailingSplit> {
    if lines.iter().any(Vec::is_empty) {
        return None;
    }
    if lines.iter().map(|l| l.len()).sum::<usize>() < 16 || lines.len() < 9 {
        return None;
    }
    let ys: Vec<f64> = lines.iter().map(|l| l.iter().map(|s| s.y).sum::<f64>() / l.len() as f64).collect();
    let gaps: Vec<f64> = ys.windows(2).map(|w| w[0] - w[1]).collect();
    let mut regular: Vec<f64> = gaps.iter().copied().filter(|g| *g > 2.0 && *g < 24.0).collect();
    if regular.len() < 4 {
        return None;
    }
    let leading = median(&mut regular)?;
    let mut start: Option<usize> = None;
    for (i, g) in gaps.iter().enumerate() {
        if *g > 22f64.max(leading * 1.8) && lines.len() - i - 1 >= 5 {
            start = Some(i + 1);
        }
    }
    let start = start.filter(|s| *s >= 2)?;
    let lower = &lines[start..];
    let mut sizes: Vec<f64> = lower.iter().flat_map(|l| l.iter().map(|s| s.size)).filter(|s| *s > 0.0).collect();
    let body = median(&mut sizes).unwrap_or(0.0);
    let (min_x, max_x) = lower.iter().flat_map(|l| l.iter()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| (a.min(s.x), b.max(s.right())));
    let span = max_x - min_x;
    if !span.is_finite() || span < 300.0 {
        return None;
    }
    // (x, 짝 줄 수, 균형)
    let mut best: Option<(f64, usize, f64)> = None;
    let step = 2f64.max(span * 0.3 / 400.0);
    let mut x = min_x + span * 0.35;
    while x <= min_x + span * 0.65 {
        let (mut paired, mut crossed, mut left_rows, mut right_rows) = (0usize, 0usize, 0usize, 0usize);
        let (mut left_chars, mut right_chars) = (0usize, 0usize);
        for l in lower {
            let left: Vec<&Seg> = l.iter().filter(|s| s.right() <= x).collect();
            let right: Vec<&Seg> = l.iter().filter(|s| s.x >= x).collect();
            if l.len() != left.len() + right.len() {
                crossed += 1;
                continue;
            }
            left_rows += usize::from(!left.is_empty());
            right_rows += usize::from(!right.is_empty());
            if left.is_empty() || right.is_empty() {
                continue;
            }
            let gap = right.iter().map(|s| s.x).fold(f64::INFINITY, f64::min) - left.iter().map(|s| s.right()).fold(f64::NEG_INFINITY, f64::max);
            let lc: usize = left.iter().map(|s| s.chars).sum();
            let rc: usize = right.iter().map(|s| s.chars).sum();
            if gap < 10f64.max(body * 1.25) || lc < 28 || rc < 28 {
                continue;
            }
            paired += 1;
            left_chars += lc;
            right_chars += rc;
        }
        if paired >= 4 && left_rows >= 4 && right_rows >= 4 && crossed <= 1 {
            let balance = left_chars.min(right_chars) as f64 / left_chars.max(right_chars) as f64;
            if balance >= 0.55 && best.is_none_or(|(_, p, b)| paired > p || (paired == p && balance > b)) {
                best = Some((x, paired, balance));
            }
        }
        x += step;
    }
    let (x, _, _) = best?;
    // 아래 영역의 모든 조각이 한쪽에 든다(가로지르는 줄 하나는 위에서 셌다 — kordoc 은 그러면 영역을 쓰지 않는다)
    if lower.iter().any(|l| l.iter().any(|s| s.x < x && s.right() > x)) {
        return None;
    }
    Some(TrailingSplit { start, x })
}

/// `noteLines` — 단 맨 아래 작은 글자 각주 줄 수(없으면 0). 줄마다 (가장 큰 글자 크기, 줄 글).
/// 본문 크기 = 줄의 25% 이상이 가진 가장 큰 크기, 그보다 0.9배 이하 크기의 맨 아래 줄들 가운데 하나가 각주 표지(`1 `·`*`·`†`·위 첨자)로
/// 시작하고, 위에 세 줄 넘게 남아야 한다.
pub(crate) fn note_lines(lines: &[(f64, String)]) -> usize {
    let n_all = lines.len();
    let sizes: Vec<f64> = lines.iter().map(|l| l.0).collect();
    let body = sizes.iter().copied().filter(|s| sizes.iter().filter(|o| (*o - s).abs() < 0.5).count() as f64 >= n_all as f64 * 0.25).fold(0.0, f64::max);
    let mut n = 0;
    while n < n_all && lines[n_all - 1 - n].0 <= body * 0.9 {
        n += 1;
    }
    if n == 0 || n_all - n < 3 {
        return 0;
    }
    let starts_note = |t: &str| {
        let t = t.trim_start();
        let mut c = t.chars();
        match c.next() {
            Some('*' | '†' | '‡' | '§' | '¹' | '²' | '³' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹') => true,
            Some(d) if d.is_ascii_digit() => {
                let digits = 1 + t[1..].chars().take_while(|c| c.is_ascii_digit()).count();
                digits <= 3 && t[digits..].starts_with(char::is_whitespace)
            }
            _ => false,
        }
    };
    if lines[n_all - n..].iter().any(|l| starts_note(&l.1)) { n } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(y: f64, parts: &[(f64, &str)]) -> Vec<Seg> {
        parts.iter().map(|(x, t)| Seg { x: *x, w: t.chars().count() as f64 * 4.5, y, size: 9.0, chars: t.chars().filter(|c| !c.is_whitespace()).count() }).collect()
    }

    /// JBC-2010 첫 쪽 꼴: 전폭 머리 셋(틈 26pt) 아래 두 단 초록(줄마다 왼 55자·오른 55자) + 오른 단만 이어지는 줄.
    #[test]
    fn trailing_two_columns_under_full_width_head() {
        let prose = "breast and ovarian cancer (HBOC) among Korean physi";
        let mut lines = Vec::new();
        for (k, y) in [330.0, 318.0, 306.0, 294.0, 282.0].iter().enumerate() {
            lines.push(line(*y, &[(60.0, &format!("{k} Department of Surgery, Seoul National University Bundang Hospital, Seongnam; Asan Medical Center"))]));
        }
        for k in 0..8 {
            let y = 252.0 - k as f64 * 11.5;
            lines.push(line(y, &[(61.0, prose), (303.0, prose)]));
        }
        for k in 0..4 {
            lines.push(line(150.0 - k as f64 * 11.5, &[(303.0, prose)]));
        }
        let s = trailing_column_split(&lines).expect("두 단 영역");
        assert_eq!(s.start, 5);
        assert!(s.x > 61.0 + prose.len() as f64 * 4.5 && s.x < 303.0, "{s:?}");
        // 줄 사이 큰 틈이 없으면(전폭 머리와 붙음) 찾지 않는다
        let flat: Vec<Vec<Seg>> = lines.iter().enumerate().map(|(k, l)| l.iter().map(|s| Seg { y: 330.0 - k as f64 * 11.5, ..*s }).collect()).collect();
        assert_eq!(trailing_column_split(&flat), None);
        // 오른 단 글이 너무 적으면(균형 0.55 미만) 두 단이 아니다
        let mut lop = lines.clone();
        for l in lop.iter_mut().skip(5).take(8) {
            l[1].chars = 10;
        }
        assert_eq!(trailing_column_split(&lop), None);
    }

    #[test]
    fn note_band_at_column_bottom() {
        let mut l: Vec<(f64, String)> = (0..6).map(|k| (9.0, format!("본문 줄 {k}"))).collect();
        l.push((7.0, "1 Kim et al. 2010".into()));
        l.push((7.0, "2 Lee et al. 2009".into()));
        assert_eq!(note_lines(&l), 2);
        l.pop();
        l.pop();
        l.push((7.0, "책임저자: 김성원".into()));
        assert_eq!(note_lines(&l), 0, "각주 표지가 없으면 각주 띠가 아니다");
    }
}
