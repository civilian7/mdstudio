//! 열린 문서 파일의 **바깥 변경** 처리 판정(원본 `LumiMD.FileWatch.HandleExternalChange`). 화면을 모른다.
//!
//! 원본 규칙:
//! - 디렉터리 감시를 쓰지 않는다 — 표식(수정 시각·크기)을 몇 초에 한 번 본다(잠긴 파일·네트워크 드라이브도 같게).
//! - **사라진 파일은 다시 읽지 않는다**(빈 화면으로 갈아 끼우는 것이 가장 나쁘다). 표식만 맞추고 알린다.
//! - **고친 것이 없으면 묻지 않고 그냥 다시 읽는다**(빌드·git·다른 편집기가 고친 파일 — 잃을 것이 없다).
//! - 양쪽에 고친 것이 있으면 설정(`ask` 기본 · `reload` 버리고 다시 읽기 · `ignore` 그대로)이 정한다.
//! - **배경 탭에서는 묻지 않는다** — 깃발을 세웠다가 그 탭으로 옮겨 갈 때 묻는다.
//! - 「그대로 둔다」를 골라도 **표식은 옮긴다**(아니면 몇 초마다 같은 물음이 다시 뜬다).
//! - 모달 창이 떠 있는 동안에는 보지 않는다(편집 창이 잡아 둔 줄 범위가 어긋난다) — 부르는 쪽이 지킨다.

use serde::{Deserialize, Serialize};

/// 양쪽에 고친 것이 있을 때의 정책(`[files] external_change`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExternalPolicy {
    /// 묻는다(기본).
    #[default]
    Ask,
    /// 저장하지 않은 편집을 버리고 다시 읽는다(알린다).
    Reload,
    /// 그대로 둔다(표식만 옮긴다).
    Ignore,
}

/// 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// 파일이 사라졌다: 표식만 맞추고 (활성 탭이면) 알린다. 본문은 그대로.
    Missing,
    /// 조용히 다시 읽는다(고친 것이 없다).
    Reload,
    /// 편집을 버리고 다시 읽고 알린다.
    ReloadDiscarding,
    /// 표식만 옮긴다(정책 = 그대로).
    Keep,
    /// 지금 묻는다.
    Ask,
    /// 배경 탭: 깃발만 세우고 나중에 묻는다.
    Defer,
}

/// 바깥에서 바뀐 것이 보인 문서 하나의 판정.
pub fn decide(exists: bool, dirty: bool, policy: ExternalPolicy, active: bool) -> Decision {
    if !exists {
        return Decision::Missing;
    }
    if !dirty {
        return Decision::Reload;
    }
    match policy {
        ExternalPolicy::Ignore => Decision::Keep,
        ExternalPolicy::Reload => Decision::ReloadDiscarding,
        ExternalPolicy::Ask if active => Decision::Ask,
        ExternalPolicy::Ask => Decision::Defer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_table_matches_original() {
        use Decision::*;
        use ExternalPolicy as P;
        assert_eq!(decide(false, true, P::Reload, true), Missing);
        assert_eq!(decide(true, false, P::Ask, false), Reload, "고친 것이 없으면 배경이어도 묻지 않고 읽는다");
        assert_eq!(decide(true, true, P::Ignore, true), Keep);
        assert_eq!(decide(true, true, P::Reload, false), ReloadDiscarding);
        assert_eq!(decide(true, true, P::Ask, true), Ask);
        assert_eq!(decide(true, true, P::Ask, false), Defer);
    }
}
