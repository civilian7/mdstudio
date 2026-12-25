//! 키 기반 문구 카탈로그(영어 폴백)
//!
//! - 엔진은 Project Fluent(`fluent-bundle`)다. 실행 중 언어 전환, 이름 붙은 인자, 복수형을 지원한다.
//! - 이 크레이트는 UI 툴킷을 모른다(gpui 의존 없음). 언어가 바뀌면 [`I18n::subscribe`]로 알려 준다.
//! - 키는 점으로 구분한다(`menu.file.open`). Fluent 파일에서는 점 대신 `-`를 쓴다(`menu-file-open`).
//! - 찾는 순서: 현재 언어 → 폴백(영어) → 키 그대로(한 번만 `log::warn!`).
//!
//! 자세한 사용법은 README.md.

mod josa;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

pub use fluent_bundle::FluentArgs;
pub use josa::attach as attach_josa;

/// 공통 카탈로그(바이너리에 내장). `(언어, 파일 이름, 내용)`.
pub const SHARED_CATALOGS: &[(&str, &str, &str)] = &[
    ("ko", "common.ftl", include_str!("../locales/ko/common.ftl")),
    ("en", "common.ftl", include_str!("../locales/en/common.ftl")),
];

/// 폴백 언어
pub const FALLBACK_LOCALE: &str = "en";
/// 전역 인스턴스의 처음 언어
pub const DEFAULT_LOCALE: &str = "ko";

/// 카탈로그 적재·언어 선택 오류
#[derive(Debug)]
pub enum Error {
    /// 언어 태그를 해석할 수 없다
    BadLocale(String),
    /// 등록되지 않은 언어
    UnknownLocale(String),
    /// Fluent 문법 오류(파일 이름 포함)
    Parse {
        source_name: String,
        details: Vec<String>,
    },
    /// 폴더나 파일을 읽지 못했다
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadLocale(s) => write!(f, "언어 태그를 해석할 수 없음: {s}"),
            Error::UnknownLocale(s) => write!(f, "등록되지 않은 언어: {s}"),
            Error::Parse {
                source_name,
                details,
            } => {
                write!(
                    f,
                    "카탈로그 문법 오류 ({source_name}): {}",
                    details.join("; ")
                )
            }
            Error::Io(e) => write!(f, "카탈로그 읽기 실패: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// 두 언어의 키 목록 차이
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageReport {
    pub base: String,
    pub locale: String,
    /// 기준 언어에는 있고 이 언어에는 없는 키(점 표기)
    pub missing: Vec<String>,
    /// 이 언어에만 있는 키(오타나 낡은 키)
    pub extra: Vec<String>,
}

impl CoverageReport {
    /// 빠진 키도 남는 키도 없다
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty() && self.extra.is_empty()
    }
}

struct LocaleData {
    bundle: FluentBundle<FluentResource>,
    /// Fluent 식별자(`-` 표기)
    ids: BTreeSet<String>,
    /// 파일 이름 → 마지막으로 넣은 (내용, 그 파일의 메시지·용어 이름). 같은 내용을 다시 넣는지 본다([`I18n::add_ftl`]).
    sources: HashMap<String, (String, Vec<String>)>,
    /// 메시지·용어(`-이름`) → 그것을 마지막으로 정한 파일 이름
    owner: HashMap<String, String>,
}

struct State {
    locales: BTreeMap<String, LocaleData>,
    active: String,
    fallback: String,
}

type Listener = Arc<dyn Fn(&str) + Send + Sync>;

/// 구독 해제용 번호
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubscriptionId(u64);

/// 문구 카탈로그 묶음. 보통은 [`global`]을 쓰고, 시험이나 격리가 필요할 때 직접 만든다.
pub struct I18n {
    state: RwLock<State>,
    generation: AtomicU64,
    listeners: Mutex<Vec<(u64, Listener)>>,
    next_id: AtomicU64,
    warned: Mutex<HashSet<(String, String)>>,
}

impl I18n {
    /// 빈 카탈로그. 현재 언어는 `active`, 폴백은 영어.
    pub fn new(active: &str) -> Self {
        I18n {
            state: RwLock::new(State {
                locales: BTreeMap::new(),
                active: active.to_string(),
                fallback: FALLBACK_LOCALE.to_string(),
            }),
            generation: AtomicU64::new(0),
            listeners: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(1),
            warned: Mutex::new(HashSet::new()),
        }
    }

    /// 공통 카탈로그([`SHARED_CATALOGS`])를 적재한 상태로 만든다.
    pub fn with_shared(active: &str) -> Self {
        let i = Self::new(active);
        for (locale, name, text) in SHARED_CATALOGS {
            i.add_ftl(locale, name, text)
                .expect("내장 공통 카탈로그는 올바르다");
        }
        i
    }

    /// Fluent 문자열 하나를 해당 언어에 더한다. 같은 키가 이미 있으면 **덮어쓴다**
    /// (앱 카탈로그가 공통 카탈로그를 바꿀 수 있다). 문법 오류가 있으면 아무것도 더하지 않는다.
    ///
    /// 같은 파일 이름으로 같은 내용을 다시 넣고 그 문구를 그 뒤에 다른 파일이 덮어쓰지 않았으면 카탈로그가 그대로이므로
    /// 아무것도 하지 않는다(세대 번호도 그대로). 앱을 다시 초기화할 때(시험 프로세스의 앱 여러 개) 열린 화면이
    /// 언어가 바뀐 줄로 알고 다시 만들지 않게 한다.
    pub fn add_ftl(&self, locale: &str, source_name: &str, text: &str) -> Result<(), Error> {
        let langid: LanguageIdentifier = locale
            .parse()
            .map_err(|_| Error::BadLocale(locale.to_string()))?;
        if self.already_loaded(&langid.to_string(), source_name, text) {
            return Ok(());
        }
        let res = FluentResource::try_new(text.to_string()).map_err(|(_, errs)| Error::Parse {
            source_name: source_name.to_string(),
            details: errs.iter().map(|e| format!("{e:?}")).collect(),
        })?;
        let ids: Vec<String> = res
            .entries()
            .filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_string()),
                _ => None,
            })
            .collect();
        // 덮어쓰기를 따지는 이름: 메시지와 용어(`-이름`)
        let owned: Vec<String> = res
            .entries()
            .filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_string()),
                fluent_syntax::ast::Entry::Term(t) => Some(format!("-{}", t.id.name)),
                _ => None,
            })
            .collect();
        let tag = langid.to_string();
        let mut st = self.state.write().unwrap();
        let data = st.locales.entry(tag).or_insert_with(|| {
            let mut bundle = FluentBundle::new_concurrent(vec![langid]);
            // 방향 표시 문자(FSI/PDI)는 화면에 그대로 보이므로 끈다.
            bundle.set_use_isolating(false);
            bundle
                .add_function("JOSA", |pos, _| match pos {
                    [word, FluentValue::String(pair)] => {
                        let w = match word {
                            FluentValue::String(s) => s.to_string(),
                            FluentValue::Number(n) => format!("{}", n.value),
                            _ => String::new(),
                        };
                        FluentValue::String(josa::attach(&w, pair).into())
                    }
                    _ => FluentValue::Error,
                })
                .expect("JOSA 함수 등록");
            LocaleData {
                bundle,
                ids: BTreeSet::new(),
                sources: HashMap::new(),
                owner: HashMap::new(),
            }
        });
        data.bundle.add_resource_overriding(res);
        for id in &owned {
            data.owner.insert(id.clone(), source_name.to_string());
        }
        data.sources
            .insert(source_name.to_string(), (text.to_string(), owned));
        data.ids.extend(ids);
        drop(st);
        self.bump();
        Ok(())
    }

    /// `source_name`으로 `text`를 이미 넣었고 그 파일의 문구를 다른 파일이 그 뒤에 덮어쓰지 않았다.
    fn already_loaded(&self, locale: &str, source_name: &str, text: &str) -> bool {
        let st = self.state.read().unwrap();
        let Some(data) = st.locales.get(locale) else {
            return false;
        };
        data.sources
            .get(source_name)
            .is_some_and(|(t, ids)| {
                t == text
                    && ids
                        .iter()
                        .all(|id| data.owner.get(id).is_some_and(|o| o == source_name))
            })
    }

    /// 폴더에서 적재한다: `<dir>/<언어>/*.ftl`(파일 이름 순). 적재한 파일 수를 돌려준다.
    /// 실행 중 카탈로그를 바꾸거나 서버에서 내려받은 파일을 쓸 때 사용한다.
    pub fn load_dir(&self, dir: &Path) -> Result<usize, Error> {
        let mut count = 0;
        let mut langs: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        langs.sort_by_key(|e| e.file_name());
        for lang in langs.into_iter().filter(|e| e.path().is_dir()) {
            let locale = lang.file_name().to_string_lossy().into_owned();
            let mut files: Vec<_> = std::fs::read_dir(lang.path())?.collect::<Result<_, _>>()?;
            files.sort_by_key(|e| e.file_name());
            for f in files {
                let p = f.path();
                if p.extension().is_some_and(|x| x == "ftl") {
                    let text = std::fs::read_to_string(&p)?;
                    self.add_ftl(&locale, &p.display().to_string(), &text)?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }

    /// 현재 언어 태그(등록된 이름, 예: `ko`). 이 스레드에 시험용 언어([`set_thread_locale`])가 있으면 그것.
    pub fn locale(&self) -> String {
        thread_locale().unwrap_or_else(|| self.state.read().unwrap().active.clone())
    }

    /// 등록된 언어 목록
    pub fn locales(&self) -> Vec<String> {
        self.state.read().unwrap().locales.keys().cloned().collect()
    }

    /// 언어를 바꾼다(재시작 불필요). `ko-KR`처럼 지역이 붙어도 같은 언어가 등록돼 있으면 고른다.
    /// 실제로 바뀌면 세대 번호를 올리고 구독자에게 알린다. 바뀐 뒤의 언어 태그를 돌려준다.
    ///
    /// 이 스레드에 시험용 언어가 걸려 있으면([`set_thread_locale`]) 전역 언어 대신 **그 스레드 언어만** 바꾼다 — 한 프로세스에서
    /// 나란히 도는 UI 시험 하나가 언어를 바꿔도(예: 영어 메뉴 확인) 다른 시험의 화면 문구·글 폭이 바뀌지 않게. 이때 세대 번호는
    /// 올리지만(그 스레드의 뷰가 다시 그려지게) 구독자에게는 알리지 않는다(구독자는 프로세스 전역 상태를 바꾼다).
    pub fn set_locale(&self, locale: &str) -> Result<String, Error> {
        let want: LanguageIdentifier = locale
            .parse()
            .map_err(|_| Error::BadLocale(locale.to_string()))?;
        if let Some(pinned) = thread_locale() {
            let chosen = Self::resolve(&self.state.read().unwrap(), &want, locale)?;
            if pinned != chosen {
                set_thread_locale(Some(&chosen));
                self.bump();
            }
            return Ok(chosen);
        }
        let chosen = {
            let mut st = self.state.write().unwrap();
            let chosen = Self::resolve(&st, &want, locale)?;
            if st.active == chosen {
                return Ok(chosen);
            }
            st.active = chosen.clone();
            chosen
        };
        self.bump();
        let listeners: Vec<Listener> = self
            .listeners
            .lock()
            .unwrap()
            .iter()
            .map(|(_, l)| l.clone())
            .collect();
        for l in listeners {
            l(&chosen);
        }
        Ok(chosen)
    }

    /// 등록된 언어 가운데 `want` 에 맞는 이름(정확히 같은 것, 없으면 같은 언어).
    fn resolve(st: &State, want: &LanguageIdentifier, asked: &str) -> Result<String, Error> {
        if st.locales.contains_key(&want.to_string()) {
            return Ok(want.to_string());
        }
        st.locales
            .keys()
            .find(|k| k.parse::<LanguageIdentifier>().is_ok_and(|l| l.language == want.language))
            .cloned()
            .ok_or_else(|| Error::UnknownLocale(asked.to_string()))
    }

    /// 카탈로그나 언어가 바뀔 때마다 올라가는 번호. 뷰가 캐시를 비교해 다시 그릴지 정한다.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// 언어 전환 알림을 받는다. 콜백은 새 언어 태그를 받는다.
    /// gpui-component의 언어(`set_locale`)나 창 다시 그리기를 여기에 연결한다(README 참고).
    pub fn subscribe(&self, f: impl Fn(&str) + Send + Sync + 'static) -> SubscriptionId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.listeners.lock().unwrap().push((id, Arc::new(f)));
        SubscriptionId(id)
    }

    /// 구독을 해제한다.
    pub fn unsubscribe(&self, id: SubscriptionId) {
        self.listeners.lock().unwrap().retain(|(i, _)| *i != id.0);
    }

    /// 키로 문구를 얻는다.
    pub fn tr(&self, key: &str) -> String {
        self.tr_args(key, &FluentArgs::new())
    }

    /// 인자를 넣어 문구를 얻는다. 인자 이름은 Fluent 변수 이름(`$count` → `"count"`).
    pub fn tr_args(&self, key: &str, args: &FluentArgs) -> String {
        let id = key.replace('.', "-");
        let st = self.state.read().unwrap();
        let over = thread_locale().filter(|l| st.locales.contains_key(l));
        let active: &str = over.as_deref().unwrap_or(&st.active);
        let mut tried: Vec<&str> = vec![active];
        if st.fallback != active {
            tried.push(&st.fallback);
        }
        for loc in tried {
            if let Some(data) = st.locales.get(loc)
                && let Some(msg) = data.bundle.get_message(&id)
                && let Some(pat) = msg.value()
            {
                let mut errs = vec![];
                let out = data.bundle.format_pattern(pat, Some(args), &mut errs);
                if !errs.is_empty() {
                    log::warn!("문구 서식 오류 [{loc}] {key}: {errs:?}");
                }
                return out.into_owned();
            }
            if loc == active {
                self.warn_once(loc, key);
            }
        }
        key.to_string()
    }

    /// 키가 현재 언어나 폴백에 있는가
    pub fn has(&self, key: &str) -> bool {
        let id = key.replace('.', "-");
        let st = self.state.read().unwrap();
        [&st.active, &st.fallback].iter().any(|l| {
            st.locales
                .get(*l)
                .is_some_and(|d| d.bundle.has_message(&id))
        })
    }

    /// `base` 언어를 기준으로 `locale`에 빠진 키와 남는 키를 알려 준다. CI 시험에서 쓴다.
    pub fn coverage(&self, base: &str, locale: &str) -> CoverageReport {
        let st = self.state.read().unwrap();
        let empty = BTreeSet::new();
        let b = st.locales.get(base).map_or(&empty, |d| &d.ids);
        let o = st.locales.get(locale).map_or(&empty, |d| &d.ids);
        let dotted = |s: &String| s.replace('-', ".");
        CoverageReport {
            base: base.to_string(),
            locale: locale.to_string(),
            missing: b.difference(o).map(dotted).collect(),
            extra: o.difference(b).map(dotted).collect(),
        }
    }

    /// `base`를 제외한 모든 등록 언어에 대해 [`coverage`](Self::coverage)를 낸다.
    pub fn coverage_all(&self, base: &str) -> Vec<CoverageReport> {
        self.locales()
            .iter()
            .filter(|l| *l != base)
            .map(|l| self.coverage(base, l))
            .collect()
    }

    fn bump(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    fn warn_once(&self, locale: &str, key: &str) {
        if self
            .warned
            .lock()
            .unwrap()
            .insert((locale.to_string(), key.to_string()))
        {
            log::warn!("문구 키 없음 [{locale}]: {key}");
        }
    }
}

static GLOBAL: LazyLock<I18n> = LazyLock::new(|| I18n::with_shared(DEFAULT_LOCALE));

/// 프로세스 전역 인스턴스(공통 카탈로그 적재, 처음 언어 `ko`). 앱은 시작할 때 자기 카탈로그를 더한다.
pub fn global() -> &'static I18n {
    &GLOBAL
}

/// 전역 카탈로그 세대를 지켜본다. 만들 때 한 번만 건 문구(입력란 플레이스홀더처럼 상태가 들고 있는 글)를
/// 언어를 바꾼 뒤 다시 걸 때 쓴다: 뷰의 `render`에서 [`LanguageWatch::changed`]가 참이면 다시 건다.
/// 그리는 글은 그릴 때마다 `t!`를 부르므로 이것이 필요 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageWatch {
    seen: u64,
}

impl LanguageWatch {
    /// 지금 세대를 본 것으로 시작한다.
    pub fn new() -> Self {
        Self { seen: global().generation() }
    }

    /// 다음 [`changed`](Self::changed)가 한 번 참이 되게 한다(시험: 전역 언어를 바꾸지 않고 다시 걸기 경로를 탄다).
    pub fn invalidate(&mut self) {
        self.seen = u64::MAX;
    }

    /// 마지막으로 본 뒤 언어나 카탈로그가 바뀌었으면 참(바뀐 한 번만).
    pub fn changed(&mut self) -> bool {
        self.changed_in(global())
    }

    /// [`changed`](Self::changed)를 주어진 인스턴스로(시험).
    pub fn changed_in(&mut self, i18n: &I18n) -> bool {
        let now = i18n.generation();
        let changed = now != self.seen;
        self.seen = now;
        changed
    }
}

impl Default for LanguageWatch {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    static THREAD_LOCALE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// 이 스레드에 시험용 언어([`set_thread_locale`])가 걸려 있는가. 걸려 있으면 [`I18n::set_locale`] 은 전역 언어를 바꾸지 않는다 —
/// 프로세스 전역 상태를 따로 바꾸는 쪽(예: gpui-component 내장 문구 언어)도 이때는 건드리지 않는다.
pub fn thread_locale_pinned() -> bool {
    THREAD_LOCALE.with(|l| l.borrow().is_some())
}

fn thread_locale() -> Option<String> {
    THREAD_LOCALE.with(|l| l.borrow().clone())
}

/// **시험용**: 이 스레드에서만 문구를 이 언어로 푼다(`None`이면 되돌림). 전역 언어·세대([`I18n::generation`])는 그대로라
/// 같은 프로세스에서 나란히 도는 다른 시험(다른 스레드)은 영향을 받지 않는다. 언어 전환 뒤 다시 그리기 경로는 부르는 쪽이
/// 직접 탄다(예: `lumi_shell::relocalize`). 등록되지 않은 언어면 무시한다.
///
/// 걸어 둔 동안은 [`I18n::set_locale`] 도 이 스레드 언어만 바꾼다(앱의 언어 전환 명령을 시험하는 스레드가 다른 시험을 흔들지 않게).
pub fn set_thread_locale(locale: Option<&str>) {
    THREAD_LOCALE.with(|l| *l.borrow_mut() = locale.map(str::to_string));
}

/// 전역 인스턴스로 문구를 얻는다.
pub fn t(key: &str) -> String {
    global().tr(key)
}

/// 전역 인스턴스로 문구를 얻는다(인자 포함). 보통은 [`t!`] 매크로를 쓴다.
pub fn t_args(key: &str, args: &FluentArgs) -> String {
    global().tr_args(key, args)
}

/// 문구 얻기: `t!("common.ok")`, `t!("common.confirm_delete", name = "거래처")`.
#[macro_export]
macro_rules! t {
    ($key:expr) => { $crate::t($key) };
    ($key:expr, $($name:ident = $val:expr),+ $(,)?) => {{
        let mut args = $crate::FluentArgs::new();
        $( args.set(stringify!($name), $val); )+
        $crate::t_args($key, &args)
    }};
}
