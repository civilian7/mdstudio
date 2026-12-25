//! 시험용: 마크다운 파일을 PDF 로(`cargo run -p md-studio-export --example pdf_sample -- in.md out.pdf`).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let md = std::fs::read_to_string(&args[1]).expect("read");
    let t = std::time::Instant::now();
    let fonts = md_studio_export::pdf::FontSet::system().expect("한글 글꼴 없음");
    eprintln!("fonts {:?}", t.elapsed());
    let dir = std::path::Path::new(&args[1]).parent().map(|p| p.to_path_buf());
    let opts = md_studio_export::pdf::PdfOptions { doc_dir: dir, ..Default::default() };
    let r = md_studio_export::pdf::render(&md, &opts, &fonts).expect("render");
    eprintln!("pages {} bytes {} total {:?}", r.pages, r.bytes.len(), t.elapsed());
    std::fs::write(&args[2], r.bytes).unwrap();
}
