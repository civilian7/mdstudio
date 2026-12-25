//! 바이너리 값(BLOB) 종류 레지스트리(툴킷 독립). 셀 아이콘·마우스 올림 정보(툴팁·썸네일)·값 보기 대화상자의 보기 방식과
//! 글 디코드가 **같은 판별**을 쓴다(docs/24 '바이너리 값 종류 레지스트리').
//!
//! - 종류 하나 = [`BlobKind`]: 식별자 · 표시 이름 키(ko/en ftl) · 우선순위 · 판별 함수(앞 [`SNIFF_BYTES`]바이트만 본다) ·
//!   셀 아이콘(자산 경로) · 툴팁 글 규칙 · 값 보기 방식 id 목록 · 글 디코드 · 미리 보기. 상태 없는 함수 + 메타 정보라 나중에
//!   플러그인이 같은 모양으로 끼울 수 있다.
//! - 내장: 이미지(PNG·JPEG·GIF·WebP·BMP·TIFF·ICO) > 글(NUL 없는 UTF-8(BOM 포함)·UTF-16 BOM). 빈 바이트는 [`EMPTY`],
//!   아무것도 맞지 않으면 [`BINARY`]. 앱이 [`register`]로 덧붙인다(SQLStudio: CP949 글).
//! - 셀은 아이콘 하나만 그린다(글·크기 없음). 종류·크기는 마우스 올림 툴팁([`tooltip`] → `이미지 PNG · 12.0 KB`).
//!   표시 이름은 앱이 건 [`set_labels`] 함수(지금 언어)로, 걸지 않았으면 영어 기본 이름.

use std::sync::RwLock;

/// 판별 함수가 보는 앞부분 바이트 수(이 뒤는 보지 않는다 — 셀마다 그리는 때 불리므로 값 크기와 무관하게 싸야 한다).
pub const SNIFF_BYTES: usize = 512;

/// 판별 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlobMatch {
    /// 세부 이름(`PNG`, `UTF-16` …). 태그에 종류 이름 뒤로 붙는다.
    pub detail: Option<&'static str>,
    /// 확신도 0~100(같은 우선순위끼리 고를 때 높은 쪽).
    pub confidence: u8,
}

/// 미리 보기 방법(마우스 올림 팝업). 새 방법은 여기 한 갈래 + 뷰의 그리기 한 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobPreview {
    /// 인코딩된 이미지(뷰가 백그라운드에서 디코드해 썸네일을 만든다).
    EncodedImage(ImageKind),
}

/// 바이너리 값 종류 하나.
#[derive(Debug)]
pub struct BlobKind {
    /// 식별자(`image`, `text`, `binary` …).
    pub id: &'static str,
    /// 표시 이름 ftl 키(`grid.blob.image` …).
    pub label_key: &'static str,
    /// 표시 이름 기본값(영어, 앱이 이름 함수를 걸지 않았거나 키가 없을 때).
    pub default_label: &'static str,
    /// 높을수록 먼저 판별한다.
    pub priority: i32,
    /// 앞부분(최대 [`SNIFF_BYTES`])을 보고 이 종류인지. 빈 바이트는 부르지 않는다.
    pub detect: fn(&[u8]) -> Option<BlobMatch>,
    /// 셀 아이콘(자산 경로, 예 `icons/image.svg` — Lucide `AllAssets`).
    pub icon: &'static str,
    /// 툴팁 글(없으면 [`default_tooltip`]: `이름 세부 · 크기`).
    pub tooltip: Option<fn(&BlobInfo, usize, bool) -> String>,
    /// 값 보기 대화상자 보기 방식 id(앞이 기본): `image`·`hex`·`text`(JSON·XML 이면 그 보기가 앞에). 모르는 id 는 앱이 무시한다.
    pub views: &'static [&'static str],
    /// 글 디코드(값 보기 글 방식). 앞부분만 받아도(끝 글자가 잘려도) 디코드해야 한다. 글 종류가 아니면 `None`.
    pub text: Option<fn(&[u8]) -> Option<String>>,
    /// 마우스 올림 미리 보기(앞부분을 보고 방법을 정한다). 없으면 팝업 없음.
    pub preview: Option<fn(&[u8]) -> Option<BlobPreview>>,
}

/// 이미지 형식(머리 바이트로 판별, `image::guess_format`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageKind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Tiff,
    Ico,
}

impl ImageKind {
    /// 태그에 쓰는 이름.
    pub fn name(self) -> &'static str {
        match self {
            ImageKind::Png => "PNG",
            ImageKind::Jpeg => "JPEG",
            ImageKind::Gif => "GIF",
            ImageKind::Webp => "WebP",
            ImageKind::Bmp => "BMP",
            ImageKind::Tiff => "TIFF",
            ImageKind::Ico => "ICO",
        }
    }
    /// 파일 확장자.
    pub fn extension(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Jpeg => "jpg",
            ImageKind::Gif => "gif",
            ImageKind::Webp => "webp",
            ImageKind::Bmp => "bmp",
            ImageKind::Tiff => "tiff",
            ImageKind::Ico => "ico",
        }
    }
}

/// 머리 바이트의 이미지 형식(값 보기 대화상자도 이것을 쓴다).
pub fn image_kind(bytes: &[u8]) -> Option<ImageKind> {
    use image::ImageFormat as F;
    Some(match image::guess_format(bytes).ok()? {
        F::Png => ImageKind::Png,
        F::Jpeg => ImageKind::Jpeg,
        F::Gif => ImageKind::Gif,
        F::WebP => ImageKind::Webp,
        F::Bmp => ImageKind::Bmp,
        F::Tiff => ImageKind::Tiff,
        F::Ico => ImageKind::Ico,
        _ => return None,
    })
}

fn detect_image(head: &[u8]) -> Option<BlobMatch> {
    image_kind(head).map(|k| BlobMatch { detail: Some(k.name()), confidence: 100 })
}

fn preview_image(head: &[u8]) -> Option<BlobPreview> {
    image_kind(head).map(BlobPreview::EncodedImage)
}

/// UTF-16 BOM 이 있는가.
pub fn has_utf16_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

/// 글: UTF-16 BOM, 또는 NUL 없는 유효 UTF-8 앞부분(끝에서 잘린 한 글자는 괜찮다).
fn detect_text(head: &[u8]) -> Option<BlobMatch> {
    if has_utf16_bom(head) {
        return Some(BlobMatch { detail: Some("UTF-16"), confidence: 90 });
    }
    if head.contains(&0) {
        return None;
    }
    match std::str::from_utf8(head) {
        Ok(_) => Some(BlobMatch { detail: None, confidence: 60 }),
        // 앞부분이 글자 중간에서 끝났을 뿐(그 뒤 바이트가 없다)
        Err(e) if e.error_len().is_none() && e.valid_up_to() + 4 > head.len() => Some(BlobMatch { detail: None, confidence: 60 }),
        Err(_) => None,
    }
}

/// UTF-8(BOM 은 뗀다, 끝에서 잘린 글자는 버린다)·UTF-16 BOM 디코드.
pub fn decode_unicode(b: &[u8]) -> Option<String> {
    if has_utf16_bom(b) {
        let le = b[0] == 0xFF;
        let units = b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) });
        return Some(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect());
    }
    let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        Err(e) if e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned()),
        Err(_) => None,
    }
}

/// 이미지.
pub static IMAGE: BlobKind = BlobKind {
    id: "image",
    label_key: "grid.blob.image",
    default_label: "Image",
    priority: 100,
    detect: detect_image,
    icon: "icons/image.svg",
    tooltip: None,
    views: &["image", "hex"],
    text: None,
    preview: Some(preview_image),
};

/// 글.
pub static TEXT: BlobKind = BlobKind {
    id: "text",
    label_key: "grid.blob.text",
    default_label: "Text",
    priority: 10,
    detect: detect_text,
    icon: "icons/file-text.svg",
    tooltip: None,
    views: &["text", "hex"],
    text: Some(decode_unicode),
    preview: None,
};

/// 알 수 없는 바이너리(아무 종류도 맞지 않을 때).
pub static BINARY: BlobKind = BlobKind {
    id: "binary",
    label_key: "grid.blob.binary",
    default_label: "Binary",
    priority: i32::MIN,
    detect: |_| None,
    icon: "icons/binary.svg",
    tooltip: None,
    views: &["hex"],
    text: None,
    preview: None,
};

/// 빈 바이트(길이 0).
pub static EMPTY: BlobKind = BlobKind {
    id: "empty",
    label_key: "grid.blob.empty",
    default_label: "Empty",
    priority: i32::MIN,
    detect: |_| None,
    icon: "icons/file.svg",
    tooltip: None,
    views: &["hex"],
    text: None,
    preview: None,
};

static BUILTIN: [&BlobKind; 2] = [&IMAGE, &TEXT];
static EXTRA: RwLock<Vec<&'static BlobKind>> = RwLock::new(Vec::new());

/// 종류를 덧붙인다(시험·나중의 확장). 같은 `id`가 이미 있으면 무시한다.
pub fn register(kind: &'static BlobKind) {
    let mut extra = EXTRA.write().unwrap_or_else(|e| e.into_inner());
    if BUILTIN.iter().any(|k| k.id == kind.id) || extra.iter().any(|k| k.id == kind.id) {
        return;
    }
    extra.push(kind);
}

/// 판별된 값.
#[derive(Clone, Copy, Debug)]
pub struct BlobInfo {
    pub kind: &'static BlobKind,
    pub detail: Option<&'static str>,
}

/// 값의 종류(앞 [`SNIFF_BYTES`]바이트만 본다). 빈 바이트는 [`EMPTY`].
pub fn classify(bytes: &[u8]) -> BlobInfo {
    let head = &bytes[..bytes.len().min(SNIFF_BYTES)];
    let mut best: Option<(&'static BlobKind, BlobMatch)> = None;
    if !head.is_empty() {
        let extra = EXTRA.read().unwrap_or_else(|e| e.into_inner());
        for kind in BUILTIN.iter().copied().chain(extra.iter().copied()) {
            if best.is_some_and(|(b, m)| (b.priority, m.confidence) >= (kind.priority, 100)) {
                continue;
            }
            if let Some(m) = (kind.detect)(head)
                && best.is_none_or(|(b, bm)| (kind.priority, m.confidence) > (b.priority, bm.confidence))
            {
                best = Some((kind, m));
            }
        }
    }
    match best {
        Some((kind, m)) => BlobInfo { kind, detail: m.detail },
        None if bytes.is_empty() => BlobInfo { kind: &EMPTY, detail: None },
        None => BlobInfo { kind: &BINARY, detail: None },
    }
}

/// 값의 미리 보기 방법(종류가 미리 보기를 내면).
pub fn preview_of(bytes: &[u8]) -> Option<BlobPreview> {
    let info = classify(bytes);
    let head = &bytes[..bytes.len().min(SNIFF_BYTES)];
    info.kind.preview.and_then(|p| p(head))
}

// ── 표시 이름 ──

static LABELS: RwLock<Option<fn(&str) -> String>> = RwLock::new(None);

/// 표시 이름 함수(ftl 키 → 지금 언어 글)를 건다. 키가 없으면 키를 그대로 돌려줘도 된다(기본 이름을 쓴다).
pub fn set_labels(f: fn(&str) -> String) {
    *LABELS.write().unwrap_or_else(|e| e.into_inner()) = Some(f);
}

/// 키의 지금 언어 글(없으면 `default`).
pub fn label(key: &str, default: &str) -> String {
    let f = *LABELS.read().unwrap_or_else(|e| e.into_inner());
    match f.map(|f| f(key)) {
        Some(s) if !s.is_empty() && s != key => s,
        _ => default.to_string(),
    }
}

/// 바이트 수를 사람이 읽는 크기로(1,024 단위, `512 B`·`12.0 KB`·`3.1 MB`).
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{n} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

/// 셀 아이콘(자산 경로).
pub fn icon_of(bytes: &[u8]) -> &'static str {
    classify(bytes).kind.icon
}

/// 마우스 올림 툴팁 글(`이미지 PNG · 12.0 KB`). `truncated`이면 읽은 크기 뒤 `+`와 `(잘림)`.
pub fn tooltip(bytes: &[u8], truncated: bool) -> String {
    let info = classify(bytes);
    match info.kind.tooltip {
        Some(f) => f(&info, bytes.len(), truncated),
        None => default_tooltip(&info, bytes.len(), truncated),
    }
}

/// 기본 툴팁 글: `이름 세부 · 크기`.
pub fn default_tooltip(info: &BlobInfo, len: usize, truncated: bool) -> String {
    let mut s = String::with_capacity(40);
    s.push_str(&label(info.kind.label_key, info.kind.default_label));
    if let Some(d) = info.detail {
        s.push(' ');
        s.push_str(d);
    }
    s.push_str(" · ");
    s.push_str(&human_bytes(len as u64));
    if truncated {
        s.push_str("+ (");
        s.push_str(&label("grid.blob.truncated", "truncated"));
        s.push(')');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

    #[test]
    fn image_magic_numbers() {
        assert_eq!(image_kind(PNG), Some(ImageKind::Png));
        assert_eq!(image_kind(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]), Some(ImageKind::Jpeg));
        assert_eq!(image_kind(b"GIF89a\x01\x00"), Some(ImageKind::Gif));
        assert_eq!(image_kind(b"RIFF\x24\x00\x00\x00WEBPVP8 "), Some(ImageKind::Webp));
        assert_eq!(image_kind(b"hello"), None);
        let i = classify(PNG);
        assert_eq!((i.kind.id, i.detail), ("image", Some("PNG")));
        assert_eq!(preview_of(PNG), Some(BlobPreview::EncodedImage(ImageKind::Png)));
    }

    #[test]
    fn text_and_binary() {
        assert_eq!(classify("가나다 abc".as_bytes()).kind.id, "text");
        // UTF-16 BOM
        let i = classify(&[0xFF, 0xFE, b'a', 0, b'b', 0]);
        assert_eq!((i.kind.id, i.detail), ("text", Some("UTF-16")));
        // NUL 섞인 UTF-8 은 바이너리
        assert_eq!(classify(b"ab\0cd").kind.id, "binary");
        assert_eq!(classify(&[0xC3, 0x28, 0x41]).kind.id, "binary");
        assert_eq!(classify(&[]).kind.id, "empty");
        // 앞부분 경계에서 잘린 한글은 글
        let mut long = "가".repeat(SNIFF_BYTES).into_bytes();
        long.truncate(SNIFF_BYTES + 1);
        assert_eq!(classify(&long).kind.id, "text");
        assert!(preview_of(b"text").is_none());
    }

    #[test]
    fn icons_tooltips_and_sizes() {
        assert_eq!(human_bytes(40), "40 B");
        assert_eq!(human_bytes(12 * 1024), "12.0 KB");
        assert_eq!(human_bytes(3 * 1024 * 1024 + 100 * 1024), "3.1 MB");
        assert_eq!(icon_of(PNG), "icons/image.svg");
        assert_eq!(icon_of(b"hello"), "icons/file-text.svg");
        assert_eq!(icon_of(&[0u8, 1, 0xFF]), "icons/binary.svg");
        assert_eq!(icon_of(&[]), "icons/file.svg");
        // 이름 함수를 걸지 않은 기본(영어) 이름 — 다른 시험이 걸었을 수 있어 뒷부분만 견준다
        assert!(tooltip(PNG, false).ends_with(" PNG · 12 B"), "{}", tooltip(PNG, false));
        assert!(tooltip(&[0u8; 40], false).ends_with(" · 40 B"));
        let t = tooltip(&vec![b'a'; 200 * 1024], true);
        assert!(t.contains(" · 200.0 KB+ (") && t.ends_with(')'), "{t}");
        assert_eq!(tooltip(&[], false), format!("{} · 0 B", label("grid.blob.empty", "Empty")));
        // 글 디코드: BOM 떼기·UTF-16·끝에서 잘린 글자
        assert_eq!(decode_unicode(b"\xEF\xBB\xBFab").as_deref(), Some("ab"));
        assert_eq!(decode_unicode(&[0xFE, 0xFF, 0, b'a', 0xAC, 0x00]).as_deref(), Some("a가"));
        assert_eq!(decode_unicode(&"가나".as_bytes()[..4]).as_deref(), Some("가"));
        assert_eq!(decode_unicode(&[0xC3, 0x28]), None);
    }

    static FAKE: BlobKind = BlobKind {
        id: "lumi-fake",
        label_key: "grid.blob.lumi_fake",
        default_label: "Fake",
        priority: 200,
        detect: |h| h.starts_with(b"LUMIFAKE").then_some(BlobMatch { detail: Some("v1"), confidence: 100 }),
        icon: "icons/file-box.svg",
        tooltip: None,
        views: &["text", "hex"],
        text: None,
        preview: None,
    };

    #[test]
    fn registered_kind_wins_by_priority() {
        register(&FAKE);
        register(&FAKE);
        let i = classify(b"LUMIFAKE body");
        assert_eq!((i.kind.id, i.detail), ("lumi-fake", Some("v1")));
        assert_eq!(tooltip(b"LUMIFAKE body", false), "Fake v1 · 13 B");
        assert_eq!(icon_of(b"LUMIFAKE body"), "icons/file-box.svg");
        // 다른 값은 그대로
        assert_eq!(classify(PNG).kind.id, "image");
    }

    /// 한 화면 120칸 판별 비용(`cargo test -p lumi-grid --release -- --ignored blob_cost --nocapture`).
    #[test]
    #[ignore]
    fn blob_cost() {
        let mut png = PNG.to_vec();
        png.resize(200 * 1024, 7);
        let text = vec![b'x'; 200 * 1024];
        let bin: Vec<u8> = (0..200 * 1024).map(|i| (i % 251) as u8).collect();
        let cells = [&png, &text, &bin];
        let frames = 1000;
        let t = std::time::Instant::now();
        let mut n = 0usize;
        for _ in 0..frames {
            for i in 0..120 {
                n += icon_of(cells[i % 3]).len();
            }
        }
        let per = t.elapsed() / frames;
        println!("120칸 아이콘 판별 한 화면: {per:?} ({n})");
    }
}
