//! 비밀(AI API 키 등) 보관: OS 키 저장소(`keyring`, Windows 자격 증명 관리자·macOS 키체인·Linux Secret Service),
//! 서비스 `MDStudio`, 계정 = `ai:anthropic` 등(`lumi_ai::ProviderKind::secret_account`). **평문 파일·로그에는 쓰지 않는다.**
//! 시험·화면 확인은 `MDSTUDIO_KEYRING_SERVICE` 로 다른 서비스 이름을 써서 실제 키를 건드리지 않는다.

/// 이 실행이 쓸 서비스 이름.
pub(crate) fn service() -> String {
    std::env::var("MDSTUDIO_KEYRING_SERVICE").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| crate::APP_NAME.to_string())
}

fn entry(account: &str) -> Result<keyring::Entry, String> {
    #[cfg(all(test, target_os = "macos"))]
    test_store();
    keyring::Entry::new(&service(), account).map_err(|e| e.to_string())
}

/// 맥 시험 전용: 로그인 키체인이 잠긴 세션(SSH 등)에서는 키체인이 「User interaction is not allowed」로 모든 쓰기를 거절한다.
/// **그 오류일 때만** 이 시험 프로세스의 기본 저장소를 keyring-core 메모리 저장소로 바꾼다(실제 키체인을 쓸 수 있는 GUI 세션에서는
/// 그대로 키체인 — 시험 서비스 이름 `MDSTUDIO_KEYRING_SERVICE`). 다른 오류는 그대로 둬 시험이 드러내게 한다.
#[cfg(all(test, target_os = "macos"))]
fn test_store() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // 첫 `Entry::new` 가 키체인을 기본 저장소로 정한다 — 그 뒤에 바꿔야 남는다
        let probe = keyring::Entry::new(&service(), "uitest:keychain-probe")
            .and_then(|e| e.set_password("probe").and_then(|()| e.delete_credential()));
        if let Err(e) = probe
            && e.to_string().contains("User interaction is not allowed")
        {
            eprintln!("[시험] 로그인 키체인이 잠겨 있다({e}) — 이 시험 프로세스는 메모리 키 저장소를 쓴다");
            keyring_core::set_default_store(keyring_core::mock::Store::new().expect("메모리 키 저장소"));
        }
    });
}

/// 읽기(없으면 `None`).
pub(crate) fn get(account: &str) -> Result<Option<String>, String> {
    match entry(account)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// 쓰기. 빈 값이면 지운다.
pub(crate) fn set(account: &str, secret: &str) -> Result<(), String> {
    if secret.is_empty() {
        return match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    entry(account)?.set_password(secret).map_err(|e| e.to_string())
}

/// 지운다. 있던 항목을 지웠으면 `true`, 없었으면 `false`.
pub(crate) fn delete(account: &str) -> Result<bool, String> {
    match entry(account)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// 이 앱이 AI 키를 두는 계정 이름 전부(`ai:<프리셋>` — [`lumi_ai::preset::AiPreset::secret_account`]).
/// 키 저장소는 항목 목록을 주지 않으므로(그리고 다른 앱 항목을 건드리면 안 되므로) **아는 이름만** 지운다.
/// MCP 토큰·플러그인 비밀까지 모으는 것은 `ai_providers::app_secret_accounts`.
pub(crate) fn ai_key_accounts() -> Vec<&'static str> {
    lumi_ai::preset::AiPreset::EVERY.iter().map(|p| p.secret_account()).collect()
}

/// [저장된 키·토큰 모두 삭제]: 주어진 계정(이 앱이 아는 이름만 — 부르는 쪽이 모은다)을 이 앱 서비스에서 지운다. 지운 개수를 돌려준다
/// (하나라도 실패하면 첫 오류 — 나머지는 계속 지운다). 같은 이름이 두 번 와도 한 번만 센다.
pub(crate) fn delete_accounts(accounts: &[String]) -> Result<usize, String> {
    let mut n = 0;
    let mut first_err = None;
    let mut seen = std::collections::BTreeSet::new();
    for account in accounts {
        if !seen.insert(account.as_str()) {
            continue;
        }
        match delete(account) {
            Ok(true) => n += 1,
            Ok(false) => {}
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(n),
    }
}
