//! 최근 로그에서 경고·오류 줄을 뽑는다(진단 정보 복사·문제 보고용).
//!
//! 로그 파일은 [`crate::init`]이 쓰는 `<앱>.<날짜>.log`(일자별 회전)이다. 최신 파일부터 끝부분(파일마다 최대
//! [`TAIL_BYTES`])만 읽어, 수준 칸이 `WARN`/`ERROR`인 줄을 시간 순서로 돌려준다. 줄은 [`crate::scrub`]으로 가린다.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

/// 파일마다 끝에서 읽을 최대 바이트.
pub const TAIL_BYTES: u64 = 256 * 1024;
/// 한 줄 최대 글자 수(넘으면 `…`로 자른다).
const MAX_LINE_CHARS: usize = 300;

/// 줄 수준.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Warn,
    Error,
}

/// tracing 기본 형식 줄(`2026-10-21T05:41:21.123Z  WARN 대상: 메시지`)의 수준. 경고·오류가 아니면 `None`.
pub fn line_level(line: &str) -> Option<Level> {
    match line.split_whitespace().nth(1)? {
        "WARN" => Some(Level::Warn),
        "ERROR" => Some(Level::Error),
        _ => None,
    }
}

/// 로그 폴더의 `<앱>.*.log` 파일들(이름순 = 날짜순).
fn log_files(dir: &Path, app_name: &str) -> Vec<PathBuf> {
    let prefix = format!("{app_name}.");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".log"))
        })
        .collect();
    files.sort();
    files
}

/// 파일 끝부분(최대 `TAIL_BYTES`). 중간에서 시작하면 첫 (잘린) 줄은 버린다.
fn tail(path: &Path) -> String {
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(TAIL_BYTES);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut bytes = Vec::new();
    let _ = f.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 { text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default() } else { text }
}

fn clip(line: &str) -> String {
    if line.chars().count() <= MAX_LINE_CHARS {
        line.to_string()
    } else {
        let mut s: String = line.chars().take(MAX_LINE_CHARS).collect();
        s.push('…');
        s
    }
}

/// 최근 경고·오류 줄을 최대 `max`개(오래된 것 → 새것), 가린 채로. 폴더·파일이 없으면 빈 목록.
pub fn recent_problems(log_dir: &Path, app_name: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // 최신 파일부터 거꾸로 모으고 마지막에 뒤집는다.
    for file in log_files(log_dir, app_name).iter().rev() {
        let text = tail(file);
        for line in text.lines().rev() {
            if out.len() >= max {
                break;
            }
            if line_level(line).is_some() {
                out.push(clip(&crate::scrub(line.trim_end())));
            }
        }
        if out.len() >= max {
            break;
        }
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_recent_warnings_and_errors_across_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("App.2026-10-20.log"),
            "2026-10-20T01:00:00Z  INFO a: 시작\n2026-10-20T01:00:01Z ERROR a: 옛 오류\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("App.2026-10-21.log"),
            "2026-10-21T01:00:00Z  WARN a: 경고 password=hunter2\n2026-10-21T01:00:01Z  INFO a: 보통\n\
             2026-10-21T01:00:02Z ERROR a: 새 오류 C:\\Users\\kim\\x.db\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Other.2026-10-21.log"), "2026-10-21T01:00:00Z ERROR b: 다른 앱\n").unwrap();
        let all = recent_problems(dir.path(), "App", 10);
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[0].contains("옛 오류"));
        assert!(all[1].contains("password=***") && !all[1].contains("hunter2"), "가림: {}", all[1]);
        assert!(all[2].contains(r"C:\Users\<user>\x.db"), "{}", all[2]);
        let last = recent_problems(dir.path(), "App", 2);
        assert_eq!(last.len(), 2);
        assert!(last[1].contains("새 오류"));
        assert!(recent_problems(&dir.path().join("none"), "App", 5).is_empty());
    }

    #[test]
    fn reads_only_the_tail_of_big_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut text = String::from("2026-10-21T00:00:00Z ERROR a: 아주 처음\n");
        let filler = "2026-10-21T00:00:01Z  INFO a: 채움 채움 채움 채움 채움 채움 채움 채움\n";
        while (text.len() as u64) < TAIL_BYTES * 2 {
            text.push_str(filler);
        }
        text.push_str("2026-10-21T00:00:02Z  WARN a: 끝 경고\n");
        std::fs::write(dir.path().join("App.2026-10-21.log"), text).unwrap();
        let got = recent_problems(dir.path(), "App", 10);
        assert_eq!(got.len(), 1, "처음 줄은 읽지 않는다: {got:?}");
        assert!(got[0].contains("끝 경고"));
        assert_eq!(line_level("2026-10-21T00:00:02Z  WARN a: x"), Some(Level::Warn));
        assert_eq!(line_level("  at foo"), None);
    }
}
