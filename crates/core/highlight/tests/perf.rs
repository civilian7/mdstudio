//! 측정(무시 시험): `cargo test -p lumi-highlight --release --test perf -- --ignored --nocapture`

use std::time::Instant;

#[test]
#[ignore]
fn measure() {
    println!("정의 파일: {} B", lumi_highlight::defs_size());

    let t = Instant::now();
    for name in lumi_highlight::builtin_names() {
        lumi_highlight::definition(name).unwrap();
    }
    println!("125개 처음 만들기: {:?}", t.elapsed());

    for (name, lang) in [("Python", "py"), ("C", "c"), ("SQL - PostgreSQL", "postgresql"), ("HTML with Scripts", "html"), ("Markdown", "md")] {
        let def = lumi_highlight::for_language(lang).unwrap();
        let unit = def.sample().to_owned() + "\n";
        let mut code = String::new();
        while code.lines().count() < 10_000 {
            code.push_str(&unit);
        }
        let lines = code.lines().count();
        let t = Instant::now();
        let spans = def.highlight(&code);
        let d = t.elapsed();
        println!(
            "{name}: {lines}줄 {} KB → {} 토큰, {:?} ({:.1} MB/s)",
            code.len() / 1024,
            spans.len(),
            d,
            code.len() as f64 / d.as_secs_f64() / 1e6
        );
    }
    // YAML 은 강조할 때마다 낱말을 모아 규칙을 다시 준비한다
    let def = lumi_highlight::definition("YAML").unwrap();
    let mut code = String::new();
    for i in 0..10_000 {
        code.push_str(&format!("key{i}: value {i} # c\n"));
    }
    let t = Instant::now();
    let spans = def.highlight(&code);
    println!("YAML 10000줄(서로 다른 키 1만): {} 토큰, {:?}", spans.len(), t.elapsed());
}
