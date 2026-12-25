//! TextBundle(`.textbundle` 폴더)·TextPack(`.textpack` zip): 열기·저장(다시 묶기)·작업 폴더 정리·다른 이름 저장(그림 옮기기)·내보내기.

use std::io::{Read as _, Write as _};

use super::*;

/// 텍스트팩을 만든다(`inner` 가 있으면 그 폴더로 감싼다). info.json 에 남의 키를 넣어 둔다.
fn make_pack(path: &Path, inner: Option<&str>, text: &str) {
    let f = std::fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let o = zip::write::SimpleFileOptions::default();
    let name = |n: &str| inner.map_or_else(|| n.to_string(), |i| format!("{i}/{n}"));
    z.start_file(name("info.json"), o).unwrap();
    z.write_all(br#"{"version":2,"type":"net.daringfireball.markdown","creatorIdentifier":"com.example.other","com.example.other":{"k":1}}"#).unwrap();
    z.start_file(name("text.md"), o).unwrap();
    z.write_all(text.as_bytes()).unwrap();
    z.start_file(name("assets/p.png"), o).unwrap();
    z.write_all(&[1, 2, 3]).unwrap();
    z.finish().unwrap();
}

fn zip_entry(pack: &Path, name: &str) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).ok()?).ok()?;
    let mut s = String::new();
    z.by_name(name).ok()?.read_to_string(&mut s).ok()?;
    Some(s)
}

fn zip_names(pack: &Path) -> Vec<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
    (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect()
}

fn open(cx: &mut TestAppContext, h: &Harness, p: &Path) {
    let a = area(cx);
    let p = p.to_path_buf();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    frame(cx, h);
}

/// (본문 파일 경로, 작업 폴더, 묶음 경로)
fn bundle_state(cx: &mut TestAppContext) -> (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    let t = active_tab(cx);
    cx.read(|cx| {
        let t = t.read(cx);
        let b = t.files.bundle.as_ref();
        (t.path().map(Path::to_path_buf), b.and_then(|b| b.work.as_ref().map(|w| w.path().to_path_buf())), b.map(|b| b.bundle.clone()))
    })
}

/// 텍스트팩(감싼 폴더) 열기 → 그림 기준·붙여넣기 폴더가 묶음 안 → 고쳐 저장하면 zip 이 다시 묶이고 info.json 남의 키가 남는다 →
/// 같은 묶음을 다시 열면 그 탭 → 닫으면 작업 폴더가 지워진다.
#[gpui::test]
fn textpack_opens_saves_back_and_cleans_up(cx: &mut TestAppContext) {
    let h = start(cx);
    let pack = h.work().join("메모.textpack");
    make_pack(&pack, Some("메모.textbundle"), "# 메모\n\n![p](assets/p.png)\n");
    open(cx, &h, &pack);
    assert_eq!(tab_title(cx), "메모.textpack");
    assert_eq!(text(cx), "# 메모\n\n![p](assets/p.png)\n");
    let (file, work, b) = bundle_state(cx);
    let (file, work) = (file.unwrap(), work.expect("작업 폴더"));
    assert_eq!(b.as_deref(), Some(pack.as_path()));
    assert!(file.starts_with(&work), "본문은 문서별 작업 폴더 안: {}", file.display());
    let root = file.parent().unwrap().to_path_buf();
    assert!(root.join("assets/p.png").is_file(), "미리보기 그림 기준 폴더(본문 옆)에 assets");
    assert_eq!(md_studio_insert::image::folder_for(&file), Some(root.join("assets")), "붙여넣은 그림은 묶음 assets 로");

    set_text(cx, &h, "# 메모\n\n고침\n![p](assets/p.png)\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "다시 묶기", |_| zip_entry(&pack, "메모.textbundle/text.md").is_some_and(|t| t.contains("고침")));
    let info: serde_json::Value = serde_json::from_str(&zip_entry(&pack, "메모.textbundle/info.json").unwrap()).unwrap();
    assert_eq!(info["com.example.other"]["k"], 1, "남의 키는 그대로");
    assert_eq!(info["creatorIdentifier"], "com.example.other", "만든 앱은 그대로");
    assert!(zip_names(&pack).contains(&"메모.textbundle/assets/p.png".to_string()));
    assert!(!tab_dirty(cx));

    let n = tab_count(cx);
    open(cx, &h, &pack);
    assert_eq!(tab_count(cx), n, "같은 묶음은 그 탭으로");

    run_command(cx, &h, "file.close");
    settle(cx, &h);
    wait_until(cx, "작업 폴더 정리", |_| !work.exists());
}

/// 감싼 폴더 없는 텍스트팩(본문이 zip 맨 위)도 연다. 다시 묶어도 같은 모양.
#[gpui::test]
fn textpack_with_content_at_root(cx: &mut TestAppContext) {
    let h = start(cx);
    let pack = h.work().join("flat.textpack");
    make_pack(&pack, None, "flat\n");
    open(cx, &h, &pack);
    assert_eq!(text(cx), "flat\n");
    set_text(cx, &h, "flat 2\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "다시 묶기", |_| zip_entry(&pack, "text.md").is_some_and(|t| t.contains("flat 2")));
    assert!(zip_names(&pack).iter().all(|n| !n.contains(".textbundle/")), "{:?}", zip_names(&pack));
}

/// 폴더 묶음: 열기 창이 고르는 `text.md` 도 묶음으로 열고, 저장하면 본문과 info.json 만 고친다(그림은 그대로).
#[gpui::test]
fn textbundle_folder_opens_from_its_text_file(cx: &mut TestAppContext) {
    let h = start(cx);
    let root = h.work().join("폴더.textbundle");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("text.md"), "# 폴더\n![p](assets/p.png)\n").unwrap();
    std::fs::write(root.join("assets/p.png"), [5u8]).unwrap();
    std::fs::write(root.join("info.json"), r#"{"version":2,"transient":false,"x-keep":"yes"}"#).unwrap();
    open(cx, &h, &root.join("text.md"));
    assert_eq!(tab_title(cx), "폴더.textbundle");
    let (_, work, b) = bundle_state(cx);
    assert_eq!(b.as_deref(), Some(root.as_path()));
    assert!(work.is_none(), "폴더 묶음은 제자리에서 고친다");
    let n = tab_count(cx);
    open(cx, &h, &root);
    assert_eq!(tab_count(cx), n, "폴더로 열어도 같은 탭");
    set_text(cx, &h, "# 폴더\n둘째\n![p](assets/p.png)\n", 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "저장", |_| std::fs::read_to_string(root.join("text.md")).is_ok_and(|t| t.contains("둘째")));
    let info: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("info.json")).unwrap()).unwrap();
    assert_eq!(info["x-keep"], "yes");
    assert_eq!(std::fs::read(root.join("assets/p.png")).unwrap(), [5]);
}

/// 보통 문서 → 「TextBundle로 저장」(이름만 적어도 확장자가 붙는다): 그림이 assets 로 복사되고 링크가 바뀌어 편집기에도 실린다 →
/// 그 뒤 저장은 묶음으로 → 「다른 이름으로 저장」 `.md` 로 되돌리면 그림이 `이름.assets` 로 나온다.
#[gpui::test]
fn save_as_textbundle_and_back_to_markdown(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::create_dir_all(w.join("doc.assets")).unwrap();
    std::fs::write(w.join("doc.assets/a.png"), [9u8, 9]).unwrap();
    std::fs::write(w.join("doc.md"), "# doc\n![a](doc.assets/a.png)\n![w](https://example.com/w.png)\n").unwrap();
    open(cx, &h, &w.join("doc.md"));

    run_command(cx, &h, "file.save_as_textbundle");
    assert!(cx.did_prompt_for_new_path(), "경로를 묻는다");
    let pick = w.join("새 묶음");
    cx.simulate_new_path_selection(move |_| Some(pick));
    let bundle = w.join("새 묶음.textbundle");
    wait_until(cx, "묶음 저장", |_| bundle.join("text.md").is_file());
    settle(cx, &h);
    assert_eq!(std::fs::read(bundle.join("assets/a.png")).unwrap(), [9, 9]);
    assert!(bundle.join("info.json").is_file());
    wait_until(cx, "편집기에 고친 링크", |cx| text(cx).contains("![a](assets/a.png)"));
    assert!(text(cx).contains("https://example.com/w.png"), "웹 주소는 그대로");
    assert_eq!(tab_title(cx), "새 묶음.textbundle");
    assert!(!tab_dirty(cx));
    assert!(w.join("doc.assets/a.png").is_file() && w.join("doc.md").is_file(), "원래 파일은 그대로");
    let (file, _, _) = bundle_state(cx);
    assert_eq!(file.as_deref().map(|p| md_studio_insert::image::folder_for(p)), Some(Some(bundle.join("assets"))));

    // 그 뒤 저장은 묶음 본문으로
    let now = text(cx);
    set_text(cx, &h, &format!("{now}끝\n"), 0..0);
    run_command(cx, &h, "file.save");
    wait_until(cx, "묶음에 저장", |_| std::fs::read_to_string(bundle.join("text.md")).is_ok_and(|t| t.contains("끝")));

    // 묶음 → 보통 파일
    run_command(cx, &h, "file.save_as");
    let back = w.join("back.md");
    let b2 = back.clone();
    cx.simulate_new_path_selection(move |_| Some(b2));
    wait_until(cx, "보통 파일로", |_| back.is_file());
    settle(cx, &h);
    assert_eq!(std::fs::read(w.join("back.assets/a.png")).unwrap(), [9, 9]);
    wait_until(cx, "편집기에 꺼낸 링크", |cx| text(cx).contains("![a](back.assets/a.png)"));
    assert_eq!(tab_title(cx), "back.md");
    assert!(bundle_state(cx).2.is_none(), "이제 묶음이 아니다");
}

/// 내보내기 창의 「TextPack」(별도 메뉴 없음)은 사본만: zip 에 본문·info.json·그림, 지금 문서는 그대로.
#[gpui::test]
fn export_textpack_makes_a_copy(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::create_dir_all(w.join("n.assets")).unwrap();
    std::fs::write(w.join("n.assets/i.png"), [4u8]).unwrap();
    let body = "# n\n![i](n.assets/i.png)\n";
    std::fs::write(w.join("n.md"), body).unwrap();
    open(cx, &h, &w.join("n.md"));
    assert!(cx.read(crate::export::entry_kinds).contains(&md_studio_export::targets::ExportKind::TextPack), "내보내기 창 목록에 있다");
    assert!(cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("file.export_textpack").is_none()), "별도 명령은 없다");
    // 내보내기 창이 TextPack 갈래로 열리고(저장 창 없음) Enter 로 문서 폴더에 `n.textpack` 을 쓴다
    cx.update(|cx| crate::with_window(cx, |w, cx| crate::export::open_with_kind(md_studio_export::targets::ExportKind::TextPack, w, cx)));
    assert!(!cx.did_prompt_for_new_path(), "TextPack 내보내기는 OS 저장 창을 띄우지 않는다");
    press(cx, &h, "enter");
    let pack = w.join("n.textpack");
    wait_until(cx, "내보내기", |_| pack.is_file());
    let names = zip_names(&pack);
    for want in ["n.textbundle/text.md", "n.textbundle/info.json", "n.textbundle/assets/i.png"] {
        assert!(names.contains(&want.to_string()), "{want}: {names:?}");
    }
    assert!(zip_entry(&pack, "n.textbundle/text.md").unwrap().contains("![i](assets/i.png)"));
    assert_eq!(text(cx), body, "지금 문서는 그대로");
    assert_eq!(tab_title(cx), "n.md");
    assert!(bundle_state(cx).2.is_none());
}
