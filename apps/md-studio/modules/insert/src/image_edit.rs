//! 그림 손보기: 자르기·크기 바꾸기·원본 형식으로 다시 굽기. 원본 `LumiMD.ImageForm`(`ApplyEdit`)의 규칙.
//!
//! - 넣기 창은 **바이트**를 돌려준다(경로가 아님) — 손대지 않았으면 원본 바이트 그대로(무손실).
//! - 손댄 그림은 **원본 형식으로 다시 굽는다**(JPEG 를 PNG 로 바꾸면 사진이 열 배로 붇는다). 모르는 형식은 PNG
//!   (무손실·알파 유지) — 그래서 확장자가 바뀔 수 있고 [`Baked::source_name`]이 그것을 나른다.
//! - JPEG 품질 92(그 아래면 글자 섞인 스크린샷에서 티가 난다).
//! - 한 변 상한 20000(터무니없는 값으로 리샘플하면 메모리를 다 쓴다).
//! - **SVG(벡터)에는 자르기·크기 바꾸기를 걸지 않는다**(손대는 순간 래스터가 되어 확대하면 깨진다).
//! - 자를 자리는 그림 안으로 맞춰 넣는다. 그림 전체를 고른 채 자르기·같은 크기로 바꾸기는 할 일이 없다(`None`).
//! - 원본과 다른 점: WebP 는 `image` 크레이트가 무손실 인코더만 있어 무손실 WebP 로 굽는다.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageFormat, imageops::FilterType};

use crate::crop::Rect;

/// 한 변 상한.
pub const MAX_EDGE: u32 = 20_000;
/// 손실 압축 품질.
pub const JPEG_QUALITY: u8 = 92;

/// 손댄 그림을 구울 형식.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    Png,
    Jpeg,
    Webp,
    Bmp,
}

impl SaveFormat {
    /// 원본 확장자를 따른다(모르면 PNG).
    pub fn for_name(name: &str) -> Self {
        match ext_of(name).as_str() {
            "jpg" | "jpeg" => SaveFormat::Jpeg,
            "webp" => SaveFormat::Webp,
            "bmp" => SaveFormat::Bmp,
            _ => SaveFormat::Png,
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            SaveFormat::Png => "png",
            SaveFormat::Jpeg => "jpg",
            SaveFormat::Webp => "webp",
            SaveFormat::Bmp => "bmp",
        }
    }
}

fn ext_of(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// 벡터 그림인가(자르기·크기 바꾸기를 걸지 않는다).
pub fn is_vector(name: &str) -> bool {
    ext_of(name) == "svg"
}

/// 손보기 실패.
#[derive(Debug)]
pub enum EditError {
    /// 그림으로 읽지 못했다.
    Decode(String),
    /// 다시 굽지 못했다.
    Encode(String),
    /// 크기가 범위 밖(1 ~ [`MAX_EDGE`]).
    BadSize,
    /// 벡터 그림.
    Vector,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Decode(e) | EditError::Encode(e) => f.write_str(e),
            EditError::BadSize => write!(f, "size out of range 1..={MAX_EDGE}"),
            EditError::Vector => f.write_str("vector image"),
        }
    }
}

/// 다시 구운 그림.
#[derive(Clone, Debug)]
pub struct Baked {
    pub bytes: Vec<u8>,
    /// 확장자가 구운 형식에 맞춘 이름(경로 없음).
    pub source_name: String,
    pub width: u32,
    pub height: u32,
}

/// 바이트의 그림 크기(디코드 실패 = `None`). SVG 는 여기서 재지 않는다(앱의 SVG 그리개 몫).
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let r = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    r.into_dimensions().ok().filter(|(w, h)| *w > 0 && *h > 0)
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, EditError> {
    image::load_from_memory(bytes).map_err(|e| EditError::Decode(e.to_string()))
}

fn encode(img: &DynamicImage, fmt: SaveFormat) -> Result<Vec<u8>, EditError> {
    let mut out = Cursor::new(Vec::new());
    let r = match fmt {
        SaveFormat::Jpeg => {
            // JPEG 은 알파가 없다 — RGB 로 낮춘다
            let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
            rgb.write_with_encoder(enc)
        }
        SaveFormat::Png => img.write_to(&mut out, ImageFormat::Png),
        SaveFormat::Webp => DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut out, ImageFormat::WebP),
        SaveFormat::Bmp => img.write_to(&mut out, ImageFormat::Bmp),
    };
    r.map_err(|e| EditError::Encode(e.to_string()))?;
    let bytes = out.into_inner();
    // 구운 것이 도로 안 읽히면 실패로(읽히지 않는 바이트를 들고 있는 것보다 낫다)
    if dimensions(&bytes).is_none() {
        return Err(EditError::Encode("re-encoded image is not readable".into()));
    }
    Ok(bytes)
}

fn renamed(source_name: &str, fmt: SaveFormat) -> String {
    let stem = Path::new(source_name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "image".into());
    let keep = matches!((ext_of(source_name).as_str(), fmt), ("jpeg", SaveFormat::Jpeg));
    if keep { source_name.to_string() } else { format!("{stem}.{}", fmt.ext()) }
}

/// 자르기. 고른 자리를 그림 안으로 맞춰 넣고, 전체면 `Ok(None)`.
pub fn crop(bytes: &[u8], source_name: &str, sel: Rect) -> Result<Option<Baked>, EditError> {
    if is_vector(source_name) {
        return Err(EditError::Vector);
    }
    let img = decode(bytes)?;
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    if sel.is_empty() || iw <= 0 || ih <= 0 {
        return Ok(None);
    }
    let x = sel.x.clamp(0, iw - 1);
    let y = sel.y.clamp(0, ih - 1);
    let w = sel.w.clamp(1, iw - x);
    let h = sel.h.clamp(1, ih - y);
    if w == iw && h == ih {
        return Ok(None);
    }
    let out = img.crop_imm(x as u32, y as u32, w as u32, h as u32);
    let fmt = SaveFormat::for_name(source_name);
    Ok(Some(Baked { bytes: encode(&out, fmt)?, source_name: renamed(source_name, fmt), width: w as u32, height: h as u32 }))
}

/// 크기 바꾸기(정확히 그 크기로). 같은 크기면 `Ok(None)`.
pub fn resize(bytes: &[u8], source_name: &str, w: u32, h: u32) -> Result<Option<Baked>, EditError> {
    if is_vector(source_name) {
        return Err(EditError::Vector);
    }
    if !(1..=MAX_EDGE).contains(&w) || !(1..=MAX_EDGE).contains(&h) {
        return Err(EditError::BadSize);
    }
    let img = decode(bytes)?;
    if img.width() == w && img.height() == h {
        return Ok(None);
    }
    let out = img.resize_exact(w, h, FilterType::Lanczos3);
    let fmt = SaveFormat::for_name(source_name);
    Ok(Some(Baked { bytes: encode(&out, fmt)?, source_name: renamed(source_name, fmt), width: w, height: h }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 10) as u8, (y * 10) as u8, 0, 255]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn crop_and_resize_keep_format() {
        let src = png(20, 10);
        assert_eq!(dimensions(&src), Some((20, 10)));
        let c = crop(&src, "a.png", Rect::new(5, 2, 100, 100)).unwrap().unwrap();
        assert_eq!((c.width, c.height), (15, 8), "그림 안으로 죈다");
        assert_eq!(c.source_name, "a.png");
        assert_eq!(dimensions(&c.bytes), Some((15, 8)));
        assert!(crop(&src, "a.png", Rect::new(0, 0, 20, 10)).unwrap().is_none(), "전체는 할 일 없음");
        let r = resize(&src, "a.gif", 40, 20).unwrap().unwrap();
        assert_eq!(r.source_name, "a.png", "모르는 형식은 PNG");
        let j = resize(&src, "b.jpeg", 10, 5).unwrap().unwrap();
        assert_eq!(j.source_name, "b.jpeg");
        assert!(j.bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(resize(&src, "a.png", 20, 10).unwrap().is_none());
        assert!(matches!(resize(&src, "a.png", 0, 10), Err(EditError::BadSize)));
        assert!(matches!(resize(&src, "a.svg", 5, 5), Err(EditError::Vector)));
        assert!(matches!(crop(b"not an image", "x.png", Rect::new(0, 0, 1, 1)), Err(EditError::Decode(_))));
    }
}
