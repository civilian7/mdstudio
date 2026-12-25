use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lumi_i18n::{FluentArgs, I18n, attach_josa};

fn sample() -> I18n {
    let i = I18n::with_shared("ko");
    i.add_ftl(
        "en",
        "app.ftl",
        "app-only_en = English only\napp-greet = Hello, { $name }!\n",
    )
    .unwrap();
    i.add_ftl(
        "ko",
        "app.ftl",
        "app-greet = { $name }님, 안녕하세요!\napp-only_ko = 한국어만\n",
    )
    .unwrap();
    i
}

#[test]
fn 현재_언어_문구() {
    let i = sample();
    assert_eq!(i.tr("common.save"), "저장");
    i.set_locale("en").unwrap();
    assert_eq!(i.tr("common.save"), "Save");
}

#[test]
fn 영어_폴백과_키_그대로() {
    let i = sample();
    // ko에 없고 en에 있음 -> 영어
    assert_eq!(i.tr("app.only_en"), "English only");
    // 둘 다 없음 -> 키 그대로
    assert_eq!(i.tr("no.such.key"), "no.such.key");
    assert!(!i.has("no.such.key"));
    assert!(i.has("app.only_en"));
}

#[test]
fn 이름_붙은_인자() {
    let i = sample();
    let mut a = FluentArgs::new();
    a.set("name", "홍길동");
    assert_eq!(i.tr_args("app.greet", &a), "홍길동님, 안녕하세요!");
    i.set_locale("en").unwrap();
    assert_eq!(i.tr_args("app.greet", &a), "Hello, 홍길동!");
}

#[test]
fn 복수형() {
    let i = sample();
    let mut a = FluentArgs::new();
    a.set("count", 1);
    i.set_locale("en").unwrap();
    assert_eq!(i.tr_args("common.items_selected", &a), "1 item selected");
    a.set("count", 3);
    assert_eq!(i.tr_args("common.items_selected", &a), "3 items selected");
    i.set_locale("ko").unwrap();
    assert_eq!(i.tr_args("common.items_selected", &a), "3개 선택됨");
}

#[test]
fn 언어_전환_알림() {
    let i = sample();
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let sub = i.subscribe(move |loc| {
        assert_eq!(loc, "en");
        h.fetch_add(1, Ordering::SeqCst);
    });
    let g0 = i.generation();
    i.set_locale("en-US").unwrap(); // 지역이 붙어도 en 선택
    assert_eq!(i.locale(), "en");
    assert!(i.generation() > g0);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    // 같은 언어로 다시 바꾸면 알리지 않는다
    i.set_locale("en").unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    i.unsubscribe(sub);
    i.set_locale("ko").unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert!(i.set_locale("fr").is_err());
}

#[test]
fn 언어_감시는_바뀐_한_번만_참() {
    let i = sample();
    let mut w = lumi_i18n::LanguageWatch::new();
    w.changed_in(&i); // 이 인스턴스 세대에 맞춘다
    assert!(!w.changed_in(&i));
    i.set_locale("en").unwrap();
    assert!(w.changed_in(&i));
    assert!(!w.changed_in(&i));
    i.set_locale("en").unwrap(); // 같은 언어는 세대가 그대로
    assert!(!w.changed_in(&i));
    w.invalidate();
    assert!(w.changed_in(&i));
    assert!(!w.changed_in(&i));
}

#[test]
fn 카탈로그_덮어쓰기() {
    let i = sample();
    i.add_ftl("ko", "override.ftl", "common-save = 보관\n")
        .unwrap();
    assert_eq!(i.tr("common.save"), "보관");
}

/// 같은 파일을 같은 내용으로 다시 넣으면 카탈로그가 그대로라 세대가 오르지 않는다(앱 다시 초기화).
/// 그 사이 다른 파일이 그 문구를 덮어썼으면 다시 넣는 것이 문구를 되돌리므로 적용하고 세대를 올린다.
#[test]
fn 같은_내용_다시_넣기는_세대를_올리지_않는다() {
    let i = sample();
    i.add_ftl("ko", "a.ftl", "x-a = 가\n-brand = 상표\n").unwrap();
    let g = i.generation();
    i.add_ftl("ko", "a.ftl", "x-a = 가\n-brand = 상표\n").unwrap();
    assert_eq!(i.generation(), g, "같은 내용");
    i.add_ftl("ko", "a.ftl", "x-a = 나\n").unwrap();
    assert!(i.generation() > g, "내용이 바뀜");
    assert_eq!(i.tr("x.a"), "나");
    // 다른 파일이 덮어쓴 뒤 원래 파일을 다시 넣으면 원래 문구로 돌아간다
    i.add_ftl("ko", "b.ftl", "x-a = 다\n").unwrap();
    let g = i.generation();
    i.add_ftl("ko", "a.ftl", "x-a = 나\n").unwrap();
    assert!(i.generation() > g);
    assert_eq!(i.tr("x.a"), "나");
    // 용어도 덮어쓰기로 따진다
    i.add_ftl("ko", "t1.ftl", "-t = 하나\nx-t = { -t }\n").unwrap();
    i.add_ftl("ko", "t2.ftl", "-t = 둘\n").unwrap();
    let g = i.generation();
    i.add_ftl("ko", "t1.ftl", "-t = 하나\nx-t = { -t }\n").unwrap();
    assert!(i.generation() > g);
    assert_eq!(i.tr("x.t"), "하나");
}

#[test]
fn 문법_오류는_적재하지_않는다() {
    let i = sample();
    assert!(i.add_ftl("ko", "bad.ftl", "bad = { $x\n").is_err());
}

#[test]
fn 커버리지_검사() {
    let i = sample();
    let r = i.coverage("en", "ko");
    assert_eq!(r.missing, vec!["app.only_en"]);
    assert_eq!(r.extra, vec!["app.only_ko"]);
    assert!(!r.is_complete());
    // 공통 카탈로그 자체는 ko/en이 완전히 일치해야 한다
    let shared = I18n::with_shared("ko");
    assert!(
        shared.coverage("en", "ko").is_complete(),
        "{:?}",
        shared.coverage("en", "ko")
    );
    assert_eq!(shared.coverage_all("en").len(), 1);
}

#[test]
fn 한국어_조사() {
    assert_eq!(attach_josa("파일", "을/를"), "파일을");
    assert_eq!(attach_josa("거래처", "을/를"), "거래처를");
    assert_eq!(attach_josa("고객", "이/가"), "고객이");
    assert_eq!(attach_josa("상품", "은/는"), "상품은");
    assert_eq!(attach_josa("서울", "으로/로"), "서울로"); // ㄹ 받침은 '로'
    assert_eq!(attach_josa("집", "으로/로"), "집으로");
    assert_eq!(attach_josa("책(1)", "을/를"), "책(1)을"); // '1'은 '일' ㄹ 받침
    assert_eq!(attach_josa("항목2", "이/가"), "항목2가");
    assert_eq!(attach_josa("", "을/를"), "을(를)"); // 판단 불가 -> 병기
}

#[test]
fn 조사_함수_카탈로그() {
    let i = sample();
    let mut a = FluentArgs::new();
    a.set("name", "거래처");
    assert_eq!(
        i.tr_args("common.confirm_delete", &a),
        "거래처를 삭제할까요?"
    );
    a.set("name", "고객");
    assert_eq!(
        i.tr_args("common.confirm_delete", &a),
        "고객을 삭제할까요?"
    );
    i.set_locale("en").unwrap();
    assert_eq!(i.tr_args("common.confirm_delete", &a), "Delete 고객?");
}

#[test]
fn 폴더에서_적재() {
    let dir = std::env::temp_dir().join(format!("lumi-i18n-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("ko")).unwrap();
    std::fs::write(dir.join("ko").join("a.ftl"), "dir-hello = 안녕\n").unwrap();
    let i = I18n::new("ko");
    assert_eq!(i.load_dir(&dir).unwrap(), 1);
    assert_eq!(i.tr("dir.hello"), "안녕");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn 전역과_매크로() {
    assert_eq!(lumi_i18n::t!("common.ok"), "확인");
    assert_eq!(
        lumi_i18n::t!("common.confirm_delete", name = "서울"),
        "서울을 삭제할까요?"
    );
}

/// 시험용 스레드 언어: 이 스레드의 문구·`locale()`만 바뀌고 전역 언어·세대는 그대로, 다른 스레드는 원래 언어.
#[test]
fn 스레드_언어는_전역을_바꾸지_않는다() {
    let i = sample();
    i.add_ftl("ko", "t.ftl", "x-hello = 안녕\n").unwrap();
    i.add_ftl("en", "t.ftl", "x-hello = Hello\n").unwrap();
    i.set_locale("ko").unwrap();
    let g = i.generation();
    lumi_i18n::set_thread_locale(Some("en"));
    assert_eq!(i.tr("x.hello"), "Hello");
    assert_eq!(i.locale(), "en");
    std::thread::scope(|s| {
        s.spawn(|| {
            assert_eq!(i.tr("x.hello"), "안녕", "다른 스레드는 원래 언어");
        });
    });
    assert_eq!(i.generation(), g, "세대 그대로");
    // 등록되지 않은 언어는 무시
    lumi_i18n::set_thread_locale(Some("fr"));
    assert_eq!(i.tr("x.hello"), "안녕");
    lumi_i18n::set_thread_locale(None);
    assert_eq!(i.tr("x.hello"), "안녕");
    assert_eq!(i.locale(), "ko");
}

/// 스레드 언어를 건 동안의 `set_locale`(앱의 언어 전환 명령을 시험하는 스레드): 그 스레드 언어만 바뀌고 전역 언어·다른 스레드·
/// 구독자는 그대로. 세대는 올라간다(그 스레드의 뷰가 다시 그려지게).
#[test]
fn 스레드_언어를_건_동안_언어_전환은_그_스레드만() {
    let i = sample();
    i.add_ftl("ko", "t.ftl", "x-hello = 안녕\n").unwrap();
    i.add_ftl("en", "t.ftl", "x-hello = Hello\n").unwrap();
    i.set_locale("ko").unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let sub = i.subscribe(move |_| {
        c.fetch_add(1, Ordering::SeqCst);
    });
    lumi_i18n::set_thread_locale(Some("ko"));
    assert!(lumi_i18n::thread_locale_pinned());
    let g = i.generation();
    assert_eq!(i.set_locale("en-US").unwrap(), "en");
    assert_eq!(i.tr("x.hello"), "Hello");
    assert_eq!(i.locale(), "en");
    assert!(i.generation() > g, "세대는 올라간다");
    std::thread::scope(|s| {
        s.spawn(|| {
            assert_eq!(i.tr("x.hello"), "안녕", "다른 스레드는 전역 언어 그대로");
            assert_eq!(i.locale(), "ko");
        });
    });
    assert_eq!(calls.load(Ordering::SeqCst), 0, "구독자(전역 상태)에게 알리지 않는다");
    assert!(i.set_locale("xx").is_err(), "없는 언어는 거절");
    lumi_i18n::set_thread_locale(None);
    assert!(!lumi_i18n::thread_locale_pinned());
    assert_eq!(i.tr("x.hello"), "안녕", "풀면 전역 언어");
    i.unsubscribe(sub);
}
