//! 시험용: 마크다운 파일을 HWPX 로(`cargo run -p md-studio-export --example hwpx_sample -- in.md out.hwpx`).
//! 그림은 입력 파일 폴더 기준으로 담는다(묶음 N, `render_in`).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let md = std::fs::read_to_string(&args[1]).expect("read");
    let dir = std::path::Path::new(&args[1]).parent().map(std::path::Path::to_path_buf);
    let r = md_studio_export::hwpx::render_in(&md, "", dir.as_deref()).expect("render");
    println!("pictures={} equations={} images_as_text={} math_as_text={}", r.pictures, r.equations, r.images_as_text, r.math_as_text);
    std::fs::write(&args[2], r.bytes).unwrap();
}
