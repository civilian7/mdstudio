// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Original work: EverythingIPC.pas (Everything_Ipc.h binding) and EverythingImpl.pas
//   of delphilite/EverythingSDK — https://github.com/delphilite/EverythingSDK
//   commit 69171649 (2024-09-04)
//   Copyright (c) 1998-2024 Super Studio, Author: Lsuper. Licensed under MPL-2.0.
//   (Those Pascal files are themselves a binding of voidtools' Everything_IPC.h.)
// This file: Rust port (2026, lumiStudio / SQLStudio project). Covered Software under MPL-2.0.
//
// ★ 파일 단위 카피레프트(MPL-2.0): 이 파일은 MPL 파생물이다. 이 파일을 고쳐 배포하면 **이 파일**(고친 판)의
//   소스를 MPL-2.0 으로 받는 사람이 구할 수 있게 해야 한다. 같은 크레이트의 다른 파일(`lib.rs`)·앱 코드에는 번지지 않는다 —
//   그래서 앱 코드와 섞지 않고 이 파일과 `win.rs` 둘로만 나눠 둔다(docs/44-everything-ipc.md).
//
//! Everything IPC 프로토콜(WM_COPYDATA `EVERYTHING_IPC_QUERY2` / `EVERYTHING_IPC_LIST2`)의 상수와 바이트 인코딩·디코딩.
//!
//! 창도 OS 호출도 없는 순수 바이트 코드라 모든 OS 에서 단위 시험한다. 실제 주고받기는 `win.rs`.
//!
//! 원본 대응: 상수는 `EverythingIPC.pas`, 질의 만들기는 `EverythingImpl.pas` `_Everything_SendIPCQuery2`,
//! 응답 읽기는 `_Everything_GetRequestData`(요청 플래그 차례대로 자료가 이어진다).
//! 원본은 응답을 포인터로 바로 따라가며 경계를 보지 않는다 — 이 이식은 **모든 길이·위치를 검사**하고 틀리면 오류를 돌려준다
//! (다른 프로세스가 보낸 바이트라 믿지 않는다).

/// `EVERYTHING_WM_IPC` = `WM_USER`. Everything 알림 창에 보내는 값 묻기 메시지.
pub const EVERYTHING_WM_IPC: u32 = 0x0400;

/// Everything 알림 창 클래스(`EVERYTHING_IPC_WNDCLASS`). 1.4 판.
pub const EVERYTHING_IPC_WNDCLASS: &str = "EVERYTHING_TASKBAR_NOTIFICATION";
/// 1.5 알파 판은 인스턴스 이름이 붙은 클래스를 쓴다(원본 헤더에는 없다 — 이 이식이 더한 대체 이름).
pub const EVERYTHING_IPC_WNDCLASS_15A: &str = "EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)";

// EVERYTHING_WM_IPC 의 wParam
pub const EVERYTHING_IPC_GET_MAJOR_VERSION: usize = 0;
pub const EVERYTHING_IPC_GET_MINOR_VERSION: usize = 1;
pub const EVERYTHING_IPC_GET_REVISION: usize = 2;
pub const EVERYTHING_IPC_GET_BUILD_NUMBER: usize = 3;
/// 색인이 올라왔는가(1.4 이상).
pub const EVERYTHING_IPC_IS_DB_LOADED: usize = 401;
/// 드라이브(0 = A:, 2 = C:)가 NTFS 색인에 있는가.
pub const EVERYTHING_IPC_IS_NTFS_DRIVE_INDEXED: usize = 400;

// 검색 플래그(search_flags)
pub const EVERYTHING_IPC_MATCHCASE: u32 = 0x0000_0001;
pub const EVERYTHING_IPC_MATCHWHOLEWORD: u32 = 0x0000_0002;
pub const EVERYTHING_IPC_MATCHPATH: u32 = 0x0000_0004;
pub const EVERYTHING_IPC_REGEX: u32 = 0x0000_0008;
pub const EVERYTHING_IPC_MATCHDIACRITICS: u32 = 0x0000_0010;

// 항목 플래그
pub const EVERYTHING_IPC_FOLDER: u32 = 0x0000_0001;
pub const EVERYTHING_IPC_ROOT: u32 = 0x0000_0002;

/// 모든 결과(`max_results`).
pub const EVERYTHING_IPC_ALLRESULTS: u32 = 0xFFFF_FFFF;

/// WM_COPYDATA `dwData`: 질의 2(유니코드). Everything 1.4.1 이상.
pub const EVERYTHING_IPC_COPYDATA_QUERY2W: usize = 18;

// 정렬(sort_type)
pub const EVERYTHING_IPC_SORT_NAME_ASCENDING: u32 = 1;
pub const EVERYTHING_IPC_SORT_NAME_DESCENDING: u32 = 2;
pub const EVERYTHING_IPC_SORT_PATH_ASCENDING: u32 = 3;
pub const EVERYTHING_IPC_SORT_PATH_DESCENDING: u32 = 4;
pub const EVERYTHING_IPC_SORT_SIZE_ASCENDING: u32 = 5;
pub const EVERYTHING_IPC_SORT_SIZE_DESCENDING: u32 = 6;
pub const EVERYTHING_IPC_SORT_DATE_MODIFIED_ASCENDING: u32 = 13;
pub const EVERYTHING_IPC_SORT_DATE_MODIFIED_DESCENDING: u32 = 14;

// 요청 플래그(request_flags) — 응답 자료는 **이 차례로** 이어진다
pub const REQUEST_NAME: u32 = 0x0000_0001;
pub const REQUEST_PATH: u32 = 0x0000_0002;
pub const REQUEST_FULL_PATH_AND_NAME: u32 = 0x0000_0004;
pub const REQUEST_EXTENSION: u32 = 0x0000_0008;
pub const REQUEST_SIZE: u32 = 0x0000_0010;
pub const REQUEST_DATE_CREATED: u32 = 0x0000_0020;
pub const REQUEST_DATE_MODIFIED: u32 = 0x0000_0040;
pub const REQUEST_DATE_ACCESSED: u32 = 0x0000_0080;
pub const REQUEST_ATTRIBUTES: u32 = 0x0000_0100;
pub const REQUEST_FILE_LIST_FILE_NAME: u32 = 0x0000_0200;
pub const REQUEST_RUN_COUNT: u32 = 0x0000_0400;
pub const REQUEST_DATE_RUN: u32 = 0x0000_0800;
pub const REQUEST_DATE_RECENTLY_CHANGED: u32 = 0x0000_1000;
pub const REQUEST_HIGHLIGHTED_NAME: u32 = 0x0000_2000;
pub const REQUEST_HIGHLIGHTED_PATH: u32 = 0x0000_4000;
pub const REQUEST_HIGHLIGHTED_FULL_PATH_AND_NAME: u32 = 0x0000_8000;

/// `EVERYTHING_IPC_QUERY2` 머리 크기(DWORD 7개, pack 1).
pub const QUERY2_HEADER: usize = 7 * 4;
/// `EVERYTHING_IPC_LIST2` 머리 크기(DWORD 5개).
pub const LIST2_HEADER: usize = 5 * 4;
/// `EVERYTHING_IPC_ITEM2` 크기(flags, data_offset).
pub const ITEM2_SIZE: usize = 2 * 4;

/// 질의 2 의 머리 값.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Query2 {
    /// 응답을 받을 창(32비트면 충분하다 — x64 에서도).
    pub reply_hwnd: u32,
    /// 응답 WM_COPYDATA 의 `dwData`로 돌아올 값.
    pub reply_copydata_message: u32,
    pub search_flags: u32,
    pub offset: u32,
    pub max_results: u32,
    pub request_flags: u32,
    pub sort_type: u32,
}

/// `EVERYTHING_IPC_QUERY2` + UTF-16LE 검색 글 + NUL 을 만든다(`_Everything_SendIPCQuery2`).
pub fn encode_query2(q: &Query2, search: &str) -> Vec<u8> {
    let units: Vec<u16> = search.encode_utf16().collect();
    let mut out = Vec::with_capacity(QUERY2_HEADER + (units.len() + 1) * 2);
    for v in [q.reply_hwnd, q.reply_copydata_message, q.search_flags, q.offset, q.max_results, q.request_flags, q.sort_type] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// 질의 2 바이트를 읽는다(시험용 가짜 Everything 이 쓴다).
pub fn decode_query2(bytes: &[u8]) -> Result<(Query2, String), DecodeError> {
    let mut r = Reader { bytes, pos: 0 };
    let q = Query2 {
        reply_hwnd: r.u32()?,
        reply_copydata_message: r.u32()?,
        search_flags: r.u32()?,
        offset: r.u32()?,
        max_results: r.u32()?,
        request_flags: r.u32()?,
        sort_type: r.u32()?,
    };
    let rest = &bytes[QUERY2_HEADER..];
    if !rest.len().is_multiple_of(2) {
        return Err(DecodeError::new("질의 글 길이가 홀수 바이트"));
    }
    let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).collect();
    Ok((q, String::from_utf16_lossy(&units)))
}

/// 응답이 틀렸다(길이·위치가 범위를 벗어남 등).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl DecodeError {
    fn new(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// 응답 항목 하나(요청한 것만 채워진다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawItem {
    pub flags: u32,
    pub name: Option<String>,
    pub path: Option<String>,
    pub full_path: Option<String>,
    pub extension: Option<String>,
    /// 바이트. Everything 은 모르는 크기(폴더 등)에 -1 을 준다.
    pub size: Option<i64>,
    /// FILETIME(1601-01-01 부터 100ns).
    pub date_created: Option<u64>,
    pub date_modified: Option<u64>,
    pub date_accessed: Option<u64>,
    pub attributes: Option<u32>,
    pub run_count: Option<u32>,
}

/// `EVERYTHING_IPC_LIST2` 를 읽은 것.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawList {
    /// 찾은 전체 수.
    pub total: u32,
    /// 이 응답의 첫 항목 차례.
    pub offset: u32,
    /// 응답에 실제로 든 요청 플래그(요청과 다를 수 있다).
    pub request_flags: u32,
    /// 실제 정렬(요청과 다를 수 있다).
    pub sort_type: u32,
    pub items: Vec<RawItem>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.pos.checked_add(n).ok_or_else(|| DecodeError::new("위치 넘침"))?;
        let s = self.bytes.get(self.pos..end).ok_or_else(|| DecodeError::new("응답이 짧다"))?;
        self.pos = end;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn u64(&mut self) -> Result<u64, DecodeError> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
    }

    /// DWORD 글자 수(NUL 제외) + (수 + 1) WCHAR.
    fn wstr(&mut self) -> Result<String, DecodeError> {
        let len = self.u32()? as usize;
        let bytes = len.checked_add(1).and_then(|n| n.checked_mul(2)).ok_or_else(|| DecodeError::new("글 길이 넘침"))?;
        let s = self.take(bytes)?;
        let units: Vec<u16> = s[..len * 2].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        Ok(String::from_utf16_lossy(&units))
    }
}

/// 응답 바이트를 읽는다(`_Everything_GetRequestData`의 차례). 항목 수는 응답 길이로 상한을 둔다.
pub fn decode_list2(bytes: &[u8]) -> Result<RawList, DecodeError> {
    let mut head = Reader { bytes, pos: 0 };
    let total = head.u32()?;
    let numitems = head.u32()? as usize;
    let offset = head.u32()?;
    let request_flags = head.u32()?;
    let sort_type = head.u32()?;
    let table = numitems.checked_mul(ITEM2_SIZE).and_then(|n| n.checked_add(LIST2_HEADER)).ok_or_else(|| DecodeError::new("항목 수 넘침"))?;
    if table > bytes.len() {
        return Err(DecodeError::new("항목 표가 응답보다 길다"));
    }
    let mut items = Vec::with_capacity(numitems);
    for i in 0..numitems {
        let mut t = Reader { bytes, pos: LIST2_HEADER + i * ITEM2_SIZE };
        let flags = t.u32()?;
        let data_offset = t.u32()? as usize;
        if data_offset > bytes.len() {
            return Err(DecodeError::new("자료 위치가 응답 밖"));
        }
        let mut r = Reader { bytes, pos: data_offset };
        let mut it = RawItem { flags, ..RawItem::default() };
        let f = request_flags;
        if f & REQUEST_NAME != 0 {
            it.name = Some(r.wstr()?);
        }
        if f & REQUEST_PATH != 0 {
            it.path = Some(r.wstr()?);
        }
        if f & REQUEST_FULL_PATH_AND_NAME != 0 {
            it.full_path = Some(r.wstr()?);
        }
        if f & REQUEST_EXTENSION != 0 {
            it.extension = Some(r.wstr()?);
        }
        if f & REQUEST_SIZE != 0 {
            it.size = Some(r.u64()? as i64);
        }
        if f & REQUEST_DATE_CREATED != 0 {
            it.date_created = Some(r.u64()?);
        }
        if f & REQUEST_DATE_MODIFIED != 0 {
            it.date_modified = Some(r.u64()?);
        }
        if f & REQUEST_DATE_ACCESSED != 0 {
            it.date_accessed = Some(r.u64()?);
        }
        if f & REQUEST_ATTRIBUTES != 0 {
            it.attributes = Some(r.u32()?);
        }
        if f & REQUEST_FILE_LIST_FILE_NAME != 0 {
            r.wstr()?;
        }
        if f & REQUEST_RUN_COUNT != 0 {
            it.run_count = Some(r.u32()?);
        }
        if f & REQUEST_DATE_RUN != 0 {
            r.u64()?;
        }
        if f & REQUEST_DATE_RECENTLY_CHANGED != 0 {
            r.u64()?;
        }
        // 칠한 이름·경로(`*글*`)는 읽어 넘기기만 한다
        for flag in [REQUEST_HIGHLIGHTED_NAME, REQUEST_HIGHLIGHTED_PATH, REQUEST_HIGHLIGHTED_FULL_PATH_AND_NAME] {
            if f & flag != 0 {
                r.wstr()?;
            }
        }
        items.push(it);
    }
    Ok(RawList { total, offset, request_flags, sort_type, items })
}

/// 응답 바이트를 만든다 — 가짜 Everything(시험)이 쓴다. `request_flags` 차례 규칙은 [`decode_list2`]와 같다.
/// 칠한 글·실행 기록 칸은 빈 값으로 채운다.
pub fn encode_list2(list: &RawList) -> Vec<u8> {
    fn wstr(out: &mut Vec<u8>, s: &str) {
        let units: Vec<u16> = s.encode_utf16().collect();
        out.extend_from_slice(&(units.len() as u32).to_le_bytes());
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    let n = list.items.len();
    let mut out = Vec::new();
    for v in [list.total, n as u32, list.offset, list.request_flags, list.sort_type] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // 항목 표 자리(나중에 채움)
    let table_at = out.len();
    out.resize(table_at + n * ITEM2_SIZE, 0);
    let f = list.request_flags;
    for (i, it) in list.items.iter().enumerate() {
        let data_offset = out.len() as u32;
        let at = table_at + i * ITEM2_SIZE;
        out[at..at + 4].copy_from_slice(&it.flags.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&data_offset.to_le_bytes());
        if f & REQUEST_NAME != 0 {
            wstr(&mut out, it.name.as_deref().unwrap_or(""));
        }
        if f & REQUEST_PATH != 0 {
            wstr(&mut out, it.path.as_deref().unwrap_or(""));
        }
        if f & REQUEST_FULL_PATH_AND_NAME != 0 {
            wstr(&mut out, it.full_path.as_deref().unwrap_or(""));
        }
        if f & REQUEST_EXTENSION != 0 {
            wstr(&mut out, it.extension.as_deref().unwrap_or(""));
        }
        if f & REQUEST_SIZE != 0 {
            out.extend_from_slice(&it.size.unwrap_or(-1).to_le_bytes());
        }
        for (flag, v) in [(REQUEST_DATE_CREATED, it.date_created), (REQUEST_DATE_MODIFIED, it.date_modified), (REQUEST_DATE_ACCESSED, it.date_accessed)] {
            if f & flag != 0 {
                out.extend_from_slice(&v.unwrap_or(0).to_le_bytes());
            }
        }
        if f & REQUEST_ATTRIBUTES != 0 {
            out.extend_from_slice(&it.attributes.unwrap_or(0).to_le_bytes());
        }
        if f & REQUEST_FILE_LIST_FILE_NAME != 0 {
            wstr(&mut out, "");
        }
        if f & REQUEST_RUN_COUNT != 0 {
            out.extend_from_slice(&it.run_count.unwrap_or(0).to_le_bytes());
        }
        for flag in [REQUEST_DATE_RUN, REQUEST_DATE_RECENTLY_CHANGED] {
            if f & flag != 0 {
                out.extend_from_slice(&0u64.to_le_bytes());
            }
        }
        for flag in [REQUEST_HIGHLIGHTED_NAME, REQUEST_HIGHLIGHTED_PATH, REQUEST_HIGHLIGHTED_FULL_PATH_AND_NAME] {
            if f & flag != 0 {
                wstr(&mut out, "");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query2_layout_is_seven_dwords_then_utf16_nul() {
        let q = Query2 {
            reply_hwnd: 0x0012_3456,
            reply_copydata_message: 7,
            search_flags: EVERYTHING_IPC_MATCHCASE | EVERYTHING_IPC_MATCHPATH,
            offset: 10,
            max_results: 100,
            request_flags: REQUEST_NAME | REQUEST_SIZE,
            sort_type: EVERYTHING_IPC_SORT_PATH_ASCENDING,
        };
        let b = encode_query2(&q, "한a");
        assert_eq!(b.len(), 28 + 3 * 2);
        assert_eq!(&b[0..4], &[0x56, 0x34, 0x12, 0x00]);
        assert_eq!(&b[4..8], &7u32.to_le_bytes());
        assert_eq!(&b[8..12], &5u32.to_le_bytes());
        assert_eq!(&b[12..16], &10u32.to_le_bytes());
        assert_eq!(&b[16..20], &100u32.to_le_bytes());
        assert_eq!(&b[20..24], &0x11u32.to_le_bytes());
        assert_eq!(&b[24..28], &3u32.to_le_bytes());
        assert_eq!(&b[28..30], &0xD55Cu16.to_le_bytes()); // '한'
        assert_eq!(&b[30..32], &[b'a', 0]);
        assert_eq!(&b[32..34], &[0, 0]);
        let (back, s) = decode_query2(&b).unwrap();
        assert_eq!(back, q);
        assert_eq!(s, "한a");
    }

    #[test]
    fn list2_layout_by_hand() {
        // 머리 + 항목 하나(NAME|SIZE|DATE_MODIFIED), 손으로 짠 바이트
        let mut b = Vec::new();
        for v in [9u32, 1, 0, REQUEST_NAME | REQUEST_SIZE | REQUEST_DATE_MODIFIED, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&EVERYTHING_IPC_FOLDER.to_le_bytes());
        b.extend_from_slice(&28u32.to_le_bytes()); // data_offset = 20 + 8
        b.extend_from_slice(&2u32.to_le_bytes());
        for u in "ab".encode_utf16().chain([0]) {
            b.extend_from_slice(&u.to_le_bytes());
        }
        b.extend_from_slice(&1234i64.to_le_bytes());
        b.extend_from_slice(&0x01DA_0000_0000_0000u64.to_le_bytes());
        let l = decode_list2(&b).unwrap();
        assert_eq!(l.total, 9);
        assert_eq!(l.items.len(), 1);
        let it = &l.items[0];
        assert_eq!(it.flags, EVERYTHING_IPC_FOLDER);
        assert_eq!(it.name.as_deref(), Some("ab"));
        assert_eq!(it.path, None);
        assert_eq!(it.size, Some(1234));
        assert_eq!(it.date_modified, Some(0x01DA_0000_0000_0000));
    }

    #[test]
    fn list2_round_trip_all_fields() {
        let all = 0xFFFF;
        let l = RawList {
            total: 3,
            offset: 5,
            request_flags: all,
            sort_type: 3,
            items: vec![
                RawItem {
                    flags: 0,
                    name: Some("가.sql".into()),
                    path: Some("C:\\폴더".into()),
                    full_path: Some("C:\\폴더\\가.sql".into()),
                    extension: Some("sql".into()),
                    size: Some(42),
                    date_created: Some(1),
                    date_modified: Some(2),
                    date_accessed: Some(3),
                    attributes: Some(0x20),
                    run_count: Some(4),
                },
                RawItem { flags: EVERYTHING_IPC_FOLDER, name: Some("d".into()), size: Some(-1), ..RawItem::default() },
            ],
        };
        let back = decode_list2(&encode_list2(&l)).unwrap();
        assert_eq!(back.items[0], l.items[0]);
        assert_eq!(back.items[1].name.as_deref(), Some("d"));
        assert_eq!(back.items[1].path.as_deref(), Some(""));
        assert_eq!(back.items[1].size, Some(-1));
        assert_eq!((back.total, back.offset, back.sort_type), (3, 5, 3));
    }

    #[test]
    fn truncated_or_lying_replies_are_errors_not_panics() {
        let l = RawList {
            total: 1,
            request_flags: REQUEST_NAME | REQUEST_PATH,
            items: vec![RawItem { name: Some("x".into()), path: Some("y".into()), ..RawItem::default() }],
            ..RawList::default()
        };
        let b = encode_list2(&l);
        for cut in 0..b.len() {
            assert!(decode_list2(&b[..cut]).is_err(), "잘린 길이 {cut}");
        }
        // 항목 수가 거짓
        let mut lie = b.clone();
        lie[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_list2(&lie).is_err());
        // 글 길이가 거짓
        let mut lie = b.clone();
        lie[28..32].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
        assert!(decode_list2(&lie).is_err());
        // 자료 위치가 밖
        let mut lie = b;
        lie[24..28].copy_from_slice(&9999u32.to_le_bytes());
        assert!(decode_list2(&lie).is_err());
    }
}
