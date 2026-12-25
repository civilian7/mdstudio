# 81. MDStudio TextBundle·TextPack

작성 2026-11-08. 원본 `LumiMD.TextBundle.pas`·`LumiMD.Document.pas`(`SaveAs`·`SaveBundle`·`WriteUnbundled`)·
`LumiMD.DocumentService.pas`(`SaveDocumentAs` 묶음 필터)·`LumiMD.ImagePaste.pas`(`MdBundleAssetsFolder`)를 명세로 삼았다.
규격은 textbundle.org v2.

## 1. 형식

| 형식 | 모양 |
|---|---|
| TextBundle | 폴더 `이름.textbundle/` = `info.json` + `text.md`(또는 `text.*`) + `assets/` |
| TextPack | 위 폴더의 zip. 감싼 폴더(`이름.textbundle/…`)가 있거나 내용이 맨 위에 있는 두 모양을 모두 읽고, 연 모양 그대로 다시 묶는다 |

`info.json` 은 남의 키를 지우지 않는다. 판(`version`)이 2보다 높으면 낮추지 않고, `creatorIdentifier` 는 처음 만든 앱 것을 둔다
(없을 때만 `kr.co.fullbit.lumimd`). `type` 이 없으면 `net.daringfireball.markdown`, `transient` 가 없으면 `false`.

## 2. 동작

| 일 | 동작 | 코드 |
|---|---|---|
| 열기 | 열기 대화상자(`.textpack`, 폴더 묶음은 안의 `text.md`), 탐색기(`.textbundle` = 파일 줄), 끌어 놓기, 명령줄·둘째 실행, 최근 파일, 세션 복원, 문서 링크 | `tab_files::resolve`, `explorer.rs` `is_document_dir`, `bundle::doc_exists` |
| 미리보기 그림 | 그림 기준 폴더 = 본문 파일 폴더 = 묶음 뿌리 → `assets/x.png` 그대로 | (미리보기 코드 수정 없음) |
| 저장 | 폴더 묶음: 본문 + info.json. TextPack: 작업 사본의 본문 + info.json → zip 을 메모리에 지어 원자적으로 바꿔 끼움 | `tab_files::save_bundle` |
| 작업 사본 | 데이터 폴더 `textpack/<시각-pid-순번>/` 문서마다 하나. 탭이 닫혀 마지막 사본이 놓이면 지움(`WorkDir` Drop), 남은 것은 7일 뒤 시작 때 치움 | `tab_files::WorkDir` |
| 그림 붙여넣기·끌어 놓기·삽입·웹 그림 받기 | 본문이 `text.*` 이고 옆에 `info.json` 이 있으면 `assets/` | `md_studio_insert::image::folder_for` |
| 파일 > TextBundle로 저장... | 다른 이름 저장(문서가 그 묶음이 됨). 로컬 그림을 `assets/` 로 복사·링크 고침, 웹·`data:` 그대로 | `bundle_save.rs` |
| 파일 > TextPack으로 내보내기... | 사본만(문서·경로 그대로) | `bundle_save.rs` |
| 다른 이름으로 저장 `.textbundle`/`.textpack` | TextBundle로 저장과 같음 | `MdTab::save_as` → `save_as_routed` |
| 묶음 → `.md` 다른 이름 저장 | 그림을 `이름.assets/` 로 꺼내고 링크 고침, 이후 묶음 아님 | `md_studio_commands::unbundle` |

메뉴 자리: 파일 메뉴 `TextBundle로 저장...`(315, 다른 이름으로 저장 아래, 접근 키 T) · `TextPack으로 내보내기...`(512, 내보내기 아래, K).

## 3. 안전 규칙

- zip 은 바깥 데이터: 항목 이름의 `..`·절대 경로·드라이브·콜론·NUL 거부, 심볼릭 링크 항목 거부, 항목 1만 개·푼 크기 512MB 상한
  (선언 크기를 믿지 않고 읽으며 셈). 풀기는 문서별 작업 폴더 안에서만. `__MACOSX/` 는 묶음으로 보지 않는다.
- 묶기는 링크를 따라가지 않는다(묶음 밖 파일·고리).
- 받은 묶음에서 새 묶음·`.md` 를 만들 때는 묶음 **안**의 그림만 옮긴다(남의 본문이 가리키는 바깥 파일을 실어 내보내지 않게).
- 폴더 묶음 저장은 옆 임시 폴더(`이름.~new…`)에 다 지은 뒤 바꿔 끼우고, 옛 폴더는 옆으로 비켰다가 끼우면 지운다. 묶음이 아닌 폴더
  (info.json·text.* 없음)는 덮지 않는다.
- 작업 폴더 지우기는 데이터 폴더 `textpack/` 아래만.

## 4. 시험

- `md-studio-files` `bundle`: 왕복(감싼 폴더/맨 위), info.json 보존, zip-slip·심볼릭 링크 거부, `__MACOSX`, 폴더 바꿔 끼우기.
- `md-studio-commands` `unbundle`: 그림 모으기·링크 고침·바깥 그림 제한.
- `md-studio-insert` `image`: 묶음 본문의 그림 폴더.
- `lumi-file-explorer`: 문서 폴더가 파일 줄로 보이고 열린다.
- 앱 `bundle_save` 단위, UI 시험 `ui_tests/textbundle.rs`(열기·저장·작업 폴더 정리, 맨 위 모양, 폴더 묶음, 다른 이름 저장 왕복, 내보내기).

## 5. 한계

- 열기 대화상자는 폴더를 고를 수 없어 `.textbundle` 은 안의 `text.md` 를 고른다(원본과 같음).
- 저장 대화상자는 형식 필터가 없어 형식은 명령(TextBundle로 저장)이나 이름 끝으로 고른다.
- `info.json` 이 없는 폴더 묶음은 그림이 `text.assets/` 로 간다(규격상 info.json 은 필수).
- 바깥 변경 감시는 TextPack 의 작업 사본만 본다(원래 `.textpack` 파일이 바깥에서 바뀌어도 알리지 않는다).
