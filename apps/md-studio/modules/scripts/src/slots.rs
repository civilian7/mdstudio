//! 스크립트 명령 칸(`script.run_0..63`): 칸 번호 ↔ 스크립트 id 를 **설정에 기억**해 둔다.
//!
//! 단축키 설정은 명령 ID 에 키를 묶는다. 칸을 목록 차례로 매기면 스크립트를 더하거나 지울 때마다 칸이 밀려 키가 다른 스크립트로
//! 옮겨 간다 — 그래서 한 번 받은 칸은 그 스크립트가 있는 동안 그대로 두고(설정 `[scripts] slots`), 새 스크립트는 빈 칸 중 가장 앞을
//! 받는다(매크로 `slot` 과 같은 규칙). 매니페스트에 키를 적게 하지 않는다: 남이 준 스크립트가 Ctrl+S 같은 키를 가로챌 수 있다.

/// 칸 수(명령 `script.run_0` … `script.run_63`). 2026-11-14 20 → 64: 기본 플러그인이 30여 개가 되어 20칸이면 뒤의 것이 팔레트에 못 나왔다.
pub const MAX_SLOTS: usize = 64;

/// `slots`(칸 차례의 id, 빈 칸 = 빈 글)를 지금 있는 `ids`(목록 차례)에 맞춘다: 없어진 id 의 칸은 비우고, 칸이 없는 id 는 빈 칸 중
/// 가장 앞에 둔다(칸이 모자라면 칸 없음). 끝의 빈 칸은 걷는다. id 는 대소문자를 가리지 않는다. 바뀌었으면 `true`.
pub fn assign(slots: &mut Vec<String>, ids: &[String]) -> bool {
    let before = slots.clone();
    let has = |id: &str| ids.iter().any(|i| i.eq_ignore_ascii_case(id));
    for s in slots.iter_mut() {
        if !s.is_empty() && !has(s) {
            s.clear();
        }
    }
    // 같은 id 가 두 칸에 있으면 뒤의 것은 비운다
    for i in 0..slots.len() {
        if !slots[i].is_empty() && slots[..i].iter().any(|p| p.eq_ignore_ascii_case(&slots[i])) {
            slots[i].clear();
        }
    }
    slots.truncate(MAX_SLOTS);
    for id in ids {
        if slots.iter().any(|s| s.eq_ignore_ascii_case(id)) {
            continue;
        }
        if let Some(free) = slots.iter().position(String::is_empty) {
            slots[free] = id.to_lowercase();
        } else if slots.len() < MAX_SLOTS {
            slots.push(id.to_lowercase());
        }
    }
    while slots.last().is_some_and(String::is_empty) {
        slots.pop();
    }
    *slots != before
}

/// id 의 칸 번호(0부터).
pub fn slot_of(slots: &[String], id: &str) -> Option<usize> {
    slots.iter().position(|s| !s.is_empty() && s.eq_ignore_ascii_case(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn slots_stay_put_when_scripts_come_and_go() {
        let mut s = Vec::new();
        assert!(assign(&mut s, &v(&["a", "b", "c"])));
        assert_eq!(s, v(&["a", "b", "c"]));
        // b 를 지워도 c 는 칸 3 그대로(키가 따라간다)
        assert!(assign(&mut s, &v(&["a", "c"])));
        assert_eq!(s, v(&["a", "", "c"]));
        // 새 d 는 빈 칸 2
        assert!(assign(&mut s, &v(&["a", "c", "d"])));
        assert_eq!(slot_of(&s, "D"), Some(1));
        assert!(!assign(&mut s, &v(&["d", "c", "a"])), "차례만 바뀌면 그대로");
        // 끝의 빈 칸은 걷는다
        assert!(assign(&mut s, &v(&["a", "d"])));
        assert_eq!(s, v(&["a", "d"]));
        // 겹친 칸·대소문자
        let mut s = v(&["A", "a", "x"]);
        assign(&mut s, &v(&["a"]));
        assert_eq!(s, v(&["A"]));
    }

    #[test]
    fn at_most_max_slots() {
        let ids: Vec<String> = (0..MAX_SLOTS + 5).map(|i| format!("s{i}")).collect();
        let mut s = Vec::new();
        assign(&mut s, &ids);
        assert_eq!(s.len(), MAX_SLOTS);
        assert_eq!(slot_of(&s, &format!("s{}", MAX_SLOTS + 4)), None);
    }
}
