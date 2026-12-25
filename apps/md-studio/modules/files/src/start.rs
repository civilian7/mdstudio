//! 명령줄 시작 모드(원본 `LumiMD.ShellUtils`의 `MdCleanStart`·`MdMcpStart`·`MdRestartStart`·`MdCommandLineFile`·
//! `MdIsUriStart`·`MdUriFromCommandLine`).
//!
//! 원본 규칙:
//! - 스위치는 `-`·`--`·`/` 어느 앞머리든 받는다(`--clean`·`-clean`·`/clean`).
//! - **스위치를 파일로 착각하지 않는다**(`--clean`이 파일 이름이 되면 「파일을 찾을 수 없습니다」).
//! - `--uri`로 띄웠으면 **다른 스위치와 파일 인자는 모두 무시**한다 — 웹 페이지가 주소에 인자를 끼워 넣어 AI 서버를
//!   켜거나(`--mcp`) 세션을 지우게(`--clean`) 두지 않는다.
//! - `--restart-after=…`는 앱이 스스로 다시 띄운 것(세션 복원 설정이 꺼져 있어도 문서를 되살린다).

use crate::uri;

/// 풀어 낸 시작 인자.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartArgs {
    /// 파일 인자(원문).
    pub files: Vec<String>,
    /// 지난 세션을 되살리지 않고 빈 채로.
    pub clean: bool,
    /// AI 다리가 띄웠다 — 이번 실행 동안 MCP 서버를 켠다.
    pub mcp: bool,
    /// 앱이 스스로 다시 시작했다.
    pub restart: bool,
    /// `--restart-after=<pid>` 의 앞 프로세스 번호(숫자가 아니면 `None`, `restart` 는 그래도 참).
    pub restart_pid: Option<u32>,
    /// `--uri` 다음 인자(값이 비어도 `Some`).
    pub uri: Option<String>,
    /// `--size 1024x768` — 이번 실행의 창 크기(논리 픽셀). 범위 밖·모양이 틀리면 무시한다.
    pub size: Option<(f32, f32)>,
    /// `--pos X,Y` — 이번 실행의 창 위치(논리 픽셀, 모니터가 왼쪽·위에 있으면 음수). 모양이 틀리면 무시한다.
    pub pos: Option<(f32, f32)>,
    /// `--monitor N` — 창을 둘 모니터 번호(1부터, 모니터 목록 차례). `--pos` 가 없으면 그 모니터 작업 영역 가운데. 없는 번호면 셸이 무시한다.
    pub monitor: Option<u32>,
}

/// 창 크기 하한·상한(논리 픽셀). 셸의 최소 창 크기(720×480)보다 작아도 셸이 올려 준다.
const SIZE_MIN: f32 = 320.0;
const SIZE_MAX: f32 = 8192.0;
/// 모니터 번호 한도.
const MONITOR_MAX: u32 = 16;
/// 위치 값 한도(모니터 좌표가 이보다 크지 않다).
const POS_LIMIT: f32 = 32768.0;

/// `1024x768`(`X`·`,`도 받는다) → (가로, 세로). 범위 밖이면 `None`.
pub fn parse_size(v: &str) -> Option<(f32, f32)> {
    let v = v.trim().to_ascii_lowercase();
    let (w, h) = v.split_once(['x', ',', '*'])?;
    let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    ((SIZE_MIN..=SIZE_MAX).contains(&w) && (SIZE_MIN..=SIZE_MAX).contains(&h)).then_some((w, h))
}

/// `2` → 모니터 번호(1~16).
pub fn parse_monitor(v: &str) -> Option<u32> {
    v.trim().parse::<u32>().ok().filter(|n| (1..=MONITOR_MAX).contains(n))
}

/// `100,50`(`x`도 받는다. 음수 가능) → (x, y). 모양이 틀리거나 한도 밖이면 `None`.
pub fn parse_pos(v: &str) -> Option<(f32, f32)> {
    let v = v.trim().to_ascii_lowercase();
    let (x, y) = v.split_once([',', 'x'])?;
    let (x, y): (f32, f32) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
    (x.is_finite() && y.is_finite() && x.abs() <= POS_LIMIT && y.abs() <= POS_LIMIT).then_some((x, y))
}

fn switch_name(a: &str) -> Option<String> {
    let t = a.trim();
    t.starts_with(['-', '/']).then(|| t.trim_start_matches(['-', '/']).to_ascii_lowercase())
}

/// 프로그램 이름을 뺀 인자들을 푼다.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> StartArgs {
    let args: Vec<String> = args.into_iter().collect();
    if let Some(u) = uri::find_argument(&args) {
        return StartArgs { uri: Some(u), ..Default::default() };
    }
    let mut out = StartArgs::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match switch_name(a) {
            Some(s) if s == "clean" => out.clean = true,
            Some(s) if s == "mcp" => out.mcp = true,
            Some(s) if s.starts_with("restart-after=") => {
                out.restart = true;
                out.restart_pid = s["restart-after=".len()..].trim().parse().ok().filter(|&p| p != 0);
            }
            // `--size=1024x768` 와 `--size 1024x768` 둘 다 — 뒤 꼴은 값이 파일 인자로 새지 않게 다음 인자를 먹는다
            Some(s) if s.starts_with("size=") => out.size = parse_size(&s["size=".len()..]),
            Some(s) if s == "size" => out.size = it.next().and_then(|v| parse_size(v)),
            Some(s) if s.starts_with("pos=") => out.pos = parse_pos(&s["pos=".len()..]),
            Some(s) if s == "pos" => out.pos = it.next().and_then(|v| parse_pos(v)),
            Some(s) if s.starts_with("monitor=") => out.monitor = parse_monitor(&s["monitor=".len()..]),
            Some(s) if s == "monitor" => out.monitor = it.next().and_then(|v| parse_monitor(v)),
            Some(_) => {}
            None if !a.trim().is_empty() => out.files.push(a.clone()),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> StartArgs {
        parse(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn switches_and_files() {
        let s = p(&["--clean", "/MCP", "a.md", "-restart-after=123", "b.md"]);
        assert!(s.clean && s.mcp && s.restart);
        assert_eq!(s.restart_pid, Some(123));
        assert_eq!(p(&["--restart-after=abc"]).restart_pid, None);
        assert!(p(&["--restart-after=abc"]).restart);
        assert_eq!(s.files, vec!["a.md".to_string(), "b.md".to_string()]);
        assert_eq!(s.uri, None);
    }

    #[test]
    fn size_and_pos_switches() {
        let s = p(&["--size", "1024x768", "a.md", "--pos", "-2500,40"]);
        assert_eq!(s.size, Some((1024.0, 768.0)));
        assert_eq!(s.pos, Some((-2500.0, 40.0)));
        assert_eq!(s.files, vec!["a.md".to_string()], "값이 파일 인자로 새면 안 된다");
        let s = p(&["--size=1280X800", "--pos=2620,-19", "/SIZE", "800*600"]);
        assert_eq!(s.size, Some((800.0, 600.0)), "마지막 것이 이긴다");
        assert_eq!(s.pos, Some((2620.0, -19.0)));
        assert!(s.files.is_empty());
    }

    #[test]
    fn monitor_switch() {
        let s = p(&["--monitor", "2", "--size", "1024x768", "a.md"]);
        assert_eq!((s.monitor, s.size), (Some(2), Some((1024.0, 768.0))));
        assert_eq!(s.files, vec!["a.md".to_string()]);
        assert_eq!(p(&["--monitor=3"]).monitor, Some(3));
        for bad in ["0", "17", "-1", "x", ""] {
            assert_eq!(parse_monitor(bad), None, "{bad}");
        }
        assert_eq!(p(&["--monitor", "9x", "b.md"]).files, vec!["b.md".to_string()]);
    }

    #[test]
    fn bad_size_and_pos_are_ignored_but_their_value_is_not_a_file() {
        for bad in ["", "abc", "1024", "10x10", "99999x768", "1024x", "x768", "1024x-5", "nanx5"] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
        assert_eq!(parse_pos("10"), None);
        assert_eq!(parse_pos("a,b"), None);
        assert_eq!(parse_pos("99999,0"), None);
        let s = p(&["--size", "oops", "b.md", "--pos"]);
        assert_eq!((s.size, s.pos), (None, None));
        assert_eq!(s.files, vec!["b.md".to_string()], "`--size oops` 의 값은 파일이 아니다");
    }

    #[test]
    fn uri_ignores_everything_else() {
        let s = p(&["--mcp", "--clean", "x.md", "--uri", "lumimd://open?path=C:%5Ca.md"]);
        assert_eq!(s, StartArgs { uri: Some("lumimd://open?path=C:%5Ca.md".into()), ..Default::default() });
        assert_eq!(p(&["--uri"]).uri, Some(String::new()));
    }
}
