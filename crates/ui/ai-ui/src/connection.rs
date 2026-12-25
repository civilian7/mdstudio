//! 연결 시험: 고른 제공자로 아주 짧은 요청 하나를 보내 응답 앞부분을 돌려준다(문서·스키마 등 앱 자료는 보내지 않는다).

use std::sync::Arc;

use lumi_ai::{AiError, CancellationToken, Message, Provider, Request, complete};

/// 시험 요청의 최대 출력 토큰(추론 모델이 한도를 추론에 다 쓰지 않게 넉넉히).
pub const TEST_MAX_TOKENS: u32 = 512;

/// 시험을 돌려 `모델 · 응답 앞 40자`를 돌려준다. `runtime`은 앱의 tokio 런타임, `fallback_label`은 모델 이름을 모를 때 보일 이름,
/// `error_text`는 제공자 오류를 앱 문구로 바꾸는 함수.
pub async fn run(provider: Arc<dyn Provider>, runtime: tokio::runtime::Handle, fallback_label: String, error_text: impl Fn(&AiError) -> String) -> Result<String, String> {
    let model = provider.model().to_string();
    let req = Request {
        system: "You are a connection test.".into(),
        messages: vec![Message::user("Reply with the single word OK.")],
        tools: Vec::new(),
        max_tokens: Some(TEST_MAX_TOKENS),
    };
    let job = runtime.spawn(async move { complete(provider.as_ref(), &req, &CancellationToken::new()).await });
    match job.await {
        Ok(Ok(resp)) => {
            let label = resp.model.clone().filter(|m| !m.is_empty()).unwrap_or(if model.is_empty() { fallback_label } else { model });
            Ok(format!("{label} · {}", resp.message.text().trim().chars().take(40).collect::<String>()))
        }
        Ok(Err(e)) => Err(error_text(&e)),
        Err(e) => Err(e.to_string()),
    }
}
