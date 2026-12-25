//! mermaid → merman(헤드리스 Rust mermaid) → PNG. 원본 `sc_mermaid.dll` 의 `render` 와 같은 길
//! (글자 재기는 시스템 글꼴로 — 그릴 글꼴과 같아야 칸에서 잘리지 않는다, `environment`. 원본은 DirectWrite 로 쟀다).

use merman::svg::export::{RasterFitBox, RasterOptions};
use merman::svg::{RootBackgroundPostprocessor, SvgEnvironment, SvgPipeline};
use merman::{Engine, MermaidConfig, OperationControl, PngRequest, RenderOutput, RenderRequest, Renderer, SvgRequest};

use crate::{DiagramOptions, Picture, RenderError};

/// 그림 전체 축소 비율: mermaid 기준 글자 16px → 본문 글자 13px.
const SHRINK: f32 = 13.0 / 16.0;

fn png_size(p: &[u8]) -> Option<(u32, u32)> {
    if p.len() < 24 || &p[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((u32::from_be_bytes(p[16..20].try_into().ok()?), u32::from_be_bytes(p[20..24].try_into().ok()?)))
}

/// 한 그림의 기한(docs/93 재점검). merman 은 자체 자원 한도(`max_layout_work_units` 등)로 대부분 일찍 끊지만 그 안에서도 수 초가
/// 걸리는 모양이 있다(관계 800개 state 2.3초, 릴리스). 기한은 배치·변환·후처리 단계마다 지켜진다(300ms 로 재어 0.30~0.33초에 끊김).
/// 굽기는 배경 스레드지만 오래 붙잡으면 다른 배경 일(미리보기 파싱)이 밀린다.
pub const DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) fn render(source: &str, opts: &DiagramOptions) -> Result<Picture, RenderError> {
    render_within(source, opts, DEADLINE)
}

fn render_within(source: &str, opts: &DiagramOptions, deadline: std::time::Duration) -> Result<Picture, RenderError> {
    let scale = opts.scale.clamp(1.0, 4.0);
    let engine = Engine::new().with_site_config(config(if opts.dark { "dark" } else { "default" }));
    let renderer = Renderer::new().with_engine(engine);
    // mermaid 는 글자 16px 를 기준으로 배치한다 — 본문(13px) 옆에서는 도형·글자가 모두 크다(2026-11-12 사용자 「너무 큼, 글꼴도 크고」).
    // 종류마다 글자 크기 설정이 달라 설정으로 맞추지 않고 그림 전체를 본문 글자 크기 비율로 줄인다: 화소는 그만큼 덜 굽고,
    // 돌려주는 논리 크기(화소 ÷ 배율)가 줄어든다.
    let raster = RasterOptions::default()
        .with_fit_to(RasterFitBox::contain(opts.max_width, opts.max_height))
        .with_scale(scale * SHRINK);
    // ★merman 은 SVG 바깥에 테마 배경색을 박는다 — 투명으로 바꿔 미리보기 바탕 위에 얹는다(원본과 같다).
    let svg_request = SvgRequest {
        environment: environment(),
        pipeline: Some(SvgPipeline::resvg_safe().with_postprocessor(RootBackgroundPostprocessor::new("transparent".to_string()))),
        ..SvgRequest::default()
    };
    let output = renderer
        .render(RenderRequest::png(source, OperationControl::new().with_deadline(deadline), PngRequest { svg: svg_request, options: raster }))
        .map_err(|e| {
            let m = e.to_string();
            if m.contains("deadline_exceeded") {
                RenderError::Failed(format!("diagram too complex (over {:.1} s)", deadline.as_secs_f32()))
            } else {
                RenderError::Syntax(m)
            }
        })?;
    match output {
        RenderOutput::Png(Some(png)) => {
            let (w, h) = png_size(&png.bytes).ok_or_else(|| RenderError::Failed("png".into()))?;
            Ok(Picture { png: png.bytes, width: w as f32 / scale, height: h as f32 / scale, baseline: None })
        }
        _ => Err(RenderError::Empty),
    }
}

/// 글자를 **실제로 그릴 글꼴로** 재는 환경(2026-11-12): merman 의 내장 수치(결정적 재기)로 재고 맑은 고딕으로 그리면 영문 글자가
/// 재어 둔 칸보다 넓어 클래스·ER 다이어그램의 이름이 잘렸다(`Animal` → `Anima`). 시스템 글꼴을 한 번 읽어 재기와 그리기가
/// 같은 글꼴을 쓰게 한다. 글꼴을 읽지 못하면 예전처럼 내장 수치로 잰다.
fn environment() -> SvgEnvironment {
    use merman::svg::export::{NativeFontContext, NativeFontOptions};
    static FONTS: std::sync::OnceLock<Option<NativeFontContext>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| NativeFontOptions::default().with_system_fonts(true).load(&OperationControl::new()).ok());
    let base = SvgEnvironment::deterministic();
    match fonts {
        Some(ctx) => base.clone().with_native_font_context(ctx.clone()).unwrap_or(base),
        None => base,
    }
}

/// 다이어그램 글자 글꼴(OS 마다 있는 한글 고딕을 차례로).
const FONT_FAMILY: &str = "\"Malgun Gothic\", \"Apple SD Gothic Neo\", \"Noto Sans CJK KR\", \"Noto Sans KR\", sans-serif";

fn config(theme: &str) -> MermaidConfig {
    let mut map = serde_json::Map::new();
    map.insert("theme".into(), serde_json::Value::String(theme.into()));
    // 한글 글꼴을 먼저 댄다: 기본값(trebuchet ms …)에는 한글이 없어 글자마다 아무 글꼴(명조)로 떨어졌다(화면 확인 2026-11-10)
    let family = serde_json::Value::String(FONT_FAMILY.into());
    map.insert("fontFamily".into(), family.clone());
    let mut vars = serde_json::Map::new();
    vars.insert("fontFamily".into(), family);
    // 어두운 테마: 선 위 글 바탕이 밝은 회색이라 밝은 글자가 묻혔다 → 미리보기 바탕에 가까운 어두운 색
    if theme == "dark" {
        vars.insert("edgeLabelBackground".into(), serde_json::Value::String("#1e1f22".into()));
    }
    map.insert("themeVariables".into(), serde_json::Value::Object(vars));
    MermaidConfig::from_value(serde_json::Value::Object(map))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/93 재점검: 기한을 넘기면 끊고 「너무 복잡」 오류(관계 800개 state — 릴리스 2.3초).
    #[test]
    fn deadline_stops_a_slow_diagram() {
        let mut src = String::from("stateDiagram-v2
");
        for i in 0..800 {
            src += &format!("S{i} --> S{}
", (i * 3 + 1) % 800);
        }
        let t = std::time::Instant::now();
        let r = render_within(&src, &DiagramOptions::default(), std::time::Duration::from_millis(100));
        assert!(matches!(&r, Err(RenderError::Failed(m)) if m.contains("too complex")), "{r:?}");
        assert!(t.elapsed() < std::time::Duration::from_secs(2));
    }
}
