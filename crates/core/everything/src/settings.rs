//! Everything **색인 설정**(`Everything.ini`) 읽기 — 제외 규칙을 알아채려고(docs/44 7절, docs/24 '파일 찾기').
//!
//! IPC 로는 색인 설정(제외 폴더·제외 파일·숨김/시스템 제외·볼륨별 '이것만 포함')을 물을 길이 없다. 그래서 **돌고 있는 Everything 의
//! 설정 파일**을 읽는다: 알림 창을 가진 프로세스의 실행 파일 폴더에 `Everything.ini`(1.5 알파는 `Everything-1.5a.ini`)가 있고,
//! 그 안에 `app_data=1`이면 실제 설정은 `%APPDATA%\Everything\` 아래 같은 이름 파일이다(설치판). 없거나 읽지 못하면 `None` —
//! 부르는 쪽은 "모른다"로 본다(물러서기).
//!
//! 한계: Everything 은 설정을 바꾼 뒤 끝날 때(또는 옵션 창 확인 때) 파일에 쓴다 — 방금 바꾼 제외 목록이 아직 파일에 없을 수 있다.
//! 이 파일은 우리 코드다(MIT OR Apache-2.0). 순수 해석은 모든 OS 에서 시험하고, 프로세스 경로 찾기만 Windows 다(`proc.rs`).

use std::path::{Path, PathBuf};

/// NTFS 볼륨 하나의 색인 설정(`ntfs_volume_*` 나란한 목록의 한 칸).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NtfsVolume {
    /// `C:` 꼴.
    pub path: String,
    /// 색인에 넣는다.
    pub include: bool,
    /// 바뀜을 지켜본다(USN 저널 — 꺼져 있으면 색인이 낡는다).
    pub monitor: bool,
    /// '이 폴더만 포함'(비면 볼륨 전체).
    pub include_only: String,
}

/// 결과를 줄일 수 있는 Everything 색인 설정.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub exclude_hidden: bool,
    pub exclude_system: bool,
    /// 제외 폴더(경로 또는 와일드카드).
    pub exclude_folders: Vec<String>,
    /// 제외 파일(와일드카드).
    pub exclude_files: Vec<String>,
    /// '이 파일만 포함'.
    pub include_only_files: Vec<String>,
    /// '이 폴더만 포함'(1.5 등) — 알려진 이름 말고도 `include_only_*` 꼴 열쇠는 모두 여기(값이 있는 것만).
    pub include_only_folders: Vec<String>,
    /// 우리가 모르는 `exclude_*` 열쇠 중 값이 있는 것(이름) — 있으면 부르는 쪽이 의심한다.
    pub unknown_filters: Vec<String>,
    pub ntfs_volumes: Vec<NtfsVolume>,
}

impl Settings {
    /// `Everything.ini` 글을 읽는다. 꼭 있어야 할 열쇠(숨김·시스템 제외, 제외 폴더, NTFS 볼륨 경로)가 없으면 모르는 꼴이라 `None`.
    pub fn parse(text: &str) -> Option<Settings> {
        let mut s = Settings::default();
        let (mut hidden, mut system, mut folders, mut vol_paths) = (None, None, None, None);
        let (mut includes, mut monitors, mut only) = (Vec::new(), Vec::new(), Vec::new());
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "exclude_hidden_files_and_folders" => hidden = Some(value != "0"),
                "exclude_system_files_and_folders" => system = Some(value != "0"),
                "exclude_folders" => folders = Some(non_empty(parse_list(value)?)),
                "exclude_files" => s.exclude_files = non_empty(parse_list(value)?),
                "include_only_files" => s.include_only_files = non_empty(parse_list(value)?),
                "exclude_list_enabled" => {}
                "ntfs_volume_paths" => vol_paths = Some(parse_list(value)?),
                "ntfs_volume_includes" => includes = parse_list(value)?,
                "ntfs_volume_monitors" => monitors = parse_list(value)?,
                "ntfs_volume_include_onlys" => only = parse_list(value)?,
                k if k.starts_with("include_only") => s.include_only_folders.extend(non_empty(parse_list(value)?)),
                k if k.starts_with("exclude_") && !value.is_empty() && value != "0" && value != "\"\"" => s.unknown_filters.push(k.to_string()),
                _ => {}
            }
        }
        s.exclude_hidden = hidden?;
        s.exclude_system = system?;
        s.exclude_folders = folders?;
        let on = |v: Option<&String>| v.is_some_and(|x| x.trim() == "1");
        s.ntfs_volumes = vol_paths?
            .into_iter()
            .enumerate()
            .map(|(i, path)| NtfsVolume { path, include: on(includes.get(i)), monitor: on(monitors.get(i)), include_only: only.get(i).cloned().unwrap_or_default() })
            .collect();
        Some(s)
    }

    /// 드라이브(`'C'`)의 NTFS 볼륨 설정.
    pub fn ntfs_volume(&self, drive: char) -> Option<&NtfsVolume> {
        let want = format!("{}:", drive.to_ascii_uppercase());
        self.ntfs_volumes.iter().find(|v| v.path.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(&want))
    }
}

/// `"a","b\\c",1` 꼴 목록(쉼표로 나눔, 따옴표 안 `\\`·`\"`는 풀어 씀). 빈 값은 빈 목록, 빈 칸(`""`)은 빈 글로 남긴다
/// (볼륨 목록은 자리로 짝짓는다 — 규칙 목록은 [`non_empty`]로 거른다). 닫히지 않은 따옴표면 `None`.
pub fn parse_list(value: &str) -> Option<Vec<String>> {
    if value.trim().is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = value.chars();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => match chars.next() {
                Some(n @ ('\\' | '"')) => cur.push(n),
                Some(n) => {
                    cur.push('\\');
                    cur.push(n);
                }
                None => return None,
            },
            ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    if quoted {
        return None;
    }
    out.push(cur.trim().to_string());
    Some(out)
}

/// 빈 칸을 뺀 목록(규칙 목록용).
pub fn non_empty(list: Vec<String>) -> Vec<String> {
    list.into_iter().filter(|s| !s.is_empty()).collect()
}

/// 실행 파일 폴더의 설정 파일 이름(1.5 알파는 따로).
pub fn ini_name(alpha_15: bool) -> &'static str {
    if alpha_15 { "Everything-1.5a.ini" } else { "Everything.ini" }
}

/// 실제 설정 파일 경로: 실행 파일 폴더의 `name`을 읽어 `app_data=1`이면 `appdata\Everything\name`, 아니면 그 파일.
/// 실행 파일 폴더에 파일이 없으면 `None`(모름).
pub fn resolve_ini(exe_dir: &Path, name: &str, appdata: Option<&Path>, read: &dyn Fn(&Path) -> Option<String>) -> Option<PathBuf> {
    let local = exe_dir.join(name);
    let text = read(&local)?;
    let app_data = text.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim() == "app_data" && v.trim() == "1"));
    if app_data { Some(appdata?.join("Everything").join(name)) } else { Some(local) }
}

/// 설정 파일을 읽어 해석한다(UTF-8, 못 읽으면 `None`).
pub fn read_file(path: &Path) -> Option<Settings> {
    let bytes = std::fs::read(path).ok()?;
    Settings::parse(&String::from_utf8_lossy(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\u{feff}; Please make sure Everything is not running before modifying this file.\r\n[Everything]\r\n\
exclude_list_enabled=1\r\nexclude_hidden_files_and_folders=0\r\nexclude_system_files_and_folders=1\r\ninclude_only_files=\r\n\
exclude_files=\"*.tmp\",\"~*\"\r\nntfs_volume_guids=\"\\\\\\\\?\\\\Volume{6774}\",\"\\\\\\\\?\\\\Volume{55c7}\"\r\n\
ntfs_volume_paths=\"C:\",\"D:\"\r\nntfs_volume_includes=1,0\r\nntfs_volume_monitors=1,1\r\nntfs_volume_include_onlys=\"\",\"D:\\\\data\"\r\n\
exclude_folders=\"C:\\\\Windows\",\"E:\\\\a,b\"\r\n";

    #[test]
    fn parses_the_real_format() {
        let s = Settings::parse(SAMPLE).unwrap();
        assert!(!s.exclude_hidden);
        assert!(s.exclude_system);
        assert_eq!(s.exclude_files, ["*.tmp", "~*"]);
        assert!(s.include_only_files.is_empty());
        assert_eq!(s.exclude_folders, ["C:\\Windows", "E:\\a,b"]);
        assert!(s.unknown_filters.is_empty());
        let c = s.ntfs_volume('c').unwrap();
        assert!(c.include && c.monitor && c.include_only.is_empty());
        let d = s.ntfs_volume('D').unwrap();
        assert!(!d.include && d.monitor);
        assert_eq!(d.include_only, "D:\\data");
        assert!(s.ntfs_volume('E').is_none());
    }

    #[test]
    fn missing_keys_or_broken_lists_mean_unknown() {
        assert!(Settings::parse("").is_none());
        assert!(Settings::parse("exclude_hidden_files_and_folders=0\nexclude_system_files_and_folders=0\nexclude_folders=\n").is_none(), "볼륨 목록 없음");
        let ok = "exclude_hidden_files_and_folders=0\nexclude_system_files_and_folders=0\nexclude_folders=\nntfs_volume_paths=\n";
        assert_eq!(Settings::parse(ok), Some(Settings::default()));
        assert!(Settings::parse(&format!("{ok}exclude_files=\"*.tmp\n")).is_none(), "닫히지 않은 따옴표");
        let s = Settings::parse(&format!("{ok}include_only_folders=\"C:\\\\x\"\nexclude_os_files=1\nexclude_other=0\n")).unwrap();
        assert_eq!(s.include_only_folders, ["C:\\x"]);
        assert_eq!(s.unknown_filters, ["exclude_os_files"]);
    }

    #[test]
    fn lists_and_ini_location() {
        assert_eq!(parse_list("").unwrap(), Vec::<String>::new());
        assert_eq!(parse_list("\"\",\"\"").unwrap(), ["", ""]);
        assert_eq!(non_empty(parse_list("\"\",\"x\"").unwrap()), ["x"]);
        assert_eq!(parse_list("1,0,1").unwrap(), ["1", "0", "1"]);
        assert_eq!(parse_list("\"a\\\"b\"").unwrap(), ["a\"b"]);
        let exe = Path::new("C:\\P\\Everything");
        let app = Path::new("C:\\U\\AppData\\Roaming");
        let installed = |p: &Path| (p == exe.join("Everything.ini")).then(|| "[Everything]\napp_data=1\n".to_string());
        assert_eq!(resolve_ini(exe, ini_name(false), Some(app), &installed), Some(app.join("Everything").join("Everything.ini")));
        assert_eq!(resolve_ini(exe, ini_name(false), None, &installed), None);
        let portable = |p: &Path| (p == exe.join("Everything-1.5a.ini")).then(|| "app_data=0\n".to_string());
        assert_eq!(resolve_ini(exe, ini_name(true), Some(app), &portable), Some(exe.join("Everything-1.5a.ini")));
        assert_eq!(resolve_ini(exe, ini_name(false), Some(app), &portable), None);
    }
}
