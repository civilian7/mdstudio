//! 능력 없는 샌드박스 실행기 시험(docs/110 §10): API 전부, 결정성, 한도, 능력 없음, 적대적 입력, docs/110 §8.1 예제 끝까지.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use lumi_script::HostValue;
use lumi_script::Limits;
use lumi_script::sandbox::{
    AfterAction, Batch, ConflictMode, EmittedRow, Limit, LocalText, OptionValue, OutputSchema, OutputTable, PackageColumn, PackageInfo,
    PackageTable, Phase, PlanInput, QuestionKind, RowValue, SANDBOX_DTS, Sandbox, SandboxConfig, SandboxError, TargetInfo,
};

fn col(name: &str, ty: &str, pk: bool) -> PackageColumn {
    PackageColumn { name: name.into(), type_name: ty.into(), nullable: !pk, primary_key: pk }
}

fn package() -> PackageInfo {
    PackageInfo {
        tables: vec![
            PackageTable { name: "customers".into(), columns: vec![col("id", "integer", true), col("name", "text", false), col("email", "text", false)], rows: 3 },
            PackageTable { name: "orders".into(), columns: vec![col("id", "integer", true), col("customer_id", "integer", false), col("total", "decimal(12,2)", false)], rows: 2 },
            PackageTable { name: "order_items".into(), columns: vec![col("order_id", "integer", true), col("line", "integer", true), col("qty", "integer", false)], rows: 4 },
            PackageTable { name: "audit_log".into(), columns: vec![col("id", "integer", true), col("msg", "text", false)], rows: 1 },
        ],
    }
}

fn target() -> TargetInfo {
    TargetInfo { dialect: "postgresql".into(), version: "18.0".into(), schema: Some("public".into()), tables: vec!["customers".into()] }
}

fn input() -> PlanInput {
    PlanInput { target: target(), package: package(), options: vec![] }
}

fn output_of(p: &PackageInfo) -> OutputSchema {
    OutputSchema {
        tables: p.tables.iter().map(|t| OutputTable { name: t.name.clone(), columns: t.columns.iter().map(|c| c.name.clone()).collect() }).collect(),
    }
}

fn fast() -> Limits {
    Limits { wall: Duration::from_secs(20), cpu: Duration::from_millis(400), memory: 32 * 1024 * 1024, stack: 256 * 1024 }
}

fn sb(src: &str) -> Sandbox {
    Sandbox::new(src, Sandbox::default_limits()).unwrap_or_else(|e| panic!("load failed: {e:?}"))
}

fn txt(s: &str) -> RowValue {
    RowValue::Text(s.into())
}

fn customers_batch() -> Batch {
    Batch {
        table: "customers".into(),
        columns: vec!["id".into(), "name".into(), "email".into()],
        rows: vec![
            vec![RowValue::Int(1), txt("홍길동"), txt("HONG@Example.COM")],
            vec![RowValue::Int(2), txt("Kim"), RowValue::Null],
            vec![RowValue::Int(3), txt("Lee"), txt("Lee@x.org")],
        ],
    }
}

fn api_message(e: &SandboxError) -> &str {
    match e {
        SandboxError::Api { message, .. } => message,
        other => panic!("expected an API error, got {other:?}"),
    }
}

/// docs/110 §8.1 의 예제를 그대로(note 의 "…" 만 채움).
const DOCS_EXAMPLE: &str = r#"export default {
  // 1) 계획: 대상 방언·기존 테이블을 보고 무엇을 어떻게 가져올지 정한다
  plan(ctx) {
    const t = ctx.target;                       // { dialect, version, schema, tables: [...이미 있는 이름] }
    ctx.include(["customers", "orders", "order_items"]);
    if (t.tables.includes("customers")) ctx.onConflict("customers", "merge-by-key");   // skip | replace | merge-by-key | rename
    ctx.rename("order_items", "order_line");    // 대상 이름 바꾸기
    ctx.ask("withSampleData", { type: "bool", label: { ko: "샘플 행 포함", en: "Include sample rows" }, default: true });
  },
  // 2) 행 변환(선택): 묶음마다 — 값 고치기·나누기·걸러내기
  transform(batch, ctx) { for (const r of batch.rows) { r.email = r.email?.toLowerCase(); ctx.emit(batch.table, r); } },
  // 3) 뒤처리(선택): 정해진 동작만
  after(ctx) {
    ctx.resetSequences();                       // 자동 증가·시퀀스를 최대값 뒤로
    ctx.createIndexes();                        // 데이터 넣은 뒤 인덱스(빠름)
    ctx.analyze();                              // 통계
    ctx.openErd("layout.erd");
    ctx.note({ ko: "가져오기가 끝났습니다. 관리자 계정은 admin / 처음 로그인 때 바꾸세요.", en: "Import finished. Change the admin password at first login." });
  }
}
"#;

#[test]
fn docs_110_example_end_to_end() {
    let mut s = sb(DOCS_EXAMPLE);
    let ph = s.phases();
    assert!(ph.plan && ph.transform && ph.after && !ph.begin && !ph.end);

    let plan = s.plan(&input()).unwrap();
    let names: Vec<(&str, &str)> = plan.tables.iter().map(|t| (t.source.as_str(), t.target.as_str())).collect();
    assert_eq!(names, [("customers", "customers"), ("orders", "orders"), ("order_items", "order_line")]);
    assert_eq!(plan.tables[0].on_conflict, Some(ConflictMode::MergeByKey));
    assert_eq!(plan.tables[1].on_conflict, None);
    assert_eq!(plan.excluded, ["audit_log"]);
    assert_eq!(plan.questions.len(), 1);
    assert_eq!(plan.questions[0].id, "withSampleData");
    assert_eq!(plan.questions[0].kind, QuestionKind::Bool);
    assert_eq!(plan.questions[0].label, LocalText { ko: "샘플 행 포함".into(), en: "Include sample rows".into() });
    assert_eq!(plan.option("withSampleData"), Some(&OptionValue::Bool(true)));

    // 대상에 customers 가 없으면 충돌 처리도 없다
    let mut other = input();
    other.target.tables.clear();
    assert_eq!(s.plan(&other).unwrap().tables[0].on_conflict, None);

    s.set_output(output_of(&package())).unwrap();
    let rows = s.transform(customers_batch()).unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| s.output().unwrap().table_name(r.table) == "customers"));
    assert_eq!(rows[0].values, vec![Some(RowValue::Int(1)), Some(txt("홍길동")), Some(txt("hong@example.com"))]);
    // null?.toLowerCase() → undefined → NULL
    assert_eq!(rows[1].values[2], Some(RowValue::Null));
    assert_eq!(rows[2].values[2], Some(txt("lee@x.org")));

    let after = s.after().unwrap();
    assert_eq!(after.len(), 5);
    assert_eq!(after[0], AfterAction::ResetSequences(None));
    assert_eq!(after[1], AfterAction::CreateIndexes);
    assert_eq!(after[2], AfterAction::Analyze);
    assert_eq!(after[3], AfterAction::OpenErd("layout.erd".into()));
    assert!(matches!(&after[4], AfterAction::Note(t) if t.ko.starts_with("가져오기가 끝났습니다") && t.en.starts_with("Import finished")));
}

#[test]
fn plan_is_rerunnable_with_answers() {
    let src = r#"export default {
      plan(ctx) {
        const mode = ctx.ask("mode", { type: "choice", label: "Mode", choices: ["all", { value: "small", label: { ko: "작게", en: "Small" } }], default: "all" });
        const prefix = ctx.ask("prefix", { type: "text", label: { en: "Prefix" } });
        const extra = ctx.ask("extra", { type: "bool", label: { ko: "부가" } });
        if (mode === "small") ctx.include("customers");
        if (prefix) ctx.rename("customers", prefix + "customers");
        if (extra) ctx.exclude(["orders"]);
        ctx.note("options were " + JSON.stringify(ctx.options));
      },
      after(ctx) { ctx.note("mode=" + ctx.options.mode); }
    }"#;
    let mut s = sb(src);
    let first = s.plan(&input()).unwrap();
    assert_eq!(first.tables.len(), 4);
    assert_eq!(first.questions.len(), 3);
    assert_eq!(first.options, vec![("mode".into(), OptionValue::Text("all".into())), ("prefix".into(), OptionValue::Text(String::new())), ("extra".into(), OptionValue::Bool(false))]);
    match &first.questions[0].kind {
        QuestionKind::Choice(c) => {
            assert_eq!(c[0].label, LocalText { ko: "all".into(), en: "all".into() });
            assert_eq!(c[1].label, LocalText { ko: "작게".into(), en: "Small".into() });
        }
        other => panic!("{other:?}"),
    }
    // 한 언어만 주면 다른 칸을 채운다
    assert_eq!(first.questions[1].label, LocalText { ko: "Prefix".into(), en: "Prefix".into() });
    assert_eq!(first.notes[0].en, "options were {}");

    let mut answered = input();
    answered.options = vec![("mode".into(), OptionValue::Text("small".into())), ("prefix".into(), OptionValue::Text("x_".into())), ("extra".into(), OptionValue::Bool(true))];
    let second = s.plan(&answered).unwrap();
    assert_eq!(second.tables.len(), 1);
    assert_eq!(second.tables[0].target, "x_customers");
    assert_eq!(second.option("mode"), Some(&OptionValue::Text("small".into())));
    assert!(second.notes[0].en.contains("\"mode\":\"small\""));
    // 뒤처리 ctx.options = 마지막 계획 값
    assert_eq!(s.after().unwrap(), vec![AfterAction::Note(LocalText { ko: "mode=small".into(), en: "mode=small".into() })]);

    // 꼴이 틀린 답·없는 선택지는 기본값
    let mut wrong = input();
    wrong.options = vec![("mode".into(), OptionValue::Text("nope".into())), ("extra".into(), OptionValue::Text("yes".into()))];
    let third = s.plan(&wrong).unwrap();
    assert_eq!(third.option("mode"), Some(&OptionValue::Text("all".into())));
    assert_eq!(third.option("extra"), Some(&OptionValue::Bool(false)));
    // 같은 입력이면 같은 계획
    assert_eq!(s.plan(&input()).unwrap(), first);
}

#[test]
fn plan_without_plan_function_takes_everything() {
    let mut s = sb("export default { transform(b, ctx) {} }");
    let p = s.plan(&input()).unwrap();
    assert_eq!(p.tables.len(), 4);
    assert!(p.tables.iter().all(|t| t.source == t.target && t.on_conflict.is_none()));
    assert!(s.after().unwrap().is_empty());
}

#[test]
fn plan_sql_note_and_default_conflict() {
    let src = r#"export default { plan(ctx) {
      ctx.onConflict("*", "skip");
      ctx.onConflict("orders", "replace");
      ctx.sql("CREATE VIEW v AS SELECT 1", { label: { ko: "뷰", en: "View" } });
      ctx.sql("GRANT SELECT ON v TO app");
      ctx.note({ en: "only english" });
    } }"#;
    let mut s = sb(src);
    let p = s.plan(&input()).unwrap();
    assert_eq!(p.tables[0].on_conflict, Some(ConflictMode::Skip));
    assert_eq!(p.tables[1].on_conflict, Some(ConflictMode::Replace));
    assert_eq!(p.sql.len(), 2);
    assert_eq!(p.sql[0].label, Some(LocalText { ko: "뷰".into(), en: "View".into() }));
    assert_eq!(p.sql[1].label, None);
    assert_eq!(p.notes, vec![LocalText { ko: "only english".into(), en: "only english".into() }]);
}

#[test]
fn plan_api_misuse_is_rejected_with_line() {
    let cases: &[(&str, &str)] = &[
        ("ctx.include(['customers', 'nope'])", "unknown table \"nope\""),
        ("ctx.exclude('ghost')", "unknown table \"ghost\""),
        ("ctx.include(42)", "expected a table name"),
        ("ctx.onConflict('customers', 'upsert')", "must be one of"),
        ("ctx.onConflict('ghost', 'skip')", "unknown table"),
        ("ctx.rename('customers', 'a.b')", "not allowed"),
        ("ctx.rename('customers', ' x')", "leading or trailing"),
        ("ctx.rename('customers', '')", "1..128"),
        ("ctx.rename('customers', 'x'.repeat(129))", "1..128"),
        ("ctx.rename('customers', 'a\"b')", "not allowed"),
        ("ctx.ask('1bad', { type: 'bool', label: 'x' })", "question id"),
        ("ctx.ask('a', { type: 'bool', label: 'x' }); ctx.ask('a', { type: 'bool', label: 'x' })", "asked twice"),
        ("ctx.ask('a', { type: 'number', label: 'x' })", "spec.type"),
        ("ctx.ask('a', { type: 'bool' })", "label"),
        ("ctx.ask('a', { type: 'bool', label: '' })", "empty"),
        ("ctx.ask('a', { type: 'bool', label: 'x', default: 'yes' })", "true or false"),
        ("ctx.ask('a', { type: 'choice', label: 'x', choices: [] })", "non-empty choices"),
        ("ctx.ask('a', { type: 'choice', label: 'x', choices: ['p', 'q'], default: 'z' })", "not one of the choices"),
        ("ctx.ask('a', { type: 'choice', label: 'x', choices: ['p', 'p'] })", "listed twice"),
        ("for (let i = 0; i < 33; i++) ctx.ask('q' + i, { type: 'bool', label: 'x' })", "more than 32 questions"),
        ("ctx.sql('')", "empty"),
        ("ctx.sql(42)", "text must be a string"),
        ("ctx.sql('x'.repeat(300 * 1024))", "larger than"),
        ("for (let i = 0; i < 65; i++) ctx.sql('SELECT ' + i)", "more than 64"),
        ("ctx.note({})", "empty"),
        ("ctx.note('x'.repeat(2001))", "longer than 2000"),
        ("ctx.include(() => 1)", "unsupported argument"),
        ("ctx.include(Symbol('x'))", "unsupported argument"),
        ("const a = []; a.push(a); ctx.include(a)", "nested too deeply"),
    ];
    for (code, want) in cases {
        let src = format!("export default {{\n  plan(ctx) {{\n    {code};\n  }}\n}}\n");
        let mut s = sb(&src);
        let e = s.plan(&input()).unwrap_err();
        let SandboxError::Api { phase, message, line, .. } = &e else { panic!("{code}: expected API error, got {e:?}") };
        assert_eq!(*phase, Phase::Plan, "{code}");
        assert!(message.contains(want), "{code}: {message:?} should contain {want:?}");
        assert_eq!(*line, Some(3), "{code}: {e:?}");
        // 같은 샌드박스를 계속 쓸 수 있다(멈춤이 아님): 빈 패키지면 include 할 것이 없어 같은 오류든 성공이든 형식 있는 결과
        let _ = s.plan(&PlanInput { package: package(), ..PlanInput::default() });
    }
}

#[test]
fn rename_collisions_are_rejected() {
    let mut s = sb("export default { plan(ctx) { ctx.rename('orders', 'CUSTOMERS'); } }");
    let e = s.plan(&input()).unwrap_err();
    assert!(api_message(&e).contains("would both be written"), "{e:?}");
    // 빠진 테이블 이름으로 바꾸는 것은 괜찮다
    let mut s = sb("export default { plan(ctx) { ctx.exclude('customers'); ctx.rename('orders', 'customers'); } }");
    assert_eq!(s.plan(&input()).unwrap().tables[0].target, "customers");
}

#[test]
fn api_errors_cannot_be_caught() {
    let src = r#"export default { plan(ctx) {
      try { ctx.include(["nope"]); } catch (e) { ctx.note("caught " + e); }
      ctx.note("kept going");
    } }"#;
    let mut s = sb(src);
    let e = s.plan(&input()).unwrap_err();
    assert!(api_message(&e).contains("unknown table"), "{e:?}");
    assert_eq!(e.line(), Some(2));
}

#[test]
fn phase_functions_are_bound_to_their_phase() {
    // 계획 ctx 를 남겨 두었다가 다른 단계에서 부르면 거절
    let src = r#"let saved, savedT;
    export default {
      plan(ctx) { saved = ctx; },
      transform(b, ctx) { savedT = ctx; if (b.table === 'customers') saved.include('orders'); },
      after(ctx) { savedT.emit('customers', { id: 1 }); }
    }"#;
    let mut s = sb(src);
    s.plan(&input()).unwrap();
    s.set_output(output_of(&package())).unwrap();
    let e = s.transform(customers_batch()).unwrap_err();
    assert!(api_message(&e).contains("only be called during plan"), "{e:?}");
    s.transform(Batch { table: "orders".into(), columns: vec![], rows: vec![] }).unwrap();
    let e = s.after().unwrap_err();
    assert!(api_message(&e).contains("only be called during transform"), "{e:?}");
}

#[test]
fn after_actions_validation_and_dedupe() {
    let ok = r#"export default { after(ctx) {
      ctx.resetSequences(["customers"]); ctx.resetSequences(["customers"]);
      ctx.createIndexes(); ctx.createIndexes();
      ctx.openErd("erd\\main.lerd");
      ctx.sql("CREATE INDEX i ON orders(total)", { label: "idx" });
    } }"#;
    let mut s = sb(ok);
    s.set_output(output_of(&package())).unwrap();
    let a = s.after().unwrap();
    assert_eq!(a, vec![
        AfterAction::ResetSequences(Some(vec!["customers".into()])),
        AfterAction::CreateIndexes,
        AfterAction::OpenErd("erd/main.lerd".into()),
        AfterAction::Sql(lumi_script::sandbox::SqlProposal { text: "CREATE INDEX i ON orders(total)".into(), label: Some(LocalText { ko: "idx".into(), en: "idx".into() }) }),
    ]);
    for (code, want) in [
        ("ctx.openErd('../x.erd')", "'..'"),
        ("ctx.openErd('/abs/x.erd')", "relative"),
        ("ctx.openErd('C:/x.erd')", "not allowed"),
        ("ctx.openErd('x.png')", ".erd"),
        ("ctx.resetSequences(['ghost'])", "unknown table"),
        ("for (let i = 0; i < 40; i++) ctx.note('n' + i)", "more than 32 notes"),
        ("for (let i = 0; i < 130; i++) ctx.sql('SELECT ' + i)", "more than 64 proposals"),
        ("ctx.analyze(1, 2); ctx.sql('x', 'label')", "options must be an object"),
    ] {
        let mut s = sb(&format!("export default {{ after(ctx) {{\n{code};\n}} }}"));
        s.set_output(output_of(&package())).unwrap();
        let e = s.after().unwrap_err();
        assert!(api_message(&e).contains(want), "{code}: {e:?}");
        assert_eq!(e.line(), Some(2), "{code}");
    }
}

#[test]
fn transform_value_types_round_trip() {
    let src = r#"export default { transform(batch, ctx) {
      for (const r of batch.rows) {
        ctx.emit("t", {
          n: r.n, f: r.f, big: r.big, s: r.s, b: r.b, z: r.z, bytes: r.bytes,
          kinds: [typeof r.n, typeof r.f, typeof r.big, typeof r.s, typeof r.b, r.z === null, r.bytes instanceof Uint8Array].join(","),
          d: new Date(Date.UTC(2024, 1, 29, 12, 0, 0)),
          ab: new Uint8Array([9, 8]).buffer,
          bigOut: 2n ** 60n,
          float: 0.5, intFloat: 3.0, undef: undefined,
        });
      }
    } }"#;
    let mut s = sb(src);
    let cols = ["n", "f", "big", "s", "b", "z", "bytes", "kinds", "d", "ab", "bigOut", "float", "intFloat", "undef"];
    s.set_output(OutputSchema { tables: vec![OutputTable { name: "t".into(), columns: cols.iter().map(|c| c.to_string()).collect() }] }).unwrap();
    let rows = s
        .transform(Batch {
            table: "src".into(),
            columns: ["n", "f", "big", "s", "b", "z", "bytes"].iter().map(|c| c.to_string()).collect(),
            rows: vec![vec![RowValue::Int(42), RowValue::Float(1.25), RowValue::Int(i64::MAX), txt("12.50"), RowValue::Bool(true), RowValue::Null, RowValue::Bytes(vec![1, 2, 255])]],
        })
        .unwrap();
    let v: Vec<RowValue> = rows[0].values.iter().map(|x| x.clone().unwrap()).collect();
    assert_eq!(v[0], RowValue::Int(42));
    assert_eq!(v[1], RowValue::Float(1.25));
    assert_eq!(v[2], RowValue::Int(i64::MAX));
    assert_eq!(v[3], txt("12.50"));
    assert_eq!(v[4], RowValue::Bool(true));
    assert_eq!(v[5], RowValue::Null);
    assert_eq!(v[6], RowValue::Bytes(vec![1, 2, 255]));
    assert_eq!(v[7], txt("number,number,bigint,string,boolean,true,true"));
    assert_eq!(v[8], txt("2024-02-29T12:00:00.000Z"));
    assert_eq!(v[9], RowValue::Bytes(vec![9, 8]));
    assert_eq!(v[10], RowValue::Int(1 << 60));
    assert_eq!(v[11], RowValue::Float(0.5));
    assert_eq!(v[12], RowValue::Int(3));
    assert_eq!(v[13], RowValue::Null);
}

#[test]
fn emit_copies_rows_and_allows_split_and_filter() {
    let src = r#"export default { transform(batch, ctx) {
      const o = {};
      for (const r of batch.rows) {
        if (r.id === 2) continue;               // 걸러내기
        o.id = r.id; o.name = r.name;
        ctx.emit("customers", o);               // 같은 객체를 고쳐 다시 내도 앞 행은 그대로
        ctx.emit("audit_log", { id: r.id, msg: "seen " + r.name });   // 나누기
      }
    } }"#;
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    let rows = s.transform(customers_batch()).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].values, vec![Some(RowValue::Int(1)), Some(txt("홍길동")), None]);
    assert_eq!(rows[2].values, vec![Some(RowValue::Int(3)), Some(txt("Lee")), None]);
    assert_eq!(s.output().unwrap().table_name(rows[1].table), "audit_log");
}

#[test]
fn emit_misuse_is_rejected() {
    let cases: &[(&str, &str, Option<u32>)] = &[
        ("ctx.emit('ghost', {})", "unknown table \"ghost\"", Some(3)),
        ("ctx.emit(1, {})", "unknown table number", Some(3)),
        ("ctx.emit('customers', [1, 2])", "plain object", Some(3)),
        ("ctx.emit('customers', null)", "plain object", Some(3)),
        ("ctx.emit('customers', { id: 1, nope: 2 })", "unknown column \"nope\"", None),
        ("ctx.emit('customers', { id: { a: 1 } })", "JSON.stringify", None),
        ("ctx.emit('customers', { id: [1] })", "JSON.stringify", None),
        ("ctx.emit('customers', { id: () => 1 })", "function", None),
        ("ctx.emit('customers', { id: Symbol('s') })", "symbol", None),
        ("ctx.emit('customers', { id: 2n ** 70n })", "64-bit", None),
        ("ctx.emit('customers', { id: new Date(NaN) })", "invalid Date", None),
        ("try { ctx.emit('ghost', {}) } catch (e) {}", "unknown table", Some(3)),
    ];
    for (code, want, line) in cases {
        let src = format!("export default {{\n  transform(batch, ctx) {{\n    {code};\n  }}\n}}\n");
        let mut s = sb(&src);
        s.set_output(output_of(&package())).unwrap();
        let e = s.transform(customers_batch()).unwrap_err();
        let SandboxError::Api { phase, message, line: l, .. } = &e else { panic!("{code}: {e:?}") };
        assert_eq!(*phase, Phase::Transform);
        assert!(message.contains(want), "{code}: {message:?}");
        assert_eq!(l, line, "{code}");
    }
    // 출력 스키마 없이 변환하면 호스트 쪽 입력 오류, transform 이 없으면 API 오류, 열 수가 틀린 행은 입력 오류
    let mut s = sb("export default { transform(b, ctx) {} }");
    assert!(matches!(s.transform(customers_batch()), Err(SandboxError::Input(_))));
    let mut s = sb("export default { plan(ctx) {} }");
    s.set_output(output_of(&package())).unwrap();
    assert!(api_message(&s.transform(customers_batch()).unwrap_err()).contains("no transform"));
    let mut bad = customers_batch();
    bad.rows[1].pop();
    assert!(matches!(s.transform(bad), Err(SandboxError::Input(_))));
    // 스키마 중복은 거절
    let dup = OutputSchema { tables: vec![OutputTable { name: "a".into(), columns: vec!["x".into(), "x".into()] }] };
    assert!(matches!(s.set_output(dup), Err(SandboxError::Input(_))));
}

#[test]
fn emit_flood_hits_the_cap() {
    let src = "export default { transform(b, ctx) { for (;;) ctx.emit('customers', { id: 1 }); } }";
    let mut s = Sandbox::with_config(src, SandboxConfig { emit_factor: 2, ..SandboxConfig::default() }).unwrap();
    s.set_output(output_of(&package())).unwrap();
    // 3행 × 2 + 1024
    assert_eq!(s.transform(customers_batch()).unwrap_err(), SandboxError::Limit { phase: Phase::Transform, limit: Limit::Emits(1030) });
    // try/catch 로 삼켜도 마찬가지
    let src = "export default { transform(b, ctx) { try { for (;;) ctx.emit('customers', { id: 1 }); } catch (e) {} } }";
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    assert!(matches!(s.transform(customers_batch()), Err(SandboxError::Limit { limit: Limit::Emits(_), .. })));
    // 다음 묶음은 다시 센다
    let src = "let n = 0; export default { transform(b, ctx) { if (n++ === 0) for (;;) ctx.emit('customers', {}); ctx.emit('customers', { id: n }); } }";
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    assert!(s.transform(customers_batch()).is_err());
    assert_eq!(s.transform(customers_batch()).unwrap().len(), 1);
}

#[test]
fn begin_end_hooks_info_and_lookup() {
    let src = r#"export default {
      begin(ctx) { ctx.emit("codes", { code: "A", name: ctx.lookup("grades", "A") }); },
      transform(batch, ctx) { for (const r of batch.rows) ctx.emit("codes", { code: r.code, name: ctx.lookup("grades", r.code) ?? ctx.info.source }); },
      end(ctx) { ctx.emit("codes", { code: "shard", name: String(ctx.info.shard) }); }
    }"#;
    let info = HostValue::Object(vec![
        ("source".into(), HostValue::Text("persona".into())),
        ("shard".into(), HostValue::Int(7)),
        ("lookups".into(), HostValue::Object(vec![("grades".into(), HostValue::Object(vec![("A".into(), HostValue::Text("우수".into())), ("B".into(), HostValue::Text("보통".into()))]))])),
    ]);
    let mut s = Sandbox::with_config(src, SandboxConfig { info, ..SandboxConfig::default() }).unwrap();
    assert!(s.phases().begin && s.phases().end);
    s.set_output(OutputSchema { tables: vec![OutputTable { name: "codes".into(), columns: vec!["code".into(), "name".into()] }] }).unwrap();
    let begin = s.begin().unwrap();
    assert_eq!(begin[0].values, vec![Some(txt("A")), Some(txt("우수"))]);
    let rows = s.transform(Batch { table: "raw".into(), columns: vec!["code".into()], rows: vec![vec![txt("B")], vec![txt("toString")], vec![txt("__proto__")]] }).unwrap();
    assert_eq!(rows[0].values[1], Some(txt("보통")));
    // 프로토타입 이름은 찾기 표에 없는 것으로
    assert_eq!(rows[1].values[1], Some(txt("persona")));
    assert_eq!(rows[2].values[1], Some(txt("persona")));
    assert_eq!(s.end().unwrap()[0].values[1], Some(txt("7")));
    // info 는 얼어 있다
    let mut s = Sandbox::with_config("export default { plan(ctx) { ctx.info.x = 1; } }", SandboxConfig { info: HostValue::Object(vec![]), ..SandboxConfig::default() }).unwrap();
    assert!(matches!(s.plan(&input()), Err(SandboxError::Script { .. })));
    // 훅이 없으면 빈 결과
    let mut s = sb("export default {}");
    assert!(s.begin().unwrap().is_empty() && s.end().unwrap().is_empty());
}

// ── 능력 없음 ──

#[test]
fn capabilities_are_absent() {
    let probe = r#"export default { plan(ctx) {
      const absent = ["db", "connect", "connectProfile", "fs", "net", "fetch", "require", "process", "std", "os", "performance",
        "WeakRef", "FinalizationRegistry", "SharedArrayBuffer", "Atomics", "eval", "sleep", "exit", "today", "now", "Decimal", "decimal",
        "progress", "lumi", "native", "api", "setTimeout", "setInterval", "XMLHttpRequest", "WebSocket", "navigator", "gc", "print", "scriptArgs"];
      const present = absent.filter((n) => typeof globalThis[n] !== "undefined");
      ctx.note("present:" + present.join(","));
      const tries = {
        newFunction: () => new Function("return 1")(),
        fnCtor: () => (function () {}).constructor("return 1")(),
        genCtor: () => Object.getPrototypeOf(function* () {}).constructor("yield 1"),
        asyncCtor: () => Object.getPrototypeOf(async function () {}).constructor("return 1"),
        dateNow: () => Date.now(),
        newDate: () => new Date(),
        dateCall: () => Date(),
        random: () => Math.random(),
        indirectEval: () => (0, globalThis["ev" + "al"])("1"),
      };
      const out = [];
      for (const k of Object.keys(tries)) { try { tries[k](); out.push(k + ":ran"); } catch (e) { out.push(k + ":" + e.name); } }
      ctx.note("tries:" + out.join(","));
      ctx.note("globals:" + Object.getOwnPropertyNames(globalThis).sort().join(","));
    } }"#;
    let mut s = sb(probe);
    let p = s.plan(&input()).unwrap();
    assert_eq!(p.notes[0].en, "present:");
    assert_eq!(
        p.notes[1].en,
        "tries:newFunction:EvalError,fnCtor:EvalError,genCtor:EvalError,asyncCtor:EvalError,dateNow:TypeError,newDate:TypeError,dateCall:TypeError,random:TypeError,indirectEval:TypeError"
    );
    // 전역은 허용 목록(표준 ES 내장 + console)만. 엔진이 새 전역을 더하면 이 시험이 알린다.
    let globals: HashSet<&str> = p.notes[2].en.trim_start_matches("globals:").split(',').collect();
    let allowed: HashSet<&str> = [
        "globalThis", "undefined", "NaN", "Infinity", "Object", "Function", "Array", "Number", "Boolean", "String", "Symbol", "BigInt", "Date",
        "RegExp", "Promise", "Proxy", "Reflect", "JSON", "Math", "Map", "Set", "WeakMap", "WeakSet", "Iterator", "Error", "AggregateError",
        "EvalError", "RangeError", "ReferenceError", "SyntaxError", "TypeError", "URIError", "InternalError", "SuppressedError", "DisposableStack",
        "AsyncDisposableStack", "ArrayBuffer", "DataView", "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array",
        "Int32Array", "Uint32Array", "BigInt64Array", "BigUint64Array", "Float16Array", "Float32Array", "Float64Array", "parseInt", "parseFloat",
        "isNaN", "isFinite", "decodeURI", "decodeURIComponent", "encodeURI", "encodeURIComponent", "escape", "unescape", "queueMicrotask", "console",
    ]
    .into_iter()
    .collect();
    let extra: Vec<_> = globals.difference(&allowed).collect();
    assert!(extra.is_empty(), "unexpected globals: {extra:?}");
    assert!(globals.contains("console") && globals.contains("Date") && globals.contains("JSON"));
}

#[test]
fn import_is_rejected() {
    for src in [
        "import x from './other.js';\nexport default {};",
        "import { readFileSync } from 'fs';\nexport default {};",
    ] {
        let e = Sandbox::new(src, Sandbox::default_limits()).unwrap_err();
        assert!(matches!(&e, SandboxError::Api { phase: Phase::Load, message, .. } if message.contains("import is not available")), "{e:?}");
    }
    // 동적 import(): Promise 가 거절된다
    let mut s = sb("export default { async plan(ctx) {\n  await import('./x.js');\n} }");
    let e = s.plan(&input()).unwrap_err();
    assert!(matches!(&e, SandboxError::Api { message, .. } if message.contains("import is not available")), "{e:?}");
    // 잡아도 아무것도 얻지 못한다
    let mut s = sb("export default { async plan(ctx) { try { await import('./x.js'); } catch (e) { ctx.note(e.message); } } }");
    let p = s.plan(&input()).unwrap();
    assert!(p.notes[0].en.contains("import is not available"));
}

#[test]
fn prototype_pollution_does_not_reach_the_host() {
    // ① Object.prototype 에 칸을 달아도 호스트는 자기 칸만 읽는다
    let src = r#"export default { plan(ctx) {
      Object.prototype.type = "bool"; Object.prototype.label = "x";
      ctx.ask("a", {});
    } }"#;
    let mut s = sb(src);
    assert!(api_message(&s.plan(&input()).unwrap_err()).contains("spec.type"));
    // ② 열 이름에 세터를 달아도 묶음 행은 제 칸을 갖고, Array/Map 을 망가뜨려도 호스트 검증은 그대로
    let src = r#"export default { transform(batch, ctx) {
      Object.defineProperty(Object.prototype, "email", { set(v) { throw new Error("hijacked"); }, get() { return "x"; }, configurable: true });
      Map.prototype.has = () => true;
      Array.prototype.push = () => { throw new Error("no push"); };
      Object.keys = () => [];
      JSON.stringify = () => "{}";
      for (const r of batch.rows) ctx.emit("customers", { id: r.id, email: r.email });
    } }"#;
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    let rows = s.transform(customers_batch()).unwrap();
    assert_eq!(rows[0].values[2], Some(txt("HONG@Example.COM")));
    // Map.prototype.has 를 바꿔 JS 쪽 검사를 넘어도 Rust 가 거절
    let src = r#"export default { transform(batch, ctx) { Map.prototype.has = () => true; ctx.emit("ghost", {}); } }"#;
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    assert!(api_message(&s.transform(customers_batch()).unwrap_err()).contains("unknown table \"ghost\""));
    // ③ ctx 는 얼어 있다: emit 을 바꿔치기할 수 없다
    let src = r#"export default { transform(batch, ctx) { "use strict"; ctx.emit = () => {}; } }"#;
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    assert!(matches!(s.transform(customers_batch()), Err(SandboxError::Script { .. })));
    // ④ __proto__ 열 이름도 자기 칸이다
    let mut s = sb("export default { transform(b, ctx) { for (const r of b.rows) ctx.emit('t', { v: Object.getPrototypeOf(r) === Object.prototype ? r['__proto__'] : 'bad' }); } }");
    s.set_output(OutputSchema { tables: vec![OutputTable { name: "t".into(), columns: vec!["v".into()] }] }).unwrap();
    let rows = s.transform(Batch { table: "x".into(), columns: vec!["__proto__".into()], rows: vec![vec![txt("p")]] }).unwrap();
    assert_eq!(rows[0].values[0], Some(txt("p")));
}

#[test]
fn hostile_emits_do_not_panic() {
    for code in [
        // 소유 키를 던지는 프록시(펼치기에서 던짐)
        "ctx.emit('customers', new Proxy({}, { ownKeys() { throw new Error('trap'); } }))",
        // 게터가 다른 ctx 함수를 부름
        "ctx.emit('customers', { get id() { ctx.emit('customers', {}); return 1; } })",
        // 아주 긴 이름
        "ctx.emit('x'.repeat(1 << 20), {})",
        "ctx.emit('customers', { ['y'.repeat(1 << 20)]: 1 })",
        // 값으로 프록시
        "ctx.emit('customers', { id: new Proxy({}, { getPrototypeOf() { throw new Error('p'); } }) })",
    ] {
        let mut s = sb(&format!("export default {{ transform(batch, ctx) {{ {code}; }} }}"));
        s.set_output(output_of(&package())).unwrap();
        let r = s.transform(customers_batch());
        // 결과가 무엇이든 패닉 없이 형식 있는 오류(또는 성공)여야 한다
        if let Err(e) = r {
            assert!(matches!(e, SandboxError::Api { .. } | SandboxError::Script { .. }), "{code}: {e:?}");
        }
        // 그 뒤에도 쓸 수 있다
        let _ = s.after();
    }
}

// ── 한도 ──

#[test]
fn infinite_loop_hits_cpu_limit_and_sandbox_stays_stopped() {
    let mut s = Sandbox::new("export default { plan(ctx) { for (;;) {} } }", fast()).unwrap();
    let t = Instant::now();
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Limit { phase: Phase::Plan, limit: Limit::Cpu });
    assert!(t.elapsed() < Duration::from_secs(5));
    // 한 번 멈추면 끝
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Limit { phase: Phase::Plan, limit: Limit::Cpu });
    // try/catch 로 삼킬 수 없다
    let mut s = Sandbox::new("export default { plan(ctx) { try { for (;;) {} } catch (e) {} ctx.note('escaped'); } }", fast()).unwrap();
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Limit { phase: Phase::Plan, limit: Limit::Cpu });
    // 최상위 코드도
    assert_eq!(Sandbox::new("while (true) {}", fast()).unwrap_err(), SandboxError::Limit { phase: Phase::Load, limit: Limit::Cpu });
}

#[test]
fn limits_are_per_call() {
    // 호출마다 300ms 쯤 쓰는 변환 — 합계는 한도를 넘지만 호출 하나는 넘지 않는다
    let src = "export default { transform(b, ctx) { let x = 0; for (let i = 0; i < 3e6; i++) x += i; ctx.emit('customers', { id: x % 7 }); } }";
    let mut s = Sandbox::new(src, Limits { cpu: Duration::from_millis(1500), ..fast() }).unwrap();
    s.set_output(output_of(&package())).unwrap();
    for _ in 0..5 {
        s.transform(customers_batch()).unwrap();
    }
}

#[test]
fn deep_recursion_hits_stack_limit() {
    let mut s = Sandbox::new("function f(n) { return f(n + 1) + 1; }\nexport default { plan(ctx) { f(0); } }", fast()).unwrap();
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Limit { phase: Phase::Plan, limit: Limit::Stack });
    // 잡으면 계속 쓸 수 있다(한도 안에서 멈춘 것이라 샌드박스는 멀쩡하다)
    let mut s = Sandbox::new("function f(n) { return f(n + 1) + 1; }\nexport default { plan(ctx) { try { f(0); } catch (e) { ctx.note(e.name); } } }", fast()).unwrap();
    assert_eq!(s.plan(&input()).unwrap().notes[0].en, "RangeError");
}

#[test]
fn huge_allocation_hits_memory_limit() {
    let mut s = Sandbox::new("export default { plan(ctx) { const a = []; for (;;) a.push(new Array(1e6).fill(1.5)); } }", fast()).unwrap();
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Limit { phase: Phase::Plan, limit: Limit::Memory });
    let mut s = Sandbox::new("export default { plan(ctx) { 'x'.repeat(1 << 29); } }", fast()).unwrap();
    assert!(matches!(s.plan(&input()).unwrap_err(), SandboxError::Limit { limit: Limit::Memory, .. } | SandboxError::Script { .. }));
}

#[test]
fn cancel_from_another_thread() {
    let mut s = Sandbox::new("export default { plan(ctx) { for (;;) {} } }", Limits { cpu: Duration::from_secs(30), ..fast() }).unwrap();
    let c = s.control();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        c.cancel();
    });
    assert_eq!(s.plan(&input()).unwrap_err(), SandboxError::Cancelled { phase: Phase::Plan });
    t.join().unwrap();
}

#[test]
fn never_settling_promise_is_an_error() {
    let mut s = sb("export default { async plan(ctx) { await new Promise(() => {}); } }");
    assert!(api_message(&s.plan(&input()).unwrap_err()).contains("never settles"));
}

// ── 오류 ──

#[test]
fn script_errors_have_lines() {
    let mut s = sb("export default {\n  plan(ctx) {\n    const x = 1;\n    throw new TypeError('boom');\n  }\n}\n");
    let e = s.plan(&input()).unwrap_err();
    let SandboxError::Script { phase, error } = &e else { panic!("{e:?}") };
    assert_eq!(*phase, Phase::Plan);
    assert_eq!(error.message, "TypeError: boom");
    assert_eq!(error.line, Some(4));
    // 구문 오류
    let e = Sandbox::new("export default {\n  plan(ctx) {\n    let = ;\n  }\n}\n", Sandbox::default_limits()).unwrap_err();
    let SandboxError::Syntax(err) = &e else { panic!("{e:?}") };
    assert_eq!(err.line, Some(3));
    let e = Sandbox::new("function plan(ctx) {\n  (\n}\n", Sandbox::default_limits()).unwrap_err();
    assert!(matches!(e, SandboxError::Syntax(_)), "{e:?}");
    // 기본 내보내기가 객체가 아니면
    let e = Sandbox::new("export default function () {}", Sandbox::default_limits()).unwrap_err();
    assert!(matches!(&e, SandboxError::Api { phase: Phase::Load, .. }), "{e:?}");
    // 값을 던짐
    let mut s = sb("export default { plan(ctx) { throw 42; } }");
    assert!(matches!(s.plan(&input()).unwrap_err(), SandboxError::Script { error, .. } if error.message == "42"));
}

#[test]
fn plain_script_and_named_exports_also_work() {
    let plain = "function plan(ctx) { ctx.include('orders'); }\nfunction transform(batch, ctx) { for (const r of batch.rows) ctx.emit('customers', { id: r.id * 10 }); }";
    let mut s = sb(plain);
    assert!(s.phases().plan && s.phases().transform && !s.phases().after);
    assert_eq!(s.plan(&input()).unwrap().tables.len(), 1);
    s.set_output(output_of(&package())).unwrap();
    assert_eq!(s.transform(customers_batch()).unwrap()[2].values[0], Some(RowValue::Int(30)));
    let named = "export function plan(ctx) { ctx.exclude('orders'); }";
    let mut s = sb(named);
    assert_eq!(s.plan(&input()).unwrap().tables.len(), 3);
}

#[test]
fn async_phases_and_logs() {
    let src = r#"export default {
      async transform(batch, ctx) {
        await null;
        console.log("rows", batch.rows.length, { t: batch.table }, 5n);
        for (const r of batch.rows) ctx.emit("customers", { id: await Promise.resolve(r.id) });
      },
      plan(ctx) { for (let i = 0; i < 2000; i++) console.warn("w" + i); }
    }"#;
    let mut s = sb(src);
    s.set_output(output_of(&package())).unwrap();
    assert_eq!(s.transform(customers_batch()).unwrap().len(), 3);
    let logs = s.take_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].text, "rows 3 {\"t\":\"customers\"} \"5n\"");
    assert_eq!(logs[0].phase, Phase::Transform);
    s.plan(&input()).unwrap();
    let logs = s.take_logs();
    assert_eq!(logs.len(), 1001, "1000 lines + one 'dropped' line");
    assert!(logs.last().unwrap().text.contains("dropped"));
}

// ── 결정성 ──

#[test]
fn deterministic_across_sandboxes_and_utc_dates() {
    let src = r#"export default {
      plan(ctx) {
        const r = ctx.random("seed-1");
        const names = ctx.package.tables.map((t) => t.name);
        ctx.include(names.filter(() => r() < 0.7).concat(["customers"]));
        const d = new Date(ctx.now);
        ctx.note([r(), r.int(1, 6), r.pick(names), d.getHours(), d.getDate(), d.getTimezoneOffset(), String(d), d.toDateString(),
                  new Date("2024-01-01T09:30").getHours(), new Date(2024, 0, 1, 9).getHours(), Date.parse("2024-01-01T00:00")].join("|"));
      },
      transform(batch, ctx) {
        const r = ctx.random(batch.table);
        for (const row of batch.rows) ctx.emit("customers", { id: row.id, name: String(r.int(0, 1e6)), email: ctx.now });
      }
    }"#;
    let cfg = || SandboxConfig { now: "2026-11-28T23:30:00.000Z".into(), ..SandboxConfig::default() };
    let run = || {
        let mut s = Sandbox::with_config(src, cfg()).unwrap();
        let plan = s.plan(&input()).unwrap();
        s.set_output(output_of(&package())).unwrap();
        let rows = s.transform(customers_batch()).unwrap();
        (plan, rows)
    };
    let (p1, r1) = run();
    let (p2, r2) = run();
    assert_eq!(p1, p2);
    assert_eq!(r1, r2);
    let parts: Vec<&str> = p1.notes[0].en.split('|').collect();
    // 시간대: 늘 UTC
    assert_eq!(&parts[3..], ["23", "28", "0", "2026-11-28T23:30:00.000Z", "2026-11-28", "9", "9", "1704067200000"]);
    // 다른 seed 면 다른 수열
    let mut s = sb("export default { plan(ctx) { ctx.note(String(ctx.random(1)() !== ctx.random(2)() && ctx.random(1)() === ctx.random(1)())); } }");
    assert_eq!(s.plan(&input()).unwrap().notes[0].en, "true");
}

// ── .d.ts ──

#[test]
fn dts_declares_every_ctx_member() {
    let src = r#"export default {
      plan(ctx) { console.log(Object.keys(ctx).join(",")); },
      transform(b, ctx) { console.log(Object.keys(ctx).join(",")); },
      after(ctx) { console.log(Object.keys(ctx).join(",")); },
    }"#;
    let mut s = sb(src);
    s.plan(&input()).unwrap();
    s.set_output(output_of(&package())).unwrap();
    s.transform(customers_batch()).unwrap();
    s.after().unwrap();
    let logs = s.take_logs();
    assert_eq!(logs.len(), 3);
    for (log, iface) in logs.iter().zip(["PlanContext", "TransformContext", "AfterContext"]) {
        assert!(SANDBOX_DTS.contains(&format!("interface {iface}")), "{iface}");
        for member in log.text.split(',') {
            let declared = SANDBOX_DTS.contains(&format!("  {member}(")) || SANDBOX_DTS.contains(&format!("  readonly {member}:"));
            assert!(declared, "{iface}.{member} is not declared in lumi-sandbox.d.ts");
        }
    }
    for phase in ["plan?(ctx: PlanContext)", "transform?(batch: Batch, ctx: TransformContext)", "after?(ctx: AfterContext)", "begin?(", "end?("] {
        assert!(SANDBOX_DTS.contains(phase), "{phase}");
    }
}

// ── 속도 ──

/// 10만 행(열 6개, 5,000행 묶음)을 가벼운 변환으로 돌려 행/초를 잰다. `cargo test -p lumi-script --test sandbox -- --nocapture throughput`
#[test]
fn throughput_100k_rows() {
    let src = r#"export default { transform(batch, ctx) {
      for (const r of batch.rows) {
        r.email = r.email.toLowerCase();
        r.score = r.score * 2;
        ctx.emit("people", r);
      }
    } }"#;
    let mut s = sb(src);
    let cols: Vec<String> = ["id", "name", "email", "score", "active", "note"].iter().map(|c| c.to_string()).collect();
    s.set_output(OutputSchema { tables: vec![OutputTable { name: "people".into(), columns: cols.clone() }] }).unwrap();
    const TOTAL: usize = 100_000;
    const BATCH: usize = 5_000;
    let mut emitted: Vec<EmittedRow> = Vec::new();
    let mut js_time = Duration::ZERO;
    let started = Instant::now();
    for b in 0..TOTAL / BATCH {
        let rows = (0..BATCH)
            .map(|i| {
                let id = (b * BATCH + i) as i64;
                vec![
                    RowValue::Int(id),
                    RowValue::Text(format!("사람{id}")),
                    RowValue::Text(format!("User{id}@Example.COM")),
                    RowValue::Float(id as f64 / 3.0),
                    RowValue::Bool(id % 2 == 0),
                    if id % 5 == 0 { RowValue::Null } else { RowValue::Text("메모".into()) },
                ]
            })
            .collect();
        let t = Instant::now();
        let out = s.transform(Batch { table: "src".into(), columns: cols.clone(), rows }).unwrap();
        js_time += t.elapsed();
        if b == 0 {
            emitted = out;
        } else {
            assert_eq!(out.len(), BATCH);
        }
    }
    let total = started.elapsed();
    assert_eq!(emitted.len(), BATCH);
    assert_eq!(emitted[7].values[2], Some(txt("user7@example.com")));
    let rate = TOTAL as f64 / js_time.as_secs_f64();
    println!("sandbox throughput: {TOTAL} rows in {:.3}s (transform calls {:.3}s) = {:.0} rows/s", total.as_secs_f64(), js_time.as_secs_f64(), rate);
    assert!(rate > 5_000.0, "too slow: {rate:.0} rows/s");
}
