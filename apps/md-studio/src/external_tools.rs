//! 설정 > 외부 도구(원본 `LumiMD.Plugins` — Pandoc·kordoc 설치 관리 화면의 앱 몫).
//!
//! 설정 대화상자의 한 쪽(2026-11-07, 예전 도구 > 외부 도구... 대화상자). 명령 `tools.external`(명령 팔레트)은 설정 대화상자를
//! 이 쪽으로 연다. 「Pandoc 사용」·경로는 설정 값이라 다른 칸처럼 [저장]에서 쓰고 [취소]로 되돌린다([`apply_prefs`]가 되돌린 값을
//! 다시 건다). **[다운로드]·[제거]·[새 버전 확인]은 누르는 즉시 일어나고 [취소]로 되돌리지 않는다**(쪽 안에 한 줄로 알린다).
//!
//! - Pandoc: 찾은 자리(설정한 경로 > PATH·흔한 설치 자리)·판(`pandoc --version` 첫 줄, 백그라운드)을 보이고,
//!   경로를 직접 적을 수 있다(`[tools] pandoc_path`, 비우면 자동으로 찾기). [설치 안내]는 공식 설치 쪽을 브라우저로 연다
//!   (사용자가 누를 때만 — 앱은 내려받지 않는다).
//! - kordoc: 원본은 Node 도구 kordoc 을 받아 HWP·HWPX·PDF 를 들여왔다. 여기는 HWPX 를 직접 읽고(파일 > 아래한글 문서
//!   가져오기) kordoc 연결은 없어 「지원하지 않음」으로 보인다.
//! - [내려받기](원본 `MdInstallPlugin`): 앱에 적은 판·SHA-256(`md_studio_export::pandoc::install`, 원본과 같은 3.11)만 받는다.
//!   GitHub 릴리스 자리(github.com·*.githubusercontent.com, `lumi-rest` NetGuard)에서 `lumi-update` 내려받기 길로 받으며 해시를
//!   세고, **풀기 전에** 맞춰 본다(다르면 버리고 알림). 받는 동안은 `.part`, 동시에 두 번 받지 않는다. 데이터 폴더 `tools\pandoc\`
//!   에 풀고(맨 위 폴더 벗김·경로 검사·크기 한도), 실행 파일 머리(PE)를 확인한다. [제거]는 그 폴더째(받은 것만 — PATH 의 것은
//!   건드리지 않는다). 찾는 차례: 직접 적은 경로 > 받아 둔 것 > PATH. 판·해시를 적은 것은 Windows x86_64 뿐 — 다른 OS 는 설치 안내.
//! - 원본과 다른 점: 원본은 도구 폴더에 납작하게 풀었다(`ExtractFlat`). 여기는 `pandoc\` 폴더째라 제거가 다른 파일을 건드리지 않는다.
//! - **이어받기**(원본 `TSCHttpClient.DownloadResumable`, 10차): `lumi_update::resume` — 끊기거나 [중지]하면 `.part`·`.part.meta`
//!   를 남기고, 다음 [내려받기]가 `Range`·`If-Range`(ETag)로 이어 받는다. 해시는 앞부분까지 다시 세어 전체로 맞춰 본다.
//! - **새 판 확인**(원본 `MdPluginLatest`, 10차): 사용자가 [새 판 확인]을 누를 때만 GitHub API `releases/latest` 를 한 번 묻는다
//!   (`lumi_update::plugin` — 받을 파일이 있고, 주소가 `github.com/jgm/pandoc/releases/download/` 이고, 자산 `digest` SHA-256 이 있을
//!   때만 「새 판」). [새 판 내려받기]는 확인 대화상자 뒤에 그 주소·digest 로 같은 설치 길을 탄다 — **digest 와 다르면 설치하지 않는다**.
//!   자동으로 묻거나 받거나 실행하지 않는다.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::Button,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, LabelWidth};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use serde::{Deserialize, Serialize};

gpui_kit::actions!(md_tools_ext, [ExternalTools]);

const PANDOC_INSTALL_URL: &str = "https://pandoc.org/installing.html";

/// `[tools]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct ToolPrefs {
    /// Pandoc 실행 파일(비우면 자동으로 찾기).
    pub pandoc_path: String,
    /// Pandoc 을 쓴다(원본 `usePandoc`). 끄면 PATH 에 있어도 **없는 것으로 친다** — 내보내기 갈래·들여오기·MCP 모두.
    /// **기본 끔**(2026-11-15, docs/94 4.1절 3 — 원본 기본과 같다): 실제 Pandoc 으로 확인한 갈래가 적어 사용자가 설정 > 시스템 >
    /// 외부 도구에서 켠 뒤에만 쓴다(그 전에는 PATH 에 있어도 내보내기 갈래·들여오기·MCP 에 나오지 않는다). 거짓이면 파일에 쓰지 않는다 —
    /// 켠 사람의 설정 파일에는 `use_pandoc = true` 가 남는다. (2026-11-15 전에는 기본 켬·참이면 쓰지 않음이었다: 그때 일부러 끈 사람의
    /// `use_pandoc = false` 는 그대로 읽히고, 칸이 없던 파일은 새 기본인 끔이 된다.)
    #[serde(skip_serializing_if = "is_false")]
    pub use_pandoc: bool,
}

impl Default for ToolPrefs {
    fn default() -> Self {
        Self { pandoc_path: String::new(), use_pandoc: false }
    }
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[cfg(not(test))]
static USE_PANDOC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// 시험은 앱을 스레드마다 띄우므로 스레드마다 따로 둔다(병렬 시험이 서로의 값을 덮지 않게)
#[cfg(test)]
thread_local! {
    static USE_PANDOC_T: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn store_use_pandoc(on: bool) {
    #[cfg(not(test))]
    USE_PANDOC.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    USE_PANDOC_T.with(|c| c.set(on));
}

/// Pandoc 을 쓰기로 했는가(끄면 찾지 않는다 — 원본 `FindPandoc` 첫 줄).
pub(crate) fn pandoc_enabled() -> bool {
    #[cfg(not(test))]
    return USE_PANDOC.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return USE_PANDOC_T.with(|c| c.get());
}

/// Pandoc 사용을 켜고 끈다(설정에 적고 바로 건다).
pub(crate) fn set_use_pandoc(on: bool, cx: &mut App) {
    store_use_pandoc(on);
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.media.tools.use_pandoc = on);
    lumi_shell::refresh_menus(cx);
}

static PANDOC_OVERRIDE: RwLock<Option<PathBuf>> = RwLock::new(None);

/// 설정이 정한 Pandoc(있는 파일일 때만), 없으면 받아 둔 Pandoc. 내보내기가 PATH 찾기보다 먼저 본다.
pub(crate) fn pandoc_override() -> Option<PathBuf> {
    PANDOC_OVERRIDE.read().ok().and_then(|g| g.clone()).or_else(|| tools_dir().and_then(|d| md_studio_export::pandoc::install::installed_exe(&d)))
}

/// 내려받은 도구를 두는 자리(데이터 폴더 `tools`, 원본 `userdata\tools` — 로밍하지 않는 쪽).
fn tools_dir() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join("tools"))
}

/// 받는 중(원본 `GInstalling` — 창을 닫았다 다시 열어도 두 번 받지 않는다).
static INSTALLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 받기 중지(원본 `ACancel`). 받은 앞부분은 남는다(다음에 이어 받기).
static CANCEL: std::sync::LazyLock<std::sync::Arc<std::sync::atomic::AtomicBool>> = std::sync::LazyLock::new(Default::default);

/// 받을 것: (주소, 기대 SHA-256). `None` = 앱에 적은 판.
type Source = Option<(String, String)>;

/// 앱에 적은 판(또는 [새 판 확인]이 준 판)의 받을 주소·해시.
fn source_of(src: &Source) -> Result<(String, String), String> {
    use md_studio_export::pandoc::install;
    match src {
        Some((u, h)) => Ok((u.clone(), h.clone())),
        None => {
            let url = install::asset_url().ok_or_else(|| t!("mdtools.pandoc.no_package"))?;
            let want = install::expected_sha256().ok_or_else(|| t!("mdtools.pandoc.no_hash"))?.to_string();
            Ok((url, want))
        }
    }
}

/// 받아 둘 zip 자리(이어받기는 이 이름 + `.part`).
fn zip_path(tools: &Path) -> PathBuf {
    tools.join("pandoc.download.zip")
}

/// Pandoc 저장소의 최신 판 묻기 규칙(원본 `TMdPlugin.Repo`·`AssetName`).
/// 이 앱의 이름표(User-Agent 등). 앱 업데이트 모듈(`update_install`, 패키지 밖 실행만)과 따로 둔다 — Pandoc 받기는 스토어 판에도 있다.
const APP_ID: lumi_update::AppIdentity = lumi_update::AppIdentity::new(crate::APP_NAME, &[]);

fn latest_spec() -> lumi_update::plugin::PluginSpec {
    use md_studio_export::pandoc::install;
    lumi_update::plugin::PluginSpec { repo: install::REPO.into(), tag_prefix: String::new(), asset_name: install::ASSET_PATTERN.into() }
}

/// 받기(이어받기) → 해시 → 풀기 → 실행 파일 확인(배경 스레드). 진행은 `progress(받은, 전체)`.
fn install_pandoc(tools: PathBuf, src: Source, progress: impl FnMut(u64, Option<u64>)) -> Result<PathBuf, String> {
    install_pandoc_from(tools, src, lumi_update::github::ASSET_HOSTS.iter().map(|s| s.to_string()).collect(), progress)
}

fn install_pandoc_from(tools: PathBuf, src: Source, hosts: Vec<String>, progress: impl FnMut(u64, Option<u64>)) -> Result<PathBuf, String> {
    use lumi_update::{resume, stage};
    use md_studio_export::pandoc::install;
    let (url, want) = source_of(&src)?;
    // ★확인할 값이 없으면 받지도 않는다(원본 — 40MB 를 받고 나서 거절하면 기다린 값만 치른다)
    if !install::is_sha256_hex(&want) {
        return Err(t!("mdtools.pandoc.no_hash"));
    }
    let zip = zip_path(&tools);
    let limits = stage::Limits { max_zip: 200 * 1024 * 1024, max_total: 800 * 1024 * 1024, ..stage::Limits::default() };
    let cancel = CANCEL.clone();
    cancel.store(false, std::sync::atomic::Ordering::SeqCst);
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let got = rt.block_on(resume::download_resumable_for(APP_ID, &url, &zip, &hosts, env!("CARGO_PKG_VERSION"), limits, cancel.clone(), progress)).map_err(|e| match e {
        stage::StageError::Cancelled => t!("mdtools.pandoc.stopped"),
        e => t!("mdtools.pandoc.download_failed", message = e.to_string()),
    })?;
    // ★풀기 전에 맞춰 본다 — 풀고 나면 이미 실행 파일이 제자리에 놓인다(다르면 verify_hash 가 zip 을 지운다)
    let checked = stage::verify_hash(&zip, &got, &want).map_err(|_| t!("mdtools.pandoc.hash_mismatch"));
    let result = checked.and_then(|()| {
        let dest = tools.join(install::FOLDER);
        let staging = tools.join(format!("{}.staging", install::FOLDER));
        let _ = std::fs::remove_dir_all(&staging);
        stage::extract(&zip, &staging, limits, &cancel).map_err(|e| t!("mdtools.pandoc.install_failed", message = e.to_string()))?;
        // zip 의 맨 위 폴더(pandoc-3.11)는 extract 가 벗긴다 — 실행 파일은 맨 위에 있어야 한다
        let exe = Some(staging.join(if cfg!(windows) { "pandoc.exe" } else { "pandoc" })).filter(|p| p.is_file()).ok_or_else(|| t!("mdtools.pandoc.main_missing"))?;
        stage::check_executable(&exe).map_err(|e| t!("mdtools.pandoc.install_failed", message = e.to_string()))?;
        // 옛 판을 지우고 새 판으로 이름 바꾸기(받은 것이 다 맞을 때만 자리를 바꾼다)
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&staging, &dest).map_err(|e| t!("mdtools.pandoc.install_failed", message = e.to_string()))?;
        install::installed_exe(&tools).ok_or_else(|| t!("mdtools.pandoc.main_missing"))
    });
    let _ = std::fs::remove_file(&zip);
    let _ = std::fs::remove_dir_all(tools.join(format!("{}.staging", install::FOLDER)));
    result
}

/// [새 판 확인] 결과.
#[derive(Clone, Debug, PartialEq)]
enum Latest {
    Checking,
    Newer(lumi_update::plugin::PluginRelease),
    Same(String),
    Failed(String),
}

fn latest_text(e: &lumi_update::plugin::LatestError) -> String {
    use lumi_update::plugin::LatestError as E;
    match e {
        E::Failed(_) => t!("mdtools.pandoc.latest_failed"),
        E::NoAsset(v) => t!("mdtools.pandoc.latest_no_asset", version = v.clone()),
        E::BadUrl => t!("mdtools.pandoc.latest_bad_url"),
        E::NoHash(v) => t!("mdtools.pandoc.latest_no_hash", version = v.clone()),
    }
}

/// 묻기(배경 스레드). `installed` = 지금 판 글(`pandoc 3.11`, 없으면 앱에 적은 판과 견준다).
fn check_latest(api_base: &str, installed: Option<&str>) -> Latest {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(_) => return Latest::Failed(t!("mdtools.pandoc.latest_failed")),
    };
    match rt.block_on(lumi_update::plugin::fetch_latest(api_base, &latest_spec(), APP_ID, env!("CARGO_PKG_VERSION"))) {
        Err(e) => {
            log::warn!("Pandoc 새 판 확인 실패: {e}");
            Latest::Failed(latest_text(&e))
        }
        Ok(r) => {
            let have = installed.unwrap_or(md_studio_export::pandoc::install::VERSION);
            if lumi_update::plugin::compare_versions(&r.version, have).is_gt() { Latest::Newer(r) } else { Latest::Same(r.version) }
        }
    }
}

fn valid_pandoc(p: &str) -> Option<PathBuf> {
    let path = PathBuf::from(p.trim());
    let name = path.file_stem()?.to_string_lossy().to_ascii_lowercase();
    (path.is_file() && name == "pandoc").then_some(path)
}

fn set_override(p: &str) {
    if let Ok(mut w) = PANDOC_OVERRIDE.write() {
        *w = valid_pandoc(p);
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    crate::ext::ext_menus::ensure(reg)?;
    reg.register(ActionSpec::new("tools.external", ExternalTools).icon(Lucide::Wrench).menu(crate::ext::ext_menus::TOOLS, 600))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    apply_prefs(cx);
    // 설정 대화상자의 「외부 도구」 쪽으로 연다(2026-11-07, 예전 별도 대화상자)
    cx.on_action(|_: &ExternalTools, cx| {
        crate::with_window(cx, |window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::ExternalTools, window, cx))
    });
}

/// 설정 `[tools]` 값(경로·Pandoc 사용)을 실행 중 값에 건다. 시작할 때, 설정 대화상자 [취소]로 값을 되돌린 뒤.
pub(crate) fn apply_prefs(cx: &App) {
    let tools = crate::media_prefs::current(cx).tools;
    set_override(&tools.pandoc_path);
    store_use_pandoc(tools.use_pandoc);
}

pub(crate) struct ToolsView {
    path: Entity<InputState>,
    error: Option<String>,
    version: Option<String>,
    /// 받는 중 진행 글(받은 MB / 전체 MB).
    progress: Option<String>,
    /// [새 판 확인] 결과.
    latest: Option<Latest>,
    _sub: Subscription,
}

impl ToolsView {
    /// 받다 만 파일이 있으면 그 크기 안내(받는 중에는 진행 글이 대신).
    fn resumable_hint(&self) -> Option<String> {
        if self.progress.is_some() {
            return None;
        }
        let tools = tools_dir()?;
        let url = md_studio_export::pandoc::install::asset_url()?;
        let mut n = lumi_update::resume::resumable_bytes(&zip_path(&tools), &url);
        if n == 0
            && let Some(Latest::Newer(r)) = &self.latest
        {
            n = lumi_update::resume::resumable_bytes(&zip_path(&tools), &r.url);
        }
        (n > 0).then(|| t!("mdtools.pandoc.resumable", mb = (n >> 20).max(1) as i64))
    }

    fn found(&self) -> Option<PathBuf> {
        if !pandoc_enabled() {
            return None;
        }
        pandoc_override().or_else(crate::export::pandoc)
    }

    /// [내려받기]: 받을 크기를 먼저 알리고(확인), 배경에서 받아 해시를 맞춘 뒤 푼다. `latest` = [새 판 확인]이 준 판.
    fn ask_install(&mut self, latest: Option<lumi_update::plugin::PluginRelease>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tools) = tools_dir() else {
            self.error = Some(t!("mdtools.pandoc.no_data_dir"));
            cx.notify();
            return;
        };
        let weak = cx.entity().downgrade();
        lumi_shell::confirm::open_destructive(
            "HelpExport",
            window,
            cx,
            {
                let latest = latest.clone();
                move |alert, _, _| {
                    use md_studio_export::pandoc::install;
                    let text = match &latest {
                        Some(r) => t!("mdtools.pandoc.download_latest_confirm", version = r.version.clone()),
                        None => t!("mdtools.pandoc.download_confirm", version = install::VERSION, mb = install::DOWNLOAD_MB as i64),
                    };
                    alert.title(t!("mdtools.title")).description(text)
                }
            },
            || t!("mdtools.pandoc.download").into(),
            move |_, cx| {
                let src = latest.as_ref().map(|r| (r.url.clone(), r.sha256.clone()));
                let _ = weak.update(cx, |v, cx| v.start_install(tools.clone(), src.clone(), cx));
            },
        );
    }

    fn start_install(&mut self, tools: PathBuf, src: Source, cx: &mut Context<Self>) {
        use std::sync::atomic::Ordering;
        if INSTALLING.swap(true, Ordering::SeqCst) {
            self.error = Some(t!("mdtools.pandoc.already"));
            cx.notify();
            return;
        }
        self.error = None;
        self.progress = Some(t!("mdtools.pandoc.downloading", got = 0i64, total = "?"));
        cx.notify();
        let (tx, rx) = futures::channel::mpsc::unbounded::<(u64, Option<u64>)>();
        let job = cx.background_spawn(async move {
            let r = install_pandoc(tools, src, move |got, total| {
                let _ = tx.unbounded_send((got, total));
            });
            INSTALLING.store(false, std::sync::atomic::Ordering::SeqCst);
            r
        });
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            let mut rx = rx;
            let mut last = 0u64;
            while let Some((got, total)) = rx.next().await {
                // 1MB 마다만 다시 그린다
                if got >= last + (1 << 20) || total.is_some_and(|t| got >= t) {
                    last = got;
                    let total = total.map_or("?".to_string(), |t| (t >> 20).to_string());
                    if this.update(cx, |v, cx| {
                        v.progress = Some(t!("mdtools.pandoc.downloading", got = (got >> 20) as i64, total = total));
                        cx.notify();
                    }).is_err()
                    {
                        break;
                    }
                }
            }
            let r = job.await;
            let _ = this.update(cx, |v, cx| {
                v.progress = None;
                match r {
                    Ok(_) => {
                        v.latest = None;
                        cx.defer(lumi_shell::refresh_menus);
                        v.probe(cx);
                    }
                    Err(e) => v.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// [제거]: 받아 둔 폴더만 지운다(PATH 의 Pandoc·직접 적은 경로는 건드리지 않는다).
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = tools_dir().map(|d| d.join(md_studio_export::pandoc::install::FOLDER)) else { return };
        let weak = cx.entity().downgrade();
        lumi_shell::confirm::open_destructive(
            "HelpExport",
            window,
            cx,
            |alert, _, _| alert.title(t!("mdtools.title")).description(t!("mdtools.pandoc.remove_confirm")),
            || t!("mdtools.pandoc.remove").into(),
            move |_, cx| {
                let r = std::fs::remove_dir_all(&dir);
                let _ = weak.update(cx, |v, cx| {
                    if let Err(e) = r {
                        v.error = Some(t!("mdtools.pandoc.install_failed", message = e.to_string()));
                    }
                    cx.defer(lumi_shell::refresh_menus);
                    v.probe(cx);
                });
            },
        );
    }

    /// [새 판 확인](사용자가 누를 때만 — 원본은 설정 창을 열 때마다 물었다).
    fn check(&mut self, cx: &mut Context<Self>) {
        self.latest = Some(Latest::Checking);
        cx.notify();
        let installed = self.version.clone();
        let task = cx.background_spawn(async move { check_latest(lumi_update::github::API_BASE, installed.as_deref()) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                v.latest = Some(r);
                cx.notify();
            });
        })
        .detach();
    }

    /// 판을 백그라운드에서 묻는다(창이 멈추지 않게).
    fn probe(&mut self, cx: &mut Context<Self>) {
        self.version = None;
        let Some(exe) = self.found() else {
            cx.notify();
            return;
        };
        let task = cx.background_spawn(async move { version_of(&exe) });
        cx.spawn(async move |this, cx| {
            let v = task.await;
            let _ = this.update(cx, |t, cx| {
                t.version = v;
                cx.notify();
            });
        })
        .detach();
    }
}

fn version_of(exe: &Path) -> Option<String> {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().next().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())
}

impl Render for ToolsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let status = match (self.found(), &self.version) {
            _ if !pandoc_enabled() => t!("mdtools.pandoc.off"),
            (Some(p), Some(v)) => t!("mdtools.pandoc.found", path = p.display().to_string(), version = v.clone()),
            (Some(p), None) => t!("mdtools.pandoc.found_nover", path = p.display().to_string()),
            (None, _) => t!("mdtools.pandoc.missing"),
        };
        v_flex()
            .debug_selector(|| "mdtools-page".into())
            .gap(dialog_kit::row_gap(cx))
            .child(dialog_kit::group_first("Pandoc", cx))
            .child(dialog_kit::hint_text(t!("mdtools.pandoc.summary"), cx))
            .child(
                gpui_kit::component::checkbox::Checkbox::new("mdtools-use-pandoc").small().label(t!("mdtools.pandoc.use")).checked(pandoc_enabled()).on_click(
                    cx.listener(|_, on: &bool, _, cx| {
                        set_use_pandoc(*on, cx);
                        cx.notify();
                    }),
                ),
            )
            .child(dialog_kit::field_row(t!("mdtools.status"), LabelWidth::Short, div().text_color(theme.foreground).child(status), cx))
            .child(dialog_kit::field_row(t!("mdtools.pandoc.path"), LabelWidth::Short, Input::new(&self.path).small(), cx))
            .when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
            .when_some(self.progress.clone(), |d, p| d.child(dialog_kit::hint_text(p, cx)))
            .when_some(self.resumable_hint(), |d, p| d.child(dialog_kit::hint_text(p, cx)))
            .when_some(self.latest.clone(), |d, l| {
                let text = match &l {
                    Latest::Checking => t!("mdtools.pandoc.checking"),
                    Latest::Newer(r) => t!("mdtools.pandoc.latest_newer", version = r.version.clone()),
                    Latest::Same(v) => t!("mdtools.pandoc.latest_same", version = v.clone()),
                    Latest::Failed(e) => e.clone(),
                };
                d.child(if matches!(l, Latest::Failed(_)) { dialog_kit::error_text(text, cx).into_any_element() } else { dialog_kit::hint_text(text, cx).into_any_element() })
            })
            .child(
                gpui_kit::component::h_flex()
                    .gap_2()
                    .flex_wrap()
                    .when(OFFER_DOWNLOAD && md_studio_export::pandoc::install::asset_url().is_some(), |d| {
                        let installed = tools_dir().and_then(|t| md_studio_export::pandoc::install::installed_exe(&t)).is_some();
                        let busy = self.progress.is_some();
                        let newer = match &self.latest {
                            Some(Latest::Newer(r)) => Some(r.clone()),
                            _ => None,
                        };
                        d.child(
                            Button::new("mdtools-download")
                                .small()
                                .outline()
                                .icon(Lucide::Download)
                                .label(t!("mdtools.pandoc.download"))
                                .tooltip(t!("mdtools.pandoc.download_tip", mb = md_studio_export::pandoc::install::DOWNLOAD_MB as i64))
                                .disabled(busy)
                                .on_click(cx.listener(|v, _, window, cx| v.ask_install(None, window, cx))),
                        )
                        .when(busy, |d| {
                            d.child(Button::new("mdtools-stop").small().outline().icon(Lucide::CircleStop).label(t!("mdtools.pandoc.stop")).on_click(|_, _, _| {
                                CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
                            }))
                        })
                        .child(
                            Button::new("mdtools-check")
                                .small()
                                .outline()
                                .icon(Lucide::RefreshCw)
                                .label(t!("mdtools.pandoc.check_latest"))
                                .disabled(busy || matches!(self.latest, Some(Latest::Checking)))
                                .on_click(cx.listener(|v, _, _, cx| v.check(cx))),
                        )
                        .when_some(newer, |d, r| {
                            d.child(
                                Button::new("mdtools-download-latest")
                                    .small()
                                    .outline()
                                    .icon(Lucide::Download)
                                    .label(t!("mdtools.pandoc.download_latest"))
                                    .disabled(busy)
                                    .on_click(cx.listener(move |v, _, window, cx| v.ask_install(Some(r.clone()), window, cx))),
                            )
                        })
                        .when(installed, |d| {
                            d.child(
                                Button::new("mdtools-remove")
                                    .small()
                                    .outline()
                                    .label(t!("mdtools.pandoc.remove"))
                                    .disabled(busy)
                                    .on_click(cx.listener(|v, _, window, cx| v.remove(window, cx))),
                            )
                        })
                    })
                    .child(Button::new("mdtools-install").small().outline().icon(Lucide::ExternalLink).label(t!("mdtools.pandoc.install")).on_click(|_, _, cx| {
                        cx.open_url(PANDOC_INSTALL_URL);
                    })),
            )
    }
}

/// 앱 안에서 Pandoc 을 내려받는 단추([내려받기]·[새 판 확인]·[제거])를 보이는가. 실제 내려받기(40 MB)를 확인한 적이 없고 박아 둔
/// 판·해시가 Windows x64 뿐이라 숨긴다(2026-11-13 재검토, 코드는 남긴다) — 경로 지정과 설치 안내만 보인다.
const OFFER_DOWNLOAD: bool = false;

/// 설정 「외부 도구」 쪽을 만든다(설정 대화상자가 처음 이 쪽을 보일 때).
pub(crate) fn new_page(window: &mut Window, cx: &mut App) -> Entity<ToolsView> {
    let current = crate::media_prefs::current(cx).tools.pandoc_path;
    let path = cx.new(|cx| InputState::new(window, cx).placeholder(t!("mdtools.pandoc.auto")).default_value(current));
    // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
    lumi_shell::relocalize::track_placeholder(&path, "mdtools.pandoc.auto", window, cx);
    let view = cx.new(|cx| {
        let sub = cx.subscribe(&path, |this: &mut ToolsView, input, ev: &InputEvent, cx| {
            if !matches!(ev, InputEvent::Change) {
                return;
            }
            let v = input.read(cx).value().trim().to_string();
            this.path_changed(v, cx);
        });
        let mut v = ToolsView { path: path.clone(), error: None, version: None, progress: None, latest: None, _sub: sub };
        v.probe(cx);
        v
    });
    #[cfg(test)]
    cx.set_global(ToolsHandle(view.downgrade()));
    view
}

/// 시험용: 지금 만든 「외부 도구」 쪽.
#[cfg(test)]
pub(crate) struct ToolsHandle(pub WeakEntity<ToolsView>);
#[cfg(test)]
impl Global for ToolsHandle {}

impl ToolsView {
    /// 경로 칸 글이 바뀜: 틀리면 오류만, 맞으면(비우기 포함) 설정에 적고 바로 건다.
    fn path_changed(&mut self, v: String, cx: &mut Context<Self>) {
        if !v.is_empty() && valid_pandoc(&v).is_none() {
            self.error = Some(t!("mdtools.pandoc.bad_path"));
            cx.notify();
            return;
        }
        self.error = None;
        set_override(&v);
        lumi_shell::update_app_prefs::<crate::Prefs>(cx, move |p| p.media.tools.pandoc_path = v.clone());
        // 내보내기 메뉴의 Pandoc 항목이 다시 판단하게
        cx.defer(lumi_shell::refresh_menus);
        self.probe(cx);
    }
}

#[cfg(test)]
impl ToolsView {
    /// 시험용: 경로 칸에 글을 쳤을 때와 같다.
    pub(crate) fn type_path_for_test(&mut self, text: &str, cx: &mut Context<Self>) {
        self.path_changed(text.trim().to_string(), cx);
    }
    pub(crate) fn error_for_test(&self) -> Option<String> {
        self.error.clone()
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 가짜 x64 PE 머리(실행하지 않는다 — `check_executable` 은 머리만 본다).
    fn fake_exe() -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        b.extend((0..200_000u32).flat_map(|i| i.wrapping_mul(2654435761).to_le_bytes()));
        b
    }

    fn fake_zip() -> Vec<u8> {
        use std::io::Write as _;
        let mut cur = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut cur);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            // 그 OS 의 실행 파일 이름(받을 배포 파일은 지금 Windows 판뿐이지만 이어 받기·해시·풀기 길은 OS 와 상관없다)
            w.start_file(if cfg!(windows) { "pandoc-9.9/pandoc.exe" } else { "pandoc-9.9/pandoc" }, opts).unwrap();
            w.write_all(&fake_exe()).unwrap();
            w.finish().unwrap();
        }
        cur.into_inner()
    }

    /// 가짜 릴리스 서버: 첫 요청은 반에서 끊고, `Range` 요청에는 206. 받은 요청 머리를 돌려준다.
    fn serve_cut(body: Vec<u8>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                s2.lock().unwrap().push(head.clone());
                let range = head.lines().find_map(|l| l.strip_prefix("range: bytes=")).and_then(|r| r.trim().trim_end_matches('-').parse::<usize>().ok());
                match range {
                    None => {
                        let _ = s.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\netag: \"p1\"\r\nconnection: close\r\n\r\n", body.len()).as_bytes());
                        let _ = s.write_all(&body[..body.len() / 2]);
                    }
                    Some(start) => {
                        let rest = &body[start..];
                        let _ = s.write_all(
                            format!("HTTP/1.1 206 P\r\ncontent-range: bytes {start}-{}/{}\r\ncontent-length: {}\r\netag: \"p1\"\r\nconnection: close\r\n\r\n", body.len() - 1, body.len(), rest.len()).as_bytes(),
                        );
                        let _ = s.write_all(rest);
                    }
                }
            }
        });
        (addr, seen)
    }

    /// 10차: 끊긴 Pandoc 받기는 `.part` 를 남기고, 다시 누르면 `Range`·`If-Range` 로 이어 받아 SHA-256 을 맞춘 뒤 푼다.
    /// 기대 해시와 다르면 풀지 않는다(이어 붙인 결과도 같은 검사를 지난다).
    #[test]
    fn pandoc_download_resumes_and_checks_the_hash() {
        let zip = fake_zip();
        let sha = {
            let d = tempfile::tempdir().unwrap();
            std::fs::write(d.path().join("z"), &zip).unwrap();
            lumi_update::stage::sha256_file(&d.path().join("z")).unwrap()
        };
        let (addr, seen) = serve_cut(zip.clone());
        let tools = tempfile::tempdir().unwrap();
        let src = Some((format!("http://{addr}/pandoc-9.9-windows-x86_64.zip"), sha.clone()));
        let first = install_pandoc_from(tools.path().to_path_buf(), src.clone(), vec![addr.clone()], |_, _| {});
        assert!(first.is_err(), "첫 받기는 끊긴다: {first:?}");
        let kept = lumi_update::resume::resumable_bytes(&zip_path(tools.path()), &src.as_ref().unwrap().0);
        assert!(kept > 0 && kept < zip.len() as u64, "{kept}");
        let mut last = (0, None);
        let exe = install_pandoc_from(tools.path().to_path_buf(), src.clone(), vec![addr.clone()], |g, t| last = (g, t)).expect("이어 받기 → 풀기");
        assert_eq!(exe, tools.path().join("pandoc").join(if cfg!(windows) { "pandoc.exe" } else { "pandoc" }));
        assert_eq!(last, (zip.len() as u64, Some(zip.len() as u64)));
        assert!(seen.lock().unwrap()[1].contains(&format!("range: bytes={kept}-")));
        assert!(!zip_path(tools.path()).exists() && !lumi_update::resume::part_path(&zip_path(tools.path())).exists());
        // 해시가 다르면 받은 뒤 풀지 않는다
        let (addr2, _) = serve_cut(zip.clone());
        let tools2 = tempfile::tempdir().unwrap();
        let bad = Some((format!("http://{addr2}/p.zip"), "0".repeat(64)));
        let _ = install_pandoc_from(tools2.path().to_path_buf(), bad.clone(), vec![addr2.clone()], |_, _| {});
        let r = install_pandoc_from(tools2.path().to_path_buf(), bad, vec![addr2], |_, _| {});
        assert_eq!(r, Err(t!("mdtools.pandoc.hash_mismatch")));
        assert!(!tools2.path().join("pandoc").exists());
        // 해시가 16진 64자가 아니면 받지도 않는다
        assert_eq!(install_pandoc_from(tools2.path().to_path_buf(), Some(("http://127.0.0.1:9/x.zip".into(), "abc".into())), vec![], |_, _| {}), Err(t!("mdtools.pandoc.no_hash")));
    }

    /// 10차: [새 판 확인] — 가짜 GitHub API 의 최신 릴리스가 받을 파일·digest·저장소 자리를 갖추면 「새 판」, 판이 같으면 「최신」.
    #[test]
    fn latest_release_check_reads_the_fake_api() {
        use std::io::{Read as _, Write as _};
        let serve = |body: String| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            std::thread::spawn(move || {
                if let Some(Ok(mut s)) = listener.incoming().next() {
                    let mut buf = vec![0u8; 4096];
                    let _ = s.read(&mut buf);
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes());
                }
            });
            format!("http://{addr}")
        };
        let rel = |tag: &str, digest: bool| {
            let mut a = serde_json::json!({"name": format!("pandoc-{tag}-windows-x86_64.zip"),
                "browser_download_url": format!("https://github.com/jgm/pandoc/releases/download/{tag}/pandoc-{tag}-windows-x86_64.zip")});
            if digest {
                a["digest"] = format!("sha256:{}", "d".repeat(64)).into();
            }
            serde_json::json!({"tag_name": tag, "assets": [a]}).to_string()
        };
        match check_latest(&serve(rel("3.12", true)), Some("pandoc 3.11")) {
            Latest::Newer(r) => assert_eq!((r.version.as_str(), r.sha256.len()), ("3.12", 64)),
            other => panic!("{other:?}"),
        }
        assert_eq!(check_latest(&serve(rel("3.11", true)), Some("pandoc 3.11")), Latest::Same("3.11".into()));
        assert_eq!(check_latest(&serve(rel("3.12", false)), None), Latest::Failed(t!("mdtools.pandoc.latest_no_hash", version = "3.12")));
    }

    /// 실검증(10차): 실제 GitHub API 로 Pandoc 최신 릴리스를 한 번 묻는다(받지 않는다). 기본 꺼짐:
    /// `LUMI_NET_TESTS=1 cargo test -p md-studio --bin MDStudio pandoc_real_latest -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pandoc_real_latest() {
        if !std::env::var("LUMI_NET_TESTS").is_ok_and(|v| !v.is_empty() && v != "0") {
            eprintln!("건너뜀: LUMI_NET_TESTS=1 일 때만 돈다");
            return;
        }
        let r = check_latest(lumi_update::github::API_BASE, Some("pandoc 3.11"));
        println!("최신 판 확인: {r:?}");
        assert!(matches!(r, Latest::Newer(_) | Latest::Same(_)), "{r:?}");
    }

    /// 실검증(8차 F): 앱의 Pandoc 내려받기 길을 **실제 GitHub** 로 — 받기(40MB 남짓) → SHA-256 → 풀기 → PE 확인 → `--version` 실행.
    /// 받은 파일은 시험용 임시 데이터 폴더에만 두고 끝나면 그 폴더째 지운다. 기본 꺼짐(망·시간):
    /// `LUMI_NET_TESTS=1 cargo test -p md-studio --bin MDStudio pandoc_real_download -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pandoc_real_download() {
        if !std::env::var("LUMI_NET_TESTS").is_ok_and(|v| !v.is_empty() && v != "0") {
            eprintln!("건너뜀: LUMI_NET_TESTS=1 일 때만 돈다");
            return;
        }
        let data = tempfile::tempdir().unwrap();
        let tools = data.path().join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        let t0 = std::time::Instant::now();
        let mut last = (0u64, None);
        let exe = install_pandoc(tools.clone(), None, |got, total| last = (got, total)).expect("내려받기·검증·풀기");
        println!("받음 {} / {:?} 바이트 · {:?} · {}", last.0, last.1, t0.elapsed(), exe.display());
        assert!(exe.starts_with(&tools));
        assert!(last.0 > 20 * 1024 * 1024, "{last:?}");
        // 받은 zip 은 지웠다(풀기 뒤)
        assert!(!tools.join("pandoc.download.zip").exists());
        let out = std::process::Command::new(&exe).arg("--version").output().expect("실행");
        let first = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().to_string();
        println!("pandoc --version: {first}");
        assert!(out.status.success());
        assert!(first.starts_with("pandoc"), "{first}");
        assert_eq!(md_studio_export::pandoc::install::installed_exe(&tools).as_deref(), Some(exe.as_path()));
        // 받은 Pandoc 으로 들여오기 길(8차 F `pandoc::import`)도: HTML 표·제목·수식 → 마크다운, 줄 접지 않음
        let html = data.path().join("가져올 문서.html");
        let long = "아주 긴 문장입니다 ".repeat(20);
        std::fs::write(&html, format!("<h1>제목</h1><p>{long}</p><table><tr><th>이름</th><th>값</th></tr><tr><td>가</td><td>1</td></tr></table>")).unwrap();
        let out = data.path().join("가져올 문서.md");
        md_studio_export::pandoc::import(&exe, &html, &out, Some("가져올 문서.assets")).expect("들여오기");
        let md = std::fs::read_to_string(&out).unwrap();
        println!("들여온 글:
{md}");
        assert!(md.starts_with("# 제목"), "{md}");
        assert!(md.contains("| 이름 |") && md.contains("| 가 "), "{md}");
        assert!(md.contains(long.trim()), "줄을 접었다: {md}");
        assert!(!out.with_extension("md.part").exists());
        drop(data);
    }
}
