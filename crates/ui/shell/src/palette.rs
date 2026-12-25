//! 명령 팔레트(명령 찾기, Ctrl+K): 등록된 명령을 찾아 실행한다. 세 앱(MDStudio·SQLStudio·eGovStudio) 공용이고 모두
//! 레지스트리에서 얻는다(앱 코드 없음).
//!
//! - [`model`]: 목록 짜기(최근 사용·기능별 묶음·이름순, 일치도 = 이름 > 초성·약어 > 범주·단축키·ID).
//! - [`initials`]: 한글 초성(`ㅂㄱ` → 붙여넣기)·영어 약어(`cp` → Command Palette).
//! - [`prefs`]: `[palette]` 설정(정렬 방식·최근 실행 명령).
//! - `view`: 화면(포크 `Command`를 대화상자에, 내장 필터는 끄고 순위는 여기서 매긴다).
//!
//! [`rank`]·[`rank_with`]는 예전의 단순 순위(제목·ID 퍼지)로, 앱 시험이 쓴다.

use fuzzy_matcher::FuzzyMatcher as _;
use fuzzy_matcher::skim::SkimMatcherV2;
use gpui_kit::SharedString;

use crate::registry::{ActionRegistry, Translate};

pub mod initials;
pub mod model;
pub mod prefs;
pub(crate) mod view;
#[cfg(test)]
mod tests;

pub use prefs::{MAX_RECENT, PalettePrefs, PaletteSort};
pub use view::{KEY_CONTEXT, NextSort, PrevSort, record_recent};

/// 팔레트 한 줄.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteMatch {
    pub id: SharedString,
    pub title: String,
    /// 퍼지 점수(빈 질의면 0).
    pub score: i64,
}

/// ID로 찾을 때의 감점. 같은 글자면 화면 제목으로 맞은 쪽을 앞에 둔다.
const ID_PENALTY: i64 = 10;

/// 질의로 명령을 고르고 순위를 매긴다.
///
/// - 빈 질의: 팔레트에 보이는 모든 명령을 화면 제목 가나다 순으로.
/// - 그 밖: 화면 제목과 ID 중 높은 점수. 점수 내림차순, 같으면 제목 순.
pub fn rank(reg: &ActionRegistry, tr: &dyn Translate, query: &str) -> Vec<PaletteMatch> {
    rank_with(reg, tr, query, &|_| None)
}

/// [`rank`]과 같고, 동적 제목(`ActionSpec::palette_title`)을 쓴다: `Some(None)`이면 빼고, `Some(Some(제목))`이면 그 제목.
pub fn rank_with(
    reg: &ActionRegistry,
    tr: &dyn Translate,
    query: &str,
    dynamic: &dyn Fn(&crate::registry::ActionSpec) -> Option<Option<String>>,
) -> Vec<PaletteMatch> {
    let query = query.trim();
    let matcher = SkimMatcherV2::default().ignore_case();
    let mut out: Vec<(usize, PaletteMatch)> = reg
        .specs()
        .iter()
        .filter(|s| s.in_palette())
        .enumerate()
        .filter_map(|(ix, spec)| {
            let title = match dynamic(spec) {
                Some(Some(t)) => t,
                Some(None) => return None,
                None => reg.title(spec.id(), tr),
            };
            let score = if query.is_empty() {
                0
            } else {
                let by_title = matcher.fuzzy_match(&title, query);
                let by_id = matcher
                    .fuzzy_match(spec.id(), query)
                    .map(|s| s - ID_PENALTY);
                by_title.max(by_id)?
            };
            Some((
                ix,
                PaletteMatch {
                    id: spec.id().clone(),
                    title,
                    score,
                },
            ))
        })
        .collect();
    // 점수 내림차순, 같으면(빈 질의 포함) 화면 제목 가나다 순.
    out.sort_by(|(ia, a), (ib, b)| {
        b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)).then(ia.cmp(ib))
    });
    out.into_iter().map(|(_, m)| m).collect()
}
