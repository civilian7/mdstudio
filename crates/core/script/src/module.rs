//! ES 모듈(`import { f } from './util.js'`, docs/27 S2): 판정(`is_module_source`)과 로더 연결.
//!
//! - 첫 스크립트에 `import`·`export` 문이 있으면 **모듈로** 돈다(그러면 strict 모드: 선언 없는 대입 `r = …`은 오류 — `const`·`let`을 쓴다).
//!   없으면 지금처럼 sloppy 전역 스크립트다.
//! - 이름 풀기·읽기는 호스트([`ModuleSource`])가 한다(허가 폴더·경로 검사·감사는 호스트 몫). 엔진은 깊이·개수 한도만 지킨다.
//! - 같은 파일은 한 번만 실행한다(ES 규칙). 순환 `import`는 ES 규칙대로 된다(먼저 시작한 쪽의 값이 아직 없을 수 있다).
//! - 동적 `import()`는 Promise 라 동기 API 에서 쓸 일이 없지만 막지는 않는다(같은 로더를 탄다).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Module};

use crate::control::RunControl;

/// 모듈 이름 풀기·읽기(호스트가 구현한다). 스크립트 스레드에서만 불린다.
pub trait ModuleSource {
    /// `base`(가져오는 쪽 모듈 이름, 첫 스크립트면 [`crate::ScriptJob::file_name`])에서 `specifier`(`'./util.js'`)를 풀어
    /// 모듈 이름(오류 위치·스택에 보이는 글, 같은 파일이면 늘 같은 이름)을 돌려준다. 안 되면 사람이 읽는 까닭.
    fn resolve(&self, base: &str, specifier: &str, control: &RunControl) -> Result<String, String>;
    /// 모듈 이름 → 소스 글.
    fn load(&self, name: &str, control: &RunControl) -> Result<String, String>;
}

/// `import` 깊이 한도(첫 스크립트 = 0).
pub const MAX_IMPORT_DEPTH: usize = 32;
/// 실행 하나에서 읽는 모듈 수 한도.
pub const MAX_MODULES: usize = 256;

struct Shared {
    source: Box<dyn ModuleSource>,
    control: RunControl,
    main: String,
    depth: RefCell<HashMap<String, usize>>,
    loaded: Cell<usize>,
}

pub(crate) struct ModuleResolver(Rc<Shared>);
pub(crate) struct ModuleLoader(Rc<Shared>);

pub(crate) fn loader(source: Box<dyn ModuleSource>, control: RunControl, main: &str) -> (ModuleResolver, ModuleLoader) {
    let shared = Rc::new(Shared { source, control, main: main.to_string(), depth: RefCell::new(HashMap::new()), loaded: Cell::new(0) });
    (ModuleResolver(shared.clone()), ModuleLoader(shared))
}

impl Resolver for ModuleResolver {
    fn resolve<'js>(&mut self, ctx: &Ctx<'js>, base: &str, name: &str, _attributes: Option<ImportAttributes<'js>>) -> rquickjs::Result<String> {
        let s = &self.0;
        let depth = if base == s.main { 0 } else { s.depth.borrow().get(base).copied().unwrap_or(0) };
        if depth + 1 > MAX_IMPORT_DEPTH {
            return Err(throw(ctx, &format!("import '{name}' ({base}): import depth exceeds {MAX_IMPORT_DEPTH}")));
        }
        // 호스트 문구를 그대로 던진다(rquickjs 의 Resolving 오류는 256바이트 고정 버퍼로 만들어 한글 문구가 잘린다)
        let resolved = s.source.resolve(base, name, &s.control).map_err(|m| throw(ctx, &m))?;
        s.depth.borrow_mut().entry(resolved.clone()).or_insert(depth + 1);
        Ok(resolved)
    }
}

impl Loader for ModuleLoader {
    fn load<'js>(&mut self, ctx: &Ctx<'js>, name: &str, _attributes: Option<ImportAttributes<'js>>) -> rquickjs::Result<Module<'js, Declared>> {
        let s = &self.0;
        let n = s.loaded.get() + 1;
        if n > MAX_MODULES {
            return Err(throw(ctx, &format!("import '{name}': more than {MAX_MODULES} modules")));
        }
        s.loaded.set(n);
        let text = s.source.load(name, &s.control).map_err(|m| throw(ctx, &m))?;
        Module::declare(ctx.clone(), name, text)
    }
}

/// 호스트 문구로 오류를 던진다(전체 문구 그대로).
fn throw(ctx: &Ctx<'_>, message: &str) -> rquickjs::Error {
    rquickjs::Exception::throw_message(ctx, message)
}

/// 구문 검사용: 어떤 이름이든 그대로.
pub(crate) struct AnyResolver;
/// 구문 검사용: 빈 모듈.
pub(crate) struct EmptyLoader;

impl Resolver for AnyResolver {
    fn resolve<'js>(&mut self, _: &Ctx<'js>, _base: &str, name: &str, _: Option<ImportAttributes<'js>>) -> rquickjs::Result<String> {
        Ok(name.to_string())
    }
}

impl Loader for EmptyLoader {
    fn load<'js>(&mut self, ctx: &Ctx<'js>, name: &str, _: Option<ImportAttributes<'js>>) -> rquickjs::Result<Module<'js, Declared>> {
        Module::declare(ctx.clone(), name, "")
    }
}

/// 글에 최상위 `import`·`export` 문이 있는가(주석·문자열·템플릿 글 안은 보지 않는다). `import(`(동적)는 모듈 문이 아니다.
pub fn is_module_source(source: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum St {
        Code,
        Line,
        Block,
        Single,
        Double,
        Template,
    }
    let b = source.as_bytes();
    let mut st = St::Code;
    // 템플릿 `${ … }` 안 코드의 중괄호 깊이(템플릿마다)
    let mut tpl: Vec<usize> = Vec::new();
    let mut braces = 0usize;
    let mut line_start = true;
    let mut i = 0;
    let word_at = |i: usize, w: &str| {
        b[i..].starts_with(w.as_bytes()) && (i == 0 || !is_ident(b[i - 1])) && b.get(i + w.len()).is_none_or(|c| !is_ident(*c))
    };
    while i < b.len() {
        let c = b[i];
        match st {
            St::Code => {
                if line_start && !c.is_ascii_whitespace() {
                    line_start = false;
                    if tpl.is_empty() && braces == 0 {
                        for w in ["import", "export"] {
                            if word_at(i, w) {
                                let rest = source[i + w.len()..].trim_start();
                                let next = rest.as_bytes().first().copied();
                                let module_stmt = match (w, next) {
                                    ("import", Some(b'(')) => false,
                                    ("import", Some(b'.')) => rest.starts_with(".meta"),
                                    ("import", Some(n)) => n == b'{' || n == b'*' || n == b'"' || n == b'\'' || is_ident(n),
                                    ("export", Some(n)) => n == b'{' || n == b'*' || is_ident(n),
                                    _ => false,
                                };
                                if module_stmt {
                                    return true;
                                }
                            }
                        }
                    }
                }
                match c {
                    b'\n' => line_start = true,
                    b'/' if b.get(i + 1) == Some(&b'/') => st = St::Line,
                    b'/' if b.get(i + 1) == Some(&b'*') => {
                        st = St::Block;
                        i += 1;
                    }
                    b'\'' => st = St::Single,
                    b'"' => st = St::Double,
                    b'`' => st = St::Template,
                    b'{' => braces += 1,
                    b'}' => {
                        if let Some(depth) = tpl.last_mut() {
                            if *depth == 0 {
                                tpl.pop();
                                st = St::Template;
                            } else {
                                *depth -= 1;
                            }
                        } else {
                            braces = braces.saturating_sub(1);
                        }
                    }
                    _ => {}
                }
                if let (b'{', Some(depth)) = (c, tpl.last_mut()) {
                    *depth += 1;
                    braces -= 1;
                }
            }
            St::Line => {
                if c == b'\n' {
                    st = St::Code;
                    line_start = true;
                }
            }
            St::Block => {
                if c == b'*' && b.get(i + 1) == Some(&b'/') {
                    st = St::Code;
                    i += 1;
                } else if c == b'\n' {
                    line_start = true;
                }
            }
            St::Single | St::Double => {
                let q = if st == St::Single { b'\'' } else { b'"' };
                if c == b'\\' {
                    i += 1;
                } else if c == q || c == b'\n' {
                    st = St::Code;
                    line_start = c == b'\n';
                }
            }
            St::Template => {
                if c == b'\\' {
                    i += 1;
                } else if c == b'`' {
                    st = St::Code;
                } else if c == b'$' && b.get(i + 1) == Some(&b'{') {
                    tpl.push(0);
                    st = St::Code;
                    i += 1;
                }
            }
        }
        i += 1;
    }
    false
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_module_statements_only_at_top_level_code() {
        assert!(is_module_source("import { f } from './a.js'\nf()"));
        assert!(is_module_source("// 머리\nimport x from \"./b.js\";"));
        assert!(is_module_source("import * as u from './u.js'"));
        assert!(is_module_source("import './side.js'"));
        assert!(is_module_source("const a = 1\nexport function f() {}"));
        assert!(is_module_source("export { a }"));
        assert!(is_module_source("console.log(import.meta.url)\nimport.meta"));
        assert!(!is_module_source("const m = import('./a.js')"));
        assert!(!is_module_source("// import { f } from './a.js'\nconst x = 1"));
        assert!(!is_module_source("/*\nimport x from './a.js'\n*/ db.select('x')"));
        assert!(!is_module_source("db.select(`\nimport x from y`)"));
        assert!(!is_module_source("db.select(`${a}\nimport x`)"));
        assert!(!is_module_source("const s = 'import x from y'"));
        assert!(!is_module_source("important = 1\nexported = 2"));
        assert!(!is_module_source("if (x) {\n  export_rows()\n}"));
        assert!(!is_module_source("db = connect('profile:a').open()\nr = db.select('SELECT 1')"));
    }
}
