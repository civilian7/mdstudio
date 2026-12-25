//! 미리보기 창 순수 비용 측정(무시 시험): 문서 크기마다 통째 파싱·자를 자리 표·구간 계획(구간 글 파싱 포함)을 잰다.
//! `MD_PERF_DIR` 의 `*.md` 를 모두(없으면 합성 문서). 릴리스로 재야 실제에 가깝다:
//! `cargo test -p md-studio-preview --release --test perf_view -- --ignored --nocapture`

use std::time::Instant;

use md_studio_preview::segment::SegmentIndex;
use md_studio_preview::view_window;

fn docs() -> Vec<(String, String)> {
    if let Ok(dir) = std::env::var("MD_PERF_DIR") {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .expect("폴더")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
            .collect();
        v.sort_by_key(|(_, t)| t.len());
        return v;
    }
    [64usize, 128, 200, 250, 1024, 5 * 1024]
        .iter()
        .map(|kb| {
            let mut s = String::new();
            let mut i = 0;
            while s.len() < kb * 1024 {
                if i % 40 == 0 {
                    s.push_str(&format!("## 제목 {}\n\n", i / 40));
                }
                s.push_str(&format!("{i} 줄입니다. **굵게** 와 `코드` 그리고 [링크](https://example.com/{i}) 가 섞인 문장.\n"));
                i += 1;
            }
            (format!("synthetic {kb} KiB"), s)
        })
        .collect()
}

#[test]
#[ignore = "측정"]
fn preview_window_costs() {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    for (name, text) in docs() {
        let t = Instant::now();
        let root = md_studio_preview::safe::parse(&text);
        let whole = ms(t);
        let blocks = root.as_ref().map_or(0, |r| md_studio_preview::blocks::BlockMap::from_root(r).len());
        drop(root);
        let t = Instant::now();
        let index = SegmentIndex::new(&text);
        let idx = ms(t);
        let n = index.line_count();
        let (mut plan_max, mut view_kb) = (0f64, 0usize);
        for top in [0, n / 2, n.saturating_sub(40)] {
            let t = Instant::now();
            let p = view_window::plan_around(&text, &index, top, 60, 14.0);
            plan_max = plan_max.max(ms(t));
            view_kb = view_kb.max(p.text.len() / 1024);
        }
        // 작은 구간(보이는 줄 둘레 수십 줄만 — 먼저 보이기 후보)
        let t = Instant::now();
        let small = view_window::plan(&text, &index, index.block_segment_for(n / 2..n / 2 + 60, 20), 14.0);
        let small_ms = ms(t);
        println!(
            "{name:<18} {:>6} KiB · 블록 {blocks:>6} · 통째 파싱 {whole:>8.1} ms · 자를 자리 표 {idx:>6.1} ms · 구간 계획(최대) {plan_max:>6.1} ms ({view_kb} KiB) · 작은 구간 {small_ms:>5.1} ms ({} KiB)",
            text.len() / 1024,
            small.text.len() / 1024
        );
    }
}

/// 확장 문법(docs/80 P0) 비용: 파싱 전 다듬기(`prepare_blocks`)·파싱 뒤 다시 쓰기(`transform`)를 통째 파싱과 견준다. 확장 문법이 가득한
/// 합성 문서(5 MiB)도 잰다. `cargo test -p md-studio-preview --release --test perf_view -- --ignored --nocapture syntax_ext`
#[test]
#[ignore = "측정"]
fn syntax_ext_costs() {
    use md_studio_preview::syntax_ext;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let mut all = docs();
    let mut ext = String::new();
    let mut i = 0;
    while ext.len() < 5 * 1024 * 1024 {
        if i % 30 == 0 {
            ext.push_str(&format!("::: note 상자 {i}\n- [ ] 할 일 ==형광 {i}== 과 H~2~O\n:::\n\n%%\n주석 {i}\n%%\n\n용어 {i}\n:   뜻풀이\n\n"));
        }
        ext.push_str(&format!("{i} 줄 ==형광== 과 x^2^ 와 ++밑줄++ #태그{i} %%숨김%% **굵게** 와 `코드` 그리고 [링크](https://example.com/{i}).\n\n"));
        i += 1;
    }
    all.push(("synthetic ext 5 MiB".into(), ext));
    // P1: 이모지·약어가 줄마다 있는 5 MiB(약어 정의 3개)
    let mut p1 = String::from("*[HTML]: Hyper Text Markup Language\n*[CSS]: Cascading Style Sheets\n*[API]: Application Programming Interface\n\n");
    let mut i = 0;
    while p1.len() < 5 * 1024 * 1024 {
        p1.push_str(&format!("{i} 줄 HTML 과 CSS 로 :smile: 그리고 API :+1: 시각 12:30 과 **굵게** 와 `:코드:` 그리고 [링크](https://example.com/{i}).\n\n"));
        i += 1;
    }
    all.push(("synthetic P1 5 MiB".into(), p1));
    for (name, text) in all {
        let t = Instant::now();
        let ready = syntax_ext::prepare_blocks(&text).into_owned();
        let abbrs = md_studio_preview::abbr::defs(&text);
        let prep = ms(t);
        let t = Instant::now();
        let Some(mut root) = md_studio_preview::safe::parse(&ready) else { continue };
        let parse = ms(t);
        let t = Instant::now();
        syntax_ext::transform_with(&mut root, &ready, &abbrs);
        let tr = ms(t);
        println!(
            "{name:<22} {:>6} KiB · 다듬기 {prep:>7.1} ms · 파싱 {parse:>8.1} ms · 다시 쓰기 {tr:>7.1} ms · (다듬기+다시 쓰기)/파싱 {:>5.1}%",
            text.len() / 1024,
            (prep + tr) / parse * 100.0
        );
    }
}
