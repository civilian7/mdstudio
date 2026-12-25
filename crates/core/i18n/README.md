# lumi-i18n

키 기반 문구 카탈로그. 한국어(`ko`)와 영어(`en`)가 기본이고 **영어가 폴백**이다.
UI 툴킷을 모른다(gpui 의존 없음). 언어가 바뀌면 콜백으로 알려 주고, 화면 갱신은 앱이 연결한다.

## 엔진 선택: Project Fluent (`fluent-bundle` 0.16, MIT/Apache-2.0)

| 기준 | fluent-bundle | rust-i18n 4.x (MIT) |
|---|---|---|
| 실행 중 언어 전환 | 됨(번들 선택) | 됨(전역 `set_locale`) |
| 실행 시점 카탈로그 적재(폴더, 서버) | 됨 | 기본은 **컴파일 시점** 매크로. 실행 시점은 백엔드를 직접 구현해야 함 |
| 이름 붙은 인자 | `{ $name }` | `%{name}` |
| 복수형, select | **있음**(CLDR 복수 규칙, `[one]`/`*[other]`) | 없음 |
| 사용자 함수(한국어 조사) | **`add_function`** | 없음 |
| 카탈로그 여러 개 겹치기(앱이 공통을 덮어씀) | `add_resource_overriding` | 폴더 병합 |
| 유지보수 | Mozilla 주도, 활발 | longbridge(gpui-component 제작사) |

rust-i18n은 gpui-component 내장 문구에만 쓴다(포크가 이미 사용). 우리 카탈로그는 실행 시점 교체와 복수형·조사 함수가
필요해서 Fluent로 한다. 얇은 래퍼(`I18n`)는 번들 관리, 폴백, 알림, 커버리지만 더한다.

## 파일 배치

```
crates/core/i18n/locales/{ko,en}/common.ftl     # 공통 낱말. 바이너리에 내장(SHARED_CATALOGS)
apps/<앱>/resources/i18n/{ko,en}/*.ftl          # 앱 카탈로그. include_str!로 내장하거나 load_dir로 실행 시점 적재
```

## 키 이름 규칙

- 점으로 구분한 소문자 snake_case 마디: `menu.file.open`, `action.console.execute`, `common.save_as`.
- 첫 마디는 영역(`common`, `menu`, `action`, `dialog`, `error`, 화면 이름 등).
- **`.ftl` 파일에서는 점을 `-`로 쓴다**(Fluent 식별자에 점이 없음): `menu-file-open = 열기`. API는 점 표기를 받아 바꿔 준다.
  마디 안에서는 `-` 대신 `_`를 쓴다(점 표기로 되돌릴 때 모호하지 않게).
- 같은 키가 모든 언어에 있어야 한다. 없으면 영어, 영어에도 없으면 키 그대로 보이고 `log::warn!`이 한 번 남는다.

## 사용

```rust
// 앱 시작
let i18n = lumi_i18n::global();                       // 공통 카탈로그 적재됨, 처음 언어 ko
i18n.add_ftl("ko", "sql-studio.ftl", include_str!("../resources/i18n/ko/main.ftl"))?;
i18n.add_ftl("en", "sql-studio.ftl", include_str!("../resources/i18n/en/main.ftl"))?;
// 실행 시점 폴더(<dir>/<언어>/*.ftl): i18n.load_dir(path)?;  같은 키는 나중 것이 덮어쓴다

lumi_i18n::t!("common.save");                         // "저장"
lumi_i18n::t!("common.confirm_delete", name = "거래처"); // "거래처를 삭제하시겠습니까?"
i18n.set_locale("en")?;                               // 재시작 없이 전환. "en-US"도 en으로 고른다
```

격리가 필요하면(시험) `I18n::with_shared("ko")`로 따로 만든다.

### 언어 전환 알림과 gpui-component 연결

`subscribe`의 콜백은 새 언어 태그를 받는다. `generation()`은 카탈로그나 언어가 바뀔 때마다 올라간다.
이 크레이트는 gpui를 모르므로 앱(또는 `lumi-shell`)이 다음을 한 번 등록한다.

```rust
lumi_i18n::global().subscribe(|locale| {
    gpui_component::set_locale(locale);   // gpui-component 내장 문구(포크 locales/ko.yml)
    // 창 다시 그리기: 앱이 cx 로 알리는 채널(예: 채널 + cx.refresh_windows())
});
gpui_component::set_locale("ko");         // 처음 한 번은 직접 맞춘다
```

콜백은 어느 스레드에서나 불릴 수 있다. GPUI 컨텍스트가 필요하면 채널로 UI 스레드에 넘긴다.

## 한국어 조사

Fluent 함수 `JOSA($낱말, "을/를")`를 모든 언어 번들에 등록했다. 결과는 **낱말 + 조사**다.

```
common-confirm_delete = { JOSA($name, "을/를") } 삭제하시겠습니까?   # 거래처를 / 고객을
```

- 지원 쌍: `을/를`, `이/가`, `은/는`, `과/와`, `으로/로`(ㄹ 받침은 `로`). 형식은 `"받침있을때/없을때"`.
- 숫자와 `L M N`은 읽는 소리로 판단한다. 판단할 수 없으면 `을(를)`처럼 병기한다.
- 복수형은 `{ $count -> [one] ... *[other] ... }`. 한국어는 `other`뿐이라 `{ $count }개`로 쓴다.
- 직접 `attach_josa(낱말, 쌍)`도 쓸 수 있다.

## 커버리지 점검

```rust
let r = i18n.coverage("en", "ko");      // missing: 한국어에 빠진 키, extra: 한국어에만 있는 키
assert!(r.is_complete(), "{r:?}");
i18n.coverage_all("en");                 // 등록된 모든 언어 점검
```

앱 시험에서 앱 카탈로그를 적재한 뒤 `coverage_all`을 단언으로 걸면 CI에서 번역 누락이 잡힌다.
