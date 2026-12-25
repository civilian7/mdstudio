use super::*;

fn opts() -> Options {
    Options::default()
}

#[test]
fn lf_normalization_handles_crlf_and_lone_cr() {
    assert_eq!(normalize_to_lf("a\r\nb\rc\nd"), "a\nb\nc\nd");
    assert_eq!(normalize_to_lf("plain"), "plain");
}

#[test]
fn tabs_expand_by_column_with_double_width_hangul() {
    // 한글 한 글자 = 2칸, 탭 폭 4 → 2칸 뒤 탭은 2칸
    let (s, n) = expand_tabs("한\tx", 4, "");
    assert_eq!(s, "한  x");
    assert_eq!(n, 1);
    // 줄마다 칸을 0 으로 되돌린다
    let (s, _) = expand_tabs("ab\tc\n\td", 4, "");
    assert_eq!(s, "ab  c\n    d");
    // 첫 줄은 앞글자 칸에서 센다
    let (s, _) = expand_tabs("\tx", 4, "ab");
    assert_eq!(s, "  x");
    assert_eq!(expand_tabs("none", 4, ""), ("none".to_string(), 0));
}

#[test]
fn elide_keeps_both_ends() {
    assert_eq!(elide_middle("short.md", 20), "short.md");
    let e = elide_middle("very-long-document-name.md", 12);
    assert_eq!(e.chars().count(), 12);
    assert!(e.ends_with(".md") || e.contains('…'));
    assert!(e.contains('…'));
    assert_eq!(elide_middle("abcdefgh", 4), "abcdefgh");
}

#[test]
fn decode_detects_bom_utf8_and_cp949() {
    let d = decode_bytes(b"\xEF\xBB\xBFhello");
    assert!(d.has_utf8_bom && d.converted_from.is_none() && !d.damaged);
    assert_eq!(d.text, "hello");

    let d = decode_bytes("안녕".as_bytes());
    assert_eq!(d.text, "안녕");
    assert!(d.converted_from.is_none());

    let (cp949, _, _) = encoding_rs::EUC_KR.encode("안녕하세요");
    let d = decode_bytes(&cp949);
    assert_eq!(d.text, "안녕하세요");
    assert_eq!(d.converted_from, Some("CP949"));
    assert!(!d.damaged);

    // UTF-16 LE BOM
    let mut u16le = vec![0xFF, 0xFE];
    for u in "가a".encode_utf16() {
        u16le.extend_from_slice(&u.to_le_bytes());
    }
    let d = decode_bytes(&u16le);
    assert_eq!(d.text, "가a");
    assert_eq!(d.converted_from, Some("UTF-16 LE"));
}

#[test]
fn bom_utf8_with_bad_bytes_is_damaged() {
    let d = decode_bytes(b"\xEF\xBB\xBFab\xFFcd");
    assert!(d.damaged);
}

#[test]
fn open_does_not_mark_dirty_and_save_keeps_crlf_and_bom() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.md");
    std::fs::write(&p, b"\xEF\xBB\xBF# T\r\n\tline\r\n").unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    assert!(!doc.is_dirty());
    assert_eq!(doc.text(), "# T\n\tline\n", "탭 문자는 그대로");
    assert_eq!(doc.expanded_tabs(), 0);
    assert!(doc.has_bom() && doc.used_crlf());

    doc.set_text("# T\n\tline\nmore\n");
    assert!(doc.is_dirty());
    doc.save(&opts()).unwrap();
    assert!(!doc.is_dirty());
    assert!(!doc.disk_changed(), "저장 직후 우리가 쓴 것을 바깥 변경으로 읽으면 안 된다");
    assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBF# T\r\n\tline\r\nmore\r\n", "열고 저장해도 탭이 남는다");
}

#[test]
fn new_document_saves_crlf_without_bom_and_policies_override() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("n.md");
    let mut doc = Document::new();
    doc.set_text("a\nb");
    assert!(doc.is_dirty());
    assert_eq!(doc.display_name("새 문서"), "새 문서");
    assert!(doc.save(&opts()).is_err(), "경로 없는 새 문서는 save 불가");
    doc.save_as(&p, &opts()).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nb");
    assert_eq!(doc.display_name("x"), "n.md");

    let lf = Options { save_eol: EolPolicy::Lf, save_bom: BomPolicy::Always, ..opts() };
    doc.save(&lf).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBFa\nb");
}

#[test]
fn damaged_file_refuses_to_save() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("d.md");
    std::fs::write(&p, b"\xEF\xBB\xBFab\xFFcd").unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    assert!(doc.read_damaged());
    doc.set_text("changed");
    assert!(matches!(doc.save(&opts()), Err(Error::Damaged)));
    assert!(doc.is_dirty());
    assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBFab\xFFcd", "원본 바이트가 그대로여야 한다");
}

#[test]
fn cp949_file_opens_clean_and_saves_as_utf8() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("k.md");
    let (bytes, _, _) = encoding_rs::EUC_KR.encode("한글 문서\n");
    std::fs::write(&p, &bytes).unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    assert_eq!(doc.converted_from(), Some("CP949"));
    assert!(!doc.read_damaged());
    doc.set_text("한글 문서 수정\n");
    doc.save(&opts()).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), "한글 문서 수정\n".as_bytes());
}

/// 「UTF-8 로 바뀌어 저장됨」 알림의 대상: UTF-8 이 아닌 인코딩(CP949·UTF-16 LE/BE)으로 연 문서만. UTF-8(BOM 유무)·손상된 UTF-8 은 아니다.
#[test]
fn utf8_notice_targets_only_non_utf8_encodings() {
    let (cp949, _, _) = encoding_rs::EUC_KR.encode("한글 문서\n");
    let utf16 = |le: bool| {
        let mut v = if le { vec![0xFF, 0xFE] } else { vec![0xFE, 0xFF] };
        for u in "가a\n".encode_utf16() {
            v.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
        }
        v
    };
    let cases: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
        ("UTF-8", "한글\n".as_bytes().to_vec(), None),
        ("UTF-8 BOM", b"\xEF\xBB\xBF\xED\x95\x9C\n".to_vec(), None),
        ("ASCII(CP949 와 같은 바이트)", b"plain\n".to_vec(), None),
        ("CP949", cp949.into_owned(), Some("CP949")),
        ("UTF-16 LE", utf16(true), Some("UTF-16 LE")),
        ("UTF-16 BE", utf16(false), Some("UTF-16 BE")),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes, want) in cases {
        assert_eq!(decode_bytes(&bytes).converted_from, want, "판별: {name}");
        let p = dir.path().join("enc.md");
        std::fs::write(&p, &bytes).unwrap();
        let mut doc = Document::open(&p, &opts()).unwrap();
        assert_eq!(doc.take_utf8_notice(), None, "열기만 해서는 없다: {name}");
        doc.save(&opts()).unwrap();
        assert_eq!(doc.take_utf8_notice(), want, "저장 뒤: {name}");
    }
    // 손상된 UTF-8(BOM 있음·없음)은 변환이 아니다 — 다른 이름으로 저장해도 알리지 않는다(손상 알림이 따로 있다)
    for bytes in [&b"\xEF\xBB\xBFab\xFFcd"[..], &[b'a', 0xFF, 0xFE, 0xFD, b'b', 0x80][..]] {
        let p = dir.path().join("bad.md");
        std::fs::write(&p, bytes).unwrap();
        let mut doc = Document::open(&p, &opts()).unwrap();
        assert!(doc.read_damaged());
        doc.save_as(&dir.path().join("copy.md"), &opts()).unwrap();
        assert_eq!(doc.take_utf8_notice(), None);
    }
}

/// 알림은 저장이 **성공한 뒤** 문서마다 한 번: 실패한 저장은 남기지 않고, 두 번째 저장·다른 이름 저장은 다시 남기지 않는다.
/// 다시 열면(새 문서) 다시 남는다. 쓰는 바이트는 이 알림과 무관하다(늘 UTF-8).
#[test]
fn utf8_notice_is_given_once_per_document_after_a_successful_save() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("k.md");
    let (bytes, _, _) = encoding_rs::EUC_KR.encode("한글\n");
    std::fs::write(&p, &bytes).unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    // 폴더 자리에는 쓸 수 없다 → 실패, 알림 없음
    assert!(doc.save_as(dir.path(), &opts()).is_err());
    assert_eq!(doc.take_utf8_notice(), None, "실패한 저장은 알리지 않는다");
    assert_eq!(std::fs::read(&p).unwrap(), &bytes[..], "원본 그대로");
    doc.set_text("한글 고침\n");
    doc.save(&opts()).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), "한글 고침\n".as_bytes(), "저장은 UTF-8(바뀌지 않은 규칙)");
    assert_eq!(doc.take_utf8_notice(), Some("CP949"));
    assert_eq!(doc.take_utf8_notice(), None, "꺼내면 빈다");
    doc.set_text("또 고침\n");
    doc.save(&opts()).unwrap();
    assert_eq!(doc.take_utf8_notice(), None, "두 번째 저장");
    doc.save_as(&dir.path().join("other.md"), &opts()).unwrap();
    assert_eq!(doc.take_utf8_notice(), None, "같은 문서의 다른 이름 저장");
    // 다른 이름 저장이 첫 저장이어도 알린다(새 파일이 UTF-8 로 생긴다)
    let q = dir.path().join("q.md");
    std::fs::write(&q, &bytes).unwrap();
    let mut doc = Document::open(&q, &opts()).unwrap();
    doc.save_as(&dir.path().join("q2.md"), &opts()).unwrap();
    assert_eq!(doc.take_utf8_notice(), Some("CP949"));
    assert_eq!(std::fs::read(&q).unwrap(), &bytes[..], "원래 파일은 그대로");
    // 다시 열면 새 문서 — CP949 파일이면 다시 알린다
    let mut doc = Document::open(&q, &opts()).unwrap();
    doc.save(&opts()).unwrap();
    assert_eq!(doc.take_utf8_notice(), Some("CP949"));
}

/// 저장에 성공하면 보이는 인코딩이 실제 것(UTF-8)이 된다: `converted_from` 이 빈다. 실패한 저장은 그대로 둔다.
/// BOM·줄 끝은 저장 규칙대로(변환 문서는 BOM 없음).
#[test]
fn converted_from_clears_after_a_successful_save() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("u16.md");
    let mut bytes = vec![0xFF, 0xFE];
    for u in "가\r\n".encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(&p, &bytes).unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    assert_eq!(doc.converted_from(), Some("UTF-16 LE"), "저장 전에는 원래 인코딩");
    assert!(doc.save_as(dir.path(), &opts()).is_err());
    assert_eq!(doc.converted_from(), Some("UTF-16 LE"), "실패한 저장은 그대로");
    doc.save(&opts()).unwrap();
    assert_eq!(doc.converted_from(), None, "저장 뒤에는 UTF-8");
    assert!(!doc.has_bom() && doc.used_crlf());
    assert_eq!(std::fs::read(&p).unwrap(), "가\r\n".as_bytes());
    assert_eq!(doc.take_utf8_notice(), Some("UTF-16 LE"), "알림 재료는 따로 남는다");
    // 다시 불러와도 UTF-8
    doc.reload(&opts()).unwrap();
    assert_eq!(doc.converted_from(), None);
}

#[test]
fn disk_change_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("w.md");
    std::fs::write(&p, "one").unwrap();
    let doc = Document::open(&p, &opts()).unwrap();
    assert!(!doc.disk_changed());
    std::fs::write(&p, "two plus").unwrap();
    assert!(doc.disk_changed());
}

#[test]
fn failed_reload_keeps_state() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("r.md");
    std::fs::write(&p, "x").unwrap();
    let mut doc = Document::open(&p, &opts()).unwrap();
    doc.set_text("edited");
    std::fs::remove_file(&p).unwrap();
    assert!(doc.reload(&opts()).is_err());
    assert_eq!(doc.text(), "edited");
}

/// 새 문서는 CRLF 로 쓰고, 그 뒤 다시 저장해도(keep) CRLF 그대로다 — 저장한 꼴이 다음 저장의 기준.
#[test]
fn new_document_keeps_crlf_on_second_save() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("n.md");
    let mut doc = Document::new();
    doc.set_text("a\nb\n");
    doc.save_as(&p, &opts()).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nb\r\n");
    doc.set_text("a\nb\nc\n");
    doc.save(&opts()).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nb\r\nc\r\n");
}

/// UTF-16 인데 풀 수 없는 단위(짝 없는 대리 문자·홀수 바이트)가 있으면 손상이다(docs/94 L6) — 전에는 대체 문자를 넣고도 보통 문서로 열려
/// 저장하면 원본이 사라졌다.
#[test]
fn broken_utf16_is_damaged() {
    // LE BOM + 'a' + 짝 없는 높은 대리(D800) + 'b'
    let d = decode_bytes(&[0xFF, 0xFE, b'a', 0, 0x00, 0xD8, b'b', 0]);
    assert!(d.damaged && d.text.contains('\u{FFFD}'));
    assert_eq!(d.converted_from, Some("UTF-16 LE"));
    // BE BOM + 홀수 바이트
    assert!(decode_bytes(&[0xFE, 0xFF, 0, b'a', 0]).damaged);
    // 온전한 UTF-16 은 손상이 아니다
    let ok = decode_bytes(&[0xFF, 0xFE, b'a', 0, 0x00, 0xAC]);
    assert!(!ok.damaged);
    assert_eq!(ok.text, "a가");
}

/// 섞인 줄 끝(docs/94 L6): 많은 쪽으로 통일해 쓰고(같으면 CRLF), 섞였다는 것을 알 수 있다. 한 번 저장하면 풀린다.
#[test]
fn mixed_line_endings_follow_the_majority() {
    let t = tempfile::tempdir().unwrap();
    let o = Options::default();
    let p = t.path().join("lf.md");
    std::fs::write(&p, "a\nb\nc\r\nd\n").unwrap();
    let mut d = Document::open(&p, &o).unwrap();
    assert!(d.mixed_eol() && !d.used_crlf(), "LF 가 많다");
    d.set_text("a\nb\nc\nd\ne\n");
    d.save(&o).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"a\nb\nc\nd\ne\n");
    assert!(!d.mixed_eol(), "저장한 뒤에는 섞이지 않았다");
    let q = t.path().join("crlf.md");
    std::fs::write(&q, "a\r\nb\r\nc\n").unwrap();
    let d = Document::open(&q, &o).unwrap();
    assert!(d.mixed_eol() && d.used_crlf(), "CRLF 가 많다");
    // 섞이지 않은 파일
    std::fs::write(&q, "a\r\nb\r\n").unwrap();
    let d = Document::open(&q, &o).unwrap();
    assert!(!d.mixed_eol() && d.used_crlf());
    assert_eq!(count_eols("a\r\nb\nc\rd"), (1, 1), "홀로 선 CR 은 세지 않는다");
}

/// 크기 상한(docs/94 M6): 넘는 파일은 읽지 않고 `FileTooLarge` 로 거절한다.
#[test]
fn files_over_the_cap_are_refused_before_reading() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("big.md");
    std::fs::write(&p, vec![b'a'; 2000]).unwrap();
    match Document::open_capped(&p, &Options::default(), 1000) {
        Err(Error::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::FileTooLarge),
        other => panic!("거절해야 한다: {other:?}"),
    }
    assert!(Document::open_capped(&p, &Options::default(), 2000).is_ok(), "상한과 같으면 연다");
    assert!(MAX_OPEN_BYTES >= 64 << 20, "수십 MB 문서는 열려야 한다");
}
