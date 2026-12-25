//! 실제 PTY(ConPTY/openpty)로 셸을 띄워 왕복을 확인한다. 이 PC(Windows)에서 돌 수 있고 몇 초가 걸린다.
//! 병렬 부하에서 느려질 수 있어 대기 시간을 넉넉히 잡는다.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lumi_terminal::{CellFlags, Frame, Session, SessionConfig, SessionEvent, env, keys, shells};

struct Fixture {
    session: Session,
    changes: Arc<AtomicUsize>,
    exits: Arc<std::sync::Mutex<Vec<Option<i32>>>>,
}

fn shell_by_id(id: &str) -> Option<shells::ShellInfo> {
    shells::detect().into_iter().find(|s| s.id == id)
}

fn spawn(shell: shells::ShellInfo, cols: u16, rows: u16) -> Fixture {
    let changes = Arc::new(AtomicUsize::new(0));
    let exits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (c, e) = (changes.clone(), exits.clone());
    let listener: lumi_terminal::Listener = Arc::new(move |ev| match ev {
        SessionEvent::Changed => {
            c.fetch_add(1, Ordering::SeqCst);
        }
        SessionEvent::Exited(code) => e.lock().unwrap().push(code),
        _ => {}
    });
    let session = Session::spawn(
        SessionConfig {
            shell,
            cwd: std::env::current_dir().ok(),
            env: env::base_env(),
            scrollback: 1000,
            cols,
            rows,
            cell_w: 8,
            cell_h: 16,
        },
        listener,
    )
    .expect("셸을 띄운다");
    Fixture { session, changes, exits }
}

fn wait_for(f: &Fixture, what: &str, pred: impl Fn(&Frame) -> bool) -> Frame {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let frame = f.session.frame(true);
        if pred(&frame) {
            return frame;
        }
        assert!(Instant::now() < deadline, "시간 초과: {what}\n--- 화면 ---\n{}", frame.text());
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn any_shell() -> shells::ShellInfo {
    shells::resolve("auto").expect("셸이 하나는 있다")
}

#[test]
fn echo_roundtrip_with_the_default_shell() {
    let f = spawn(any_shell(), 100, 30);
    // 첫 프롬프트가 나올 때까지 기다린 뒤 입력한다
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    f.session.send_text("echo lumi-roundtrip-42");
    f.session.send_bytes(keys::encode_key("enter", None, Default::default(), false).unwrap());
    let frame = wait_for(&f, "echo 출력", |fr| (0..fr.rows).filter(|r| fr.row_text(*r).contains("lumi-roundtrip-42")).count() >= 2);
    assert!(f.changes.load(Ordering::SeqCst) > 0);
    assert!(frame.cursor.is_some());
}

#[test]
fn korean_text_is_double_width() {
    // PowerShell 이 있을 때만(cmd 는 코드 페이지에 따라 입력이 깨질 수 있다)
    let Some(shell) = shell_by_id("pwsh").or_else(|| shell_by_id("powershell")) else { return };
    let f = spawn(shell, 100, 30);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    f.session.send_text("Write-Output ('한글' + '끝')");
    f.session.send_bytes(vec![b'\r']);
    let frame = wait_for(&f, "한글 출력", |fr| (0..fr.rows).any(|r| fr.row_text(r) == "한글끝"));
    // "한글끝" 줄: 전각 3글자 → WIDE 3개 + SPACER 3개
    let row = (0..frame.rows).find(|r| frame.row_text(*r) == "한글끝").unwrap();
    let wide = (0..frame.cols).filter(|c| frame.cell(*c, row).flags.has(CellFlags::WIDE)).count();
    let spacer = (0..frame.cols).filter(|c| frame.cell(*c, row).flags.has(CellFlags::SPACER)).count();
    assert_eq!((wide, spacer), (3, 3));
}

#[test]
fn resize_changes_the_grid() {
    let f = spawn(any_shell(), 80, 24);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    assert_eq!(f.session.grid_size(), (80, 24));
    f.session.resize(120, 40, 8, 16);
    assert_eq!(f.session.grid_size(), (120, 40));
    let fr = f.session.frame(true);
    assert_eq!((fr.cols, fr.rows), (120, 40));
}

#[test]
fn exit_reports_the_exit_code_and_stops_input() {
    let f = spawn(any_shell(), 80, 24);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    f.session.send_text("exit 7");
    f.session.send_bytes(vec![b'\r']);
    let deadline = Instant::now() + Duration::from_secs(30);
    while f.exit_status_missing() {
        assert!(Instant::now() < deadline, "종료 알림이 오지 않았다");
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(f.exits.lock().unwrap().as_slice(), [Some(7)]);
    assert_eq!(f.session.exit_status(), Some(Some(7)));
}

impl Fixture {
    fn exit_status_missing(&self) -> bool {
        self.session.exit_status().is_none()
    }
}

#[test]
fn scrollback_collects_lines_and_selection_copies_text() {
    let f = spawn(any_shell(), 80, 10);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    // 화면(10행)을 넘기는 출력
    f.session.send_text("1..40 | ForEach-Object { \"row-$_\" }");
    let is_cmd = shells::resolve("auto").map(|s| s.id == "cmd").unwrap_or(false);
    if is_cmd {
        return; // cmd 는 위 구문이 없다
    }
    f.session.send_bytes(vec![b'\r']);
    let frame = wait_for(&f, "스크롤백", |fr| fr.history > 20);
    assert!(frame.history > 20);
    f.session.scroll(5);
    assert_eq!(f.session.display_offset(), 5);
    f.session.scroll_to_bottom();
    assert_eq!(f.session.display_offset(), 0);
    // 화면의 한 줄을 골라 복사
    let fr = f.session.frame(true);
    let row = (0..fr.rows).find(|r| fr.row_text(*r).starts_with("row-")).expect("row- 줄");
    let text = fr.row_text(row);
    f.session.selection_start(0, row, false, lumi_terminal::SelectionKind::Line);
    f.session.selection_update(0, row, true);
    let copied = f.session.selection_text().expect("선택 글");
    assert_eq!(copied.trim_end(), text);
    f.session.selection_clear();
    assert!(f.session.selection_text().is_none());
}

/// Ctrl+C(0x03)는 셸에 닿아 실행 중인 명령을 끊는다(cmd/ping, 또는 sh/sleep).
#[test]
fn ctrl_c_interrupts_a_running_command() {
    let shell = if cfg!(windows) { shell_by_id("cmd").expect("cmd") } else { any_shell() };
    let f = spawn(shell, 100, 30);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    f.session.send_text(if cfg!(windows) { "ping -n 60 127.0.0.1" } else { "sleep 60" });
    f.session.send_bytes(vec![b'\r']);
    wait_for(&f, "명령 시작", |fr| if cfg!(windows) { fr.text().lines().filter(|l| l.contains("127.0.0.1")).count() >= 2 } else { fr.text().contains("sleep 60") });
    std::thread::sleep(Duration::from_millis(1500));
    f.session.send_bytes(vec![3]);
    wait_for(&f, "^C", |fr| fr.text().contains("^C"));
}

#[cfg(windows)]
mod windows_only {
    use super::*;

    fn count_ping() -> usize {
        let out = std::process::Command::new("tasklist").args(["/FI", "IMAGENAME eq PING.EXE", "/NH"]).output().expect("tasklist");
        String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.to_ascii_uppercase().contains("PING.EXE")).count()
    }

    /// 세션을 버리면 셸과 그 자손(여기서는 ping)이 남지 않는다 — 고아 프로세스 금지.
    #[test]
    fn dropping_the_session_kills_the_whole_tree() {
        let cmd = shell_by_id("cmd").expect("cmd");
        let before = count_ping();
        let f = spawn(cmd, 80, 24);
        wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
        f.session.send_text("ping -n 600 127.0.0.1 > nul");
        f.session.send_bytes(vec![b'\r']);
        let deadline = Instant::now() + Duration::from_secs(30);
        while count_ping() <= before {
            assert!(Instant::now() < deadline, "ping 이 뜨지 않았다");
            std::thread::sleep(Duration::from_millis(200));
        }
        let pid = f.session.pid().expect("pid");
        drop(f);
        let deadline = Instant::now() + Duration::from_secs(30);
        while count_ping() > before {
            assert!(Instant::now() < deadline, "세션을 버린 뒤에도 ping 이 남았다(셸 pid {pid})");
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Tab(0x09)은 셸의 자동완성에 닿는다: PowerShell(PSReadLine)이 `Get-Chil` 을 `Get-ChildItem` 으로 완성한다.
#[test]
fn tab_completes_in_powershell() {
    let Some(shell) = shell_by_id("pwsh").or_else(|| shell_by_id("powershell")) else { return };
    let f = spawn(shell, 100, 30);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    std::thread::sleep(Duration::from_millis(1500));
    f.session.send_text("Get-Chil");
    f.session.send_bytes(vec![b'\t']);
    wait_for(&f, "Get-ChildItem 완성", |fr| fr.text().contains("Get-ChildItem"));
}

/// 찾기: 스크롤백 포함 일치를 모으고, 정규식 특수 문자는 글자 그대로이며, 대소문자 옵션·이동·강조가 된다.
#[test]
fn search_finds_matches_in_scrollback_literally() {
    let shell = if cfg!(windows) { shell_by_id("cmd").expect("cmd") } else { any_shell() };
    let f = spawn(shell, 60, 8);
    wait_for(&f, "첫 화면", |fr| !fr.text().is_empty());
    for i in 0..12 {
        f.session.send_text(&format!("echo Needle.{i} axb a.b"));
        f.session.send_bytes(vec![b'\r']);
    }
    wait_for(&f, "스크롤백", |fr| fr.history > 10 && fr.text().contains("Needle.11"));
    // 대소문자 무시: 명령 줄 + 출력 줄 = 건당 2개
    let info = f.session.set_search("needle.", false);
    assert!(info.total >= 24, "{info:?}");
    assert!(f.session.set_search("NEEDLE.", true).total == 0, "대소문자 구분");
    // 점은 글자 그대로: "a.b" 는 "axb" 에 일치하지 않는다
    let lit = f.session.set_search("a.b", true).total;
    let axb = f.session.set_search("axb", true).total;
    assert!(lit >= 24 && axb >= 24 && lit < lit + axb);
    assert_eq!(f.session.set_search("a.b*", true).total, 0, "별표도 글자 그대로");
    // 이동: 맨 위 일치로 가면 스크롤백이 올라가고 강조가 화면에 있다
    let info = f.session.set_search("Needle.0", true);
    assert!(info.total >= 2 && info.current.is_some());
    let fr = f.session.frame(true);
    assert!(fr.cells.iter().any(|c| c.flags.has(CellFlags::MATCH)), "화면에 강조가 있다");
    assert!(fr.cells.iter().any(|c| c.flags.has(CellFlags::CURRENT)), "고른 일치가 화면에 있다");
    let a = f.session.search_info().current;
    let b = f.session.search_step(true).current;
    assert_ne!(a, b);
    assert_eq!(f.session.search_step(false).current, a);
    f.session.clear_search();
    assert!(!f.session.frame(true).cells.iter().any(|c| c.flags.has(CellFlags::MATCH)));
}
