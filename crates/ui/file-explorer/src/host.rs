//! 앱이 정하는 것: 파일을 어떻게 열지, 열린 탭이 따라가는 법, 설정 저장, 확인 대화상자, 줄 꾸밈. 패널은 이 트레잇만 안다.

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::*;

/// 문맥 메뉴 묶음 이름(레지스트리 `popup` 묶음). 루트·폴더·파일 줄마다 다르다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Popups {
    pub root: &'static str,
    pub folder: &'static str,
    pub file: &'static str,
}

/// 명령이 보는 대상 요약.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    pub dir: bool,
    pub root: bool,
}

/// 줄 끝 꼬리표(Git 배지 같은 것).
#[derive(Clone)]
pub struct Badge {
    pub letter: SharedString,
    pub color: Hsla,
    pub tooltip: SharedString,
}

/// 줄 꾸밈(앱이 정한다: 이름 색·꼬리표·"바뀐 것을 품음" 점).
#[derive(Clone, Default)]
pub struct Decoration {
    /// 이름 색(없으면 기본·숨김 항목은 흐리게).
    pub name_color: Option<Hsla>,
    pub badge: Option<Badge>,
    /// 폴더 안에 바뀐 것이 있다(점).
    pub dirty: bool,
}

/// 구역 모드의 구역(호스트 [`ExplorerHost::sections`]가 켠다): 작업 영역(고정한 폴더) · 내 컴퓨터(드라이브).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Workspace,
    Computer,
}

/// 경로 막대가 보는 자리([`ExplorerHost::path_bar`]).
pub struct PathBarState<'a> {
    /// 지금 고른 줄이 속한 루트(없으면 첫 루트).
    pub root: Option<&'a Path>,
    /// 루트 목록(구역 모드면 작업 영역 폴더만).
    pub roots: &'a [PathBuf],
    /// 지금 고른 항목(구역 머리 줄이면 `None`).
    pub active: Option<&'a Target>,
    /// 지금 고른 줄이 구역 머리 줄이면 그 구역.
    pub section: Option<Section>,
    /// 구역 모드인가.
    pub sections: bool,
}

/// 창이 필요한 일.
pub type WindowTask = Box<dyn FnOnce(&mut Window, &mut App)>;
/// 휴지통 결과: 실패한 (경로, 까닭).
pub type TrashDone = Box<dyn FnOnce(Vec<(PathBuf, String)>, &mut App)>;

/// 앱별 차이.
pub trait ExplorerHost: 'static {
    /// 패널 키 문맥 이름(F1 도움말 쪽 고르기도 이 이름을 본다).
    fn key_context(&self) -> &'static str;
    /// 확인 대화상자의 F1 문맥(`Help…`).
    fn help_context(&self) -> &'static str;
    fn popups(&self) -> Popups;
    /// 요소 ID 앞붙이(시험·접근성).
    fn id_prefix(&self) -> &'static str {
        "files"
    }

    /// 창을 찾아 일을 시킨다(명령 처리기는 창이 없다).
    fn with_window(&self, cx: &mut App, f: WindowTask);
    /// 새 파일·새 폴더 입력란의 처음 이름(`folder`가 참이면 폴더). 앱이 정한다(예: 마크다운 `새 파일.md`).
    fn suggest_name(&self, _dir: &Path, _folder: bool) -> String {
        String::new()
    }
    /// 새 파일 이름을 만들기 전에 고친다(확장자가 없으면 `.md`를 붙이는 앱).
    fn normalize_file_name(&self, name: String) -> String {
        name
    }
    /// 알림(경고 또는 오류). 기본: 주 창 알림.
    fn notify(&self, warning: bool, msg: String, cx: &mut App) {
        self.with_window(
            cx,
            Box::new(move |window, cx| {
                use gpui_kit::component::{WindowExt as _, notification::Notification};
                let n = if warning { Notification::warning(msg) } else { Notification::error(msg) };
                window.push_notification(n, cx);
            }),
        );
    }
    /// 메뉴 항목의 흐림·체크가 바뀌었을 수 있다(붙여넣기 가능 여부, 숨김 파일 체크) — 메뉴를 다시 만든다.
    fn menus_changed(&self, cx: &mut App) {
        lumi_shell::refresh_menus(cx);
    }
    /// 펼친 폴더의 바깥 변경을 지켜본다(시험은 끈다).
    fn watch_changes(&self) -> bool {
        true
    }
    /// 파일을 연다(규칙은 앱: 마크다운만, 글·DB·실행 파일 규칙…).
    fn open(&self, path: &Path, cx: &mut App);
    /// 도구 줄에 새 파일·새 폴더 단추를 둔다. 기본은 참 — 거짓이면 문맥 메뉴(오른쪽 누르기)에서만 만든다(실수로 눌러 만드는 것을 막는다).
    fn toolbar_new_buttons(&self) -> bool {
        true
    }
    /// 파일을 한 번 누르면 연다. 기본은 거짓 — 두 번 누르거나 Enter 로 연다(사용자 결정, 폴더는 한 번에 펼침/접힘).
    fn single_click_opens(&self) -> bool {
        false
    }
    /// 문서 하나로 다룰 폴더(MDStudio `.textbundle`): 펼치지 않고 파일처럼 [`Self::open`] 한다. 기본은 거짓.
    fn is_document_dir(&self, _path: &Path) -> bool {
        false
    }
    /// 흐리게 그릴 항목(열지 않는 파일 등).
    fn is_dim(&self, _name: &str, _dir: bool) -> bool {
        false
    }
    /// 줄 아이콘과 색.
    fn icon(&self, name: &str, dir: bool, expanded: bool, cx: &App) -> (Lucide, Hsla);
    /// 줄 꾸밈(Git 상태 등).
    fn decorate(&self, _path: &Path, _dir: bool, _cx: &App) -> Decoration {
        Decoration::default()
    }
    /// 도구 줄 앞에 더 둘 것(Git 칩). `root`는 지금 고른 줄이 속한 루트(없으면 첫 루트).
    fn header_extra(&self, _root: Option<&Path>, _cx: &mut App) -> Option<AnyElement> {
        None
    }
    /// 도구 줄 아래·목록 위에 한 줄 더 둘 것(경로 막대 등). 패널은 그리는 중이라 앱이 패널을 다시 읽으면 안 된다 —
    /// 필요한 것은 `at`에 담아 준다.
    fn path_bar(&self, _at: PathBarState<'_>, _cx: &mut App) -> Option<AnyElement> {
        None
    }

    // ── 구역(작업 영역 + 내 컴퓨터) ──
    /// 「작업 영역 + 내 컴퓨터」 두 구역으로 보인다(윈도 탐색기의 빠른 액세스처럼). 기본은 끔 — 루트만 나열한다.
    fn sections(&self) -> bool {
        false
    }
    /// 내 컴퓨터 구역의 루트(기본: Windows 드라이브 전부, 그 밖은 `/`). 펼칠 때 읽는다.
    fn computer_roots(&self) -> Vec<PathBuf> {
        crate::computer_roots()
    }
    /// 처음 구역 펼침: (작업 영역, 내 컴퓨터). 기본은 둘 다 펼침.
    fn initial_sections(&self, _cx: &App) -> (bool, bool) {
        (true, true)
    }
    /// 구역 펼침이 바뀌었다(설정에 남긴다).
    fn save_sections(&self, _workspace: bool, _computer: bool, _cx: &mut App) {}
    /// 작업 영역에 폴더 더하기(구역 머리 줄 `+`·빈 작업 영역 안내). 기본: 폴더 고르기 대화상자.
    fn open_folder(&self, cx: &mut App) {
        crate::actions::open_folder_dialog(cx);
    }
    /// 줄을 다시 만든 뒤(루트 목록이 바뀌었을 수 있다) — Git 저장소 찾기 같은 일.
    fn rebuilt(&self, _roots: &[PathBuf], _cx: &mut App) {}

    // ── 설정 ──
    fn save_roots(&self, roots: &[PathBuf], cx: &mut App);
    /// 펼친 폴더(루트 제외)를 남긴다(다음에 되살린다).
    fn save_expanded(&self, _dirs: &[PathBuf], _cx: &mut App) {}
    fn save_show_hidden(&self, on: bool, cx: &mut App);

    // ── 열린 문서와의 관계 ──
    /// 이 경로(아래 포함)가 열려 있어 이름 바꾸기·옮기기를 막아야 하는가(열린 탭이 따라가지 못하는 앱).
    fn blocks_move(&self, _path: &Path, _cx: &App) -> bool {
        false
    }
    /// 이름을 바꾸거나 옮긴 뒤(열린 탭·최근 파일이 따라간다).
    fn moved(&self, _old: &Path, _new: &Path, _cx: &mut App) {}
    /// 휴지통으로 보낸 뒤(수정하지 않은 탭은 닫는다).
    fn trashed(&self, _path: &Path, _cx: &mut App) {}

    // ── 시스템 ──
    fn reveal_in_os(&self, path: &Path, cx: &mut App) {
        cx.reveal_path(path);
    }
    /// 휴지통으로 보낸다(시험은 바꿔 끼운다). 기본: 배경에서 OS 휴지통.
    fn trash(&self, items: Vec<PathBuf>, cx: &mut App, done: TrashDone) {
        cx.spawn(async move |cx| {
            let failures = cx
                .background_spawn(async move {
                    items.into_iter().filter_map(|p| crate::move_to_trash(&p).err().map(|e| (p, e.to_string()))).collect::<Vec<_>>()
                })
                .await;
            let _ = cx.update(|cx| done(failures, cx));
        })
        .detach();
    }
    /// 루트로 올리기 전에 한 번 확인해야 하는 폴더(시스템·자격 증명)인가.
    fn root_needs_confirm(&self, _path: &Path) -> bool {
        false
    }
}
