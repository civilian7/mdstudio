# forks — 우리가 소유하는 포크

> ## 평소에는 우리가 관리하고, 업스트림은 정해진 때에만 반영한다
>
> 2026-10-14에 가져온 코드를 **우리가 직접 고치고 키운다.** 평소에는 업스트림을 따라가지 않는다.
> 대신 **주기적으로(또는 필요할 때) `tools/fork/sync_upstream.py`로 업스트림 새 버전을 3-way 병합할 수 있는 길을 열어 둔다.**
> ([ADR 0003](../docs/adr/0003-gpui-hard-fork.md))
>
> `vendor/`와 다르다. `vendor/`는 업스트림을 늘 따라가면서 작은 패치만 얹는 곳이다.

## 들어 있는 것

| 폴더 | 출처 | 기준 | 라이선스 | 규모 |
|---|---|---|---|---|
| `gpui/` | crates.io `gpui-pre-*` 0.3.9 (Zed `zed@93d7456` 스냅샷), `gpui-pre-reqwest` 0.12.15 | 2026-10-14 | Apache-2.0 (reqwest는 MIT OR Apache-2.0) | 24개 크레이트, 약 21만 줄 |
| `gpui-component/` | `github.com/longbridge/gpui-component` rev `595266c` (2026-10-14) | 2026-10-14 | Apache-2.0 | kit, base, component, component-macros, assets, fps, shell, story. 약 25만 줄 |

뺀 것:
- gpui-component의 `crates/story-web`, `crates/webview`, `crates/base/examples/wasm`, `examples/`, `website/`, `docs/`, `script/`, `skills/`
- 웹뷰는 lumiStudio에서 쓰지 않는다.

## 구조와 빌드

- `gpui-component/`는 자체 Cargo 워크스페이스다. 그 `[workspace.dependencies]`의 `gpui`, `gpui_platform`, `gpui_macros`, `sum-tree`, `reqwest` 등은 `../gpui/`의 포크를 경로로 가리킨다.
- `gpui/*`의 `Cargo.toml`은 crates.io 정규화 형식이다. 서로 간의 `gpui-pre-*` 의존에 `path`를 넣었다(`tools/fork/repath_gpui.py`, 가져올 때 한 번만 실행).
- 루트 제품 워크스페이스는 `forks`를 `exclude`한다. 제품 크레이트와 데모는 `path`로 의존한다.
  ```toml
  gpui-kit = { path = "../../forks/gpui-component/crates/kit" }
  ```
- `gpui-fast*` 항목은 원본 워크스페이스에 선택 기능으로 남아 있다(crates.io). 쓰지 않는다. 정리 대상이다.

## 관리 규칙

1. **원본 기준을 정확히 기록한다.**
   - `UPSTREAM.toml`에 지금 포크가 어느 원본(gpui-component rev, gpui-pre 버전)에서 왔는지 적는다.
   - 3-way 병합의 base가 이 값이다. 틀리면 병합이 망가진다.
2. **병합하기 쉽게 고친다.** 업스트림 반영 비용을 줄이기 위한 규칙이다.
   - 업스트림 파일을 고치기보다 **새 파일이나 새 모듈을 추가**하는 쪽을 먼저 택한다. 예: 컴포넌트를 바꾸지 말고 감싼 새 컴포넌트를 만든다.
   - 업스트림 파일을 고칠 때는 **필요한 줄만** 고친다. 서식 일괄 변경, 파일 이동, 이름 일괄 변경(패키지명 포함)은 하지 않는다.
   - 고친 파일 머리에 `// lumiStudio: 수정함 (YYYY-MM-DD) — 이유`를 남긴다. Apache-2.0 4(b) 고지 의무이면서, 병합 충돌 때 우리 수정이라는 표시가 된다.
3. **Apache-2.0 의무를 지킨다.** 각 크레이트의 `LICENSE*`와 저작권 고지를 지우지 않는다. 이 README가 포크 전체에 대한 고지 역할을 한다.
4. **변경 기록**: `CHANGES.md`에 날짜, 크레이트, 내용을 한 줄씩 남긴다. 업스트림 반영도 기록한다.
5. **줄이는 것은 자유다.** 쓰지 않는 기능(웹, gpui-fast, 음성 등)은 지워도 된다.
   - 지운 파일은 업스트림이 고쳐도 다시 생기지 않는다. 동기화 보고서에 "판단 필요"로 나온다.
   - 지운 것도 `CHANGES.md`에 남긴다.

## 업스트림 반영 절차

주기: **분기에 한 번 검토**한다. 보안, 새 OS 대응처럼 필요한 수정이 업스트림에 있으면 그때 바로 한다. 반영하지 않기로 해도 된다.

```bash
git status                                                  # 1. 깨끗한 상태에서 시작 (반영 전 커밋)
python -I tools/fork/sync_upstream.py <새 rev> --dry-run    # 2. 미리 보기: 교체/병합/충돌 개수
python -I tools/fork/sync_upstream.py <새 rev>              # 3. 적용 (UPSTREAM.toml 자동 갱신)
grep -rn '<<<<<<<' forks/                                   # 4. 충돌 해결
cd demos/001-gpui-basic && cargo build && cargo run         # 5. 빌드, 데모와 IME 점검
#                                                             6. CHANGES.md 기록 → 커밋 ("forks: upstream <rev> 반영")
```

동작 방식(`sync_upstream.py`):
- base(기록된 원본), theirs(새 원본), ours(지금 forks/) 세 트리를 비교한다. base와 theirs는 `import-upstream.sh`로 그때그때 다시 만든다.
- 우리가 안 고친 파일은 새 원본으로 교체한다. 양쪽이 고친 파일은 `git merge-file`로 병합하고, 충돌은 `<<<<<<<` 표시로 남긴다.
- `gpui/*/Cargo.toml`은 병합하지 않는다. 새 원본을 쓴 뒤 경로 전환(`repath_gpui.py`)을 다시 적용한다.
- 우리가 추가한 파일과 `README.md`/`CHANGES.md`/`UPSTREAM.toml`은 건드리지 않는다.
- 문제가 생기면 git으로 되돌린다. 그래서 반영 전 커밋이 필수다.

시험 결과 (2026-10-14):
- 같은 rev(`595266c`)를 반영하면 변경 0건이다.
- 다른 rev(`c5f8eca`)를 dry-run으로 반영하면 교체 36건, 삭제 2건, 충돌 0건이다.

## 패키지 이름

당분간 원본 그대로 둔다(`gpui-pre`, `gpui`, `gpui-kit` …). 업스트림 병합을 쉽게 하려는 것이다.
- crates.io의 같은 이름 패키지가 섞이지 않게 `cargo tree -i gpui-pre`로 하나인지 확인한다.
