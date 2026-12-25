//! Islands 테마 갤러리. 기본 위젯이 Islands 색으로 그려지는지 눈으로 확인한다.
//!
//! ```text
//! cargo run -p lumi-theme --example gallery
//! ```
//!
//! 위쪽 도구 모음의 버튼으로 다크/라이트를 바꾼다. 인자로 `light` 를 주면 라이트로 시작한다.

use lumi_theme::TextRoleExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Editor, EditorState, Input, InputState},
    list::ListItem,
    switch::Switch,
    tab::TabBar,
    table::{Column, DataTable, TableDelegate, TableState},
    tree::{TreeItem, TreeState, tree},
    v_flex,
};
use gpui_kit::*;
use lumi_theme::Mode;

// SQL 문법(tree-sitter-sequel)은 루트 워크스페이스에서 cc 버전 충돌로 아직 켤 수 없다(README 참고).
// 그래서 갤러리는 JSON 으로 구문 색(키워드·문자열·숫자·불리언·구두점)을 보여 준다.
const SAMPLE_CODE: &str = r#"{
  "query": "SELECT * FROM orders WHERE amount > :min",
  "params": { "min": 10000, "status": "PAID", "cancelled": false },
  "limit": 100,
  "note": null
}
"#;

/// 그리드 샘플. 마지막 두 행은 제출 전 변경 셀 색을 확인하기 위한 것이다.
struct SampleGrid {
    rows: Vec<[String; 4]>,
    columns: Vec<Column>,
}

impl SampleGrid {
    fn new() -> Self {
        let rows = (0..60)
            .map(|i| {
                [
                    format!("C{:05}", i + 1),
                    format!("가나상사 {}지점", i % 17 + 1),
                    format!("{}", (i * 7919) % 9_000_000 + 10_000),
                    format!("2026-{:02}-{:02}", i % 12 + 1, i % 28 + 1),
                ]
            })
            .collect();
        let columns = vec![
            Column::new("code", "코드").width(px(110.)),
            Column::new("name", "거래처명").width(px(200.)),
            Column::new("amount", "금액").width(px(140.)).text_right(),
            Column::new("date", "일자").width(px(120.)),
        ];
        Self { rows, columns }
    }
}

impl TableDelegate for SampleGrid {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        self.rows[row_ix][col_ix].clone()
    }
}

struct Gallery {
    mode: Mode,
    tab: usize,
    name: Entity<InputState>,
    sql: Entity<EditorState>,
    grid: Entity<TableState<SampleGrid>>,
    tree: Entity<TreeState>,
    notify: bool,
    check: bool,
}

impl Gallery {
    fn new(mode: Mode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("거래처명"));
        let sql = cx.new(|cx| EditorState::new(window, cx).language("json").default_value(SAMPLE_CODE));
        let grid = cx.new(|cx| TableState::new(SampleGrid::new(), window, cx));
        let items = vec![
            TreeItem::new("db", "ecommerce (PostgreSQL)")
                .expanded(true)
                .child(
                    TreeItem::new("public", "public").expanded(true).children([
                        TreeItem::new("customers", "customers"),
                        TreeItem::new("orders", "orders"),
                        TreeItem::new("products", "products"),
                    ]),
                )
                .child(TreeItem::new("views", "views")),
            TreeItem::new("sqlite", "ecommerce-ko.db (SQLite)"),
        ];
        let tree = cx.new(|cx| TreeState::new(cx).items(items));
        Self { mode, tab: 0, name, sql, grid, tree, notify: true, check: true }
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.mode.is_dark() { "라이트로" } else { "다크로" };
        h_flex()
            .h(px(40.))
            .px_3()
            .gap_2()
            .items_center()
            .bg(cx.theme().title_bar)
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Islands 테마 갤러리"))
            .child(div().flex_1())
            .child(Button::new("toggle").primary().label(label).on_click(cx.listener(|this, _, _, cx| {
                this.mode = this.mode.toggled();
                lumi_theme::set_mode(cx, this.mode);
                cx.notify();
            })))
    }

    fn form(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .p_4()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(Button::new("b-default").label("기본"))
                    .child(Button::new("b-primary").primary().label("저장"))
                    .child(Button::new("b-danger").danger().label("삭제"))
                    .child(Button::new("b-success").success().label("실행"))
                    .child(Button::new("b-warning").warning().label("경고"))
                    .child(Button::new("b-outline").outline().label("윤곽"))
                    .child(Button::new("b-ghost").ghost().label("고스트"))
                    .child(Button::new("b-disabled").label("비활성").disabled(true)),
            )
            .child(h_flex().gap_3().child(div().w(px(80.)).child("거래처명")).child(div().w(px(320.)).child(Input::new(&self.name))))
            .child(
                h_flex()
                    .gap_4()
                    .child(Checkbox::new("chk").label("대기 변경 표시").checked(self.check).on_click(cx.listener(
                        |this, checked: &bool, _, cx| {
                            this.check = *checked;
                            cx.notify();
                        },
                    )))
                    .child(Switch::new("sw").label("알림").checked(self.notify).on_click(cx.listener(
                        |this, checked: &bool, _, cx| {
                            this.notify = *checked;
                            cx.notify();
                        },
                    ))),
            )
            .child(div().text_ui().text_color(cx.theme().muted_foreground).child("보조 글자(muted_foreground) 예시"))
            .into_any_element()
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.tab {
            0 => self.form(cx),
            1 => div().size_full().p_2().child(Editor::new(&self.sql).size_full()).into_any_element(),
            _ => div().size_full().p_2().child(DataTable::new(&self.grid)).into_any_element(),
        };
        let sidebar = div()
            .w(px(240.))
            .h_full()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .bg(cx.theme().sidebar)
            .child(tree(&self.tree, |ix, entry, _selected, _, _| {
                ListItem::new(ix).pl(px(12. + 16. * entry.depth() as f32)).child(entry.item().label.clone())
            }));

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.toolbar(cx))
            .child(
                h_flex().flex_1().min_h_0().child(sidebar).child(
                    v_flex().flex_1().min_w_0().h_full().child(
                        TabBar::new("tabs")
                            .w_full()
                            .underline()
                            .selected_index(self.tab)
                            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                this.tab = *ix;
                                cx.notify();
                            }))
                            .child("폼")
                            .child("코드 에디터")
                            .child("그리드"),
                    )
                    .child(div().flex_1().min_h_0().child(body)),
                ),
            )
            .child(
                h_flex()
                    .h(px(24.))
                    .px_3()
                    .items_center()
                    .bg(cx.theme().status_bar)
                    .text_ui()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} 테마", if self.mode.is_dark() { "Islands Dark" } else { "Islands Light" })),
            )
    }
}

fn main() {
    let mode = if std::env::args().any(|a| a == "light") { Mode::Light } else { Mode::Dark };
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        lumi_theme::install(cx, mode).expect("테마 설치");

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1100.), px(720.)), cx)),
            titlebar: Some(TitlebarOptions { title: Some("lumi-theme 갤러리".into()), ..Default::default() }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| Gallery::new(mode, window, cx)))
            .expect("창을 열지 못했다");
    });
}
