//! AI 공용 화면 부품(`lumi-ai-ui`). SQLStudio·MDStudio 가 같이 쓴다(docs/77).
//!
//! | 부분 | 내용 |
//! |---|---|
//! | [`cli`] | 설치된 AI CLI(`claude`·`codex`) 감지 결과(전역 [`cli::CliRoster`])·상태 글·툴팁·진단 한 토막 |
//! | [`card`] | 확인 카드 틀: 처음 초점 [취소]·Enter 로 시작하지 않음·확인란·바깥 누르기로 안 닫힘. 전송 고지·에이전트 권한 카드가 이것으로 만들어진다 |
//! | [`chat`] | 채팅 패널 그리기 틀: 머리 줄(모델 전환)·빈 상태·대화 목록·슬래시 목록·패널 높이 재기(상태·동작은 앱 패널이 쥔다) |
//! | [`composer`] | 작성부 틀: 치수 재기·자람 범위·높이 손잡이·입력란 상자(칩 줄·도구 줄 내용과 입력 사건은 앱이 넘긴다) |
//! | [`message`] | 대화 카드 틀: 질문 말풍선·답 카드·헤더 줄·본문 코드 블록 모양·진행/오류/메타 줄(단추 내용은 앱이 넘긴다) |
//! | [`settings`] | 제공자 설정 화면 부품: 등록 목록 줄(이름·모델·키 상태 색·배지·툴팁·구분선)·작업별 제공자 드롭다운·`AiSettingsHost`(저장 방식은 앱이 고른다) |
//! | [`settings`] | 제공자 설정 화면 부품: 등록 목록 줄(이름·모델·키 상태 색·배지·툴팁·구분선)·작업별 제공자 드롭다운·`AiSettingsHost`(저장 방식은 앱이 고른다) |
//! | [`consent`] | CLI 로 처음 보낼 때의 전송 고지(어디로 가는지 알림) |
//! | [`connection`] | 연결 시험(아주 짧은 요청 하나) |
//!
//! 앱마다 다른 것(설정 저장 방식·전송 내용 설명·범위·위험 경고)은 호출하는 앱이 글과 클로저로 넘긴다.
//! 공용 쪽에 앱 이름·도메인 낱말을 두지 않는다.

pub mod card;
pub mod chat;
pub mod composer;
pub mod cli;
pub mod connection;
pub mod consent;
pub mod message;
pub mod settings;
#[cfg(test)]
mod tests;

/// 공용 문구 카탈로그: (언어, 이름, 내용).
pub const CATALOGS: &[(&str, &str, &str)] = &[
    ("ko", "ai-ui.ftl", include_str!("../locales/ko/ai-ui.ftl")),
    ("en", "ai-ui.ftl", include_str!("../locales/en/ai-ui.ftl")),
];

/// 공용 문구를 넣는다(앱 시작 때 한 번).
pub fn register_catalogs(i18n: &lumi_i18n::I18n) -> Result<(), lumi_i18n::Error> {
    for (locale, name, text) in CATALOGS {
        i18n.add_ftl(locale, name, text)?;
    }
    Ok(())
}
