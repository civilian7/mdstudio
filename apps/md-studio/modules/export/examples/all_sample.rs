//! 시험용: 마크다운 파일을 PDF·HTML·DOCX·HWPX 로 한 번에(`cargo run -p md-studio-export --example all_sample -- in.md out_stem`).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let md = std::fs::read_to_string(&args[1]).expect("read");
    let dir = std::path::Path::new(&args[1]).parent().map(|p| p.to_path_buf());
    let stem = &args[2];
    let fonts = md_studio_export::pdf::FontSet::system().expect("한글 글꼴 없음");
    let opts = md_studio_export::pdf::PdfOptions { doc_dir: dir.clone(), ..Default::default() };
    let r = md_studio_export::pdf::render(&md, &opts, &fonts).expect("pdf");
    eprintln!("pdf: pages {} missing_images {} math {}/{}", r.pages, r.missing_images, r.math_drawn, r.math_failed);
    std::fs::write(format!("{stem}.pdf"), r.bytes).unwrap();
    let h = md_studio_export::html::file_html(&md, &md_studio_export::html::HtmlOptions { doc_dir: dir.clone(), embed_images: true, ..Default::default() });
    eprintln!("html: {} bytes, embedded {} missing {}", h.html.len(), h.embedded, h.missing);
    std::fs::write(format!("{stem}.html"), h.html).unwrap();
    let d = md_studio_export::docx::render_in(&md, "견본", dir.as_deref()).expect("docx");
    eprintln!("docx: {} bytes, pictures {} as_text {} math_images {}", d.bytes.len(), d.pictures, d.images_as_text, d.math_images);
    std::fs::write(format!("{stem}.docx"), d.bytes).unwrap();
    let x = md_studio_export::hwpx::render_in(&md, "견본", dir.as_deref()).expect("hwpx");
    eprintln!("hwpx: {} bytes, pictures {} as_text {} equations {}", x.bytes.len(), x.pictures, x.images_as_text, x.equations);
    std::fs::write(format!("{stem}.hwpx"), x.bytes).unwrap();
}
