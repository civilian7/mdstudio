# numfmt (`lumi-numfmt`)

서식 코드 엔진이다. 저장된 서식 문자열(그리드·리포트·필드 DisplayFormat)을 해석해 값을 문자열로 그린다.

| 모듈 | 용도 | 근거 |
|---|---|---|
| (최상위) `NumberFormat`, `format_value`, `text_function` | **Excel 서식 코드**: XLSX 입출력, 차트 레이블, Excel 호환 화면 | gridcraft-numfmt 원본 시험 + Apache POI 대조 |
| `delphi` | **Delphi 마스크**: `format`(FormatFloat), `format_fixed`(FormatCurr), `general`(FloatToStr). 기존 Delphi 시스템(Win64)과 **같은 문자열** | Delphi 13 Win64 정답표: FormatFloat 399건, FormatCurr 전부, FloatToStr 일치 |

저장된 마스크가 Delphi에서 온 것이면 `delphi`를, Excel 서식 코드면 최상위 API를 쓴다. 두 문법은 `%`, `,`, `?`, 0 구역, 소수점 처리, 반올림이 다르다(docs/20 6절).

## 출처와 관리

| 항목 | 값 |
|---|---|
| 원본 | craft `gridcraft-numfmt` + `gridcraft-core`의 `date.rs`, `value.rs`, `parse.rs` |
| 원본 위치 | `E:\Works\PROJECTS.ArtCraft\gridcraft\crates\{numfmt, core}` |
| 기준 | gridcraft 0.6.1, 커밋 `84acf62` (2026-10-13) |
| 라이선스 | MIT OR Apache-2.0 (원본과 같다). 원본 고지: "Copyright (c) 2026 ArtCraft Team and the GridCraft contributors" |
| 가져온 날 | 2026-10-14 (사용자 결정: "우리쪽으로 모두 가져와서 처리") |
| 관리 | **lumiStudio가 소유한다. 원본을 따라가지 않는다.** 원본의 수정이 필요하면 직접 비교해 옮긴다 |

가져오면서 바꾼 것:
- `gridcraft_core::` → `crate::excel::` (같은 코드를 `excel` 모듈로 옮겼다)
- serde 파생과 wasm 시계 분기를 뺐다
- 셀 주소(`addr.rs`)는 가져오지 않았다

## 속도 개선 (2026-10-14)

값마다 일어나던 할당과 문자열 왕복을 없앴다. 결과는 원본 시험 51개, POI 대조, 퍼즈 시험, Delphi 정답표(demos/011)로 같음을 확인했다.

| 바꾼 것 | 내용 |
|---|---|
| 레이아웃 사전 계산 | 정수·소수·지수 자리 위치(`Layout`)를 서식 해석 때 한 번만 계산한다 |
| 토큰 조각 버퍼 | 토큰마다 `String`을 만들지 않고 버퍼 하나에 이어 쓴다(`Pieces`) |
| 스레드별 작업 버퍼 | 조각 버퍼, 정수·소수 문자열을 값마다 다시 쓴다 |
| 자릿수 생성 | `{:.15e}`를 스택 버퍼에 쓴다. **정규수이고 최단 왕복 표현(zmij)이 15자리 이하면 그것을 그대로 쓴다.** 반 ulp가 16번째 자리 1.11단위 이하라 5가 생길 수 없다는 논증이고, `decimal_digits_matches_exact` 시험이 400만 값으로 정확한 경로와 대조한다. 비정규수는 정밀도가 낮아 제외했다(시험이 반례를 찾았다) |
| 날짜 | 토큰마다 `format!` 하던 것을 출력에 바로 쓴다 |

| 서식 (값 100만 개) | 가져온 그대로 | 개선 후 |
|---|---:|---:|
| `#,##0.00` | 1,016 ms | 275 ms |
| `0.00` | 926 ms | 247 ms |
| `0.00E+00` | 1,283 ms | 343 ms |
| `# ?/?` | 1,257 ms | 637 ms |
| `yyyy-mm-dd hh:mm:ss` | 700 ms | 410 ms |
| General | 544 ms | 277 ms |

## 앞으로 할 일 (docs/20 6·7절)

1. ~~속도~~ → 완료(2026-10-14). Delphi `FormatFloat`보다 2.4배 느리던 것이 **2.0배 빠르다**(docs/22). 아래 "속도 개선" 참고
2. ~~Delphi 방언~~ → 완료(2026-10-14): `delphi` 모듈. 아래 "Delphi 방식" 참고
3. 남은 것: `FormatBcd`(TFMTBCDField, Data.FmtBcd의 다른 알고리즘), Delphi 날짜 마스크(`FormatDateTime`), `lumi_data::Value`(Float/Decimal)에서 바로 부르는 진입점

## Delphi 방식 (`delphi` 모듈, 2026-10-14)

Delphi 13의 `System.SysUtils`(`FloatToTextFmt`, `FloatToDecimal`, `FloatToText`)와 `System.Power10`을 명세로 삼아 다시 작성했다(코드를 옮기지 않았다).

- **Excel 엔진에 옵션을 덧대지 않고 모듈을 따로 둔 이유**: Delphi `FormatFloat`은 알고리즘 자체가 다르다. 자리 표시자는 `0`, `#`뿐이고, `,`가 어디 있든 천 단위를 켜며, 소수점은 숫자가 찍힐 때만 나온다. 구역은 원래 값의 부호로 고른다.
- **자릿수(Win64 `FloatToDecimal`)**: 값 × 10^(18-지수)를 double-double 곱셈(`Power10`)과 은행가 반올림으로 18자리 정수로 만들고, 정밀도 17자리 안에서 '5 이상 올림'으로 자른다. 그래서 `123456789012.345`를 소수 10자리로 찍으면 `…3450100000`처럼 Delphi와 같은 계산 오차까지 같다.
- **`Power10` 상수표**(`src/delphi_pow10.rs`): `tools/gen_pow10.py`가 정확한 유리수 계산으로 만든다(10^n을 유효 27비트로 자른 hi + 나머지 lo). `--check`로 Delphi `System.pas`의 표와 **비트 단위로 모두 일치**함을 확인했다.
- **Win64 RTL 결함도 같다**: `format("0.00E+00", 0.0)` = `0.00E-01`.
- **속도**: 같은 문자열을 내면서 Delphi `FormatFloat`보다 2.3배 빠르다(docs/22).
- 시험: `tests/delphi.rs`(정답표에서 고른 FormatFloat 315건, FormatCurr 147건, 퍼즈 2만 회), 전체 대조는 `demos/011-numfmt-delphi/tests/delphi_dialect.rs`.
