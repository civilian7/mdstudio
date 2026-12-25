//! 크래시 폴더(`<로그 폴더>/crashes`)의 파일 다루기: 지난 실행 이후 새로 생긴 것 찾기(다음 시작 알림), 미니덤프 보관 수·
//! 기간([`MAX_DUMP_AGE`]) 지키기, 덤프의 민감한 스트림 지우기([`scrub_dump_streams`]), 지우기. 표준 라이브러리만 쓴다.
//!
//! | 파일 | 만드는 곳 |
//! |---|---|
//! | `crash-<시각>-<pid>.txt` | 패닉 훅([`crate::install_panic_hook`]) |
//! | `minidump-<시각>-<pid>.dmp` + 같은 이름 `.txt`(가린 요약) | 감시 프로세스([`crate::minidump`]) |
//! | `.noticed` | 이미 알린 파일 이름 목록(한 줄에 하나) |

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 미니덤프를 남기는 최대 기간(2026-11-15, docs/93): 이보다 오래된 덤프는 보관 수와 상관없이 [`prune_dumps`]가 지운다.
pub const MAX_DUMP_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// 알린 파일 이름 목록 파일.
const NOTICED: &str = ".noticed";

/// 크래시 폴더의 파일 묶음.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CrashFiles {
    /// 패닉 보고서(`crash-*.txt`).
    pub reports: Vec<PathBuf>,
    /// 미니덤프(`minidump-*.dmp`).
    pub dumps: Vec<PathBuf>,
}

impl CrashFiles {
    pub fn is_empty(&self) -> bool {
        self.reports.is_empty() && self.dumps.is_empty()
    }
}

fn name_of(p: &Path) -> Option<&str> {
    p.file_name().and_then(|n| n.to_str())
}

fn is_report(name: &str) -> bool {
    name.starts_with("crash-") && name.ends_with(".txt")
}

fn is_dump(name: &str) -> bool {
    name.starts_with("minidump-") && name.ends_with(".dmp")
}

/// 폴더의 크래시 파일(이름순 = 시각순).
pub fn list(dir: &Path) -> CrashFiles {
    let mut names: Vec<PathBuf> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    names.sort();
    let mut out = CrashFiles::default();
    for p in names {
        match name_of(&p) {
            Some(n) if is_report(n) => out.reports.push(p),
            Some(n) if is_dump(n) => out.dumps.push(p),
            _ => {}
        }
    }
    out
}

fn noticed(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join(NOTICED)).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// 아직 알리지 않은 크래시 파일(지난 실행들이 남긴 것).
pub fn unnoticed(dir: &Path) -> CrashFiles {
    let seen = noticed(dir);
    let fresh = |p: &PathBuf| name_of(p).is_some_and(|n| !seen.iter().any(|s| s == n));
    let all = list(dir);
    CrashFiles { reports: all.reports.into_iter().filter(fresh).collect(), dumps: all.dumps.into_iter().filter(fresh).collect() }
}

/// 지금 폴더의 크래시 파일을 모두 알린 것으로 적는다(없어진 파일 이름은 목록에서 뺀다).
pub fn mark_noticed(dir: &Path) -> std::io::Result<()> {
    let all = list(dir);
    let mut text = String::new();
    for p in all.reports.iter().chain(all.dumps.iter()) {
        if let Some(n) = name_of(p) {
            text.push_str(n);
            text.push('\n');
        }
    }
    std::fs::create_dir_all(dir)?;
    // 원자적 쓰기: 임시 파일 → 이름 바꾸기
    let tmp = dir.join(format!("{NOTICED}.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, dir.join(NOTICED))
}

/// 미니덤프 곁 요약 파일(`minidump-….txt`).
pub fn dump_note(dump: &Path) -> PathBuf {
    dump.with_extension("txt")
}

/// 미니덤프를 최근 `keep`개만 남기고, [`MAX_DUMP_AGE`]보다 오래된 것(수정 시각 기준)도 지운다(곁 요약 파일도 함께). 지운 수.
pub fn prune_dumps(dir: &Path, keep: usize) -> usize {
    prune_dumps_aged(dir, keep, MAX_DUMP_AGE)
}

/// [`prune_dumps`]의 기간 지정판(시험).
pub fn prune_dumps_aged(dir: &Path, keep: usize, max_age: Duration) -> usize {
    let dumps = list(dir).dumps;
    let extra = dumps.len().saturating_sub(keep.max(1));
    let now = std::time::SystemTime::now();
    let old = |p: &Path| {
        std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|age| age > max_age)
    };
    let mut removed = 0;
    for (i, p) in dumps.into_iter().enumerate() {
        if i >= extra && !old(&p) {
            continue;
        }
        if std::fs::remove_file(&p).is_ok() {
            removed += 1;
        }
        let _ = std::fs::remove_file(dump_note(&p));
    }
    removed
}

/// 덤프에서 지우는 스트림: Linux 명령줄(`LinuxCmdLine`, 연 파일 경로 등)·환경 변수(`LinuxEnviron`, 토큰 등).
/// minidump-writer 의 Linux 작성기가 늘 넣고 minidumper 는 끄는 설정을 내주지 않아, 쓴 뒤에 내용을 0 으로 덮는다.
const SCRUBBED_STREAMS: [u32; 2] = [0x4767_0006, 0x4767_0007];

/// 미니덤프의 민감한 스트림([`SCRUBBED_STREAMS`]) 내용을 제자리에서 0 으로 덮는다(목록·크기는 그대로라 분석기는 그대로 읽는다).
/// 덮은 스트림 수. 미니덤프가 아니면 0.
pub fn scrub_dump_streams(path: &Path) -> std::io::Result<usize> {
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let len = f.metadata()?.len();
    let mut head = [0u8; 16];
    if f.read_exact(&mut head).is_err() || &head[..4] != b"MDMP" {
        return Ok(0);
    }
    let u32_at = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (count, dir_rva) = (u64::from(u32_at(&head, 8)), u64::from(u32_at(&head, 12)));
    if count == 0 || count > 4096 || dir_rva + count * 12 > len {
        return Ok(0);
    }
    let mut dir = vec![0u8; (count * 12) as usize];
    f.seek(SeekFrom::Start(dir_rva))?;
    f.read_exact(&mut dir)?;
    let mut done = 0;
    for e in dir.chunks_exact(12) {
        let (kind, size, rva) = (u32_at(e, 0), u64::from(u32_at(e, 4)), u64::from(u32_at(e, 8)));
        if !SCRUBBED_STREAMS.contains(&kind) || rva >= len {
            continue;
        }
        let size = size.min(len - rva);
        f.seek(SeekFrom::Start(rva))?;
        f.write_all(&vec![0u8; size as usize])?;
        done += 1;
    }
    f.flush()?;
    Ok(done)
}

/// 미니덤프를 모두 지운다(동의를 거둘 때). 지운 수.
pub fn delete_dumps(dir: &Path) -> usize {
    let mut removed = 0;
    for p in list(dir).dumps {
        if std::fs::remove_file(&p).is_ok() {
            removed += 1;
        }
        let _ = std::fs::remove_file(dump_note(&p));
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_removes_old_dumps_even_within_keep() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let a = dir.join("minidump-20261001-090000-1.dmp");
        let b = dir.join("minidump-20261101-090000-2.dmp");
        std::fs::write(&a, "x").unwrap();
        std::fs::write(dump_note(&a), "x").unwrap();
        std::fs::write(&b, "x").unwrap();
        // 31일 전 수정 시각
        let past = std::time::SystemTime::now() - Duration::from_secs(31 * 24 * 60 * 60);
        std::fs::File::options().write(true).open(&a).unwrap().set_modified(past).unwrap();
        assert_eq!(prune_dumps(dir, 10), 1, "보관 수 안이라도 30일 넘은 것은 지운다");
        assert!(!a.exists() && !dump_note(&a).exists() && b.exists());
        assert_eq!(prune_dumps_aged(dir, 10, Duration::from_secs(3600)), 0, "새 덤프는 남는다");
    }

    #[test]
    fn scrub_zeroes_cmdline_and_environ_streams() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("minidump-x.dmp");
        // 머리(16) + 디렉터리 3개(36) + 데이터
        let streams: [(u32, &[u8]); 3] = [(3, b"THREADS"), (0x4767_0006, b"md-studio C:/secret.md"), (0x4767_0007, b"TOKEN=abc")];
        let mut data = Vec::new();
        let mut dir = Vec::new();
        let mut rva = 16 + 36;
        for (k, body) in streams {
            dir.extend_from_slice(&k.to_le_bytes());
            dir.extend_from_slice(&(body.len() as u32).to_le_bytes());
            dir.extend_from_slice(&(rva as u32).to_le_bytes());
            data.extend_from_slice(body);
            rva += body.len();
        }
        let mut file = b"MDMP".to_vec();
        file.extend_from_slice(&0xa793u32.to_le_bytes());
        file.extend_from_slice(&3u32.to_le_bytes());
        file.extend_from_slice(&16u32.to_le_bytes());
        file.extend_from_slice(&dir);
        file.extend_from_slice(&data);
        std::fs::write(&p, &file).unwrap();
        assert_eq!(scrub_dump_streams(&p).unwrap(), 2);
        let out = std::fs::read(&p).unwrap();
        assert_eq!(out.len(), file.len());
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("THREADS") && !text.contains("secret") && !text.contains("TOKEN"));
        // 미니덤프가 아니면 건드리지 않는다
        std::fs::write(&p, b"not a dump").unwrap();
        assert_eq!(scrub_dump_streams(&p).unwrap(), 0);
        assert_eq!(std::fs::read(&p).unwrap(), b"not a dump");
    }

    #[test]
    fn unnoticed_mark_prune_delete() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        assert!(unnoticed(dir).is_empty());
        for n in ["crash-20261025-1.txt", "minidump-20261025-090000-1.dmp", "minidump-20261025-090000-1.txt", "other.log"] {
            std::fs::write(dir.join(n), "x").unwrap();
        }
        let u = unnoticed(dir);
        assert_eq!((u.reports.len(), u.dumps.len()), (1, 1), "곁 요약 .txt 는 보고서가 아니다");
        mark_noticed(dir).unwrap();
        assert!(unnoticed(dir).is_empty());
        std::fs::write(dir.join("minidump-20261025-100000-2.dmp"), "x").unwrap();
        std::fs::write(dir.join("minidump-20261025-110000-3.dmp"), "x").unwrap();
        assert_eq!(unnoticed(dir).dumps.len(), 2);
        assert_eq!(prune_dumps(dir, 2), 1, "가장 오래된 것부터");
        assert!(!dir.join("minidump-20261025-090000-1.dmp").exists() && !dir.join("minidump-20261025-090000-1.txt").exists());
        assert_eq!(list(dir).dumps.len(), 2);
        assert_eq!(delete_dumps(dir), 2);
        assert!(list(dir).dumps.is_empty() && list(dir).reports.len() == 1);
    }
}
