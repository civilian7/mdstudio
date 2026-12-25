//! PDF 들여오기 전에 문서를 고치는 규칙(9차 H): pdf-extract 0.12.1 의 `make_colorspace`(`src/lib.rs`)가
//! 색 공간 배열 `[/Lab <<…>>]`·`[/CalRGB …]`·`[/CalGray …]` 의 둘째 값을 **간접 참조로 두면** `as_dict().expect(..)` 로 panic 한다
//! (PDF 규격은 참조를 허용한다 — NSGC-2022 PDF 는 `[/Separation /All /Lab 12 0 R …]`·`[/Lab 12 0 R]`).
//! 크레이트를 vendor 하지 않고, 읽기 전에 그 자리의 참조를 같은 사전 값으로 바꾼다(뜻이 같다 — 사전 내용을 그대로 복사).
//!
//! 같은 함수의 다른 panic 자리(`Indexed`·`DeviceN` 대체 공간·모르는 이름)는 크레이트가 색을 쓰지 않는 들여오기에는
//! 영향이 없도록 **쪽 자원의 이름 붙은 색 공간 항목만** 같은 성분 수의 장치 색 공간으로 바꾼다(그림 XObject 의 색 공간 배열은
//! 건드리지 않는다 — 그림은 `pdf_geom` 이 직접 푼다).

use std::collections::{HashMap, HashSet};

use pdf_extract::{Object, ObjectId};

/// 둘째 값이 사전이어야 하는 색 공간 이름.
const DICT_SPACES: &[&[u8]] = &[b"Lab", b"CalRGB", b"CalGray"];

fn is_dict_space(a: &[Object]) -> bool {
    a.first().and_then(|o| o.as_name().ok()).is_some_and(|n| DICT_SPACES.contains(&n))
}

/// 색 공간 배열 안(`[/Lab R]` 자체, 또는 `Separation`·`DeviceN` 의 대체 공간 자리)에 있는 참조 번호를 모은다.
fn collect(o: &Object, out: &mut HashSet<ObjectId>, depth: u8) {
    if depth > 32 {
        return;
    }
    match o {
        Object::Array(a) => {
            if is_dict_space(a)
                && let Some(Object::Reference(r)) = a.get(1)
            {
                out.insert(*r);
            }
            for x in a {
                collect(x, out, depth + 1);
            }
        }
        Object::Dictionary(d) => {
            for (_, v) in d.iter() {
                collect(v, out, depth + 1);
            }
        }
        Object::Stream(s) => {
            for (_, v) in s.dict.iter() {
                collect(v, out, depth + 1);
            }
        }
        _ => {}
    }
}

fn replace(o: &mut Object, dicts: &HashMap<ObjectId, Object>, depth: u8) -> usize {
    if depth > 32 {
        return 0;
    }
    let mut n = 0;
    match o {
        Object::Array(a) => {
            if is_dict_space(a)
                && let Some(Object::Reference(r)) = a.get(1)
                && let Some(d) = dicts.get(r)
            {
                a[1] = d.clone();
                n += 1;
            }
            for x in a.iter_mut() {
                n += replace(x, dicts, depth + 1);
            }
        }
        Object::Dictionary(d) => {
            for (_, v) in d.iter_mut() {
                n += replace(v, dicts, depth + 1);
            }
        }
        Object::Stream(s) => {
            for (_, v) in s.dict.iter_mut() {
                n += replace(v, dicts, depth + 1);
            }
        }
        _ => {}
    }
    n
}

/// 색 공간 배열의 참조 사전을 그 자리에 풀어 넣는다. 바꾼 자리 수를 돌려준다.
pub(crate) fn inline_color_space_dicts(doc: &mut pdf_extract::Document) -> usize {
    let mut refs = HashSet::new();
    for o in doc.objects.values() {
        collect(o, &mut refs, 0);
    }
    if refs.is_empty() {
        return 0;
    }
    // 참조가 사전(또는 사전을 가리키는 참조 한 번)일 때만
    let mut dicts = HashMap::new();
    for r in refs {
        let mut cur = doc.objects.get(&r);
        if let Some(Object::Reference(r2)) = cur {
            cur = doc.objects.get(r2);
        }
        if let Some(d @ Object::Dictionary(_)) = cur {
            dicts.insert(r, d.clone());
        }
    }
    let mut n = 0;
    for o in doc.objects.values_mut() {
        n += replace(o, &dicts, 0);
    }
    n
}

/// pdf-extract 가 이 색 공간 배열을 panic 없이 받는가(`make_colorspace` 규칙 그대로 — 받지 못하면 성분 수를 돌려준다).
fn unsupported_components(doc: &pdf_extract::Document, cs: &Object) -> Option<usize> {
    let deref = |o: &Object| -> Object {
        match o {
            Object::Reference(r) => doc.objects.get(r).cloned().unwrap_or(Object::Null),
            x => x.clone(),
        }
    };
    let cs = deref(cs);
    let Object::Array(a) = &cs else {
        return match cs.as_name() {
            Ok(b"DeviceRGB") | Ok(b"DeviceGray") => None,
            Ok(b"DeviceCMYK") => Some(4),
            Ok(_) => Some(3),
            Err(_) => Some(3),
        };
    };
    let Some(name) = a.first().and_then(|o| o.as_name().ok()) else { return Some(3) };
    let comps_of_alt = |o: &Object| -> Option<usize> {
        match deref(o) {
            Object::Name(n) => match &n[..] {
                b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" => Some(0),
                _ => None,
            },
            Object::Array(b) => match b.first().and_then(|o| o.as_name().ok()) {
                Some(b"ICCBased") => matches!(b.get(1).map(&deref), Some(Object::Stream(_))).then_some(0),
                Some(b"CalGray" | b"CalRGB" | b"Lab") => matches!(b.get(1), Some(Object::Dictionary(_))).then_some(0),
                _ => None,
            },
            _ => None,
        }
    };
    match name {
        b"Separation" => {
            let ok = a.get(1).is_some_and(|o| o.as_name().is_ok()) && a.get(2).and_then(comps_of_alt).is_some() && a.len() >= 4;
            (!ok).then_some(1)
        }
        b"ICCBased" => {
            let ok = matches!(a.get(1).map(&deref), Some(Object::Stream(_)));
            (!ok).then(|| {
                // N 값이 성분 수
                if let Some(Object::Stream(s)) = a.get(1).map(&deref) {
                    s.dict.get(b"N").ok().and_then(|n| n.as_i64().ok()).map_or(3, |n| n.clamp(1, 4) as usize)
                } else {
                    3
                }
            })
        }
        b"CalGray" => (!matches!(a.get(1), Some(Object::Dictionary(_)))).then_some(1),
        b"CalRGB" | b"Lab" => (!matches!(a.get(1), Some(Object::Dictionary(_)))).then_some(3),
        b"Pattern" | b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" | b"DeviceN" => None,
        b"Indexed" => Some(1),
        _ => Some(3),
    }
}

fn device_for(comps: usize) -> Object {
    Object::Name(match comps {
        1 => b"DeviceGray".to_vec(),
        4 => b"DeviceCMYK".to_vec(),
        _ => b"DeviceRGB".to_vec(),
    })
}

/// 자원 사전(`/Resources`)의 `/ColorSpace` 항목 가운데 pdf-extract 가 panic 할 것을 같은 성분 수의 장치 색 공간 이름으로.
/// 자원의 색 공간 사전이 참조라면 그 사전 객체를 고친다(그 사전은 이름 → 색 공간 표일 뿐이라 그림 XObject 의 `/ColorSpace` 배열과 다르다).
pub(crate) fn simplify_resource_color_spaces(doc: &mut pdf_extract::Document) -> usize {
    // 1) 색 공간 표(ColorSpace 사전)가 어디 있는지: 직접 값이면 (자원 담은 객체, 경로), 참조면 그 객체 번호
    let mut tables_by_ref: HashSet<ObjectId> = HashSet::new();
    let mut holders: Vec<ObjectId> = Vec::new();
    for (id, o) in &doc.objects {
        let d = match o {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => continue,
        };
        // 쪽·폼·패턴 등: /Resources 가 직접 사전이거나 이 객체 자체가 자원 사전(참조로 쓰인 자원)
        let res = match d.get(b"Resources") {
            Ok(Object::Dictionary(r)) => Some(r),
            _ => None,
        };
        for r in res.into_iter().chain(std::iter::once(d)) {
            match r.get(b"ColorSpace") {
                Ok(Object::Reference(t)) => {
                    tables_by_ref.insert(*t);
                }
                Ok(Object::Dictionary(_)) => holders.push(*id),
                _ => {}
            }
        }
    }
    let fix_table = |doc: &pdf_extract::Document, t: &pdf_extract::Dictionary| -> Vec<(Vec<u8>, Object)> {
        t.iter().filter_map(|(k, v)| unsupported_components(doc, v).map(|c| (k.clone(), device_for(c)))).collect()
    };
    let mut n = 0;
    for t in tables_by_ref {
        let Some(Object::Dictionary(table)) = doc.objects.get(&t) else { continue };
        let fixes = fix_table(doc, table);
        if let Some(Object::Dictionary(table)) = doc.objects.get_mut(&t) {
            for (k, v) in fixes {
                table.set(k, v);
                n += 1;
            }
        }
    }
    for id in holders {
        let fixes: Vec<(bool, Vec<(Vec<u8>, Object)>)> = {
            let d = match doc.objects.get(&id) {
                Some(Object::Dictionary(d)) => d,
                Some(Object::Stream(s)) => &s.dict,
                _ => continue,
            };
            let mut v = Vec::new();
            if let Ok(Object::Dictionary(r)) = d.get(b"Resources")
                && let Ok(Object::Dictionary(t)) = r.get(b"ColorSpace")
            {
                v.push((true, fix_table(doc, t)));
            }
            if let Ok(Object::Dictionary(t)) = d.get(b"ColorSpace") {
                v.push((false, fix_table(doc, t)));
            }
            v
        };
        let d = match doc.objects.get_mut(&id) {
            Some(Object::Dictionary(d)) => d,
            Some(Object::Stream(s)) => &mut s.dict,
            _ => continue,
        };
        for (in_res, fx) in fixes {
            if fx.is_empty() {
                continue;
            }
            let t = if in_res {
                match d.get_mut(b"Resources") {
                    Ok(Object::Dictionary(r)) => r.get_mut(b"ColorSpace").ok(),
                    _ => None,
                }
            } else {
                d.get_mut(b"ColorSpace").ok()
            };
            // 그림 XObject 자신의 /ColorSpace 는 표가 아니라 배열·이름이다 — 사전일 때만(= 자원 표)
            if let Some(Object::Dictionary(t)) = t {
                for (k, v) in fx {
                    t.set(k, v);
                    n += 1;
                }
            }
        }
    }
    n
}

// ───────────────────────── 칠하기 연산 바꾸기(9차 H) ─────────────────────────
//
// pdf-extract 0.12.1 `process_stream` 은 `S`·`f`/`F` 만 `OutputDev::stroke`/`fill` 로 넘기고 `s`·`f*`·`B`·`B*`·`b`·`b*` 는
// 아무것도 하지 않으며(**경로도 비우지 않아** 다음 `S`/`f` 에 앞 경로가 섞인다), 클립 `W`·`W*` 도 무시한다. kordoc 은 pdf.js 가
// 이것들을 모두 넘겨 받아 괘선·채움 칸(`B`·`f*`)·한컴 칸 클립(`W n`, clip-cells)을 쓴다. 크레이트를 vendor 하지 않고
// **읽기 전에 내용 흐름을 같은 뜻의 연산으로 바꾼다**:
// - `f*` → `f`, `s` → `h S`, `B`/`B*` → `f` + 같은 경로 다시 + `S`, `b`/`b*` → `h f` + 경로 다시 + `h S`.
// - 클립 `W`/`W*` 뒤 `n` → `q /DeviceRGB cs <표지 색> sc f Q` — 수집기가 표지 색 채움을 클립 사각형으로 받는다(`CLIP_MARK`).
//   `q`/`Q` 로 감싸 색 상태는 그대로다. 클립 뒤 바로 칠하면(`W f`) 그 칠하기가 경로를 넘기므로 클립은 따로 내지 않는다.
// - 쪽 내용이 여러 흐름이면 한 흐름으로 합쳐 바꾼다(경로가 흐름 경계를 넘을 수 있다). 폼 XObject 흐름도 같은 규칙.
// - 인라인 그림(`BI`)이 든 흐름은 lopdf 가 다시 쓰지 못해(그림 자료를 객체로 적음) 그대로 둔다. 바꿀 연산이 없으면 손대지 않는다.
// - 폼 XObject 의 `/Matrix` 는 pdf-extract 가 곱하지 않아 내용 앞 `q … cm` 으로 옮긴다(`rewrite_paint_ops` 끝).

/// 클립 사각형 표지 색(DeviceRGB) — 실제 그림에 나올 리 없는 값.
pub(crate) const CLIP_MARK: [f64; 3] = [0.012_345, 0.456_789, 0.890_123];

fn is_path_op(op: &str) -> bool {
    matches!(op, "m" | "l" | "c" | "v" | "y" | "h" | "re")
}

/// 연산 목록을 바꾼다. 바꾼 것이 없으면 `None`.
fn rewrite_ops(ops: Vec<pdf_extract::content::Operation>) -> Option<Vec<pdf_extract::content::Operation>> {
    use pdf_extract::content::Operation;
    if ops.iter().any(|o| o.operator == "BI" || o.operator == "ID") {
        return None;
    }
    let num = |v: f64| Object::Real(v as f32);
    let mut out = Vec::with_capacity(ops.len() + 16);
    let mut path: Vec<Operation> = Vec::new();
    let mut clip = false;
    let mut changed = false;
    for o in ops {
        let op_s = o.operator.clone();
        let op = op_s.as_str();
        if is_path_op(op) {
            path.push(o.clone());
            out.push(o);
            continue;
        }
        match op {
            "W" | "W*" => {
                clip = true;
                changed = true;
                // pdf-extract 는 무시하지만 그대로 두어도 해롭지 않다 — 지워서 흐름을 짧게
                continue;
            }
            "f*" => {
                out.push(Operation::new("f", vec![]));
                changed = true;
            }
            "s" => {
                out.push(Operation::new("h", vec![]));
                out.push(Operation::new("S", vec![]));
                changed = true;
            }
            "B" | "B*" | "b" | "b*" => {
                let close = op.starts_with('b');
                if close {
                    out.push(Operation::new("h", vec![]));
                }
                out.push(Operation::new("f", vec![]));
                out.extend(path.iter().cloned());
                if close {
                    out.push(Operation::new("h", vec![]));
                }
                out.push(Operation::new("S", vec![]));
                changed = true;
            }
            "n" if clip => {
                out.push(Operation::new("q", vec![]));
                out.push(Operation::new("cs", vec![Object::Name(b"DeviceRGB".to_vec())]));
                out.push(Operation::new("sc", CLIP_MARK.iter().map(|v| num(*v)).collect()));
                out.push(Operation::new("f", vec![]));
                out.push(Operation::new("Q", vec![]));
            }
            _ => out.push(o),
        }
        if matches!(op, "S" | "f" | "F" | "f*" | "s" | "B" | "B*" | "b" | "b*" | "n") {
            path.clear();
            clip = false;
        }
    }
    changed.then_some(out)
}

fn rewrite_bytes(data: &[u8]) -> Option<Vec<u8>> {
    let c = pdf_extract::content::Content::decode(data).ok()?;
    let ops = rewrite_ops(c.operations)?;
    pdf_extract::content::Content { operations: ops }.encode().ok()
}

/// 쪽·폼 XObject 내용 흐름의 칠하기·클립 연산을 pdf-extract 가 넘기는 꼴로 바꾼다. 바꾼 흐름 수를 돌려준다.
pub(crate) fn rewrite_paint_ops(doc: &mut pdf_extract::Document) -> usize {
    let mut n = 0;
    // 쪽: 여러 흐름은 하나로 합친다
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for pid in pages {
        let Ok(data) = doc.get_page_content(pid) else { continue };
        let Some(new) = rewrite_bytes(&data) else { continue };
        let sid = doc.add_object(Object::Stream(pdf_extract::Stream::new(pdf_extract::Dictionary::new(), new)));
        if let Some(Object::Dictionary(p)) = doc.objects.get_mut(&pid) {
            p.set("Contents", Object::Reference(sid));
            n += 1;
        }
    }
    // 폼 XObject
    let forms: Vec<ObjectId> = doc
        .objects
        .iter()
        .filter_map(|(id, o)| match o {
            Object::Stream(s) if s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Form") => Some(*id),
            _ => None,
        })
        .collect();
    for id in forms {
        let Some(Object::Stream(s)) = doc.objects.get(&id) else { continue };
        let Ok(data) = s.get_plain_content() else { continue };
        let matrix = form_matrix(s);
        let rewritten = rewrite_bytes(&data);
        if rewritten.is_none() && matrix.is_none() {
            continue;
        }
        let mut body = rewritten.unwrap_or(data);
        // pdf-extract 는 폼 `/Matrix` 를 CTM 에 곱하지 않는다(`Do` 가 같은 상태로 내용만 다시 훑음) — 폼 안 글·괘선이 엉뚱한 자리(음수 x)에
        // 놓였다. 행렬을 내용 앞 `q … cm` 으로 옮기고 `/Matrix` 는 지운다(뜻이 같다 — PDF 는 `Do` 때 Matrix 를 곱한다). 바이트로 잇기라
        // 인라인 그림이 든 흐름도 된다.
        if let Some(m) = matrix {
            let mut b = format!("q {} {} {} {} {} {} cm\n", m[0], m[1], m[2], m[3], m[4], m[5]).into_bytes();
            b.extend_from_slice(&body);
            b.extend_from_slice(b"\nQ");
            body = b;
        }
        if let Some(Object::Stream(s)) = doc.objects.get_mut(&id) {
            s.set_plain_content(body);
            if matrix.is_some() {
                s.dict.remove(b"Matrix");
            }
            n += 1;
        }
    }
    n
}

/// 폼 XObject 의 `/Matrix`(항등이 아니면).
fn form_matrix(s: &pdf_extract::Stream) -> Option<[f64; 6]> {
    let a = s.dict.get(b"Matrix").ok()?.as_array().ok()?;
    let v: Vec<f64> = a.iter().filter_map(|o| o.as_float().ok().map(f64::from).or_else(|| o.as_i64().ok().map(|i| i as f64))).collect();
    let m: [f64; 6] = v.try_into().ok()?;
    let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    (m.iter().zip(identity).any(|(a, b)| (a - b).abs() > 1e-9)).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_extract::{Dictionary, Document};

    fn lab_dict() -> Object {
        let mut d = Dictionary::new();
        d.set("WhitePoint", Object::Array(vec![Object::Real(0.95), Object::Real(1.0), Object::Real(1.09)]));
        d.set("Range", Object::Array(vec![(-100).into(), 100.into(), (-100).into(), 100.into()]));
        Object::Dictionary(d)
    }

    #[test]
    fn lab_reference_is_inlined() {
        let mut doc = Document::with_version("1.5");
        let lab = doc.add_object(lab_dict());
        let mut cs = Dictionary::new();
        cs.set("CS0", Object::Array(vec![Object::Name(b"Lab".to_vec()), Object::Reference(lab)]));
        cs.set(
            "CS1",
            Object::Array(vec![
                Object::Name(b"Separation".to_vec()),
                Object::Name(b"All".to_vec()),
                Object::Array(vec![Object::Name(b"Lab".to_vec()), Object::Reference(lab)]),
                Object::Null,
            ]),
        );
        let mut res = Dictionary::new();
        res.set("ColorSpace", Object::Dictionary(cs));
        let mut page = Dictionary::new();
        page.set("Resources", Object::Dictionary(res));
        let pid = doc.add_object(Object::Dictionary(page));
        assert_eq!(inline_color_space_dicts(&mut doc), 2);
        let Object::Dictionary(p) = &doc.objects[&pid] else { panic!() };
        let t = p.get(b"Resources").unwrap().as_dict().unwrap().get(b"ColorSpace").unwrap().as_dict().unwrap();
        let a = t.get(b"CS0").unwrap().as_array().unwrap();
        assert!(a[1].as_dict().is_ok());
        let alt = t.get(b"CS1").unwrap().as_array().unwrap()[2].as_array().unwrap();
        assert!(alt[1].as_dict().is_ok());
        // 두 번 해도 바뀌지 않는다
        assert_eq!(inline_color_space_dicts(&mut doc), 0);
    }

    #[test]
    fn indexed_resource_space_becomes_device() {
        let mut doc = Document::with_version("1.5");
        let mut cs = Dictionary::new();
        cs.set(
            "CS0",
            Object::Array(vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceRGB".to_vec()), 1.into(), Object::String(vec![0; 6], pdf_extract::StringFormat::Hexadecimal)]),
        );
        cs.set("CS1", Object::Array(vec![Object::Name(b"Lab".to_vec()), lab_dict()]));
        let csid = doc.add_object(Object::Dictionary(cs));
        let mut res = Dictionary::new();
        res.set("ColorSpace", Object::Reference(csid));
        doc.add_object(Object::Dictionary(res));
        assert_eq!(simplify_resource_color_spaces(&mut doc), 1);
        let t = doc.objects[&csid].as_dict().unwrap();
        assert_eq!(t.get(b"CS0").unwrap().as_name().unwrap(), b"DeviceGray");
        assert!(t.get(b"CS1").unwrap().as_array().is_ok());
    }

    fn ops(src: &str) -> Vec<String> {
        let data = rewrite_bytes(src.as_bytes()).unwrap_or_else(|| src.as_bytes().to_vec());
        pdf_extract::content::Content::decode(&data).unwrap().operations.into_iter().map(|o| o.operator).collect()
    }

    #[test]
    fn paint_ops_become_s_and_f() {
        assert_eq!(ops("0 0 m 10 0 l f*"), ["m", "l", "f"]);
        assert_eq!(ops("0 0 10 10 re B"), ["re", "f", "re", "S"]);
        assert_eq!(ops("0 0 m 10 0 l 10 10 l b"), ["m", "l", "l", "h", "f", "m", "l", "l", "h", "S"]);
        assert_eq!(ops("0 0 m 10 0 l s"), ["m", "l", "h", "S"]);
        // 클립 + n → 표지 색 채움, 클립 뒤 바로 칠하기는 그 칠하기만
        assert_eq!(ops("0 0 10 10 re W n 0 0 m 5 5 l S"), ["re", "q", "cs", "sc", "f", "Q", "m", "l", "S"]);
        assert_eq!(ops("0 0 10 10 re W f*"), ["re", "f"]);
        // 바꿀 것 없음 = 그대로
        assert!(rewrite_bytes(b"0 0 m 10 0 l S").is_none());
        // 인라인 그림 = 손대지 않음
        assert!(rewrite_bytes(b"0 0 m 1 1 l f* BI /W 1 /H 1 /CS /G /BPC 8 ID \x00 EI").is_none());
    }

    #[test]
    fn form_matrix_moves_into_content() {
        let mut doc = Document::with_version("1.5");
        let mut d = Dictionary::new();
        d.set("Subtype", Object::Name(b"Form".to_vec()));
        d.set("Matrix", Object::Array(vec![1.into(), 0.into(), 0.into(), 1.into(), 100.into(), 50.into()]));
        let id = doc.add_object(Object::Stream(pdf_extract::Stream::new(d, b"0 0 m 20 0 l S".to_vec())));
        assert_eq!(rewrite_paint_ops(&mut doc), 1);
        let Object::Stream(s) = &doc.objects[&id] else { panic!() };
        assert!(s.dict.get(b"Matrix").is_err());
        let ops: Vec<String> = pdf_extract::content::Content::decode(&s.content).unwrap().operations.into_iter().map(|o| o.operator).collect();
        assert_eq!(ops, ["q", "cm", "m", "l", "S", "Q"]);
    }
}
