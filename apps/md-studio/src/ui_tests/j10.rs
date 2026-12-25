//! 10차: 시작할 때 파일 연결 묻기(원본 `CheckFileAssociation`, 메모리 레지스트리 — 실제 레지스트리는 건드리지 않는다)·암호 PDF 들여오기.

use super::*;
use gpui_kit::component::WindowExt as _;

#[cfg(windows)]
fn mem(cx: &mut TestAppContext) -> Rc<md_studio_files::assoc::MemoryRegistry> {
    let m = Rc::new(md_studio_files::assoc::MemoryRegistry::default());
    cx.update(|cx| cx.set_global(crate::file_assoc::AssocRegistry(m.clone())));
    m
}

/// 연결 안 된 형식이 있으면 묻고, [연결]이면 넷 다 등록, 「다시 표시하지 않음」은 설정에 남는다. 다 연결되면 묻지 않는다.
/// 파일 연결은 패키지 밖(zip) 판에만 있다 — zip 판으로 돈다. Windows 기능이다(다른 OS 는 묻지 않는다 — `c7::non_windows_has_no_file_association_ui`).
#[cfg(windows)]
#[gpui::test]
fn startup_prompt_registers_pending_types_and_remembers_dont_ask(cx: &mut TestAppContext) {
    use md_studio_files::assoc::Registry as _;
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let m = mem(cx);
    assert_eq!(cx.read(|cx| crate::file_assoc::pending(cx).len()), 5);
    cx.update(|cx| cx.set_global(crate::file_assoc::ForcePrompt));
    cx.update_window(h.window, |_, window, cx| crate::file_assoc::prompt_on_start(window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "묻는 창");
    let v = cx.read(|cx| cx.try_global::<crate::file_assoc::PromptHandle>().and_then(|p| p.0.upgrade())).expect("묻기 본문");
    cx.update(|cx| v.update(cx, |v, _| v.dont_ask = true));
    cx.update_window(h.window, |_, window, cx| crate::file_assoc::prompt_answer(&v, true, window, cx)).unwrap();
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert!(m.get(r"HKCU\Software\Classes\.md\OpenWithProgids", Some("MDStudio.Document.1")).is_some());
    assert!(m.get(r"HKCU\Software\Classes\.xml\OpenWithProgids", Some("MDStudio.Xml.1")).is_some());
    assert_eq!(cx.read(|cx| crate::file_assoc::pending(cx).len()), 0);
    // URL 프로토콜은 묻는 대상이 아니다(원본과 같다)
    assert!(m.get(r"HKCU\Software\Classes\lumimd\shell\open\command", None).is_none());
    assert!(cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().files.assoc_prompt_off), "다시 표시하지 않음");
    // 다 연결됐으니 다시 불러도 창이 없다
    cx.update_window(h.window, |_, window, cx| crate::file_assoc::prompt_on_start(window, cx)).unwrap();
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
}

/// [아니요]는 아무것도 등록하지 않고, 체크하지 않았으면 다음에도 묻는다. 도구 > 파일 연결의 체크 상자가 같은 설정을 끈다.
#[cfg(windows)]
#[gpui::test]
fn startup_prompt_no_leaves_registry_and_dialog_checkbox_toggles(cx: &mut TestAppContext) {
    use md_studio_files::assoc::Registry as _;
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let m = mem(cx);
    cx.update_window(h.window, |_, window, cx| crate::file_assoc::prompt_on_start(window, cx)).unwrap();
    settle(cx, &h);
    let v = cx.read(|cx| cx.try_global::<crate::file_assoc::PromptHandle>().and_then(|p| p.0.upgrade())).unwrap();
    cx.update_window(h.window, |_, window, cx| crate::file_assoc::prompt_answer(&v, false, window, cx)).unwrap();
    settle(cx, &h);
    assert!(m.get(r"HKCU\Software\Classes\.md\OpenWithProgids", Some("MDStudio.Document.1")).is_none());
    assert!(!cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().files.assoc_prompt_off));
    cx.update(|cx| cx.set_global(crate::file_assoc::ForcePrompt));
    assert!(cx.read(crate::file_assoc::prompt_allowed_for_test));
    cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, |p| p.files.assoc_prompt_off = true));
    assert!(!cx.read(crate::file_assoc::prompt_allowed_for_test), "끄면 묻지 않는다");
}

/// 10차: 암호 PDF 견본(RC4 128, 사용자 암호 1234).
fn locked_pdf() -> Vec<u8> {
    use pdf_extract::{Dictionary, Document, EncryptionState, EncryptionVersion, Object, Permissions, Stream, StringFormat};
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
    let font_id = doc.add_object(font);
    let mut fonts = Dictionary::new();
    fonts.set("F1", Object::Reference(font_id));
    let mut res = Dictionary::new();
    res.set("Font", Object::Dictionary(fonts));
    let content_id = doc.add_object(Stream::new(Dictionary::new(), b"BT /F1 12 Tf 72 700 Td (Locked import body) Tj ET".to_vec()));
    let mut page = Dictionary::new();
    page.set("Type", Object::Name(b"Page".to_vec()));
    page.set("Parent", Object::Reference(pages_id));
    page.set("Contents", Object::Reference(content_id));
    page.set("Resources", Object::Dictionary(res));
    page.set("MediaBox", Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]));
    let page_id = doc.add_object(page);
    let mut pages = Dictionary::new();
    pages.set("Type", Object::Name(b"Pages".to_vec()));
    pages.set("Kids", Object::Array(vec![Object::Reference(page_id)]));
    pages.set("Count", Object::Integer(1));
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", Object::Reference(catalog_id));
    let id = Object::String(b"fedcba9876543210".to_vec(), StringFormat::Hexadecimal);
    doc.trailer.set("ID", Object::Array(vec![id.clone(), id]));
    let state = EncryptionState::try_from(EncryptionVersion::V2 { document: &doc, owner_password: "o", user_password: "1234", key_length: 128, permissions: Permissions::all() }).unwrap();
    doc.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

/// 암호 PDF 들여오기(원본 `MdKordocImport` 의 암호 묻기): 암호 창 → 틀린 암호면 「맞지 않습니다」와 함께 다시 묻고 → 맞으면 .md 를 쓴다.
#[gpui::test]
fn locked_pdf_import_asks_for_the_password(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("locked.md");
    let bytes = locked_pdf();
    {
        let (b, t) = (bytes.clone(), target.clone());
        cx.update_window(h.window, move |_, window, cx| crate::hwp_import::convert(b, t, String::new(), window, cx)).unwrap();
    }
    wait_until(cx, "암호 창", |cx| cx.read(|cx| cx.has_global::<crate::hwp_import::PasswordInput>()));
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let enter = |cx: &mut TestAppContext, pw: &'static str| {
        let (input, go) = cx.read(|cx| {
            let g = cx.global::<crate::hwp_import::PasswordInput>();
            (g.0.clone(), g.1.clone())
        });
        cx.update_window(h.window, |_, window, cx| {
            input.update(cx, |s, cx| s.set_value(pw, window, cx));
            if go(window, cx) {
                window.close_dialog(cx);
            }
        })
        .unwrap();
        cx.update(|cx| cx.remove_global::<crate::hwp_import::PasswordInput>());
    };
    enter(cx, "0000");
    wait_until(cx, "다시 묻는 암호 창", |cx| cx.read(|cx| cx.has_global::<crate::hwp_import::PasswordInput>()));
    assert!(!target.exists());
    enter(cx, "1234");
    wait_until(cx, "들여온 파일", |_| target.exists());
    let md = std::fs::read_to_string(&target).unwrap();
    assert!(md.contains("Locked import body"), "{md}");
}
