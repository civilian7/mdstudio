//! 앱 안 로고(제목 표시줄 버전 칩·정보 창): exe 아이콘과 같은 그림(`assets/icon/mdstudio.ico` — Delphi 원본 앱의 아이콘)에서 꺼낸
//! PNG 를 자산 경로 `app/…` 로 내준다(SQLStudio `app_icon.rs` 와 같은 꼴).

use std::borrow::Cow;

use gpui_kit::*;

/// 버전 칩(16 논리 px, 배율 2까지)용 로고.
pub(crate) const LOGO_SMALL: &str = "app/logo-32.png";
/// 정보 창(48 논리 px, 배율 2 이상)용 로고.
pub(crate) const LOGO_LARGE: &str = "app/logo-128.png";

/// 채운 하트(상태 표시줄 「후원」) — Lucide `heart` 의 윤곽을 채운 것.
pub(crate) const HEART_FILLED: &str = "app/heart-filled.svg";

const FILES: &[(&str, &[u8])] = &[
    (LOGO_SMALL, include_bytes!("../assets/icon/logo-32.png")),
    (LOGO_LARGE, include_bytes!("../assets/icon/logo-128.png")),
    (HEART_FILLED, include_bytes!("../assets/icon/heart-filled.svg")),
];

/// 셸에 넘길 로고.
pub(crate) fn logo() -> lumi_shell::LogoSource {
    lumi_shell::LogoSource::Image { small: LOGO_SMALL.into(), large: LOGO_LARGE.into() }
}

/// 앱 자산 + 앱 로고(`app/…`).
pub(crate) struct AppIconAssets<A>(pub A);

impl<A: AssetSource> AssetSource for AppIconAssets<A> {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = FILES.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        self.0.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out = self.0.list(path)?;
        out.extend(FILES.iter().filter(|(p, _)| p.starts_with(path)).map(|(p, _)| SharedString::from(*p)));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 앱 안 로고는 이름에 적힌 크기의 정사각 PNG 이고 자산 경로로 읽힌다.
    #[test]
    fn in_app_logos_are_png_of_expected_size() {
        for (path, bytes) in FILES.iter().filter(|(p, _)| p.ends_with(".png")) {
            assert!(bytes.starts_with(b"\x89PNG"), "{path}");
            let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            assert_eq!(w, h, "{path}");
            assert!(path.ends_with(&format!("-{w}.png")), "{path} = {w}");
        }
        assert!(AppIconAssets(gpui_kit::assets::AllAssets).load(LOGO_LARGE).unwrap().is_some());
        assert!(AppIconAssets(gpui_kit::assets::AllAssets).load(HEART_FILLED).unwrap().is_some());
    }
}
