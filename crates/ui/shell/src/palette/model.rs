//! 팔레트 목록 짜기(화면 없음, 시험 대상): 후보(레지스트리에서 모은 명령) + 질의 + 정렬 방식 → 묶음(머리 + 줄).
//!
//! - 빈 질의, 추천: `최근 사용`(최대 8) → 기능별 묶음(앱 메뉴 차례, 메뉴에 없는 명령은 `기타`).
//! - 빈 질의, 기능별: 기능별 묶음만. 묶음 안은 메뉴 순서, 지금 쓸 수 없는 명령은 묶음 끝.
//! - 이름순: 가나다/ABC 순 평평한 목록(흐린 명령도 제자리).
//! - 질의가 있으면 찾은 명령만. 추천 = 일치도 순(이름 > 초성·약어 > 범주·단축키·ID, 같으면 최근 사용한 것 먼저),
//!   기능별 = 묶음 + 메뉴 순서, 이름순 = 가나다 순. 추천에서는 지금 쓸 수 없는 명령이 쓸 수 있는 명령 뒤로 간다.

use std::collections::HashMap;

use fuzzy_matcher::FuzzyMatcher as _;
use fuzzy_matcher::skim::SkimMatcherV2;

use super::initials;
use super::prefs::{MAX_RECENT, PaletteSort};

/// 팔레트 후보 하나(명령 하나).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidate {
    pub id: String,
    /// 화면 제목(동적 제목 반영).
    pub title: String,
    /// 범주 = 최상위 메뉴 이름(없으면 `기타` 문구).
    pub category: String,
    /// 묶음 차례(최상위 메뉴 차례, 메뉴에 없으면 `usize::MAX` = 맨 끝).
    pub group_rank: usize,
    /// 묶음 안 메뉴 순서(하위 메뉴 순서 사슬 + 항목 순서). 메뉴에 없으면 빈 열.
    pub menu_key: Vec<u32>,
    /// 찾기용 단축키 글(`ctrl-b`, `Ctrl+B` 등, 소문자로 비교한다).
    pub keys: Vec<String>,
    /// 지금 실행할 수 있는가(`enabled_when`).
    pub enabled: bool,
}

/// 보이는 줄 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// 후보 번호.
    pub cand: usize,
    /// 일치 점수(빈 질의면 0).
    pub score: i64,
    /// 강조할 제목 글자 번호(char 기준).
    pub highlights: Vec<usize>,
}

/// 묶음(머리가 없으면 평평한 목록).
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub heading: Option<String>,
    pub rows: Vec<Row>,
}

/// 머리 문구.
pub struct Headings<'a> {
    pub recent: &'a str,
}

/// 점수 단계(이름 > 초성·약어 > 범주·단축키·ID).
const TIER: i64 = 1_000_000;

/// 질의 하나로 후보 하나를 잰다: (점수, 강조).
pub(crate) struct Scorer {
    matcher: SkimMatcherV2,
    q: String,
    q_lower: String,
    initials: bool,
    /// `ctrl+b` 처럼 쓴 키 글을 `ctrl-b`로도 본다.
    q_key: String,
}

impl Scorer {
    pub(crate) fn new(query: &str) -> Self {
        let q = query.trim().to_string();
        let q_lower = q.to_lowercase();
        let q_key = q_lower.replace('+', "-").replace(' ', "");
        Self { matcher: SkimMatcherV2::default().ignore_case(), initials: initials::is_initials_query(&q), q, q_lower, q_key }
    }

    pub(crate) fn score(&self, c: &Candidate) -> Option<(i64, Vec<usize>)> {
        let q = &self.q;
        if self.initials {
            return initials::match_initials(&c.title, q).map(|(s, h)| (2 * TIER + s, h));
        }
        // 이름: 퍼지(skim)와 영어 약어 중 높은 쪽
        let fuzzy = self.matcher.fuzzy_indices(&c.title, q);
        let acronym = initials::match_acronym(&c.title, &self.q_lower);
        let name = match (fuzzy, acronym) {
            (Some(f), Some(a)) => Some(if a.0 > f.0 { a } else { f }),
            (f, a) => f.or(a),
        };
        if let Some((s, h)) = name {
            // 이름이 질의로 시작하면 조금 더(퍼지는 띄엄띄엄 맞은 긴 이름과 비슷한 점수를 줄 수 있다)
            let bonus = if c.title.to_lowercase().starts_with(&self.q_lower) { 50 } else { 0 };
            return Some((3 * TIER + s + bonus, h));
        }
        // 범주·단축키·ID
        let mut best: Option<i64> = None;
        let mut take = |s: i64| best = Some(best.map_or(s, |b| b.max(s)));
        if c.category.to_lowercase().contains(&self.q_lower) {
            take(300);
        }
        for k in &c.keys {
            let k = k.to_lowercase();
            let kk = k.replace('+', "-");
            if k == self.q_lower || kk == self.q_key {
                take(400);
            } else if k.starts_with(&self.q_lower) || kk.starts_with(&self.q_key) {
                take(250);
            } else if k.contains(&self.q_lower) || (!self.q_key.is_empty() && kk.contains(&self.q_key)) {
                take(150);
            }
        }
        if let Some(s) = self.matcher.fuzzy_match(&c.id, q) {
            take(s.min(200));
        }
        best.map(|s| (TIER + s, Vec::new()))
    }
}

/// 이름 비교(대소문자 무시, 같으면 원래 글).
fn name_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// 목록을 짠다. `recent` = 최근 실행한 ID(새것이 앞). 없는 ID 는 건너뛴다.
pub fn arrange(cands: &[Candidate], recent: &[String], query: &str, sort: PaletteSort, headings: &Headings) -> Vec<Section> {
    let by_id: HashMap<&str, usize> = cands.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    // 최근 순위(작을수록 최근). 지워진 ID 는 건너뛴다.
    let recent_ix: Vec<usize> = {
        let mut seen = Vec::new();
        for id in recent {
            if let Some(&i) = by_id.get(id.as_str())
                && !seen.contains(&i)
            {
                seen.push(i);
            }
        }
        seen.truncate(MAX_RECENT);
        seen
    };
    let recent_rank = |i: usize| recent_ix.iter().position(|&r| r == i).unwrap_or(usize::MAX);

    let query = query.trim();
    let rows: Vec<Row> = if query.is_empty() {
        (0..cands.len()).map(|cand| Row { cand, score: 0, highlights: Vec::new() }).collect()
    } else {
        let scorer = Scorer::new(query);
        cands
            .iter()
            .enumerate()
            .filter_map(|(cand, c)| scorer.score(c).map(|(score, highlights)| Row { cand, score, highlights }))
            .collect()
    };

    let mut out = Vec::new();
    match (sort, query.is_empty()) {
        (PaletteSort::Name, _) => {
            let mut rows = rows;
            rows.sort_by(|a, b| name_cmp(&cands[a.cand].title, &cands[b.cand].title).then(a.cand.cmp(&b.cand)));
            out.push(Section { heading: None, rows });
        }
        (PaletteSort::Recommended, false) => {
            let mut rows = rows;
            rows.sort_by(|a, b| {
                let (ca, cb) = (&cands[a.cand], &cands[b.cand]);
                cb.enabled
                    .cmp(&ca.enabled)
                    .then(b.score.cmp(&a.score))
                    .then(recent_rank(a.cand).cmp(&recent_rank(b.cand)))
                    .then_with(|| name_cmp(&ca.title, &cb.title))
                    .then(a.cand.cmp(&b.cand))
            });
            out.push(Section { heading: None, rows });
        }
        (sort, empty) => {
            if sort == PaletteSort::Recommended && empty && !recent_ix.is_empty() {
                out.push(Section {
                    heading: Some(headings.recent.to_string()),
                    rows: recent_ix.iter().map(|&cand| Row { cand, score: 0, highlights: Vec::new() }).collect(),
                });
            }
            out.extend(groups(cands, rows));
        }
    }
    out.retain(|s| !s.rows.is_empty());
    out
}

/// 기능별 묶음: 묶음 차례대로, 묶음 안은 (쓸 수 있음 먼저, 메뉴 순서, 이름).
fn groups(cands: &[Candidate], mut rows: Vec<Row>) -> Vec<Section> {
    rows.sort_by(|a, b| {
        let (ca, cb) = (&cands[a.cand], &cands[b.cand]);
        ca.group_rank
            .cmp(&cb.group_rank)
            .then_with(|| ca.category.cmp(&cb.category))
            .then(cb.enabled.cmp(&ca.enabled))
            // 메뉴 순서가 없는(빈) 명령은 묶음 끝에서 이름순
            .then_with(|| ca.menu_key.is_empty().cmp(&cb.menu_key.is_empty()))
            .then_with(|| ca.menu_key.cmp(&cb.menu_key))
            .then_with(|| name_cmp(&ca.title, &cb.title))
            .then(a.cand.cmp(&b.cand))
    });
    let mut out: Vec<Section> = Vec::new();
    for r in rows {
        let cat = &cands[r.cand].category;
        match out.last_mut() {
            Some(s) if s.heading.as_deref() == Some(cat.as_str()) => s.rows.push(r),
            _ => out.push(Section { heading: Some(cat.clone()), rows: vec![r] }),
        }
    }
    out
}
