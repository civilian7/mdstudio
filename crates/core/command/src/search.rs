//! 명령 찾기 점수: 제목·설명·ID 에서 낱말을 찾는다(대소문자 무시). 모델의 `find_commands` 와 팔레트 밖 찾기가 쓴다.
//!
//! 규칙(단순하고 예측 가능하게):
//! - 질의를 공백으로 낱말로 나눈다. **모든 낱말**이 제목·ID·설명 중 어딘가에 있어야 맞는다.
//! - 낱말마다 가장 좋은 자리 점수를 더한다: 제목 > ID > 설명, 마디 처음에서 맞으면 더 높다.
//! - 낱말 일치가 없으면 질의(공백 뺌)가 제목이나 ID 의 **부분 수열**이면 낮은 점수로 맞는다(`tgexp` → `toggle_explorer`).
//! - 빈 질의는 모두 0점으로 맞는다.

/// 찾을 글.
#[derive(Debug, Clone, Copy)]
pub struct SearchText<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub desc: &'a str,
}

const W_TITLE: u32 = 40;
const W_ID: u32 = 30;
const W_DESC: u32 = 10;
/// 마디 처음에서 맞을 때 더하는 점수.
const W_START: u32 = 15;
/// 부분 수열로만 맞을 때.
const W_SUBSEQ: u32 = 5;

/// 맞으면 점수(클수록 좋음), 안 맞으면 `None`.
pub fn score(query: &str, text: &SearchText<'_>) -> Option<u32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let title = text.title.to_lowercase();
    let id = text.id.to_lowercase();
    let desc = text.desc.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut total = 0;
    let mut all = true;
    for w in &words {
        let best = [(title.as_str(), W_TITLE), (id.as_str(), W_ID), (desc.as_str(), W_DESC)]
            .iter()
            .filter_map(|(hay, weight)| field_score(hay, w).map(|start| weight + if start { W_START } else { 0 }))
            .max();
        match best {
            Some(s) => total += s,
            None => {
                all = false;
                break;
            }
        }
    }
    if all {
        // 제목 전체가 질의와 같으면 맨 앞.
        if title == q {
            total += W_TITLE;
        }
        return Some(total);
    }
    let compact: String = q.chars().filter(|c| !c.is_whitespace()).collect();
    (is_subsequence(&compact, &title) || is_subsequence(&compact, &id)).then_some(W_SUBSEQ)
}

/// `hay` 안에 `w`가 있으면 `Some(마디 처음인가)`.
fn field_score(hay: &str, w: &str) -> Option<bool> {
    let mut found = None;
    for (i, _) in hay.match_indices(w) {
        let start = hay[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        if start {
            return Some(true);
        }
        found = Some(false);
    }
    found
}

fn is_subsequence(needle: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}

/// `items` 를 점수로 거르고 줄 세워 앞 `limit` 개의 차례(입력 순번)를 돌려준다. 점수가 같으면 입력 순서.
pub fn rank<'a>(query: &str, items: impl IntoIterator<Item = SearchText<'a>>, limit: usize) -> Vec<usize> {
    let mut scored: Vec<(usize, u32)> = items.into_iter().enumerate().filter_map(|(i, t)| score(query, &t).map(|s| (i, s))).collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.into_iter().take(limit).map(|(i, _)| i).collect()
}
