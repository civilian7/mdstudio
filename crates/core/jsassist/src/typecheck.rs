//! 가벼운 타입 검사(docs/27 24절 '가벼운 타입 검사'): **같은 파일의 JSDoc 이 붙은 함수**를 부르는 곳의 인자를 점검한다.
//! 진짜 타입 추론이 아니라 JSDoc `@param` 타입과 **인자 자리의 단순한 값 종류**만 견준다(TypeScript 가 아니다).
//!
//! - **개수**(`jsdoc-arg-count`, 정보): 인자가 필수 인자(기본값·`[선택]`·`...나머지` 아님)보다 적거나, 나머지·`arguments` 없이 인자 수보다 많음.
//! - **타입**(`jsdoc-arg-type`, 경고): 인자의 종류가 숫자·문자열·불리언·`null`·배열·객체·함수일 때 `@param` 타입이 받을 수 없는 것
//!   (`{number}`에 `'7'`). 유니온·`?T`·`T=`를 풀어 하나라도 받으면 통과, 모르는 타입 이름(클래스·`Date` …)·`*`·`any`가 하나라도 있으면 점검하지 않는다.
//! - **반환**(`jsdoc-return-type`, 경고): `@returns {T}`가 있는 함수(async·제너레이터 제외)의 `return` 값 종류를 같은 규칙으로 견준다.
//!   `null`·`undefined` 반환은 흔한 관용이라 점검하지 않는다.
//! - **값 종류를 아는 식**([`Cx::lit`]): 리터럴 · **변수**(파일에 선언이 정확히 하나, 초기값이 위 식이고, `let`·`var`면 어디서도 다시 대입하지 않음, 호출보다
//!   앞에서 선언) · **같은 파일 함수 호출 결과**(`@returns {T}`가 한 종류로 정해지거나 몸통 `return`들의 공통 추정) · `!x`·비교(`===`·`<` …)·`typeof`
//!   · `+`(문자열이 끼면 string, 둘 다 number면 number)·`-`·`*`·`/`·`%`(둘 다 number). 깊이 4까지만 따라간다. 모르는 것은 점검하지 않는다.
//! - 전개 인자(2026-11-24): `f(...[1, 2])`와 `f(...xs)`(선언 하나·다시 대입 없음·초기값 배열 리터럴·파일에서 선언과 전개 밖에 쓰이지 않는
//!   변수)는 원소로 펼쳐 수·종류를 본다. 빈 칸·안쪽 전개·그 밖 전개는 모른다.
//! - 건너뛰는 것: 모르는 전개 인자(`f(...load())`), 점·인덱스 호출(`a.f()`), 문서가 없는 함수, 구조 분해 인자, `@param a.b` 하위 속성 줄, 같은 이름 함수가 여럿인 경우(앞의 것).
//!
//! - **같은 파일에서 선언한 타입 이름**: `@typedef {T} 이름`은 `T`로 풀어 견주고(깊이 4), `class 이름`(상속 없음)은 객체만 받는다고 본다
//!   (숫자·문자열·불리언·배열·`null`이면 문제, 함수는 모름). 같은 이름이 둘 이상 선언되면 모르는 이름으로 둔다. `new X()`는 객체(`new Array`·`new Function`은 그 종류,
//!   `new Number/String/Boolean`은 모름).
//! - **속성 접근**: `obj.prop` — `obj`가 선언이 하나인 객체 리터럴 변수이고 어디서도 고치지 않으며(`obj.x = …`·`obj.x++`·`delete obj.x`·`obj[k] = …`)
//!   다른 곳으로 넘기지 않았을 때(인자·대입 오른쪽·`{ obj }`·`obj.method()` 호출 등 속성 읽기 밖의 쓰임이 없음)만, 그 속성 값(전개·메서드·계산된 키가 있으면 모름).
//!   문자열·배열의 `.length`는 number.
//! - **메서드 결과**: 값 종류를 아는 문자열·배열·숫자의 내장 메서드 몇 개(`'a'.toUpperCase()`→string, `xs.join()`→string, `xs.map()`→Array, `s.includes()`→boolean …).
//! - **같은 파일 클래스 인스턴스**([`ClassInfo`]): 받는 쪽이 `new X()`이거나 초기값이 `new X()`인 변수(선언 하나·다시 대입 없음)이고 `X`가 같은 파일의
//!   상속 없는 클래스(선언 하나)일 때
//!   - 속성 `.x`: 필드 `x = 리터럴` 또는 생성자 몸통 맨 위 문장 `this.x = 리터럴`로 정해지고, 클래스 안 `this.x` 대입이 모두 같은 종류의 리터럴이며
//!     (`+=`·`++`·`delete`·리터럴 아닌 값이면 모름) 파일 어디에도 클래스 밖에서 `.x`를 고치지 않을 때(`a.x = …`·`a.x++`·`delete a.x`). 같은 이름 메서드·
//!     게터·세터·정적 필드가 있거나 `obj[k] = …`·`Object.assign`·`defineProperty`가 파일에 있으면 모름. 변수는 속성 읽기·메서드 호출 밖으로 넘기지 않았을 때만.
//!   - 메서드 결과 `.m()`: 정적·게터·세터·async·제너레이터가 아닌 메서드가 그 클래스에 하나뿐이면 같은 파일 함수 호출 결과와 같은 규칙(`@returns {T}` 한 종류,
//!     없으면 `return`들의 공통 추정). 같은 이름 속성 대입이나 클래스 밖 `.m = …`이 있으면 모름.
//!   - **게터** `get x() { return 식; }`: 몸통이 그 한 문장이고 식 종류를 알며, 같은 이름 세터·필드·메서드·`this.x` 대입·클래스 밖 `.x` 고치기가 없으면 속성 `.x`의 종류.
//!   - **생성자 인자**: 생성자 몸통 맨 위 문장 `this.x = p`(`p`는 꾸밈 없는 매개변수, 어디서도 다시 대입하지 않음)이고 파일에서 클래스 이름이
//!     **`new X(…)` 한 번에만** 쓰이며(상속·별명·넘기기 없음) 그 자리 인자가 리터럴이면 그 종류(다른 규칙은 위와 같다).
//!   - **상속**(`class B extends A`, `A`가 같은 파일 클래스, 사슬 깊이 4): 부모의 속성·메서드 결과를 물려받되, 자식이 같은 이름을 다시 정의하면
//!     (메서드 재정의·같은 이름 필드·게터·`this.x` 대입) 그 이름은 모름. 부모가 같은 파일 밖이면 모름.
//!     상속 클래스 이름을 `@param` 타입으로 쓴 것은 여전히 점검하지 않는다.
//!   - **`super.m()`**: 호출을 품은 클래스 선언의 부모가 같은 파일 클래스면 부모 메서드 결과(자식 재정의와 무관). 클래스 식 안은 모름.
//!   - **`super(리터럴)`**: 부모가 `new` 없이 자식 하나의 `extends`로만 쓰이고 그 자식의 `super(…)`가 하나·생성자 몸통의 문장 그대로면 그 인자가 부모 생성자 인자.
//!   - **클래스 식** `const X = class { … };`: 이름 없는 클래스 식이 `const` 변수 하나의 초기값에 바로 있고(괄호·쉼표 식 안이 아님) 상속이 없으며,
//!     파일에서 `X`가 선언 이름과 `new X(…)` 자리에만 쓰일 때(넘기기·별명·`X.prototype …`·`instanceof X`·`{ X }`가 없음) 클래스 선언과 같이 본다
//!     (`@param {X}`는 객체만, 인스턴스 속성·메서드 결과·생성자 인자). 이름 있는 클래스 식(`class Foo { … }`의 안쪽 이름)·`let`/`var`·상속 클래스 식은 예전대로 모른다.
//!
//! 오탐보다 놓침을 택한다: 이름이 여러 번 선언된 변수(다른 범위의 같은 이름)·다시 대입된 변수·위 밖의 속성 접근·메서드 호출 결과는 보지 않는다.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use tree_sitter::Node;

use crate::dts::convert_type;
use crate::jsdoc::{self, FnDoc};
use crate::syntax::{self, node_text};

/// 인자 리터럴의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lit {
    Number,
    String,
    Boolean,
    Null,
    Undefined,
    Array,
    Object,
    Function,
}

impl Lit {
    /// 안내 문구에 쓰는 이름.
    pub fn name(self) -> &'static str {
        match self {
            Lit::Number => "number",
            Lit::String => "string",
            Lit::Boolean => "boolean",
            Lit::Null => "null",
            Lit::Undefined => "undefined",
            Lit::Array => "Array",
            Lit::Object => "Object",
            Lit::Function => "Function",
        }
    }
}

/// 문제 종류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 인자 수: (함수, 필수 수, 최대 수(없으면 제한 없음), 준 수).
    Count { function: String, min: usize, max: Option<usize>, given: usize },
    /// 인자 타입: (함수, 인자 이름, 문서 타입, 준 리터럴).
    Type { function: String, param: String, expected: String, found: Lit },
    /// 반환 타입: (함수, 문서 타입, 돌려주는 종류).
    Return { function: String, expected: String, found: Lit },
}

/// 문제 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub range: Range<usize>,
    pub kind: Kind,
}

fn lit_of(n: Node) -> Option<Lit> {
    Some(match n.kind() {
        "number" => Lit::Number,
        "string" | "template_string" => Lit::String,
        "true" | "false" => Lit::Boolean,
        "null" => Lit::Null,
        "undefined" => Lit::Undefined,
        "array" => Lit::Array,
        "object" => Lit::Object,
        "arrow_function" | "function_expression" | "function" | "generator_function" => Lit::Function,
        "unary_expression" => {
            // -1 → number
            let op = n.child(0)?;
            if matches!(op.kind(), "-" | "+") && n.child(1)?.kind() == "number" {
                Lit::Number
            } else {
                return None;
            }
        }
        "parenthesized_expression" => return lit_of(n.named_child(0)?),
        _ => return None,
    })
}

/// 최상위 `|`로 나눈다(`<>`·`()`·`[]`·`{}` 안은 나누지 않는다).
fn split_union(s: &str) -> Vec<&str> {
    let (mut depth, mut start) = (0i32, 0usize);
    let mut out = Vec::new();
    for (i, c) in s.char_indices() {
        match c {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            '|' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

/// 같은 파일에서 선언한 타입 이름.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TypeName {
    /// `class 이름`(상속 없음): 객체만 받는다.
    Class,
    /// `@typedef {T} 이름`의 `T`(문서 타입 글).
    Typedef(String),
    /// 같은 이름이 둘 이상이거나 상속 클래스: 모른다.
    Unknown,
}

/// 이름 → 선언(빈 표 = 예전과 같이 모르는 이름은 점검 안 함).
type Names = HashMap<String, TypeName>;

/// TS 타입 한 갈래가 리터럴을 받는가. `None` = 모르는 타입(점검하지 않는다).
fn alt_accepts(alt: &str, lit: Lit, names: &Names, depth: usize) -> Option<bool> {
    let a = alt.trim();
    if a.is_empty() {
        return None;
    }
    // 괄호로 감싼 유니온 `(A | B)`는 안쪽을 다시 푼다
    if a.starts_with('(') && a.ends_with(')') && !a.contains("=>") {
        return union_accepts(&a[1..a.len() - 1], lit, names, depth);
    }
    match names.get(a) {
        Some(TypeName::Class) => {
            return match lit {
                Lit::Object => Some(true),
                Lit::Function => None,
                _ => Some(false),
            };
        }
        Some(TypeName::Typedef(t)) if depth < DEPTH => return accepts_in(t, lit, names, depth + 1),
        Some(_) => return None,
        None => {}
    }
    match a {
        "any" | "unknown" => None,
        "number" => Some(lit == Lit::Number),
        "string" => Some(lit == Lit::String),
        "boolean" => Some(lit == Lit::Boolean),
        "null" => Some(lit == Lit::Null),
        "undefined" | "void" => Some(matches!(lit, Lit::Undefined | Lit::Null)),
        "object" | "Object" => Some(matches!(lit, Lit::Object | Lit::Array | Lit::Function)),
        "Function" => Some(lit == Lit::Function),
        "Array" => Some(lit == Lit::Array),
        _ if a.ends_with("[]") || a.starts_with("Array<") || a.starts_with("readonly ") => Some(lit == Lit::Array),
        _ if a.starts_with("Record<") || a.starts_with('{') => Some(matches!(lit, Lit::Object | Lit::Array)),
        _ if a.contains("=>") => Some(lit == Lit::Function),
        // 리터럴 타입 `'a'`·`1`·`true`
        _ if a.starts_with('\'') || a.starts_with('"') => Some(lit == Lit::String),
        _ if a.parse::<f64>().is_ok() => Some(lit == Lit::Number),
        _ => None,
    }
}

/// 유니온 전체가 리터럴을 받는가. 모르는 갈래가 하나라도 있으면 `None`.
fn union_accepts(ts: &str, lit: Lit, names: &Names, depth: usize) -> Option<bool> {
    let mut any_unknown = false;
    let mut ok = false;
    for alt in split_union(ts) {
        match alt_accepts(alt, lit, names, depth) {
            Some(true) => ok = true,
            Some(false) => {}
            None => any_unknown = true,
        }
    }
    if ok {
        Some(true)
    } else if any_unknown {
        None
    } else {
        Some(false)
    }
}

/// JSDoc 타입 글이 리터럴을 받는가(`None` = 점검하지 않는다).
pub fn accepts(doc_type: &str, lit: Lit) -> Option<bool> {
    accepts_in(doc_type, lit, &Names::new(), 0)
}

fn accepts_in(doc_type: &str, lit: Lit, names: &Names, depth: usize) -> Option<bool> {
    let known: HashSet<String> = names.keys().cloned().collect();
    let c = convert_type(doc_type, &known);
    // `any`로 대신한 갈래(알 수 없는 이름)가 있으면 점검하지 않는다
    if !c.fallbacks.is_empty() {
        return None;
    }
    union_accepts(&c.ty, lit, names, depth)
}

/// 한 종류로 정해지는 JSDoc 타입(`number`·`string[]` …)의 값 종류. 유니온·모르는 이름은 `None`.
fn single_lit(doc_type: &str, names: &Names, depth: usize) -> Option<Lit> {
    let known: HashSet<String> = names.keys().cloned().collect();
    let c = convert_type(doc_type, &known);
    if !c.fallbacks.is_empty() {
        return None;
    }
    let alts = split_union(c.ty.trim());
    let mut found: Option<Lit> = None;
    for alt in alts {
        let a = alt.trim();
        let lit = match names.get(a) {
            Some(TypeName::Class) => Lit::Object,
            Some(TypeName::Typedef(t)) if depth < DEPTH => single_lit(t, names, depth + 1)?,
            Some(_) => return None,
            None => match a {
            "number" => Lit::Number,
            "string" => Lit::String,
            "boolean" => Lit::Boolean,
            "Function" => Lit::Function,
            "Array" => Lit::Array,
            "object" | "Object" => Lit::Object,
            _ if a.ends_with("[]") || a.starts_with("Array<") => Lit::Array,
            _ if a.contains("=>") => Lit::Function,
            _ if a.starts_with('{') || a.starts_with("Record<") => Lit::Object,
            _ => return None,
            },
        };
        match found {
            None => found = Some(lit),
            Some(f) if f == lit => {}
            Some(_) => return None,
        }
    }
    found
}

/// 추정 반환 타입 이름(`jsdoc::expr_type`의 이름)의 값 종류.
fn lit_from_name(name: &str) -> Option<Lit> {
    Some(match name {
        "number" => Lit::Number,
        "string" => Lit::String,
        "boolean" => Lit::Boolean,
        "Array" => Lit::Array,
        "Object" => Lit::Object,
        "Function" => Lit::Function,
        _ => return None,
    })
}

/// 식 종류를 따라가는 깊이 한도(변수 → 변수 → 호출 …).
const DEPTH: usize = 4;

/// 같은 파일 클래스(선언 하나, 상속은 같은 파일 부모만)에서 알아낸 인스턴스 속성·메서드 결과 종류(`None` = 모름).
#[derive(Default, Clone)]
struct ClassInfo {
    props: HashMap<String, Option<Lit>>,
    methods: HashMap<String, Option<Lit>>,
}

/// 멤버 대입 한 곳(`a.x = …`·`a.x += …`·`a.x++`·`delete a.x`).
struct MemberWrite {
    /// 대상이 `this`인가.
    this: bool,
    prop: String,
    at: usize,
    /// 생성자 몸통 맨 위 문장인가(`this.x = …;`).
    ctor_top: bool,
    /// 평범한 `=`의 오른쪽이 리터럴이면 그 종류(그 밖 = `None`).
    lit: Option<Lit>,
    /// 평범한 `=`의 오른쪽이 이름 하나면 그 이름(생성자 인자 `this.x = p`).
    rhs_ident: Option<String>,
}

/// 이름 하나의 선언 한 곳.
struct Binding<'t> {
    /// 변수 선언이면 (`const`인가, 초기값). 매개변수·함수·클래스 이름 등은 `None`.
    var: Option<(bool, Option<Node<'t>>, usize)>,
}

/// 파일 하나를 훑어 만든 점검 바탕.
struct Cx<'a, 't> {
    text: &'a str,
    /// 이름 → 선언들(변수·매개변수·함수·클래스·가져오기 …).
    bindings: HashMap<String, Vec<Binding<'t>>>,
    /// 다시 대입되는 이름(`x = …`·`x += …`·`x++`).
    assigned: HashSet<String>,
    /// 이름 → 함수(문서가 없어도).
    fns: HashMap<String, jsdoc::FnDoc>,
    /// 같은 파일에서 선언한 타입 이름(typedef·클래스).
    names: Names,
    /// 속성 읽기(`x.p`) 밖에서 쓰인 이름(인자·대입 오른쪽·`{ x }`·`x.m()` …): 객체 속성을 따라가지 않는다.
    escaped: HashSet<String>,
    /// 속성 읽기·메서드 호출(`x.p`·`x.m()`) 밖에서 쓰인 이름: 클래스 인스턴스 속성을 따라가지 않는다.
    passed: HashSet<String>,
    /// 멤버 대입들.
    member_writes: Vec<MemberWrite>,
    /// 계산된 멤버 대입(`a[k] = …`)·`Object.assign`·`defineProperty`가 있다: 인스턴스 속성을 따라가지 않는다.
    dynamic_writes: bool,
    /// 클래스 선언 노드들(상속 포함).
    class_nodes: Vec<Node<'t>>,
    /// 이름 → 파일 안 `identifier` 쓰임 수(선언 이름 포함).
    ident_uses: HashMap<String, usize>,
    /// 클래스 이름 → `new 이름(…)` 식들.
    news: HashMap<String, Vec<Node<'t>>>,
    /// `@typedef` 이름.
    typedefs: HashSet<String>,
    /// 클래스 이름 → 인스턴스 정보(선언이 하나인 상속 없는 클래스만).
    classes: HashMap<String, ClassInfo>,
    /// 함수 이름 글자 시작 → 함수(메서드 결과에 쓴다).
    fn_at: HashMap<usize, jsdoc::FnDoc>,
    /// 부모 생성자 호출 `super(…)` 식들.
    super_calls: Vec<Node<'t>>,
    /// `const X = class { … }` 후보(이름, 클래스 식 노드). 훑기가 끝난 뒤 쓰임 수로 거른다.
    class_exprs: Vec<(String, Node<'t>)>,
}

/// `const X = class { … }`(이름 없음·상속 없음, `const` 선언자의 초기값 그 자체)이면 `X`.
fn class_expr_name(node: Node<'_>, text: &str) -> Option<String> {
    if node.kind() != "class" || node.child_by_field_name("name").is_some() {
        return None;
    }
    let mut c = node.walk();
    if node.children(&mut c).any(|ch| ch.kind() == "class_heritage") {
        return None;
    }
    let d = node.parent().filter(|d| d.kind() == "variable_declarator")?;
    if d.child_by_field_name("value") != Some(node) {
        return None;
    }
    let name = d.child_by_field_name("name").filter(|n| n.kind() == "identifier")?;
    d.parent().filter(|p| p.kind() == "lexical_declaration" && node_text(*p, text).trim_start().starts_with("const"))?;
    Some(node_text(name, text).to_string())
}

fn pattern_names<'t>(n: Node<'t>, text: &str, out: &mut Vec<String>) {
    match n.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => out.push(node_text(n, text).to_string()),
        "assignment_pattern" | "object_assignment_pattern" => {
            if let Some(l) = n.child_by_field_name("left") {
                pattern_names(l, text, out);
            }
        }
        "pair_pattern" => {
            if let Some(v) = n.child_by_field_name("value") {
                pattern_names(v, text, out);
            }
        }
        _ => {
            let mut c = n.walk();
            for ch in n.named_children(&mut c) {
                pattern_names(ch, text, out);
            }
        }
    }
}

impl<'a, 't> Cx<'a, 't> {
    fn build(root: Node<'t>, text: &'a str) -> Self {
        let mut cx = Cx {
            text,
            bindings: HashMap::new(),
            assigned: HashSet::new(),
            fns: HashMap::new(),
            names: Names::new(),
            escaped: HashSet::new(),
            passed: HashSet::new(),
            member_writes: Vec::new(),
            dynamic_writes: text.contains("Object.assign") || text.contains("defineProperty") || text.contains("setPrototypeOf"),
            class_nodes: Vec::new(),
            ident_uses: HashMap::new(),
            news: HashMap::new(),
            typedefs: HashSet::new(),
            classes: HashMap::new(),
            fn_at: HashMap::new(),
            super_calls: Vec::new(),
            class_exprs: Vec::new(),
        };
        for f in jsdoc::function_docs(text) {
            cx.fn_at.insert(f.info.name_range.start, f.clone());
            cx.fns.entry(f.info.name.clone()).or_insert(f);
        }
        for (name, ty) in crate::dts::typedefs_all(text) {
            cx.typedefs.insert(name.clone());
            cx.add_name(name, TypeName::Typedef(ty));
        }
        cx.walk(root);
        // 클래스 식: 선언 이름 + `new X(…)` 밖의 쓰임이 없을 때만 클래스 선언과 같이(넘기거나 고칠 수 있으면 모름)
        for (name, node) in std::mem::take(&mut cx.class_exprs) {
            let news = cx.news.get(&name).map_or(0, Vec::len);
            if cx.ident_uses.get(&name).copied() != Some(1 + news) || cx.typedefs.contains(&name) {
                continue;
            }
            cx.add_name(name, TypeName::Class);
            cx.class_nodes.push(node);
        }
        cx.build_classes();
        cx
    }

    /// 클래스 노드의 이름(선언 = 자기 이름, 클래스 식 = 묶인 `const` 변수 이름).
    fn class_name(&self, node: Node<'t>) -> Option<String> {
        match node.kind() {
            "class" => class_expr_name(node, self.text),
            _ => node.child_by_field_name("name").map(|n| node_text(n, self.text).to_string()),
        }
    }

    /// 멤버 대입 하나를 적는다(`target`은 대입·증감·delete 의 대상 식).
    fn note_member_write(&mut self, target: Node<'t>, lit: Option<Lit>, rhs_ident: Option<String>) {
        match target.kind() {
            "member_expression" => {
                let Some(prop) = target.child_by_field_name("property") else { return };
                let this = target.child_by_field_name("object").is_some_and(|o| o.kind() == "this");
                // 생성자 몸통 맨 위 문장: 대입 → 식 문장 → 문장 묶음 → 메서드(constructor)
                let stmt = target.parent().and_then(|a| a.parent()).filter(|e| e.kind() == "expression_statement");
                let ctor_top = this
                    && stmt.and_then(|e| e.parent()).filter(|b| b.kind() == "statement_block").and_then(|b| b.parent()).is_some_and(|m| {
                        m.kind() == "method_definition" && m.child_by_field_name("name").is_some_and(|n| node_text(n, self.text) == "constructor")
                    });
                self.member_writes.push(MemberWrite { this, prop: node_text(prop, self.text).to_string(), at: target.start_byte(), ctor_top, lit, rhs_ident });
            }
            "subscript_expression" => self.dynamic_writes = true,
            "parenthesized_expression" => {
                if let Some(i) = target.named_child(0) {
                    self.note_member_write(i, lit, rhs_ident);
                }
            }
            _ => {}
        }
    }

    /// 클래스마다 인스턴스 속성·메서드 결과 종류를 정한다(규칙은 모듈 문서). 먼저 클래스마다 자기 것(own)을 만들고, 상속은 부모 것을 물려받아 합친다.
    fn build_classes(&mut self) {
        // 이름 → (자기 정보, 자기가 정의·대입한 이름들, 부모: None = 상속 없음 / Some(None) = 따라갈 수 없는 부모 / Some(Some(이름)))
        let mut own: HashMap<String, (ClassInfo, HashSet<String>, Option<Option<String>>)> = HashMap::new();
        let mut count: HashMap<String, usize> = HashMap::new();
        for node in &self.class_nodes {
            if let Some(n) = self.class_name(*node) {
                *count.entry(n).or_default() += 1;
            }
        }
        for node in self.class_nodes.clone() {
            let Some(name) = self.class_name(node) else { continue };
            // 선언이 하나(같은 이름 클래스·변수·함수·typedef 없음)인 클래스만
            if count.get(&name) != Some(&1) || self.typedefs.contains(&name) || self.bindings.get(&name).is_none_or(|b| b.len() != 1) {
                continue;
            }
            let parent = {
                let mut c = node.walk();
                node.children(&mut c).find(|ch| ch.kind() == "class_heritage").map(|h| {
                    let mut hc = h.walk();
                    let e: Vec<Node> = h.named_children(&mut hc).filter(|x| x.kind() != "comment").collect();
                    match e.as_slice() {
                        [id] if id.kind() == "identifier" => Some(node_text(*id, self.text).to_string()),
                        _ => None,
                    }
                })
            };
            let Some((info, touched)) = self.own_class_info(node, &name) else { continue };
            own.insert(name, (info, touched, parent));
        }
        let mut out = HashMap::new();
        for name in own.keys() {
            if let Some(info) = Self::merged_info(&own, name, 0) {
                out.insert(name.clone(), info);
            }
        }
        self.classes = out;
    }

    /// 상속을 따라 합친 정보(부모를 따라갈 수 없거나 사슬이 깊이 4를 넘으면 `None`).
    fn merged_info(own: &HashMap<String, (ClassInfo, HashSet<String>, Option<Option<String>>)>, name: &str, depth: usize) -> Option<ClassInfo> {
        if depth > DEPTH {
            return None;
        }
        let (info, touched, parent) = own.get(name)?;
        let parent = match parent {
            None => return Some(info.clone()),
            Some(None) => return None,
            Some(Some(p)) => p,
        };
        let base = Self::merged_info(own, parent, depth + 1)?;
        let mut merged = ClassInfo::default();
        // 부모 것: 자식이 같은 이름을 건드렸으면(재정의·필드·게터·`this.x` 대입) 모름
        for (k, v) in &base.props {
            merged.props.insert(k.clone(), if touched.contains(k) { None } else { *v });
        }
        for (k, v) in &base.methods {
            merged.methods.insert(k.clone(), if touched.contains(k) { None } else { *v });
        }
        // 자식 것: 부모에 같은 이름(속성↔메서드)이 있으면 모름
        for (k, v) in &info.props {
            if !merged.props.contains_key(k) {
                merged.props.insert(k.clone(), if base.methods.contains_key(k) { None } else { *v });
            }
        }
        for (k, v) in &info.methods {
            if !merged.methods.contains_key(k) {
                merged.methods.insert(k.clone(), if base.props.contains_key(k) { None } else { *v });
            }
        }
        Some(merged)
    }

    /// 클래스 하나의 자기 속성·메서드 결과 종류와 자기가 정의·대입한 이름들.
    fn own_class_info(&self, node: Node<'t>, name: &str) -> Option<(ClassInfo, HashSet<String>)> {
        let body = node.child_by_field_name("body")?;
        let range = node.byte_range();
        let mut info = ClassInfo::default();
        let mut touched: HashSet<String> = HashSet::new();
        // 속성 이름 → (필드·생성자 맨 위 정의가 있나, 종류들), 메서드 이름 → (보통 메서드인가)들, 속성으로 쓸 수 없는 이름, 게터 → 종류들, 세터 이름
        let mut defs: HashMap<String, (bool, Vec<Option<Lit>>)> = HashMap::new();
        let mut methods: HashMap<String, Vec<Option<Node<'t>>>> = HashMap::new();
        let mut blocked: HashSet<String> = HashSet::new();
        let mut getters: HashMap<String, Vec<Option<Lit>>> = HashMap::new();
        let mut setters: HashSet<String> = HashSet::new();
        let mut ctor_params: Option<Vec<Option<String>>> = None;
        let mut c = body.walk();
        for m in body.named_children(&mut c) {
            let mut mc = m.walk();
            let words: Vec<&str> = m.children(&mut mc).map(|ch| node_text(ch, self.text)).collect();
            let is_static = words.first() == Some(&"static");
            match m.kind() {
                "method_definition" => {
                    let Some(n) = m.child_by_field_name("name") else { continue };
                    let mname = node_text(n, self.text).to_string();
                    if mname == "constructor" {
                        // 꾸밈 없는 매개변수 이름들(기본값·나머지·구조 분해는 None)
                        ctor_params = m.child_by_field_name("parameters").map(|ps| {
                            let mut pc = ps.walk();
                            ps.named_children(&mut pc)
                                .filter(|x| x.kind() != "comment")
                                .map(|x| (x.kind() == "identifier").then(|| node_text(x, self.text).to_string()))
                                .collect()
                        });
                        continue;
                    }
                    touched.insert(mname.clone());
                    let plain_name = n.kind() == "property_identifier" && !is_static;
                    if plain_name && words.contains(&"get") && !words.iter().any(|w| matches!(*w, "async" | "*")) {
                        getters.entry(mname.clone()).or_default().push(self.getter_lit(m));
                        continue;
                    }
                    if plain_name && words.contains(&"set") {
                        setters.insert(mname.clone());
                    }
                    blocked.insert(mname.clone());
                    let plain = plain_name && !words.iter().any(|w| matches!(*w, "get" | "set" | "async" | "*"));
                    methods.entry(mname).or_default().push(plain.then_some(m));
                }
                "field_definition" => {
                    let Some(n) = m.child_by_field_name("property") else { continue };
                    let fname = node_text(n, self.text).to_string();
                    touched.insert(fname.clone());
                    if is_static || n.kind() != "property_identifier" {
                        blocked.insert(fname);
                        continue;
                    }
                    let lit = m.child_by_field_name("value").and_then(lit_of);
                    let e = defs.entry(fname).or_insert((false, Vec::new()));
                    e.0 = true;
                    e.1.push(lit);
                }
                _ => {}
            }
        }
        // 생성자 인자: 클래스 이름이 파일에서 `new X(…)` 한 번에만 쓰였을 때 그 인자 리터럴들
        // 또는 `new` 없이 자식 클래스 하나의 `extends X`로만 쓰였고 그 자식 생성자 맨 위 문장이 `super(…)` 하나일 때 그 인자들
        let ctor_args: Option<Vec<Option<Lit>>> = (|| {
            let params = ctor_params.as_ref()?;
            if self.ident_uses.get(name).copied() != Some(2) {
                return None; // 선언 이름 + (new 한 번 | extends 한 번) 밖의 쓰임(별명·넘기기·여러 번)
            }
            let call = match self.news.get(name).map(Vec::as_slice) {
                Some([call]) => *call,
                None | Some([]) => self.only_super_call_of(name)?,
                _ => return None,
            };
            let args = call.child_by_field_name("arguments")?;
            let mut ac = args.walk();
            let list: Vec<Node> = args.named_children(&mut ac).filter(|x| x.kind() != "comment").collect();
            if list.iter().any(|x| x.kind() == "spread_element") {
                return None;
            }
            Some((0..params.len()).map(|i| list.get(i).and_then(|a| lit_of(*a))).collect())
        })();
        for w in &self.member_writes {
            if w.this && range.contains(&w.at) {
                touched.insert(w.prop.clone());
                let mut lit = w.lit;
                if lit.is_none()
                    && w.ctor_top
                    && let (Some(p), Some(params), Some(args)) = (&w.rhs_ident, &ctor_params, &ctor_args)
                    && !self.assigned.contains(p)
                    && let Some(ix) = params.iter().position(|q| q.as_deref() == Some(p.as_str()))
                    && params.iter().filter(|q| q.as_deref() == Some(p.as_str())).count() == 1
                {
                    lit = args[ix];
                }
                let e = defs.entry(w.prop.clone()).or_insert((false, Vec::new()));
                e.0 |= w.ctor_top;
                e.1.push(lit);
            }
        }
        // 클래스 밖에서 고치는 속성 이름(무엇의 속성이든)
        let outside: HashSet<&str> = self.member_writes.iter().filter(|w| !range.contains(&w.at)).map(|w| w.prop.as_str()).collect();
        let same = |lits: &[Option<Lit>]| match lits.split_first() {
            Some((Some(first), rest)) if rest.iter().all(|l| *l == Some(*first)) => Some(*first),
            _ => None,
        };
        for (pname, (defined, lits)) in defs {
            let kind = if !defined
                || self.dynamic_writes
                || blocked.contains(&pname)
                || getters.contains_key(&pname)
                || outside.contains(pname.as_str())
            {
                None
            } else {
                same(&lits)
            };
            info.props.insert(pname, kind);
        }
        for (gname, lits) in getters {
            if info.props.contains_key(&gname) {
                continue;
            }
            let kind = if self.dynamic_writes || blocked.contains(&gname) || setters.contains(&gname) || outside.contains(gname.as_str()) || lits.len() != 1 {
                None
            } else {
                same(&lits)
            };
            info.props.insert(gname, kind);
        }
        for (mname, nodes) in methods {
            let kind = match nodes.as_slice() {
                [Some(m)] if !info.props.contains_key(&mname) && !outside.contains(mname.as_str()) => m
                    .child_by_field_name("name")
                    .and_then(|n| self.fn_at.get(&n.start_byte()))
                    .filter(|fd| !fd.info.is_async)
                    .and_then(|fd| self.fn_doc_lit(fd)),
                _ => None,
            };
            info.methods.insert(mname, kind);
        }
        Some((info, touched))
    }

    /// 클래스 선언 `node`의 부모 이름(`extends 이름`이 꾸밈 없는 이름일 때).
    fn parent_name(&self, node: Node<'t>) -> Option<String> {
        let mut c = node.walk();
        let h = node.children(&mut c).find(|ch| ch.kind() == "class_heritage")?;
        let mut hc = h.walk();
        let e: Vec<Node> = h.named_children(&mut hc).filter(|x| x.kind() != "comment").collect();
        match e.as_slice() {
            [id] if id.kind() == "identifier" => Some(node_text(*id, self.text).to_string()),
            _ => None,
        }
    }

    /// 노드를 품은 가장 안쪽 클래스(선언이 아니라 클래스 식이면 `None`).
    fn enclosing_class(&self, n: Node<'t>) -> Option<Node<'t>> {
        let mut cur = n.parent();
        while let Some(p) = cur {
            match p.kind() {
                "class_declaration" => return Some(p),
                "class" => return None,
                _ => cur = p.parent(),
            }
        }
        None
    }

    /// 부모 `parent`를 `extends`하는 같은 파일 클래스가 하나이고, 그 생성자 몸통 맨 위 문장이 `super(…)`이며 그 클래스 안 `super(…)`가 그것 하나면 그 호출.
    fn only_super_call_of(&self, parent: &str) -> Option<Node<'t>> {
        let children: Vec<Node<'t>> = self.class_nodes.iter().copied().filter(|c| self.parent_name(*c).as_deref() == Some(parent)).collect();
        let [child] = children.as_slice() else { return None };
        let range = child.byte_range();
        let calls: Vec<Node<'t>> = self.super_calls.iter().copied().filter(|c| range.contains(&c.start_byte())).collect();
        let [call] = calls.as_slice() else { return None };
        // 호출 → 식 문장 → 문장 묶음 → constructor 메서드 → 이 클래스(조건·안쪽 함수 안이 아님)
        let stmt = call.parent().filter(|e| e.kind() == "expression_statement")?;
        let ctor = stmt.parent().filter(|b| b.kind() == "statement_block").and_then(|b| b.parent())?;
        let is_ctor = ctor.kind() == "method_definition" && ctor.child_by_field_name("name").is_some_and(|n| node_text(n, self.text) == "constructor");
        (is_ctor && self.enclosing_class(ctor) == Some(*child)).then_some(*call)
    }

    /// `super.m()`: 둘레 클래스의 부모(같은 파일 클래스)의 메서드 결과 종류. 자식이 `m`을 다시 정의해도 `super.m()`은 부모 것이다.
    fn super_method_lit(&self, call: Node<'t>) -> Option<Lit> {
        let f = call.child_by_field_name("function").filter(|f| f.kind() == "member_expression")?;
        f.child_by_field_name("object").filter(|o| o.kind() == "super")?;
        let prop = f.child_by_field_name("property").filter(|p| p.kind() == "property_identifier")?;
        let class = self.enclosing_class(call)?;
        let parent = self.parent_name(class)?;
        *self.classes.get(&parent)?.methods.get(node_text(prop, self.text))?
    }

    /// 게터 `get x() { return 식; }`의 값 종류(몸통이 return 한 문장일 때만).
    fn getter_lit(&self, m: Node<'t>) -> Option<Lit> {
        let body = m.child_by_field_name("body")?;
        let mut c = body.walk();
        let stmts: Vec<Node> = body.named_children(&mut c).filter(|x| x.kind() != "comment").collect();
        let [ret] = stmts.as_slice() else { return None };
        if ret.kind() != "return_statement" {
            return None;
        }
        let mut rc = ret.walk();
        let v = ret.named_children(&mut rc).find(|x| x.kind() != "comment")?;
        self.lit(v, 1)
    }

    /// 함수 하나의 결과 종류: `@returns {T}`가 한 종류면 그것, 없으면 몸통 `return`들의 공통 추정.
    fn fn_doc_lit(&self, fd: &jsdoc::FnDoc) -> Option<Lit> {
        if let Some((Some(ty), _)) = fd.doc.as_ref().and_then(|d| d.returns.as_ref()) {
            return single_lit(ty, &self.names, 0);
        }
        fd.info.return_type.as_deref().and_then(lit_from_name)
    }

    /// 식 `n`이 같은 파일 클래스의 인스턴스면 그 클래스 정보. `props` = 속성을 읽으려 함(변수가 밖으로 넘어갔으면 모름).
    fn instance_of(&self, n: Node<'t>, props: bool, depth: usize) -> Option<&ClassInfo> {
        if depth >= DEPTH {
            return None;
        }
        match n.kind() {
            "new_expression" => {
                let c = n.child_by_field_name("constructor").filter(|c| c.kind() == "identifier")?;
                self.classes.get(node_text(c, self.text))
            }
            "parenthesized_expression" => self.instance_of(n.named_child(0)?, props, depth + 1),
            "identifier" => {
                let name = node_text(n, self.text);
                if props && self.passed.contains(name) {
                    return None;
                }
                let [b] = self.bindings.get(name)?.as_slice() else { return None };
                let (konst, init, end) = b.var.as_ref()?;
                if *end > n.start_byte() || (!*konst && self.assigned.contains(name)) {
                    return None;
                }
                self.instance_of((*init)?, props, depth + 1)
            }
            _ => None,
        }
    }

    /// `obj.m()`: 같은 파일 클래스 인스턴스의 메서드 결과 종류.
    fn class_method_lit(&self, call: Node<'t>, depth: usize) -> Option<Lit> {
        let f = call.child_by_field_name("function").filter(|f| f.kind() == "member_expression")?;
        let prop = f.child_by_field_name("property").filter(|p| p.kind() == "property_identifier")?;
        let ci = self.instance_of(f.child_by_field_name("object")?, false, depth + 1)?;
        *ci.methods.get(node_text(prop, self.text))?
    }

    /// 타입 이름 하나를 더한다. 이미 있으면(같은 이름 둘) 모르는 이름이 된다.
    fn add_name(&mut self, name: String, kind: TypeName) {
        use std::collections::hash_map::Entry;
        match self.names.entry(name) {
            Entry::Occupied(mut e) => {
                e.insert(TypeName::Unknown);
            }
            Entry::Vacant(e) => {
                e.insert(kind);
            }
        }
    }

    fn other(&mut self, n: Node<'t>) {
        let mut names = Vec::new();
        pattern_names(n, self.text, &mut names);
        for name in names {
            self.bindings.entry(name).or_default().push(Binding { var: None });
        }
    }

    fn walk(&mut self, n: Node<'t>) {
        match n.kind() {
            "variable_declarator" => {
                let konst = n.parent().is_some_and(|p| p.kind() == "lexical_declaration" && node_text(p, self.text).trim_start().starts_with("const"));
                if let Some(name) = n.child_by_field_name("name") {
                    if name.kind() == "identifier" {
                        let id = node_text(name, self.text).to_string();
                        let end = n.end_byte();
                        self.bindings.entry(id).or_default().push(Binding { var: Some((konst, n.child_by_field_name("value"), end)) });
                    } else {
                        self.other(name);
                    }
                }
            }
            "formal_parameters" => self.other(n),
            "function_declaration" | "generator_function_declaration" => {
                if let Some(name) = n.child_by_field_name("name") {
                    self.other(name);
                }
            }
            "class_declaration" => {
                if let Some(name) = n.child_by_field_name("name") {
                    self.other(name);
                    // 상속 클래스는 무엇을 받는지 모른다
                    let mut c = n.walk();
                    let extends = n.children(&mut c).any(|ch| ch.kind() == "class_heritage");
                    self.add_name(node_text(name, self.text).to_string(), if extends { TypeName::Unknown } else { TypeName::Class });
                    self.class_nodes.push(n);
                }
            }
            "new_expression" => {
                if let Some(c) = n.child_by_field_name("constructor").filter(|c| c.kind() == "identifier") {
                    self.news.entry(node_text(c, self.text).to_string()).or_default().push(n);
                }
            }
            "class" => {
                if let Some(name) = class_expr_name(n, self.text) {
                    self.class_exprs.push((name, n));
                }
            }
            "call_expression" if n.child_by_field_name("function").is_some_and(|f| f.kind() == "super") => self.super_calls.push(n),
            "identifier" => {
                *self.ident_uses.entry(node_text(n, self.text).to_string()).or_default() += 1;
                // 속성 읽기의 대상(`x.p`, 메서드 호출 `x.m()`은 빼고)·선언 이름이 아닌 쓰임 = 밖으로 넘김
                let p = n.parent();
                let member_read = p.is_some_and(|p| {
                    p.kind() == "member_expression"
                        && p.child_by_field_name("object") == Some(n)
                        && !p.parent().is_some_and(|g| g.kind() == "call_expression" && g.child_by_field_name("function") == Some(p))
                });
                let decl = p.is_some_and(|p| p.kind() == "variable_declarator" && p.child_by_field_name("name") == Some(n));
                let method_recv = p.is_some_and(|p| {
                    p.kind() == "member_expression"
                        && p.child_by_field_name("object") == Some(n)
                        && p.parent().is_some_and(|g| g.kind() == "call_expression" && g.child_by_field_name("function") == Some(p))
                });
                if !member_read && !decl {
                    self.escaped.insert(node_text(n, self.text).to_string());
                    if !method_recv {
                        self.passed.insert(node_text(n, self.text).to_string());
                    }
                }
            }
            "shorthand_property_identifier" => {
                // `{ X }`도 이름 쓰임(클래스 이름이 넘어가면 클래스·생성자 인자를 따라가지 않는다)
                *self.ident_uses.entry(node_text(n, self.text).to_string()).or_default() += 1;
                self.escaped.insert(node_text(n, self.text).to_string());
                self.passed.insert(node_text(n, self.text).to_string());
            }
            "function_expression" | "function" | "generator_function" => {
                if let Some(name) = n.child_by_field_name("name") {
                    self.other(name);
                }
            }
            "arrow_function" => {
                if let Some(p) = n.child_by_field_name("parameter") {
                    self.other(p);
                }
            }
            "catch_clause" => {
                if let Some(p) = n.child_by_field_name("parameter") {
                    self.other(p);
                }
            }
            "for_in_statement" => {
                if let Some(l) = n.child_by_field_name("left") {
                    self.other(l);
                }
            }
            "import_specifier" | "namespace_import" | "import_clause" => self.other(n),
            "assignment_expression" | "augmented_assignment_expression" => {
                if let Some(l) = n.child_by_field_name("left") {
                    let mut names = Vec::new();
                    pattern_names(l, self.text, &mut names);
                    self.assigned.extend(names);
                    let plain = n.kind() == "assignment_expression";
                    let right = n.child_by_field_name("right").filter(|_| plain);
                    let lit = right.and_then(lit_of);
                    let rhs = right.filter(|r| r.kind() == "identifier").map(|r| node_text(r, self.text).to_string());
                    self.note_member_write(l, lit, rhs);
                }
            }
            "update_expression" => {
                if let Some(a) = n.child_by_field_name("argument") {
                    // `x++`·`o.p++`(바뀌는 것은 o)
                    let mut names = Vec::new();
                    pattern_names(a, self.text, &mut names);
                    self.assigned.extend(names);
                    self.note_member_write(a, None, None);
                }
            }
            "unary_expression" if n.child_by_field_name("operator").is_some_and(|o| node_text(o, self.text) == "delete") => {
                if let Some(a) = n.child_by_field_name("argument") {
                    let mut names = Vec::new();
                    pattern_names(a, self.text, &mut names);
                    self.assigned.extend(names);
                    self.note_member_write(a, None, None);
                }
            }
            _ => {}
        }
        let mut c = n.walk();
        for ch in n.children(&mut c) {
            self.walk(ch);
        }
    }

    /// 변수 `name`(`at` 바이트에서 쓰인)의 값 종류. 선언이 정확히 하나일 때만.
    fn var_lit(&self, name: &str, at: usize, depth: usize) -> Option<Lit> {
        let list = self.bindings.get(name)?;
        let [b] = list.as_slice() else { return None };
        let (konst, init, end) = b.var.as_ref()?;
        if *end > at || (!*konst && self.assigned.contains(name)) {
            return None;
        }
        self.lit((*init)?, depth + 1)
    }

    /// 같은 파일 함수 호출 결과의 값 종류.
    fn call_lit(&self, call: Node<'t>) -> Option<Lit> {
        let f = call.child_by_field_name("function").filter(|f| f.kind() == "identifier")?;
        let fd = self.fns.get(node_text(f, self.text))?;
        if fd.info.is_async {
            return None;
        }
        self.fn_doc_lit(fd)
    }

    /// `obj.prop`의 값 종류: `obj`가 고치지도 넘기지도 않은 객체 리터럴 변수일 때 그 속성 값. 문자열·배열의 `.length`는 number.
    fn member_lit(&self, n: Node<'t>, depth: usize) -> Option<Lit> {
        let obj = n.child_by_field_name("object")?;
        let prop = n.child_by_field_name("property").filter(|p| p.kind() == "property_identifier")?;
        let key = node_text(prop, self.text);
        if key == "length" {
            return matches!(self.lit(obj, depth + 1)?, Lit::String | Lit::Array).then_some(Lit::Number);
        }
        if let Some(ci) = self.instance_of(obj, true, depth + 1) {
            return *ci.props.get(key)?;
        }
        if obj.kind() != "identifier" {
            return None;
        }
        let name = node_text(obj, self.text);
        if self.assigned.contains(name) || self.escaped.contains(name) {
            return None;
        }
        let [b] = self.bindings.get(name)?.as_slice() else { return None };
        let (_, init, end) = b.var.as_ref()?;
        let init = (*init)?;
        if *end > n.start_byte() || init.kind() != "object" {
            return None;
        }
        // 전개·계산된 키·메서드·게터가 있으면 모른다. 같은 키가 여럿이면 마지막 것.
        let mut value = None;
        let mut c = init.walk();
        for el in init.named_children(&mut c) {
            match el.kind() {
                "pair" => {
                    let k = el.child_by_field_name("key")?;
                    let kt = match k.kind() {
                        "property_identifier" | "number" => node_text(k, self.text).to_string(),
                        "string" => node_text(k, self.text).trim_matches(|c| c == '\'' || c == '"').to_string(),
                        _ => return None,
                    };
                    if kt == key {
                        value = el.child_by_field_name("value");
                    }
                }
                "shorthand_property_identifier" => {
                    if node_text(el, self.text) == key {
                        value = Some(el);
                    }
                }
                "comment" => {}
                _ => return None,
            }
        }
        let value = value?;
        if value.kind() == "shorthand_property_identifier" {
            // `{ key }`: 같은 이름 변수의 값(객체 자리 기준)
            return self.var_lit(key, value.start_byte(), depth + 1);
        }
        self.lit(value, depth + 1)
    }

    /// 값 종류를 아는 문자열·배열·숫자의 내장 메서드 결과(몇 개만).
    fn method_lit(&self, call: Node<'t>, depth: usize) -> Option<Lit> {
        let f = call.child_by_field_name("function").filter(|f| f.kind() == "member_expression")?;
        let prop = f.child_by_field_name("property").filter(|p| p.kind() == "property_identifier")?;
        let m = node_text(prop, self.text);
        let recv = self.lit(f.child_by_field_name("object")?, depth + 1)?;
        Some(match (recv, m) {
            (
                Lit::String,
                "toUpperCase" | "toLowerCase" | "toLocaleUpperCase" | "toLocaleLowerCase" | "trim" | "trimStart" | "trimEnd" | "slice"
                | "substring" | "padStart" | "padEnd" | "repeat" | "replace" | "replaceAll" | "charAt" | "concat" | "normalize" | "toString",
            ) => Lit::String,
            (Lit::String, "indexOf" | "lastIndexOf" | "charCodeAt" | "localeCompare" | "search") => Lit::Number,
            (Lit::String, "includes" | "startsWith" | "endsWith") => Lit::Boolean,
            (Lit::String, "split") => Lit::Array,
            (Lit::Array, "join" | "toString") => Lit::String,
            (Lit::Array, "map" | "filter" | "slice" | "concat" | "flat" | "flatMap" | "reverse" | "sort" | "toSorted" | "toReversed") => Lit::Array,
            (Lit::Array, "indexOf" | "lastIndexOf" | "findIndex" | "findLastIndex" | "push" | "unshift") => Lit::Number,
            (Lit::Array, "includes" | "some" | "every") => Lit::Boolean,
            (Lit::Number, "toFixed" | "toPrecision" | "toString" | "toExponential" | "toLocaleString") => Lit::String,
            _ => return None,
        })
    }

    /// 식의 값 종류(리터럴 · 변수 · 같은 파일 함수 호출 · 단순 연산). 모르면 `None`.
    fn lit(&self, n: Node<'t>, depth: usize) -> Option<Lit> {
        if let Some(l) = lit_of(n) {
            return Some(l);
        }
        if depth >= DEPTH {
            return None;
        }
        match n.kind() {
            "identifier" => self.var_lit(node_text(n, self.text), n.start_byte(), depth),
            "parenthesized_expression" => self.lit(n.named_child(0)?, depth + 1),
            "call_expression" => self
                .call_lit(n)
                .or_else(|| self.super_method_lit(n))
                .or_else(|| self.class_method_lit(n, depth))
                .or_else(|| self.method_lit(n, depth)),
            "member_expression" => self.member_lit(n, depth),
            "new_expression" => {
                let c = n.child_by_field_name("constructor")?;
                match node_text(c, self.text) {
                    "Number" | "String" | "Boolean" => None,
                    "Array" => Some(Lit::Array),
                    "Function" => Some(Lit::Function),
                    _ => Some(Lit::Object),
                }
            }
            "unary_expression" => {
                let op = n.child_by_field_name("operator").map(|o| node_text(o, self.text)).unwrap_or_default();
                match op {
                    "!" => Some(Lit::Boolean),
                    "typeof" => Some(Lit::String),
                    "void" => Some(Lit::Undefined),
                    "-" | "+" => (self.lit(n.child_by_field_name("argument")?, depth + 1)? == Lit::Number).then_some(Lit::Number),
                    _ => None,
                }
            }
            "binary_expression" => {
                let op = n.child_by_field_name("operator").map(|o| node_text(o, self.text)).unwrap_or_default();
                match op {
                    "===" | "!==" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "instanceof" | "in" => Some(Lit::Boolean),
                    "+" => {
                        let (l, r) = (self.lit(n.child_by_field_name("left")?, depth + 1), self.lit(n.child_by_field_name("right")?, depth + 1));
                        match (l, r) {
                            (Some(Lit::String), _) | (_, Some(Lit::String)) => Some(Lit::String),
                            (Some(Lit::Number), Some(Lit::Number)) => Some(Lit::Number),
                            _ => None,
                        }
                    }
                    "-" | "*" | "/" | "%" | "**" => {
                        let (l, r) = (self.lit(n.child_by_field_name("left")?, depth + 1), self.lit(n.child_by_field_name("right")?, depth + 1));
                        (l == Some(Lit::Number) && r == Some(Lit::Number)).then_some(Lit::Number)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

fn collect_calls<'t>(n: Node<'t>, out: &mut Vec<Node<'t>>) {
    if n.kind() == "call_expression" {
        out.push(n);
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        collect_calls(ch, out);
    }
}

/// 함수 몸통 안의 `return 값`들(안쪽 함수·클래스는 건너뛴다). 화살표 식 몸통이면 그 식.
fn return_values<'t>(body: Node<'t>, out: &mut Vec<Node<'t>>) {
    if body.kind() != "statement_block" {
        out.push(body);
        return;
    }
    fn walk<'t>(n: Node<'t>, out: &mut Vec<Node<'t>>) {
        let mut c = n.walk();
        for ch in n.children(&mut c) {
            match ch.kind() {
                "function_declaration" | "function_expression" | "function" | "generator_function_declaration" | "generator_function" | "arrow_function"
                | "method_definition" | "class_declaration" | "class" => continue,
                "return_statement" => {
                    let mut cc = ch.walk();
                    if let Some(v) = ch.named_children(&mut cc).find(|x| x.kind() != "comment") {
                        out.push(v);
                    }
                    walk(ch, out);
                }
                _ => walk(ch, out),
            }
        }
    }
    walk(body, out);
}

/// 이름 글자 범위 → 함수 노드(문서 함수와 짝짓기).
fn function_nodes<'t>(n: Node<'t>, out: &mut HashMap<std::ops::Range<usize>, Node<'t>>) {
    match n.kind() {
        "function_declaration" | "generator_function_declaration" | "method_definition" => {
            if let Some(name) = n.child_by_field_name("name") {
                out.insert(name.byte_range(), n);
            }
        }
        "variable_declarator" => {
            if let (Some(name), Some(v)) = (n.child_by_field_name("name"), n.child_by_field_name("value"))
                && matches!(v.kind(), "arrow_function" | "function_expression" | "function" | "generator_function")
            {
                out.insert(name.byte_range(), v);
            }
        }
        _ => {}
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        function_nodes(ch, out);
    }
}

/// 같은 파일 함수 호출의 개수·타입 문제와 `@returns` 반환 타입 문제.
pub fn check_calls(text: &str) -> Vec<Issue> {
    if !text.contains("/**") {
        return Vec::new();
    }
    let docs = jsdoc::docs_by_name(text);
    if docs.is_empty() {
        return Vec::new();
    }
    let Some(tree) = syntax::parse(text) else { return Vec::new() };
    let cx = Cx::build(tree.root_node(), text);
    let mut calls = Vec::new();
    collect_calls(tree.root_node(), &mut calls);
    let mut spreads = HashMap::new();
    spread_uses(tree.root_node(), text, &mut spreads);
    let mut out = Vec::new();
    for call in calls {
        let Some(f) = call.child_by_field_name("function").filter(|f| f.kind() == "identifier") else { continue };
        let name = node_text(f, text);
        let Some(fd) = docs.get(name) else { continue };
        // 정의 자리(함수 선언의 이름 자체)는 호출이 아니다 — call_expression 만 모았으므로 해당 없음
        let Some(args) = call.child_by_field_name("arguments") else { continue };
        let mut c = args.walk();
        let raw: Vec<Node> = args.named_children(&mut c).filter(|n| n.kind() != "comment").collect();
        // 전개 인자: 배열 리터럴(`...[1, 2]`)이나 그런 변수(`...xs`)면 원소로 펼쳐 센다(2026-11-24), 모르면 점검하지 않는다
        let mut given: Vec<Node> = Vec::with_capacity(raw.len());
        let mut known = true;
        for a in raw {
            if a.kind() != "spread_element" {
                given.push(a);
                continue;
            }
            match spread_elements(&cx, a, &spreads) {
                Some(items) => given.extend(items),
                None => {
                    known = false;
                    break;
                }
            }
        }
        if !known {
            continue;
        }
        check_one(&cx, name, fd, &given, args.byte_range(), &mut out);
    }
    check_returns(&cx, tree.root_node(), &mut out);
    out.sort_by_key(|i| i.range.start);
    out
}

/// 타입 문제의 빠른 수정 재료([`type_fix`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeFix {
    /// 문서 타입 넓히기: (문서 주석 `{…}` 안 글 범위, 새 타입 — 원래 타입에 준 종류를 유니온으로 더한 것).
    pub widen: Option<(Range<usize>, String)>,
    /// 값 바꾸기: 리터럴 인자·반환 값을 문서 타입이 받는 꼴로 바꾼 글(`'7'` → `7`, `7` → `'7'`, `'true'` → `true`).
    pub convert: Option<String>,
}

/// 문제 자리 `range`(인자·반환 값)의 타입 문제(`Kind::Type`·`Kind::Return`)에 대한 빠른 수정 재료. 문제가 없거나 고칠 것이 없으면 `None`.
pub fn type_fix(text: &str, range: Range<usize>) -> Option<TypeFix> {
    let issue = check_calls(text).into_iter().find(|i| i.range == range)?;
    let docs = jsdoc::docs_by_name(text);
    let (function, expected, found, tag) = match &issue.kind {
        Kind::Type { function, param, expected, found } => (function, expected, *found, Some(param.as_str())),
        Kind::Return { function, expected, found } => (function, expected, *found, None),
        Kind::Count { .. } => return None,
    };
    let fd = docs.get(function.as_str())?;
    let widen = fd.info.comment.clone().and_then(|c| {
        let inner = match tag {
            Some(param) => {
                let dp = fd.doc.as_ref()?.params.iter().find(|d| d.name == param)?;
                let line_start = text[..dp.name_range.start].rfind('\n').map_or(0, |i| i + 1).max(c.start);
                let at = line_start + text[line_start..dp.name_range.start].find("@param")?;
                brace_inner(text, at, dp.name_range.start)?
            }
            None => {
                let body = &text[c.clone()];
                let at = c.start + ["@returns", "@return"].iter().find_map(|k| body.find(k))?;
                brace_inner(text, at, c.end)?
            }
        };
        let ty = widen_type(&text[inner.clone()], found.name());
        Some((inner, ty))
    });
    let convert = convert_literal(&text[range], expected);
    (widen.is_some() || convert.is_some()).then_some(TypeFix { widen, convert })
}

/// `from`부터 `until` 앞까지에서 첫 `{`와 짝 `}` 사이 글 범위(중첩 괄호를 센다).
fn brace_inner(text: &str, from: usize, until: usize) -> Option<Range<usize>> {
    let open = from + text[from..until].find('{')?;
    let mut depth = 0usize;
    for (i, ch) in text[open..until].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + 1..open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// 타입 글 `inner`에 `add`를 유니온으로 더한다(`number` → `number|string`, `number=` → `(number|string)=`, 복잡한 꼴은 괄호로 감싼다).
fn widen_type(inner: &str, add: &str) -> String {
    let t = inner.trim();
    let (core, optional) = match t.strip_suffix('=') {
        Some(c) => (c.trim(), true),
        None => (t, false),
    };
    let simple = !core.starts_with('?') && core.chars().all(|c| c.is_alphanumeric() || "_$|.<>[], ".contains(c));
    let u = if simple { format!("{core}|{add}") } else { format!("({core})|{add}") };
    if optional { format!("({u})=") } else { u }
}

/// 이름 → 전개(`...이름`)로 쓰인 수(호출 인자·배열 안 모두). 전개는 배열을 고치지 않는 쓰임이다.
fn spread_uses(node: Node, text: &str, out: &mut HashMap<String, usize>) {
    if node.kind() == "spread_element"
        && let Some(inner) = node.named_child(0).filter(|n| n.kind() == "identifier")
    {
        *out.entry(node_text(inner, text).to_string()).or_default() += 1;
    }
    let mut c = node.walk();
    for ch in node.named_children(&mut c) {
        spread_uses(ch, text, out);
    }
}

/// 전개 인자의 원소들: 배열 리터럴이면 그 원소, 이름이면 선언이 하나이고(호출보다 앞) 다시 대입하지 않으며 초기값이 배열 리터럴이고
/// 파일에서 선언과 전개 밖에 쓰이지 않는 변수(`xs.push(…)`·`xs[0] = …`·인자로 넘기기가 없음)의 원소. 원소에 전개·빈 칸이 있으면 모른다.
fn spread_elements<'t>(cx: &Cx<'_, 't>, spread: Node<'t>, spreads: &HashMap<String, usize>) -> Option<Vec<Node<'t>>> {
    let inner = spread.named_child(0)?;
    let array = match inner.kind() {
        "array" => inner,
        "identifier" => {
            let name = node_text(inner, cx.text);
            let [b] = cx.bindings.get(name)?.as_slice() else { return None };
            let (konst, init, end) = b.var.as_ref()?;
            if *end > spread.start_byte() || (!*konst && cx.assigned.contains(name)) {
                return None;
            }
            if cx.ident_uses.get(name).copied() != Some(1 + spreads.get(name).copied().unwrap_or(0)) {
                return None;
            }
            (*init).filter(|n| n.kind() == "array")?
        }
        _ => return None,
    };
    // 빈 칸(`[1, , 2]`)은 이름 있는 자식으로 나오지 않는다: `[` 또는 `,` 바로 뒤의 `,`(끝 쉼표 `[1, 2,]`는 빈 칸이 아니다)
    let mut c = array.walk();
    let mut after_sep = true;
    for ch in array.children(&mut c) {
        match ch.kind() {
            "[" => after_sep = true,
            "," if after_sep => return None,
            "," => after_sep = true,
            "]" | "comment" => {}
            _ => after_sep = false,
        }
    }
    let mut c = array.walk();
    let items: Vec<Node<'t>> = array.named_children(&mut c).filter(|n| n.kind() != "comment").collect();
    if items.iter().any(|n| n.kind() == "spread_element") {
        return None;
    }
    Some(items)
}

/// 리터럴 값을 `expected`가 이름으로 받는 종류로 바꾼 글(뜻이 분명한 것만: 숫자 글 ↔ 숫자, `'true'`·`'false'` → 불리언).
fn convert_literal(value: &str, expected: &str) -> Option<String> {
    let names: Vec<String> = expected.split('|').map(|s| s.trim().trim_matches(|c| "()?=!".contains(c)).trim().to_ascii_lowercase()).collect();
    let accepts = |n: &str| names.iter().any(|x| x == n);
    let v = value.trim();
    let quoted = v.len() >= 2 && (v.starts_with('\'') && v.ends_with('\'') || v.starts_with('"') && v.ends_with('"'));
    if quoted {
        let inner = &v[1..v.len() - 1];
        if inner.contains('\\') || inner.is_empty() || inner.trim() != inner {
            return None;
        }
        if accepts("number") && inner.parse::<f64>().is_ok_and(f64::is_finite) && !inner.starts_with('+') && !inner.contains(['e', 'E', 'i', 'I', 'n', 'N']) {
            return Some(inner.to_string());
        }
        if accepts("boolean") && matches!(inner, "true" | "false") {
            return Some(inner.to_string());
        }
        return None;
    }
    if accepts("string") && !v.is_empty() && v.parse::<f64>().is_ok_and(f64::is_finite) && v.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
        return Some(format!("'{v}'"));
    }
    if accepts("string") && matches!(v, "true" | "false") {
        return Some(format!("'{v}'"));
    }
    None
}

fn check_one<'t>(cx: &Cx<'_, 't>, name: &str, fd: &FnDoc, given: &[Node<'t>], args_range: Range<usize>, out: &mut Vec<Issue>) {
    let info = &fd.info;
    let Some(doc) = &fd.doc else { return };
    if info.params.iter().any(|p| p.destructured) {
        return;
    }
    // 개수
    let required = info
        .params
        .iter()
        .filter(|p| !p.rest && p.default.is_none() && !doc.param(&p.name).is_some_and(|d| d.optional || d.default.is_some()))
        .count();
    let rest = info.params.iter().any(|p| p.rest);
    let max = (!rest && !info.uses_arguments).then_some(info.params.len());
    if given.len() < required && !info.uses_arguments {
        out.push(Issue { range: args_range.clone(), kind: Kind::Count { function: name.to_string(), min: required, max, given: given.len() } });
    } else if max.is_some_and(|m| given.len() > m) {
        let extra = &given[max.unwrap_or(0)];
        out.push(Issue { range: extra.byte_range(), kind: Kind::Count { function: name.to_string(), min: required, max, given: given.len() } });
    }
    // 타입(자리 i 의 인자 이름과 같은 `@param`)
    for (i, arg) in given.iter().enumerate() {
        let Some(p) = info.params.get(i).filter(|p| !p.rest) else { break };
        let Some(dp) = doc.params.iter().find(|d| d.name == p.name) else { continue };
        let Some(ty) = dp.ty.as_deref().filter(|t| !t.trim().is_empty()) else { continue };
        let Some(lit) = cx.lit(*arg, 0) else { continue };
        // 선택 인자(`[x]`·`x=`·기본값)에 null/undefined 를 주는 것은 흔한 JS 관용이라 점검하지 않는다
        if matches!(lit, Lit::Null | Lit::Undefined) && (dp.optional || dp.default.is_some() || p.default.is_some()) {
            continue;
        }
        if accepts_in(ty, lit, &cx.names, 0) == Some(false) {
            out.push(Issue {
                range: arg.byte_range(),
                kind: Kind::Type { function: name.to_string(), param: p.name.clone(), expected: ty.trim().to_string(), found: lit },
            });
        }
    }
}

/// `@returns {T}`가 있는 함수의 `return` 값 종류를 견준다.
fn check_returns<'t>(cx: &Cx<'_, 't>, root: Node<'t>, out: &mut Vec<Issue>) {
    let mut nodes = HashMap::new();
    function_nodes(root, &mut nodes);
    for fd in cx.fns.values() {
        // 이름이 같은 함수가 여럿이면 첫 것만 `cx.fns`에 있으므로 다른 것은 건너뛴다(오탐보다 놓침)
        let Some((Some(ty), _)) = fd.doc.as_ref().and_then(|d| d.returns.as_ref()) else { continue };
        if ty.trim().is_empty() || fd.info.is_async {
            continue;
        }
        let Some(node) = nodes.get(&fd.info.name_range) else { continue };
        if node.kind().starts_with("generator") || node_text(*node, cx.text).trim_start().starts_with("function*") {
            continue;
        }
        let Some(body) = node.child_by_field_name("body") else { continue };
        let mut values = Vec::new();
        return_values(body, &mut values);
        for v in values {
            let Some(lit) = cx.lit(v, 0) else { continue };
            // 값 없음(null/undefined) 반환은 관용이라 점검하지 않는다
            if matches!(lit, Lit::Null | Lit::Undefined) {
                continue;
            }
            if accepts_in(ty, lit, &cx.names, 0) == Some(false) {
                out.push(Issue {
                    range: v.byte_range(),
                    kind: Kind::Return { function: fd.info.name.clone(), expected: ty.trim().to_string(), found: lit },
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Kind> {
        check_calls(src).into_iter().map(|i| i.kind).collect()
    }

    const DOC: &str = "/**\n * 합계\n * @param {number} a\n * @param {string} [label]\n * @param {number|string} c\n */\nfunction sum(a, label, c) { return a; }\n";

    #[test]
    fn literal_types_are_checked_against_param_types() {
        let src = format!("{DOC}sum(1, 'x', 2);\nsum('7', 'x', true);\nsum(-1, null, 'ok');\n");
        let k = kinds(&src);
        assert_eq!(
            k,
            [
                Kind::Type { function: "sum".into(), param: "a".into(), expected: "number".into(), found: Lit::String },
                Kind::Type { function: "sum".into(), param: "c".into(), expected: "number|string".into(), found: Lit::Boolean },
            ]
        );
    }

    /// 전개 인자(2026-11-24): 배열 리터럴·그런 변수는 원소로 펼쳐 수와 종류를 본다. 고치거나 넘기는 배열·다시 대입하는 변수·빈 칸·
    /// 안쪽 전개는 모른다(점검하지 않는다).
    #[test]
    fn spread_of_known_arrays_is_counted() {
        let f = "/**\n * @param {number} a\n * @param {number} b\n */\nfunction f(a, b) { return a + b; }\n";
        let count = |k: &[Kind]| k.iter().filter(|k| matches!(k, Kind::Count { .. })).count();
        // 리터럴 전개: 원소 셋 = 하나 많음, 원소 종류도 본다
        let k = kinds(&format!("{f}f(...[1, 2, 3]);\nf(...['x', 2]);\n"));
        assert_eq!(count(&k), 1, "{k:?}");
        assert!(k.iter().any(|k| matches!(k, Kind::Type { param, found: Lit::String, .. } if param == "a")), "{k:?}");
        // 변수: 선언과 전개만 쓰인 const 배열
        let k = kinds(&format!("{f}const xs = [1];\nf(...xs);\nconst ys = [1, 2];\nf(...ys);\nconst all = [...ys, 3];\n"));
        assert_eq!(k, [Kind::Count { function: "f".into(), min: 2, max: Some(2), given: 1 }], "xs 하나 = 모자람, ys 는 맞음(다른 배열 안 전개도 고치지 않는 쓰임)");
        // 모르는 것: 고치는 배열, 넘기는 배열, let 다시 대입, 빈 칸, 안쪽 전개, 호출보다 뒤 선언
        for src in [
            "const xs = [1];\nxs.push(2);\nf(...xs);\n",
            "const xs = [1];\ng(xs);\nf(...xs);\n",
            "let xs = [1];\nxs = [1, 2];\nf(...xs);\n",
            "f(...[1, , 2]);\n",
            "f(...[...zs, 1]);\n",
            "f(...late);\nconst late = [1];\n",
        ] {
            assert!(kinds(&format!("{f}{src}")).is_empty(), "{src}");
        }
        // 끝 쉼표는 빈 칸이 아니다
        assert!(kinds(&format!("{f}f(...[1, 2,]);\n")).is_empty());
    }

    #[test]
    fn counts_use_required_defaults_and_rest() {
        let src = "/**\n * @param {number} a\n * @param {number} [b]\n * @param {number} c\n */\nfunction f(a, b, c = 3) {}\nf();\nf(1);\nf(1, 2, 3, 4);\nf(1, 2);\n";
        let k = kinds(src);
        assert_eq!(k.len(), 2, "{k:?}");
        assert!(matches!(&k[0], Kind::Count { min: 1, max: Some(3), given: 0, .. }), "{k:?}");
        assert!(matches!(&k[1], Kind::Count { given: 4, max: Some(3), .. }), "{k:?}");
        // 나머지·arguments 는 많이 줘도 된다
        let ok = "/**\n * @param {number} a\n * @param {...number} rest\n */\nfunction g(a, ...rest) {}\ng(1, 2, 3, 4);\n/**\n * @param {number} a\n */\nfunction h(a) { return arguments.length; }\nh(1, 2, 3);\n";
        assert!(kinds(ok).is_empty());
    }

    #[test]
    fn unknown_types_spreads_methods_and_undocumented_functions_are_skipped() {
        // 상속 클래스는 무엇을 받는지 모른다(같은 파일의 상속 없는 클래스는 객체만 받는다 — 아래 시험)
        let src = "class P extends Base {}\n/**\n * @param {Date} when\n * @param {*} any\n * @param {P} p\n */\nfunction f(when, any, p) {}\nf('x', 'y', 1);\nf(...load());\nobj.f(1, 2, 3);\nfunction nodoc(a) {}\nnodoc(1, 2, 3);\n";
        assert!(kinds(src).is_empty(), "{:?}", kinds(src));
    }

    #[test]
    fn arrays_objects_functions_and_nullable() {
        let src = "/**\n * @param {string[]} list\n * @param {Object} o\n * @param {?number} n\n * @param {Function} cb\n */\nfunction f(list, o, n, cb) {}\nf([1], {}, null, () => 1);\nf('x', [], 'no', 5);\n";
        let k = kinds(src);
        assert_eq!(k.len(), 3, "{k:?}");
        assert!(matches!(&k[0], Kind::Type { param, found: Lit::String, .. } if param == "list"));
        assert!(matches!(&k[1], Kind::Type { param, found: Lit::String, .. } if param == "n"));
        assert!(matches!(&k[2], Kind::Type { param, found: Lit::Number, .. } if param == "cb"));
    }

    const NUM: &str = "/**
 * @param {number} n
 */
function take(n) {}
";

    fn types(src: &str) -> Vec<(String, Lit)> {
        kinds(src)
            .into_iter()
            .filter_map(|k| match k {
                Kind::Type { param, found, .. } => Some((param, found)),
                Kind::Return { function, found, .. } => Some((format!("return:{function}"), found)),
                Kind::Count { .. } => None,
            })
            .collect()
    }

    #[test]
    fn variables_holding_literals_are_followed() {
        // const·한 번도 다시 대입하지 않은 let/var 는 초기값 종류로, 변수 → 변수도 따라간다
        let src = format!("{NUM}const s = 'x';
let k = 1;
var t = true;
const a = s;
take(s);
take(k);
take(t);
take(a);
");
        let r = types(&src);
        assert_eq!(r, [("n".to_string(), Lit::String), ("n".into(), Lit::Boolean), ("n".into(), Lit::String)], "{r:?}");
        // 다시 대입된 let, 선언이 둘인 이름(다른 범위), 매개변수와 같은 이름, 선언 앞 사용은 점검하지 않는다
        let src = format!("{NUM}let k = 'x';
k = 5;
take(k);
const d = 'a';
function other(d) {{ return d; }}
take(d);
take(early);
const early = 'x';
let u = 'x';
u += 'y';
take(u);
let v = 'x';
v++;
take(v);
");
        assert!(types(&src).is_empty(), "{:?}", types(&src));
        // 구조 분해·for-of·catch 로 만든 이름은 변수로 보지 않는다
        let src = format!("{NUM}const {{ q }} = o;
take(q);
for (const w of xs) take(w);
try {{}} catch (e) {{ take(e); }}
");
        assert!(types(&src).is_empty());
    }

    #[test]
    fn call_results_and_simple_expressions_have_a_kind() {
        let src = format!(
            "{NUM}/**
 * @returns {{string}}
 */
function name() {{ return 'a'; }}
function guess() {{ return 3; }}
function mixed(x) {{ if (x) return 1; return 'a'; }}
             take(name());
take(guess());
take(mixed(1));
take(1 + 2);
take('a' + 1);
take(1 < 2);
take(!x);
take(typeof y);
take(2 * 3);
take(x * 3);
take(-4);
"
        );
        let r = types(&src);
        // name()→string, 'a'+1→string, 1<2→boolean, !x→boolean, typeof y→string 가 걸린다. guess()→number·mixed→모름·1+2·2*3·x*3(모름)·-4 는 통과
        let found: Vec<Lit> = r.iter().map(|(_, l)| *l).collect();
        assert_eq!(found, [Lit::String, Lit::String, Lit::Boolean, Lit::Boolean, Lit::String], "{r:?}");
        // async 함수는 Promise 라 점검하지 않는다
        let src = format!("{NUM}/**
 * @returns {{string}}
 */
async function f() {{ return 'a'; }}
take(f());
");
        assert!(types(&src).is_empty());
    }

    #[test]
    fn documented_return_types_are_compared_with_returned_values() {
        let src = "/**
 * @returns {number}
 */
function a() { return '7'; }
                   /**
 * @returns {string|number}
 */
function b(x) { if (x) return 1; return 'z'; }
                   /**
 * @returns {boolean}
 */
function c(x) { if (x) return null; return 1 > 0; }
                   /**
 * @returns {string[]}
 */
const d = () => 5;
                   /**
 * @returns {number}
 */
function e() { const inner = () => 'x'; return 1; }
                   /**
 * @returns {Promise<number>}
 */
async function f() { return 'x'; }
                   /**
 * @returns {Date}
 */
function g() { return 1; }
";
        let r = types(src);
        assert_eq!(r, [("return:a".to_string(), Lit::String), ("return:d".into(), Lit::Number)], "{r:?}");
        // 변수·호출을 거친 반환도 따라간다
        let src = "/**
 * @returns {number}
 */
function h() { const s = 'x'; return s; }
";
        assert_eq!(types(src), [("return:h".to_string(), Lit::String)]);
    }

    #[test]
    fn typedef_and_class_names_from_the_same_file() {
        let src = "/** @typedef {number} Id */
/** @typedef {{name: string}} Row */
class Repo {}
class Child extends Repo {}
/**
 * @param {Id} id
 * @param {Row} row
 * @param {Repo} repo
 * @param {Child} child
 */
function f(id, row, repo, child) {}
f('x', 5, 'r', 7);
f(1, {}, new Repo(), {});
f(1, {}, {}, 'c');
";
        let r = types(src);
        // Id = number 에 'x', Row(객체)에 5, Repo(클래스)에 'r' 이 걸린다. 상속 클래스 Child 는 모른다(7·'c' 통과)
        assert_eq!(r, [("id".to_string(), Lit::String), ("row".into(), Lit::Number), ("repo".into(), Lit::String)], "{r:?}");
        // 반환: @returns {Id} 는 number 로 본다(호출 결과도), new 는 객체
        let src = "/** @typedef {string} Name */
/** @returns {Name} */
function name() { return 1; }
/** @param {number} n */
function take(n) {}
take(name());
take(new Map());
take(new Number(1));
/** @typedef {number} Dup */
/** @typedef {string} Dup */
/** @param {Dup} d */
function g(d) {}
g(true);
";
        let r = types(src);
        assert_eq!(r, [("return:name".to_string(), Lit::Number), ("n".into(), Lit::String), ("n".into(), Lit::Object)], "{r:?}");
    }

    #[test]
    fn object_literal_properties_and_builtin_methods() {
        let src = format!(
            "{NUM}const cfg = {{ port: '80', retry: 3, 'name': 'a', short }};
const short = true;
take(cfg.port);
take(cfg.retry);
take(cfg.name);
take(cfg.missing);
take('abc'.length);
take('abc'.toUpperCase());
const xs = [1, 2];
take(xs.join(','));
take(xs.length);
take(xs.includes(1));
take((5).toFixed(1));
"
        );
        let found: Vec<Lit> = types(&src).into_iter().map(|(_, l)| l).collect();
        // port '80' → string, name → string, toUpperCase → string, join → string, includes → boolean, toFixed → string
        assert_eq!(found, [Lit::String, Lit::String, Lit::String, Lit::String, Lit::Boolean, Lit::String], "{found:?}");
        // 고치거나 넘긴 객체·전개·메서드·다시 대입은 따라가지 않는다
        let src = format!(
            "{NUM}const a = {{ v: 'x' }};
a.v = 1;
take(a.v);
const b = {{ v: 'x' }};
b.v++;
take(b.v);
const c = {{ v: 'x' }};
mutate(c);
take(c.v);
const d = {{ ...base, v: 'x' }};
take(d.v);
const e = {{ v: 'x', get w() {{ return 1; }} }};
take(e.v);
const g = {{ v: 'x' }};
g.reset();
take(g.v);
const h = {{ v: 'x' }};
const alias = h;
take(h.v);
const k = {{ v: 'x' }};
delete k.v;
take(k.v);
let m = {{ v: 'x' }};
m = {{ v: 1 }};
take(m.v);
const n2 = {{ v: 'x' }};
const box = {{ n2 }};
take(n2.v);
"
        );
        assert!(types(&src).is_empty(), "{:?}", types(&src));
    }

    #[test]
    fn simple_class_instance_properties_and_method_results() {
        let src = format!(
            "{NUM}class Conn {{
  port = 80;
  constructor(host) {{
    this.host = 'localhost';
    this.open = false;
    this.peer = host;
  }}
  /** @returns {{string}} */
  label() {{ return this.host; }}
  size() {{ return 1; }}
  close() {{ this.open = true; }}
}}
take(new Conn().host);
const c = new Conn('x');
take(c.open);
take(c.port);
take(c.label());
take(c.size());
take(new Conn().peer);
take(c.missing);
"
        );
        let found: Vec<Lit> = types(&src).into_iter().map(|(_, l)| l).collect();
        // host → string, open → boolean(close 도 boolean 리터럴), label() → @returns string. port·size() 는 number 라 통과, peer 는 리터럴 아님
        assert_eq!(found, [Lit::String, Lit::Boolean, Lit::String], "{found:?}");
    }

    #[test]
    fn class_instances_that_may_change_are_skipped() {
        let src = format!(
            "{NUM}class A {{ constructor() {{ this.v = 'x'; }} }}
const a = new A();
a.v = 1;
take(a.v);
class B {{ constructor() {{ this.v = 'x'; }} bump() {{ this.v = 2; }} }}
take(new B().v);
class C {{ constructor() {{ this.v = 'x'; }} }}
const c = new C();
mutate(c);
take(c.v);
class D {{ constructor(f) {{ if (f) {{ this.v = 'x'; }} }} }}
take(new D().v);
class E {{ get v() {{ return 'x'; }} set v(x) {{}} }}
take(new E().v);
class F {{ constructor() {{ this.v = 'x'; }} }}
const f = new F();
take(f.v);
f['v'] = 1;
class G {{ constructor() {{ this.v = 'x'; }} static w = 's'; }}
class G2 extends G {{ constructor() {{ super(); this.v = 'x'; }} }}
take(new G2().v);
class H {{ async name() {{ return 'x'; }} get g() {{ return 'x'; }} static s() {{ return 'x'; }} }}
take(new H().name());
take(new H().s());
class K {{ m() {{ return 'x'; }} m() {{ return 1; }} }}
take(new K().m());
let k = new K();
k = other;
take(k.m());
class L {{ constructor() {{ this.v = 'x'; this.v += 'y'; }} }}
take(new L().v);
"
        );
        assert!(types(&src).is_empty(), "{:?}", types(&src));
        // 같은 이름 클래스가 둘이면 모른다
        let src = format!("{NUM}class M {{ constructor() {{ this.v = 'x'; }} }}
class M {{ constructor() {{ this.v = 'y'; }} }}
take(new M().v);
");
        assert!(types(&src).is_empty(), "{:?}", types(&src));
    }

    #[test]
    fn inherited_members_getters_and_constructor_arguments() {
        let src = format!(
            "{NUM}class Base {{
  kind = 'base';
  constructor() {{ this.ready = true; }}
  /** @returns {{string}} */
  name() {{ return 'b'; }}
  get size() {{ return 'big'; }}
}}
class Mid extends Base {{ count = 'n'; }}
class Leaf extends Mid {{ extra() {{ return 'e'; }} }}
const leaf = new Leaf();
take(leaf.kind);
take(leaf.ready);
take(leaf.name());
take(leaf.count);
take(leaf.size);
take(leaf.extra());
class Pt {{ constructor(x, label) {{ this.x = x; this.label = label; }} }}
const p = new Pt('1', 2);
take(p.x);
take(p.label);
"
        );
        let found: Vec<Lit> = types(&src).into_iter().map(|(_, l)| l).collect();
        // 물려받은 kind·ready·name()·count·게터 size, 자식 메서드 extra(), 생성자 인자 x='1'(label=2 는 number 라 통과)
        assert_eq!(found, [Lit::String, Lit::Boolean, Lit::String, Lit::String, Lit::String, Lit::String, Lit::String], "{found:?}");
    }

    #[test]
    fn inheritance_getters_and_constructor_arguments_that_may_change_are_skipped() {
        let src = format!(
            "{NUM}class A {{ constructor() {{ this.v = 'x'; }} m() {{ return 'x'; }} }}
class B extends A {{ m() {{ return 1; }} }}
take(new B().m());
class C extends A {{ constructor() {{ super(); this.v = 2; }} }}
take(new C().v);
class D extends Unknown {{ constructor() {{ super(); this.v = 'x'; }} }}
take(new D().v);
class E extends mixin(A) {{}}
take(new E().v);
class F extends A {{ get v() {{ return 'x'; }} }}
take(new F().v);
class G {{ get g() {{ if (a) return 'x'; return 1; }} get h() {{ return this.q; }} }}
take(new G().g);
take(new G().h);
class H {{ get g() {{ return 'x'; }} }}
const h = new H();
h.g = 1;
take(h.g);
class P1 {{ constructor(x) {{ this.x = x; }} }}
take(new P1('a').x);
take(new P1('b').x);
class P2 {{ constructor(x) {{ this.x = x; }} }}
const Alias = P2;
take(new P2('a').x);
class P3 {{ constructor(z) {{ z = 5; this.x = z; }} }}
take(new P3('a').x);
class P4 {{ constructor(x = 'd') {{ this.x = x; }} }}
take(new P4('a').x);
class P5 {{ constructor(x) {{ this.x = x; }} }}
take(new P5(...xs).x);
class P6 {{ constructor(x) {{ if (x) {{ this.x = x; }} }} }}
take(new P6('a').x);
class P7 {{ constructor(x) {{ this.x = x; }} }}
class P8 extends P7 {{}}
take(new P7('a').x);
class P9 {{ constructor(x) {{ this.x = x; }} }}
take(new P9(y).x);
class Q {{ constructor() {{ this.v = 'x'; }} }}
class Q2 extends Q {{}}
class Q2 {{}}
take(new Q2().v);
"
        );
        assert!(types(&src).is_empty(), "{:?}", types(&src));
        // 상속 사슬이 깊이 4를 넘으면 모른다
        let src = format!(
            "{NUM}class L0 {{ constructor() {{ this.v = 'x'; }} }}
class L1 extends L0 {{}}
class L2 extends L1 {{}}
class L3 extends L2 {{}}
class L4 extends L3 {{}}
class L5 extends L4 {{}}
class L6 extends L5 {{}}
take(new L6().v);
take(new L2().v);
"
        );
        let found: Vec<Lit> = types(&src).into_iter().map(|(_, l)| l).collect();
        assert_eq!(found, [Lit::String], "L2 만: {found:?}");
    }

    #[test]
    fn super_method_results_and_super_constructor_arguments() {
        let src = format!(
            "{NUM}class Base {{
  constructor(x, n) {{ this.x = x; this.n = n; }}
  /** @returns {{string}} */
  name() {{ return 'b'; }}
}}
class Kid extends Base {{
  constructor() {{ super('s', 1); }}
  name() {{ return 1; }}
  who() {{ take(super.name()); }}
}}
const k = new Kid();
take(k.x);
take(k.n);
"
        );
        let found: Vec<Lit> = types(&src).into_iter().map(|(_, l)| l).collect();
        // super.name() 은 자식 재정의(number)가 아니라 부모 것(string), super('s', 1) → x = string(n = 1 은 number 라 통과)
        assert_eq!(found, [Lit::String, Lit::String], "{found:?}");
    }

    #[test]
    fn super_calls_that_may_change_are_skipped() {
        let src = format!(
            "{NUM}class K1 extends Outside {{ f() {{ take(super.name()); }} }}
class B2 {{ m() {{ return 's'; }} }}
B2.prototype.m = () => 1;
class K2 extends B2 {{ f() {{ take(super.m()); }} }}
class B3 {{ m() {{ return 's'; }} m() {{ return 's'; }} }}
class K3 extends B3 {{ f() {{ take(super.m()); }} }}
class B4 {{ m() {{ return 's'; }} }}
const K4 = class extends B4 {{ f() {{ take(super.m()); }} }};
class B5 {{ async m() {{ return 's'; }} }}
class K5 extends B5 {{ f() {{ take(super.m()); }} }}
class P1 {{ constructor(x) {{ this.x = x; }} }}
class C1a extends P1 {{ constructor() {{ super('a'); }} }}
class C1b extends P1 {{ constructor() {{ super('b'); }} }}
take(new C1a().x);
class P2 {{ constructor(x) {{ this.x = x; }} }}
class C2 extends P2 {{ constructor(f) {{ if (f) {{ super('a'); }} else {{ super(1); }} }} }}
take(new C2().x);
class P3 {{ constructor(x) {{ this.x = x; }} }}
class C3 extends P3 {{ constructor(v) {{ super(v); }} }}
take(new C3('a').x);
class P4 {{ constructor(x) {{ this.x = x; }} }}
class C4 extends P4 {{ constructor() {{ super('a'); }} }}
take(new P4(7).x);
class P5 {{ constructor(x) {{ this.x = x; }} }}
class C5 extends P5 {{}}
take(new C5('a').x);
class P6 {{ constructor(x) {{ x = 3; this.x = x; }} }}
class C6 extends P6 {{ constructor() {{ super('a'); }} }}
take(new C6().x);
class P7 {{ constructor(x) {{ this.x = x; }} }}
class C7 extends P7 {{ constructor() {{ super('a'); this.x = 1; }} }}
take(new C7().x);
class P8 {{ constructor(x) {{ this.x = x; }} }}
class C8 extends P8 {{ constructor() {{ const g = () => super('a'); g(); }} }}
take(new C8().x);
class P9 {{ constructor(x) {{ this.x = x; }} }}
class C9 extends P9 {{ constructor() {{ super('a'); }} }}
const Other = P9;
take(new C9().x);
"
        );
        assert!(types(&src).is_empty(), "{:?}", types(&src));
    }

    #[test]
    fn const_class_expressions_act_like_class_declarations() {
        let src = format!(
            "{NUM}const Conn = class {{
  port = 80;
  constructor(host) {{ this.host = 'localhost'; this.peer = host; }}
  /** @returns {{string}} */
  label() {{ return this.host; }}
}};
take(new Conn().host);
const c = new Conn('x');
take(c.label());
take(c.port);
const Pt = class {{ constructor(x) {{ this.x = x; }} }};
take(new Pt('1').x);
/**
 * @param {{Conn}} conn
 */
function use(conn) {{}}
use('s');
use(c);
"
        );
        let r = types(&src);
        // host → string, label() → string, 생성자 인자 x = '1' → string, @param {Conn} 에 's'(객체만). port = 80·인스턴스 c 는 통과
        assert_eq!(
            r,
            [("n".to_string(), Lit::String), ("n".into(), Lit::String), ("n".into(), Lit::String), ("conn".into(), Lit::String)],
            "{r:?}"
        );
    }

    #[test]
    fn class_expressions_that_may_change_are_skipped() {
        let src = format!(
            "{NUM}const A = class {{ constructor() {{ this.v = 'x'; }} }};
mutate(A);
take(new A().v);
const B = class {{ constructor() {{ this.v = 'x'; }} }};
const Alias = B;
take(new B().v);
const C = class {{ m() {{ return 'x'; }} }};
C.prototype.m = () => 1;
take(new C().m());
let D = class {{ constructor() {{ this.v = 'x'; }} }};
take(new D().v);
var E = class {{ constructor() {{ this.v = 'x'; }} }};
take(new E().v);
const F = class Inner {{ constructor() {{ this.v = 'x'; }} }};
take(new F().v);
const G = class extends Base {{ constructor() {{ super(); this.v = 'x'; }} }};
take(new G().v);
const H = (class {{ constructor() {{ this.v = 'x'; }} }});
take(new H().v);
const K = class {{ constructor() {{ this.v = 'x'; }} }};
const box = {{ K }};
take(new K().v);
const L = class {{ constructor() {{ this.v = 'x'; }} }};
if (o instanceof L) {{}}
take(new L().v);
const M = class {{ constructor() {{ this.v = 'x'; }} }};
function scope() {{ const M = class {{ constructor() {{ this.v = 1; }} }}; return new M(); }}
take(new M().v);
const N = class {{ constructor() {{ this.v = 'x'; }} }};
const n = new N();
n.v = 2;
take(n.v);
const P = class {{ constructor(x) {{ this.x = x; }} }};
take(new P('a').x);
take(new P(1).x);
const Q = class {{ constructor() {{ this.v = 'x'; }} }}, R = Q;
take(new Q().v);
export const S = class {{ constructor() {{ this.v = 'x'; }} }};
export {{ S as T }};
take(new S().v);
"
        );
        assert!(types(&src).is_empty(), "{:?}", types(&src));
        // 이름 있는 클래스 식의 안쪽 이름·넘긴 클래스 식은 @param 타입으로도 점검하지 않는다
        let src = "const F = class Inner {};
const A = class {};
register(A);
/**
 * @param {F} f
 * @param {Inner} i
 * @param {A} a
 */
function g(f, i, a) {}
g(1, 2, 3);
";
        assert!(types(src).is_empty(), "{:?}", types(src));
    }

    #[test]
    fn accepts_handles_unions_and_unknown_names() {
        assert_eq!(accepts("number|string", Lit::String), Some(true));
        assert_eq!(accepts("number|string", Lit::Boolean), Some(false));
        assert_eq!(accepts("Date", Lit::Number), None);
        assert_eq!(accepts("number|Date", Lit::String), None, "모르는 갈래가 있으면 점검 안 함");
        assert_eq!(accepts("*", Lit::Number), None);
        assert_eq!(accepts("'a'|'b'", Lit::String), Some(true));
    }
}
