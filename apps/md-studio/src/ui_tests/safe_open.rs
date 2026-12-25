//! OS 열기 관문(docs/93 H1·H2·1단계 재점검): 문서 링크 따라가기가 실행 파일·허용 목록 밖 형식·폴더·바깥·UNC·링크를 거친
//! 경로를 OS 로 넘기지 않는다. OS 열기 자리는 `export::SystemOpener`, 보이기 자리는 `safe_open::SystemRevealer` 로 바꿔 끼워
//! 넘긴 경로만 받는다(바깥 창을 띄우지 않는다).

use super::*;
use md_studio_nav::resolve::Clicked;

/// 관문이 OS 에 넘기는 실제 경로(긴 이름, `\\?\` 없음)와 견주려고.
fn long(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap();
    let s = c.to_string_lossy().into_owned();
    s.strip_prefix(r"\\?\").map_or(c, PathBuf::from)
}

fn names(v: &[PathBuf]) -> Vec<String> {
    v.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect()
}

struct Probe {
    opened: Rc<RefCell<Vec<PathBuf>>>,
    revealed: Rc<RefCell<Vec<PathBuf>>>,
}

impl Probe {
    fn install(cx: &mut TestAppContext) -> Self {
        let opened: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
        let rec = opened.clone();
        cx.update(|cx| cx.set_global(crate::export::SystemOpener(Rc::new(move |p: &Path, _| rec.borrow_mut().push(p.to_path_buf())))));
        let revealed: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
        let rev = revealed.clone();
        cx.update(|cx| cx.set_global(crate::safe_open::SystemRevealer(Rc::new(move |p: &Path, _| rev.borrow_mut().push(p.to_path_buf())))));
        Self { opened, revealed }
    }

    /// 링크 하나를 따라가고 (열린 것, 보인 것)을 돌려준다(기록은 비운다).
    fn follow(&self, cx: &mut TestAppContext, h: &Harness, target: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let c = Clicked::File(target.to_string());
        cx.update_window(h.window, |_, window, cx| crate::nav_links::follow(c, window, cx)).unwrap();
        frame(cx, h);
        (std::mem::take(&mut *self.opened.borrow_mut()), std::mem::take(&mut *self.revealed.borrow_mut()))
    }
}

#[gpui::test]
fn following_file_links_never_hands_programs_or_network_paths_to_the_os(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    for f in ["pic.png", "run.BaT", "report.pdf.lnk", "x.exe"] {
        std::fs::write(w.join(f), [1u8]).unwrap();
    }
    save_to(cx, &h, "a.md", "# 문서\n");
    let probe = Probe::install(cx);
    let wl = long(&w);
    // 실행 계열(대소문자·이중 확장자·끝 점)은 열지 않는다(폴더에서 보이기만)
    for (bad, shown) in [("run.BaT", "run.BaT"), ("report.pdf.lnk", "report.pdf.lnk"), ("x.exe", "x.exe"), ("x.exe.", "x.exe")] {
        // 끝 점은 Windows 만 떼어 같은 파일로 본다 — 다른 OS 에서 `x.exe.` 는 없는 파일이라 열지도 보이지도 않는다
        if bad.ends_with('.') && !cfg!(windows) {
            let (o, r) = probe.follow(cx, &h, bad);
            assert!(o.is_empty() && r.is_empty(), "{bad}: {o:?} {r:?}");
            continue;
        }
        let (o, r) = probe.follow(cx, &h, bad);
        assert!(o.is_empty(), "{bad}: {o:?}");
        assert_eq!(names(&r), [shown], "{bad}");
        assert!(r.iter().all(|p| p.starts_with(&wl)), "{r:?}");
    }
    // 바깥·UNC·장치·절대 경로는 디스크도 보지 않고 거절
    for bad in [r"\\host\share\a.png", "//host/share/a.png", r"\\?\C:\Windows\notepad.exe", "C:/Windows/notepad.exe", "../../x.png", "file:///C:/x.png"] {
        let (o, r) = probe.follow(cx, &h, bad);
        assert!(o.is_empty() && r.is_empty(), "{bad}: {o:?} {r:?}");
    }
    // 문서 폴더의 보통 파일은 연다(실제 경로로)
    let (o, r) = probe.follow(cx, &h, "pic.png");
    assert_eq!(o, [wl.join("pic.png")], "그림은 OS 기본 앱으로");
    assert!(r.is_empty());
}

/// 재점검 우회 1: `..`·`.` 성분으로 이름 검사를 빠져나가던 경로(`[보고서](evil.bat/x/..)` 가 배치 파일을 실행했다).
#[gpui::test]
fn dot_segments_cannot_smuggle_a_program_past_the_gate(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::write(w.join("evil.bat"), b"@echo off").unwrap();
    std::fs::write(w.join("a.png"), [1u8]).unwrap();
    std::fs::create_dir_all(w.join("img")).unwrap();
    std::fs::write(w.join("img").join("b.png"), [1u8]).unwrap();
    save_to(cx, &h, "a.md", "# 문서\n");
    let probe = Probe::install(cx);
    let wl = long(&w);
    for bad in ["evil.bat/x/..", "evil.bat/.", "evil.bat/x/../", r"evil.bat\x\.."] {
        let (o, r) = probe.follow(cx, &h, bad);
        assert!(o.is_empty() && r.is_empty(), "끝 마디 `..`·`.` 는 거절 {bad}: {o:?} {r:?}");
    }
    let (o, r) = probe.follow(cx, &h, "a.png/../evil.bat");
    assert!(o.is_empty(), "정규화한 이름(evil.bat)으로 판정: {o:?}");
    assert_eq!(r, [wl.join("evil.bat")]);
    // 문서 폴더 안 정상 이동은 그대로 연다
    let (o, _) = probe.follow(cx, &h, "img/../a.png");
    assert_eq!(o, [wl.join("a.png")]);
    let (o, _) = probe.follow(cx, &h, "./img/./b.png");
    assert_eq!(o, [wl.join("img").join("b.png")]);
}

/// 재점검 우회 2: 차단 목록이 놓친 형식·확장자 없음·폴더(`x.{CLSID}`)는 열지 않고 보이기만(허용 목록).
#[gpui::test]
fn only_allow_listed_types_reach_the_os(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    for f in ["c.rdp", "t.theme", "d.iso", "s.wsb", "run.py", "a.ahk", "m.xlsm", "z.zip", "tool", "doc.pdf"] {
        std::fs::write(w.join(f), [1u8]).unwrap();
    }
    for d in ["x.{645FF040-5081-101B-9F08-00AA002F954E}", "pics"] {
        std::fs::create_dir_all(w.join(d)).unwrap();
    }
    save_to(cx, &h, "a.md", "# 문서\n");
    let probe = Probe::install(cx);
    let wl = long(&w);
    for f in ["c.rdp", "t.theme", "d.iso", "s.wsb", "run.py", "a.ahk", "m.xlsm", "z.zip", "tool", "x.{645FF040-5081-101B-9F08-00AA002F954E}", "pics"] {
        let (o, r) = probe.follow(cx, &h, f);
        assert!(o.is_empty(), "{f}: {o:?}");
        assert_eq!(r, [wl.join(f)], "{f}");
    }
    let (o, _) = probe.follow(cx, &h, "doc.pdf");
    assert_eq!(o, [wl.join("doc.pdf")]);
}

/// 재점검 우회 2(8.3): `REPORT~1.SET` 같은 짧은 이름은 실제 긴 이름(`.settingcontent-ms`)으로 판정한다.
/// 8.3 이름 생성이 꺼진 볼륨이면 짧은 이름이 없으므로 건너뛴다.
#[cfg(windows)]
#[gpui::test]
fn short_names_are_judged_by_their_long_name(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let long_name = "report.settingcontent-ms";
    std::fs::write(w.join(long_name), b"<x/>").unwrap();
    let Some(short) = short_name(&w, long_name) else {
        eprintln!("8.3 이름이 없는 볼륨 — 건너뜀");
        return;
    };
    save_to(cx, &h, "a.md", "# 문서\n");
    let probe = Probe::install(cx);
    let (o, r) = probe.follow(cx, &h, &short);
    assert!(o.is_empty(), "{short}: {o:?}");
    assert_eq!(r, [long(&w).join(long_name)], "{short} 는 긴 이름으로 보인다");
}

/// `dir /X` 로 그 파일의 8.3 짧은 이름을 얻는다(없으면 `None`).
#[cfg(windows)]
fn short_name(dir: &Path, long_name: &str) -> Option<String> {
    let out = std::process::Command::new("cmd").args(["/C", "dir", "/X", "/A-D"]).arg(dir).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .filter(|l| l.trim_end().to_ascii_lowercase().ends_with(&long_name.to_ascii_lowercase()))
        .find_map(|l| l.split_whitespace().find(|t| t.contains('~') && !t.eq_ignore_ascii_case(long_name)).map(str::to_string))
}

/// 재점검 우회 3: 문서 폴더 안 정션이 밖(공유 폴더일 수도)을 가리키면 디스크를 보기 전에 거절한다.
#[cfg(windows)]
#[gpui::test]
fn junctions_inside_the_document_folder_are_refused(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("a.png"), [1u8]).unwrap();
    std::fs::write(outside.path().join("n.md"), "# 밖\n").unwrap();
    let j = w.join("j");
    let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&j).arg(outside.path()).output().is_ok_and(|o| o.status.success());
    assert!(ok, "정션을 만들지 못함");
    save_to(cx, &h, "a.md", "# 문서\n");
    let probe = Probe::install(cx);
    for bad in ["j/a.png", "j/../j/a.png", "j/n.md"] {
        let (o, r) = probe.follow(cx, &h, bad);
        assert!(o.is_empty() && r.is_empty(), "{bad}: {o:?} {r:?}");
    }
    let opened_beyond = cx.update(|cx| {
        AreaHandle::get(cx).is_some_and(|a| a.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| p.ends_with("n.md"))))
    });
    assert!(!opened_beyond, "정션 너머 문서는 열지 않는다");
    std::fs::remove_dir(&j).ok();
}
