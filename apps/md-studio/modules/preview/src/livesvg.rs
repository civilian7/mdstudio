//! 미리보기의 SVG 그림(10차) — 원본 `LumiMD.LiveSvg`(순수 함수, 대조기 `test\specs\livesvg.json`)를 그대로.
//!
//! - [`intrinsic_size`]: 루트 `<svg>` 의 원본 크기(CSS px, 96dpi — px·pt·pc·in·cm·mm). 퍼센트·0·음수·숫자 아님은 없는 것, 한쪽만 있으면
//!   viewBox 비율로, 모두 없으면 viewBox, 그것도 없으면 300×150(브라우저 기본값).
//! - [`strip_external_refs`]: 접두어와 상관없이 이름이 `href` 인 속성 가운데 값이 `#`(문서 안)·`data:image/png|jpeg|webp` 로 바로 시작하지
//!   않는 것을 빈 글로 — 그림 렌더러(GPUI 의 usvg)는 `<image href="경로">` 를 **디스크에서 읽는다**. 남이 준 SVG 를 미리보기만 해도 아무
//!   파일이나 열게 되므로 넘기기 전에 비운다. 박아 넣은 SVG(`data:image/svg+xml`)도 비운다(그 안의 href 는 들여다볼 수 없다).
//! - [`has_text`]: 주석 밖 `<text>`·`<foreignObject>`. 원본은 ThorVG 가 글꼴 없이 글자를 그리지 않아 자리표시로 돌렸다 — GPUI 의 usvg 는
//!   시스템 글꼴로 글자를 그리므로 여기서는 판정만 둔다(대조기 같음).
//! - [`raster_size`]: 1600×1000 안, 작은 그림은 4배까지 키워 푼다.
//!
//! 정규식 대신 손으로 훑는다(원본의 앞보기 `(?<![\w:.-])` 는 `regex` 크레이트에 없다).

/// 래스터 상한(px).
pub const RASTER_MAX_WIDTH: u32 = 1600;
/// 래스터 상한(px).
pub const RASTER_MAX_HEIGHT: u32 = 1000;
/// 작은 그림을 키워 푸는 상한.
pub const RASTER_MAX_UPSCALE: f64 = 4.0;
/// 읽을 SVG 파일 상한(원본 `SVG_MAX_BYTES`).
pub const SVG_MAX_BYTES: u64 = 8 * 1024 * 1024;

const DEFAULT_WIDTH: f64 = 300.0;
const DEFAULT_HEIGHT: f64 = 150.0;

/// `<!-- … -->` 를 지운 글.
fn strip_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        match rest[i + 4..].find("-->") {
            Some(j) => rest = &rest[i + 4 + j + 3..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == ':' || c == '.' || c == '-'
}

/// 첫 `<svg …>` 시작 태그(대소문자 무관, 뒤가 공백·`/`·`>`)의 속성 부분. 따옴표 안의 `>` 는 끝이 아니다.
fn root_attributes(xml: &str) -> Option<String> {
    let text = strip_comments(xml);
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    let start = loop {
        let i = lower[from..].find("<svg")? + from;
        let after = text[i + 4..].chars().next();
        if after.is_some_and(|c| c.is_whitespace() || c == '/' || c == '>') {
            break i + 4;
        }
        from = i + 4;
    };
    let mut quote: Option<char> = None;
    let mut end = text.len();
    for (k, c) in text[start..].char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => {
                end = start + k;
                break;
            }
            None => {}
        }
    }
    Some(text[start..end].to_string())
}

/// `name="값"`·`name='값'`(앞 글자가 이름 글자가 아닐 때만 — `data-width`·`stroke-width` 는 `width` 가 아니다).
fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = attrs[from..].find(name).map(|i| i + from) {
        from = i + name.len();
        if attrs[..i].chars().next_back().is_some_and(name_char) {
            continue;
        }
        let rest = attrs[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let rest = rest.trim_start();
        let q = rest.chars().next()?;
        if q != '"' && q != '\'' {
            continue;
        }
        let body = &rest[1..];
        let end = body.find(q)?;
        return Some(body[..end].to_string());
    }
    None
}

/// 길이 하나를 px 로. 퍼센트·0·음수·숫자 아님은 `None`.
fn parse_length(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_prefix('+').unwrap_or(t);
    let lower = t.to_ascii_lowercase();
    let (num, unit) = match ["px", "pt", "pc", "in", "cm", "mm", "%"].iter().find(|u| lower.ends_with(*u)) {
        Some(u) => (lower[..lower.len() - u.len()].trim_end(), *u),
        None => (lower.as_str(), ""),
    };
    if num.is_empty() || !num.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '.') || num.starts_with('-') {
        return None;
    }
    let v: f64 = num.parse().ok()?;
    let px = match unit {
        "%" => return None,
        "pt" => v * 96.0 / 72.0,
        "pc" => v * 16.0,
        "in" => v * 96.0,
        "cm" => v * 96.0 / 2.54,
        "mm" => v * 96.0 / 25.4,
        _ => v,
    };
    (px > 0.0).then_some(px)
}

fn parse_view_box(text: &str) -> Option<(f64, f64)> {
    let parts: Vec<&str> = text.split([' ', ',', '\t', '\n', '\r']).filter(|s| !s.is_empty()).collect();
    if parts.len() != 4 {
        return None;
    }
    let (w, h): (f64, f64) = (parts[2].parse().ok()?, parts[3].parse().ok()?);
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// 루트 `<svg>` 의 원본 크기(px, 1 이상). 루트가 없으면 `None`.
pub fn intrinsic_size(xml: &str) -> Option<(u32, u32)> {
    let attrs = root_attributes(xml)?;
    let w = attr_value(&attrs, "width").and_then(|t| parse_length(&t));
    let h = attr_value(&attrs, "height").and_then(|t| parse_length(&t));
    let bx = attr_value(&attrs, "viewBox").and_then(|t| parse_view_box(&t));
    let (w, h) = match (w, h, bx) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some((bw, bh))) => (w, w * bh / bw),
        (Some(w), None, None) => (w, DEFAULT_HEIGHT),
        (None, Some(h), Some((bw, bh))) => (h * bw / bh, h),
        (None, Some(h), None) => (DEFAULT_WIDTH, h),
        (None, None, Some(b)) => b,
        (None, None, None) => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
    };
    // 원본 Round = 은행가 반올림
    let r = |v: f64| (v.min(1.0e6).round_ties_even() as u32).max(1);
    Some((r(w), r(h)))
}

/// 문서 밖을 가리키는 `href` 값을 비운다(바꿀 것이 없으면 원문 그대로).
pub fn strip_external_refs(xml: &str) -> String {
    let lower = xml.to_ascii_lowercase();
    let b = xml.as_bytes();
    let mut out = String::with_capacity(xml.len());
    let mut last = 0;
    let mut from = 0;
    while let Some(i) = lower[from..].find("href").map(|i| i + from) {
        from = i + 4;
        // 이름 시작: 접두어(`xlink:`·`xl:`)를 거슬러 간다
        let mut s = i;
        if s > 0 && b[s - 1] == b':' {
            let mut k = s - 1;
            while k > 0 && (b[k - 1].is_ascii_alphanumeric() || b[k - 1] == b'_' || b[k - 1] == b'.' || b[k - 1] == b'-') {
                k -= 1;
            }
            if k < s - 1 {
                s = k;
            }
        }
        if xml[..s].chars().next_back().is_some_and(name_char) {
            continue;
        }
        // `\s*=\s*` 그다음 값
        let after = &xml[from..];
        let sp1 = after.len() - after.trim_start().len();
        let Some(rest) = after[sp1..].strip_prefix('=') else { continue };
        let sp2 = rest.len() - rest.trim_start().len();
        let vstart = from + sp1 + 1 + sp2;
        let tail = &xml[vstart..];
        let (raw_len, value, quote) = match tail.chars().next() {
            Some(q @ ('"' | '\'')) => match tail[1..].find(q) {
                Some(e) => (e + 2, &tail[1..1 + e], q),
                None => continue,
            },
            Some(_) => {
                let e = tail.find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '>').unwrap_or(tail.len());
                if e == 0 {
                    continue;
                }
                (e, &tail[..e], '"')
            }
            None => continue,
        };
        let lv = value.to_ascii_lowercase();
        if lv.starts_with('#') || lv.starts_with("data:image/png") || lv.starts_with("data:image/jpeg") || lv.starts_with("data:image/webp") {
            from = vstart + raw_len;
            continue;
        }
        out.push_str(&xml[last..vstart]);
        out.push(quote);
        out.push(quote);
        last = vstart + raw_len;
        from = last;
    }
    if last == 0 {
        return xml.to_string();
    }
    out.push_str(&xml[last..]);
    out
}

/// 주석 밖에 `<text>`·`<foreignObject>`(접두어 무관) 요소가 있나.
pub fn has_text(xml: &str) -> bool {
    let text = strip_comments(xml).to_ascii_lowercase();
    let b = text.as_bytes();
    let mut from = 0;
    while let Some(i) = text[from..].find('<').map(|i| i + from) {
        from = i + 1;
        let mut name_end = from;
        while name_end < b.len() && (b[name_end].is_ascii_alphanumeric() || matches!(b[name_end], b'_' | b'.' | b'-' | b':')) {
            name_end += 1;
        }
        let name = &text[from..name_end];
        let local = name.rsplit(':').next().unwrap_or(name);
        let next = b.get(name_end).copied();
        if (local == "text" || local == "foreignobject") && next.is_some_and(|c| c.is_ascii_whitespace() || c == b'/' || c == b'>') {
            return true;
        }
    }
    false
}

/// 원본 크기 → 풀 크기(비율 유지, 상한 1600×1000, 키움 4배까지).
pub fn raster_size(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let scale = RASTER_MAX_UPSCALE.min((RASTER_MAX_WIDTH as f64 / w).min(RASTER_MAX_HEIGHT as f64 / h));
    let rw = ((w * scale + 0.0001).trunc() as u32).clamp(1, RASTER_MAX_WIDTH);
    let rh = ((h * scale + 0.0001).trunc() as u32).clamp(1, RASTER_MAX_HEIGHT);
    (rw, rh)
}

/// 파일 바이트 → 그려도 되는 SVG 글(BOM 벗김, UTF-8/UTF-16, 루트가 없으면 `None`, 바깥 참조 비움).
pub fn sanitize_file(bytes: &[u8]) -> Option<String> {
    let text = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    intrinsic_size(&text)?;
    Some(strip_external_refs(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 원본 대조기 `test\specs\livesvg.json` 36건(크기 18·href 10·글자 5·래스터 3)을 그대로.
    #[test]
    fn original_spec_cases() {
        let spec: serde_json::Value = serde_json::from_str(include_str!("../tests/specs/livesvg.json")).unwrap();
        let mut n = 0;
        for c in spec.as_array().unwrap() {
            let case = c["case"].as_i64().unwrap();
            let svg = c["svg"].as_str().unwrap_or("");
            let expect = c["expect"].as_str().unwrap();
            let got = match c["fn"].as_str().unwrap() {
                "size" => intrinsic_size(svg).map_or("fail".to_string(), |(w, h)| format!("{w}x{h}")),
                "strip" => strip_external_refs(svg),
                "hastext" => has_text(svg).to_string(),
                "raster" => {
                    let (w, h) = raster_size(c["w"].as_u64().unwrap() as u32, c["h"].as_u64().unwrap() as u32);
                    format!("{w}x{h}")
                }
                f => panic!("모르는 fn {f}"),
            };
            assert_eq!(got, expect, "case {case}");
            n += 1;
        }
        assert_eq!(n, 36);
    }

    #[test]
    fn file_bytes_are_decoded_and_sanitized() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(br#"<svg width="10" height="10"><image href="C:\a.png"/></svg>"#);
        assert_eq!(sanitize_file(&b).unwrap(), r#"<svg width="10" height="10"><image href=""/></svg>"#);
        assert_eq!(sanitize_file(b"not svg"), None);
    }
}
