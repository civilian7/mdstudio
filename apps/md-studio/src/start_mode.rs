//! 시작 모드(원본 `LumiMD.ShellUtils` 시작 스위치 + `LumiMD.Uri` 앱 쪽 처리). 규칙은 `md_studio_files::{start, uri}`.
//!
//! - 파일 인자는 스위치를 뺀 것만(절대 경로로).
//! - `--clean`: 지난 세션을 되살리지 않고 새 문서로 시작.
//! - `--uri lumimd://open?…`: 다른 스위치·파일 인자는 모두 무시하고, 검증을 지난 주소의 문서 하나만 연다.
//!   2단계(`folder=…&file=…`)는 탐색기 뿌리 폴더의 이름과 맞춘다. 모르는 폴더·없는 파일·거절된 주소는 로그만 남기고 열지 않는다.
//!   OS 에 `lumimd:` 스킴을 등록하는 일은 설치 프로그램 몫(앱은 받아 처리만).
//! - `--mcp`(6차 B): AI 다리가 띄운 것 — 설정 `[mcp] enabled` 가 꺼져 있어도 **이번 실행 동안** MCP 서버를 켜고(설정은 그대로),
//!   시작할 때 업데이트 확인을 하지 않는다(원본 MainForm). 이미 떠 있는 첫째에게 넘길 때는 표지 줄(`single::MCP_MARK`)을
//!   함께 보내 그쪽이 서버를 켠다(원본 `MD_COPYDATA_OPEN_MCP` — 다리가 기다리는 서버를 떠 있는 쪽이 켜야 한다).
//! - `--restart-after=<pid>`(6차 B): 앱이 스스로 다시 띄운 것 — 앞 프로세스가 **완전히** 끝나기를 최대 30초 기다린 뒤
//!   단일 실행 잠금을 잡고(원본 `MdWaitRestartPredecessor`), 세션 복원 설정이 꺼져 있어도 지난 문서를 되살린다(같은 작업의 이어짐).

use std::path::PathBuf;

use md_studio_files::{start, uri};

/// 시작할 때 열 것.
#[derive(Default)]
pub(crate) struct Launch {
    pub paths: Vec<PathBuf>,
    /// 지난 세션을 되살리지 않는다.
    pub clean: bool,
    /// 주소가 준 줄(1부터, 0 = 없음).
    pub line: u32,
    /// 이번 실행 동안 MCP 서버를 켠다(`--mcp`).
    pub mcp: bool,
    /// 앱이 스스로 다시 시작했다(`--restart-after`).
    pub restart: bool,
    /// 기다릴 앞 프로세스.
    pub restart_pid: Option<u32>,
    /// 명령줄 창 자리(`--size`·`--pos`·`--monitor`, 이번 실행만).
    pub window: lumi_shell::WindowOverride,
    /// `lumimd:` 주소로 띄웠다(업데이트 확인을 하지 않는다).
    pub uri: bool,
}

/// 앱이 뜬 뒤 읽는 시작 모드(전역 한 번).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StartFlags {
    pub mcp: bool,
    /// 다시 시작으로 떴다 — 시작 때 파일 연결 묻기를 건너뛴다.
    pub restart: bool,
    pub uri: bool,
}
impl gpui_kit::Global for StartFlags {}

/// 시작 모드(없으면 기본값 — 시험).
pub(crate) fn flags(cx: &gpui_kit::App) -> StartFlags {
    cx.try_global::<StartFlags>().copied().unwrap_or_default()
}

/// 이번 실행이 바깥 자동화(MCP 다리·주소)로 떴는가 — 시작 업데이트 확인 같은 사람 대상 일을 건너뛴다.
pub(crate) fn automated(cx: &gpui_kit::App) -> bool {
    let f = flags(cx);
    f.mcp || f.uri
}

/// 앞 프로세스가 끝나기를 기다린다(최대 30초, 원본과 같다). 시간이 지나도 그냥 뜬다.
pub(crate) fn wait_predecessor(pid: Option<u32>) {
    let Some(pid) = pid.filter(|&p| p != std::process::id()) else { return };
    if !lumi_update::apply::wait_for_exit(pid, std::time::Duration::from_secs(30)) {
        log::warn!("다시 시작: 앞 프로세스({pid})가 30초 안에 끝나지 않아 그냥 뜬다");
    }
}

/// 첫째에게 넘길 줄: 파일 경로 + (`--mcp` 면) 표지 줄.
pub(crate) fn hand_off_lines(l: &Launch) -> Vec<PathBuf> {
    let mut out = l.paths.clone();
    if l.mcp {
        out.push(PathBuf::from(crate::single_app::MCP_MARK));
    }
    out
}

/// 명령줄을 푼다. `roots`는 탐색기 뿌리(2단계 주소의 폴더 이름 맞추기).
pub(crate) fn launch(roots: &[String]) -> Launch {
    let args = start::parse(std::env::args().skip(1));
    if let Some(u) = args.uri {
        return match resolve_uri(&u, roots) {
            Ok((p, line)) => Launch { paths: vec![p], line, uri: true, ..Default::default() },
            Err(why) => {
                log::warn!("lumimd 주소를 열지 않았습니다: {why} ({} 자)", u.chars().count());
                Launch { uri: true, ..Default::default() }
            }
        };
    }
    let paths = args.files.iter().map(|a| std::path::absolute(a).unwrap_or_else(|_| PathBuf::from(a))).collect();
    Launch { paths, clean: args.clean, line: 0, mcp: args.mcp, restart: args.restart, restart_pid: args.restart_pid, uri: false, window: lumi_shell::WindowOverride { size: args.size, pos: args.pos, monitor: args.monitor } }
}

fn resolve_uri(u: &str, roots: &[String]) -> Result<(PathBuf, u32), String> {
    let req = uri::parse(u).map_err(|e| e.id().to_string())?;
    let path = if req.path.is_empty() {
        let folder = uri::resolve_folder(&req.folder, roots).ok_or_else(|| "unknownfolder".to_string())?;
        PathBuf::from(folder).join(&req.rel_file)
    } else {
        PathBuf::from(&req.path)
    };
    if !path.is_file() {
        return Err("notfound".into());
    }
    Ok((path, req.line))
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn mcp_start_sends_the_mark_to_the_first_instance() {
        let l = Launch { paths: vec![PathBuf::from("C:/a.md")], mcp: true, ..Default::default() };
        let lines = hand_off_lines(&l);
        assert_eq!(lines.last().map(|p| p.to_string_lossy().into_owned()), Some(crate::single_app::MCP_MARK.to_string()));
        assert_eq!(hand_off_lines(&Launch { paths: vec![PathBuf::from("C:/a.md")], ..Default::default() }).len(), 1);
    }

    #[test]
    fn waiting_for_self_or_nothing_returns_at_once() {
        let t = std::time::Instant::now();
        wait_predecessor(None);
        wait_predecessor(Some(std::process::id()));
        assert!(t.elapsed() < std::time::Duration::from_secs(1));
    }
}
