//! 큰 결과 측정(docs/33 G2·G7): 50만 행 × 6열에서 고유 값·필터·정렬·합계 줄 시간을 찍는다.
//! 평소 시험에서는 건너뛴다: `cargo test -p lumi-grid --release --test perf -- --ignored --nocapture`

use std::rc::Rc;
use std::time::Instant;

use lumi_data::{ColumnMeta, ColumnType, DatasetBuilder, Value};
use lumi_grid::{ColumnFilter, DatasetSource, GridModel, GroupAggregate, SortDir, SortState};

#[test]
#[ignore]
fn half_million_rows() {
    let n = 500_000usize;
    let metas = vec![
        ColumnMeta { name: "id".into(), column_type: ColumnType::Int },
        ColumnMeta { name: "city".into(), column_type: ColumnType::Text },
        ColumnMeta { name: "code".into(), column_type: ColumnType::Text },
        ColumnMeta { name: "amt".into(), column_type: ColumnType::Float },
        ColumnMeta { name: "qty".into(), column_type: ColumnType::Int },
        ColumnMeta { name: "memo".into(), column_type: ColumnType::Text },
    ];
    let cities = ["서울", "부산", "대구", "인천", "광주", "대전", "울산", "세종"];
    let mut b = DatasetBuilder::new(metas, n);
    for i in 0..n {
        b.push_row(vec![
            Value::Int(i as i64),
            Value::Text(cities[i % cities.len()].into()),
            Value::Text(format!("C{:05}", i % 20_000)),
            Value::Float((i % 1000) as f64 * 1.5),
            if i % 10 == 0 { Value::Null } else { Value::Int((i % 50) as i64) },
            Value::Text(format!("메모 {i}")),
        ])
        .unwrap();
    }
    let t = Instant::now();
    let mut m = GridModel::new(Rc::new(DatasetSource::new(b.finish())));
    println!("모델 만들기: {:?}", t.elapsed());

    for (col, name) in [(1, "city(8개)"), (2, "code(2만 개)"), (0, "id(50만 개)")] {
        let t = Instant::now();
        let d = m.distinct_values(col);
        println!("고유 값 {name}: {}개 {:?}", d.len(), t.elapsed());
    }
    let t = Instant::now();
    m.set_filter(1, Some(ColumnFilter::only(&Value::Text("서울".into()))));
    println!("필터 city=서울: {}행 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    let mut f = ColumnFilter::default();
    for i in 0..5_000 {
        f.values.insert(format!("C{i:05}"));
    }
    m.set_filter(2, Some(f));
    println!("필터 + code 5천 개 값: {}행 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.set_sort(Some(SortState { column: 3, dir: SortDir::Desc }));
    println!("거른 행 정렬(amt): {:?}", t.elapsed());
    let t = Instant::now();
    m.clear_filters();
    println!("필터 해제(50만 행 다시 정렬): {:?}", t.elapsed());
    let t = Instant::now();
    let (totals, complete) = m.column_totals();
    println!("합계 줄 50만×6: {:?} (완전 {complete}, amt 합 {})", t.elapsed(), totals[3].sum);
    assert_eq!(m.row_count(), n);
    // 푸터 열별 집계: 기본값(숫자 = 합계, 글 = 개수), 최솟값·최댓값(원본 값 비교), 고유 값 개수(해시 집합)
    let t = Instant::now();
    let f = m.footer_totals();
    println!("푸터 기본 50만×6: {:?} (보이는 {}행)", t.elapsed(), f.shown);
    m.set_footer_agg(1, Some(lumi_grid::FooterAgg::Min));
    m.set_footer_agg(5, Some(lumi_grid::FooterAgg::Max));
    let t = Instant::now();
    let _ = m.footer_totals();
    println!("푸터 + 글 최솟값·최댓값 2열: {:?}", t.elapsed());
    for (col, name) in [(1, "city(8개)"), (2, "code(2만 개)"), (0, "id(50만 개)"), (5, "memo(50만 개)")] {
        m.reset_footer_aggs();
        m.set_footer_agg(col, Some(lumi_grid::FooterAgg::Distinct));
        let t = Instant::now();
        let f = m.footer_totals();
        println!("푸터 고유 값 개수 {name}: {:?} {:?}", f.cells[col].distinct, t.elapsed());
    }
    m.reset_footer_aggs();

    // 그룹(G3)·열 통계(G8)
    let t = Instant::now();
    m.add_group_column(1);
    println!("그룹 city(8개): 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.add_group_column(2);
    println!("그룹 city > code(2만 개): 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.set_all_groups_collapsed(true);
    println!("모두 접기: 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.set_group_collapsed(0, Some(false));
    println!("그룹 하나 펴기: 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.set_group_sums(true);
    println!("그룹 합계 켜기(두 단계): {:?}", t.elapsed());
    for agg in [GroupAggregate::Avg, GroupAggregate::Min, GroupAggregate::Max] {
        let t = Instant::now();
        m.set_group_aggregate(Some(agg));
        println!("그룹 집계 {agg:?}(두 단계, 다시 정렬 없음): {:?}", t.elapsed());
    }
    m.set_group_sums(false);
    // 칩: 방향 뒤집기·순서 바꾸기(그룹 정렬을 다시 한다)
    let t = Instant::now();
    m.toggle_group_dir(1);
    println!("칩 방향 뒤집기 city(두 단계): 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    let t = Instant::now();
    m.move_group_column(1, 0);
    println!("칩 순서 바꾸기 code > city: 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    m.set_group_columns(vec![1, 2]);
    m.set_all_groups_collapsed(false);
    let t = Instant::now();
    m.set_group_columns(vec![0]);
    println!("그룹 id(50만 개): 화면 {}줄 {:?}", m.row_count(), t.elapsed());
    m.set_group_columns(Vec::new());
    // 트리 연결선 재료(다시 묶을 때마다 그룹 목록 전체를 한 번 훑는다): 바깥 8 · 안쪽 50만
    let depths: Vec<usize> = (0..n + 8).map(|i| usize::from(i % (n / 8 + 1) != 0)).collect();
    let t = Instant::now();
    let links = lumi_grid::group::tree_links(&depths);
    println!("트리 연결선 {}개 그룹: {:?} (마지막 형제 {}개)", depths.len(), t.elapsed(), links.iter().filter(|l| l.0).count());
    for (col, name) in [(0, "id"), (5, "memo"), (3, "amt")] {
        let t = Instant::now();
        let st = m.column_stats(col, false);
        println!("열 통계 {name}: 고유 {} {:?}", st.distinct, t.elapsed());
    }
}

/// 편집 가능 결과(docs/88 S1·S5·S10): 10만 행 × 20열에서 열 정보 바꾸기(`set_columns`), 모두 선택한 선택 합계
/// (처음·같은 선택 반복), LOB(긴 글 4KB·바이트 64KB) 열 한 화면 그리기 시간.
#[test]
#[ignore]
fn editable_result_100k_by_20() {
    use lumi_grid::GridColumn;
    let n = 100_000usize;
    let mut metas = Vec::new();
    for c in 0..20 {
        let column_type = match c % 4 {
            0 => ColumnType::Int,
            1 => ColumnType::Text,
            2 => ColumnType::Decimal,
            _ => ColumnType::Float,
        };
        metas.push(ColumnMeta { name: format!("c{c}"), column_type });
    }
    let mut b = DatasetBuilder::new(metas.clone(), n);
    for i in 0..n {
        let row = (0..20)
            .map(|c| match c % 4 {
                0 => Value::Int(i as i64),
                1 => Value::Text(format!("글자 {i} {c}")),
                2 => Value::Decimal(rust_decimal::Decimal::new(i as i64 * 7 + c, 2)),
                _ => Value::Float(i as f64 * 0.5),
            })
            .collect();
        b.push_row(row).unwrap();
    }
    let mut m = GridModel::new(Rc::new(DatasetSource::new(b.finish())));
    let cols: Vec<GridColumn> = m.columns().iter().cloned().map(|mut c| {
        c.editable = true;
        c
    }).collect();
    for k in 0..3 {
        let t = Instant::now();
        m.set_columns(cols.clone());
        println!("set_columns 10만×20 ({k}번째): {:?}", t.elapsed());
    }
    m.selection.select_all(m.row_count(), m.column_count());
    let t = Instant::now();
    let st = m.selection_stats();
    println!("선택 합계 처음(모두 선택, 앞 20만 셀): {:?} (셀 {}, 숫자 {}, 합 {})", t.elapsed(), st.cells, st.numeric, st.sum);
    let frames = 100;
    let t = Instant::now();
    for _ in 0..frames {
        assert_eq!(m.selection_stats(), st);
    }
    println!("선택 합계 같은 선택 반복: {:?}/번", t.elapsed() / frames);

    // LOB 열 한 화면(40행 × 2열: 4KB 글, 64KB 바이트)
    let lob = vec![
        ColumnMeta { name: "memo".into(), column_type: ColumnType::Text },
        ColumnMeta { name: "blob".into(), column_type: ColumnType::Bytes },
    ];
    let rows = 2_000usize;
    let mut b = DatasetBuilder::new(lob, rows);
    for i in 0..rows {
        b.push_row(vec![Value::Text("가나다라".repeat(1024 / 4 * 3) + &i.to_string()), Value::Bytes(vec![(i % 251) as u8; 64 * 1024])]).unwrap();
    }
    let m = GridModel::new(Rc::new(DatasetSource::new(b.finish())));
    let frames = 200;
    let t = Instant::now();
    let mut chars = 0;
    for f in 0..frames {
        for r in (f * 7 % (rows - 40))..(f * 7 % (rows - 40) + 40) {
            for c in 0..2 {
                chars += m.cell_text(r, c).text.len();
            }
        }
    }
    println!("LOB 한 화면(40행×2열): {:?}/화면 ({chars}자)", t.elapsed() / frames as u32);
}

/// 숫자 서식(자동·마스크): 50만 행에서 자동 자릿수 재기(원천이 바뀔 때 열마다 한 번)와 보이는 셀 서식 비용.
#[test]
#[ignore]
fn half_million_number_format() {
    use lumi_grid::{ColumnNumberFormat, NumberMask};
    let n = 500_000usize;
    let metas = vec![
        ColumnMeta { name: "id".into(), column_type: ColumnType::Int },
        ColumnMeta { name: "amt".into(), column_type: ColumnType::Decimal },
        ColumnMeta { name: "f".into(), column_type: ColumnType::Float },
    ];
    let mut b = DatasetBuilder::new(metas, n);
    for i in 0..n {
        b.push_row(vec![
            Value::Int(i as i64 * 1000),
            Value::Decimal(rust_decimal::Decimal::new(i as i64 * 7, 2)),
            Value::Float(i as f64 * 0.25),
        ])
        .unwrap();
    }
    let ds = b.finish();
    let t = Instant::now();
    let plain = GridModel::new(Rc::new(DatasetSource::new(ds.clone())));
    println!("모델 만들기(자동 자릿수 재기 포함): {:?}", t.elapsed());
    drop(plain);
    let mut m = GridModel::new(Rc::new(DatasetSource::new(ds)));
    // 한 화면 = 40행 × 3열, 1,000번 그리기
    let frames = 1_000;
    let t = Instant::now();
    let mut chars = 0;
    for f in 0..frames {
        for r in (f * 37 % (n - 40))..(f * 37 % (n - 40) + 40) {
            for c in 0..3 {
                chars += m.cell_text(r, c).text.len();
            }
        }
    }
    println!("자동 서식 한 화면(120칸): {:?}/화면 ({chars}자)", t.elapsed() / frames as u32);
    m.set_auto_numbers(false);
    let t = Instant::now();
    for f in 0..frames {
        for r in (f * 37 % (n - 40))..(f * 37 % (n - 40) + 40) {
            for c in 0..3 {
                chars += m.cell_text(r, c).text.len();
            }
        }
    }
    println!("서식 없음 한 화면(120칸): {:?}/화면", t.elapsed() / frames as u32);
    for c in 0..3 {
        m.set_number_format(c, ColumnNumberFormat::Mask(NumberMask::parse("#,##0.00").unwrap()));
    }
    let t = Instant::now();
    for f in 0..frames {
        for r in (f * 37 % (n - 40))..(f * 37 % (n - 40) + 40) {
            for c in 0..3 {
                chars += m.cell_text(r, c).text.len();
            }
        }
    }
    println!("마스크 #,##0.00 한 화면(120칸): {:?}/화면 ({chars})", t.elapsed() / frames as u32);
}
