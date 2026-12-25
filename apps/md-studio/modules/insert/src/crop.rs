//! 그림 자르기 상자의 셈(툴킷 독립). 원본 `LumiMD.CropImage`(`TMdCropImage`, 웹의 크롭 상자와 같은 몸짓).
//!
//! 원본 규칙:
//! - **끌어서 새로 그리기**(빈 곳) — 어느 방향으로 끌어도 상자가 따라온다(시작점을 한 모서리로 고정하지 않는다).
//! - **여덟 손잡이로 고치기**(모서리 넷·변 넷). 판정은 **손잡이가 먼저**(모서리가 안쪽과 겹친다).
//!   그리는 크기는 8, 잡히는 크기는 11(보이는 것보다 넓게).
//! - **안쪽을 끌어 옮기기** — 크기는 그대로, 그림 밖으로는 못 나간다(가장자리에 붙는다).
//! - 상자는 늘 **바로 세운 뒤** 그림 안으로 죈다(뒤집힌 사각형을 먼저 검사하면 선택이 사라진다 — 원본 실측).
//! - 변 최소 8px(그림 픽셀) — 0 이 되면 손잡이가 겹쳐 되살릴 수 없다.
//! - 놓았을 때 4px 보다 작으면 **누르기**로 보고 선택을 지운다(빈 곳 한 번 = 전체로 되돌리기).
//! - 좌표는 **그림 픽셀**로 쥔다(화면 좌표가 아니다). 화면 ↔ 그림은 그림이 놓인 자리(`view`)로 옮긴다.

/// 그림 픽셀 사각형(왼쪽 위 + 크기). `w`·`h`가 0 이면 비었다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    /// 두 점으로(어느 차례든).
    pub fn from_points(a: (i32, i32), b: (i32, i32)) -> Self {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        Self { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// 화면 사각형(논리 픽셀, f32).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl View {
    fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
}

/// 상자에서 마우스가 잡을 수 있는 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    None,
    /// 빈 곳에서 끌어 새로 그리는 중.
    New,
    Inside,
    Left,
    Top,
    Right,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Part {
    fn left(self) -> bool {
        matches!(self, Part::Left | Part::TopLeft | Part::BottomLeft)
    }
    fn right(self) -> bool {
        matches!(self, Part::Right | Part::TopRight | Part::BottomRight)
    }
    fn top(self) -> bool {
        matches!(self, Part::Top | Part::TopLeft | Part::TopRight)
    }
    fn bottom(self) -> bool {
        matches!(self, Part::Bottom | Part::BottomLeft | Part::BottomRight)
    }
    /// 커서 모양 이름(앱이 GPUI 커서로 옮긴다).
    pub fn cursor(self) -> Cursor {
        match self {
            Part::None => Cursor::Default,
            Part::New => Cursor::Cross,
            Part::Inside => Cursor::Move,
            Part::Left | Part::Right => Cursor::EastWest,
            Part::Top | Part::Bottom => Cursor::NorthSouth,
            Part::TopLeft | Part::BottomRight => Cursor::NwSe,
            Part::TopRight | Part::BottomLeft => Cursor::NeSw,
        }
    }
}

/// 커서 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Cross,
    Move,
    EastWest,
    NorthSouth,
    NwSe,
    NeSw,
}

/// 손잡이를 그릴 자리들(모서리 넷·변 넷).
pub const HANDLES: [Part; 8] =
    [Part::TopLeft, Part::Top, Part::TopRight, Part::Right, Part::BottomRight, Part::Bottom, Part::BottomLeft, Part::Left];
/// 그려지는 손잡이 한 변(논리 px).
pub const HANDLE_SIZE: f32 = 8.0;
/// 잡히는 손잡이 한 변(논리 px).
pub const GRAB: f32 = 11.0;
/// 상자 최소 변(그림 px).
pub const MIN_EDGE: i32 = 8;
/// 끌기로 인정할 최소 변(그림 px). 그보다 작으면 누르기 → 선택 지우기.
pub const MIN_DRAG: i32 = 4;
/// 바깥을 덮는 그늘의 진하기.
pub const SHADE_ALPHA: f32 = 0.45;

/// 그림(`img_w`×`img_h`)을 `area` 안에 비율 맞춰 가운데 놓은 자리(키우지 않는다 — 원본 idmProportional).
pub fn fit(area: View, img_w: u32, img_h: u32) -> View {
    if img_w == 0 || img_h == 0 || area.w <= 0.0 || area.h <= 0.0 {
        return View::default();
    }
    let s = (area.w / img_w as f32).min(area.h / img_h as f32).min(1.0);
    let (w, h) = (img_w as f32 * s, img_h as f32 * s);
    View { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h) / 2.0, w, h }
}

/// 자르기 상자 상태.
#[derive(Clone, Debug, Default)]
pub struct Crop {
    img_w: i32,
    img_h: i32,
    selection: Rect,
    drag: Option<Part>,
    drag_from: (i32, i32),
    drag_rect: Rect,
    hot: Option<Part>,
}

impl Crop {
    pub fn new(img_w: u32, img_h: u32) -> Self {
        Self { img_w: img_w as i32, img_h: img_h as i32, ..Default::default() }
    }
    pub fn image_size(&self) -> (u32, u32) {
        (self.img_w.max(0) as u32, self.img_h.max(0) as u32)
    }
    pub fn selection(&self) -> Rect {
        self.selection
    }
    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }
    pub fn hot(&self) -> Option<Part> {
        self.hot
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    /// 바로 세우고 그림 안으로 죈 뒤 둔다. 바뀌었으면 `true`.
    pub fn set_selection(&mut self, r: Rect) -> bool {
        let r = Rect::from_points((r.x, r.y), (r.right(), r.bottom()));
        let new = if self.img_w > 0 && !r.is_empty() {
            let x0 = r.x.clamp(0, self.img_w);
            let y0 = r.y.clamp(0, self.img_h);
            let x1 = r.right().clamp(0, self.img_w);
            let y1 = r.bottom().clamp(0, self.img_h);
            let c = Rect::from_points((x0, y0), (x1, y1));
            if c.is_empty() { Rect::default() } else { c }
        } else if r.is_empty() {
            Rect::default()
        } else {
            r
        };
        let changed = new != self.selection;
        self.selection = new;
        changed
    }
    pub fn clear(&mut self) {
        self.selection = Rect::default();
    }
    pub fn select_all(&mut self) {
        if self.img_w > 0 {
            self.selection = Rect::new(0, 0, self.img_w, self.img_h);
        }
    }

    /// 화면 점 → 그림 픽셀(그림 밖은 가장자리로 죈다).
    pub fn to_image(&self, view: View, p: (f32, f32)) -> (i32, i32) {
        if view.w <= 0.0 || view.h <= 0.0 {
            return (0, 0);
        }
        let x = ((p.0 - view.x) * self.img_w as f32 / view.w).round() as i32;
        let y = ((p.1 - view.y) * self.img_h as f32 / view.h).round() as i32;
        (x.clamp(0, self.img_w), y.clamp(0, self.img_h))
    }

    /// 그림 픽셀 사각형 → 화면.
    pub fn to_view(&self, view: View, r: Rect) -> View {
        if self.img_w <= 0 || self.img_h <= 0 {
            return View::default();
        }
        let sx = view.w / self.img_w as f32;
        let sy = view.h / self.img_h as f32;
        View { x: view.x + r.x as f32 * sx, y: view.y + r.y as f32 * sy, w: r.w as f32 * sx, h: r.h as f32 * sy }
    }

    /// 손잡이 하나의 화면 사각형(`size` 한 변).
    pub fn handle_rect(&self, view: View, part: Part, size: f32) -> Option<View> {
        if !self.has_selection() || !HANDLES.contains(&part) {
            return None;
        }
        let s = self.to_view(view, self.selection);
        let x = if part.left() {
            s.x
        } else if part.right() {
            s.x + s.w
        } else {
            s.x + s.w / 2.0
        };
        let y = if part.top() {
            s.y
        } else if part.bottom() {
            s.y + s.h
        } else {
            s.y + s.h / 2.0
        };
        let half = size / 2.0;
        Some(View { x: x - half, y: y - half, w: size, h: size })
    }

    /// 화면 한 점이 상자의 어느 자리인가(손잡이 먼저).
    pub fn part_at(&self, view: View, p: (f32, f32)) -> Part {
        if !self.has_selection() {
            return Part::None;
        }
        for part in HANDLES {
            if let Some(b) = self.handle_rect(view, part, GRAB)
                && b.contains(p)
            {
                return part;
            }
        }
        if self.to_view(view, self.selection).contains(p) { Part::Inside } else { Part::None }
    }

    /// 누르기. 그림 밖이면 아무것도 안 한다(`false`).
    pub fn mouse_down(&mut self, view: View, p: (f32, f32)) -> bool {
        if self.img_w <= 0 || !view.contains(p) {
            return false;
        }
        self.drag_from = self.to_image(view, p);
        self.drag_rect = self.selection;
        let part = self.part_at(view, p);
        self.drag = Some(if part == Part::None {
            self.selection = Rect::default();
            Part::New
        } else {
            part
        });
        true
    }

    /// 움직임. 끄는 중이면 상자를 고치고 `true`, 아니면 얹힌 자리만 고친다(바뀌면 `true`).
    pub fn mouse_move(&mut self, view: View, p: (f32, f32)) -> bool {
        let Some(drag) = self.drag else {
            let hot = Some(self.part_at(view, p)).filter(|h| *h != Part::None);
            let changed = hot != self.hot;
            self.hot = hot;
            return changed;
        };
        let pt = self.to_image(view, p);
        self.apply_drag(drag, pt)
    }

    fn apply_drag(&mut self, drag: Part, pt: (i32, i32)) -> bool {
        if drag == Part::New {
            return self.set_selection(Rect::from_points(self.drag_from, pt));
        }
        let r = self.drag_rect;
        let (mut l, mut t, mut rr, mut b) = (r.x, r.y, r.right(), r.bottom());
        if drag == Part::Inside {
            // 옮기기는 그림 안에서만 — 밖으로 끌면 가장자리에 붙고 크기는 지킨다
            let dx = (pt.0 - self.drag_from.0).clamp(-l, self.img_w - rr);
            let dy = (pt.1 - self.drag_from.1).clamp(-t, self.img_h - b);
            l += dx;
            rr += dx;
            t += dy;
            b += dy;
        }
        if drag.left() {
            l = pt.0.min(rr - MIN_EDGE);
        }
        if drag.right() {
            rr = pt.0.max(l + MIN_EDGE);
        }
        if drag.top() {
            t = pt.1.min(b - MIN_EDGE);
        }
        if drag.bottom() {
            b = pt.1.max(t + MIN_EDGE);
        }
        self.set_selection(Rect::from_points((l, t), (rr, b)))
    }

    /// 놓기. 너무 작은 상자는 지운다(누르기).
    pub fn mouse_up(&mut self, view: View, p: (f32, f32)) {
        if self.drag.take().is_none() {
            return;
        }
        if self.selection.w < MIN_DRAG || self.selection.h < MIN_DRAG {
            self.clear();
        }
        self.hot = Some(self.part_at(view, p)).filter(|h| *h != Part::None);
    }

    /// 끌기 취소(Esc). 시작할 때의 상자로 되돌린다.
    pub fn cancel_drag(&mut self) {
        if self.drag.take().is_some() {
            self.selection = self.drag_rect;
        }
    }
}

/// 비율 유지: 너비를 주인으로 높이를 따라오게(둘이 서로 따라가면 반올림이 흐른다).
pub fn ratio_height(new_w: u32, img_w: u32, img_h: u32) -> u32 {
    if img_w == 0 {
        return img_h.max(1);
    }
    ((new_w as f64 * img_h as f64 / img_w as f64).round() as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { x: 0.0, y: 0.0, w: 100.0, h: 50.0 };

    #[test]
    fn draw_any_direction_and_click_clears() {
        let mut c = Crop::new(200, 100); // 화면 반 크기
        assert!(c.mouse_down(V, (80.0, 40.0)));
        c.mouse_move(V, (20.0, 10.0)); // 오른쪽 아래 → 왼쪽 위
        assert_eq!(c.selection(), Rect::new(40, 20, 120, 60));
        c.mouse_up(V, (20.0, 10.0));
        assert!(c.has_selection());
        // 빈 곳 한 번 누르기 = 지우기
        c.mouse_down(V, (95.0, 2.0));
        c.mouse_up(V, (95.0, 2.0));
        assert!(!c.has_selection());
    }

    #[test]
    fn handles_win_over_inside_and_min_edge() {
        let mut c = Crop::new(100, 50);
        c.set_selection(Rect::new(10, 10, 50, 30));
        assert_eq!(c.part_at(V, (10.0, 10.0)), Part::TopLeft);
        assert_eq!(c.part_at(V, (35.0, 25.0)), Part::Inside);
        assert_eq!(c.part_at(V, (35.0, 10.0)), Part::Top);
        assert_eq!(c.part_at(V, (95.0, 45.0)), Part::None);
        // 왼쪽 손잡이를 오른쪽 끝 너머로 → 최소 변에서 멈춘다
        c.mouse_down(V, (10.0, 25.0));
        c.mouse_move(V, (90.0, 25.0));
        assert_eq!(c.selection(), Rect::new(52, 10, 8, 30));
    }

    #[test]
    fn move_stays_inside_and_keeps_size() {
        let mut c = Crop::new(100, 50);
        c.set_selection(Rect::new(10, 10, 20, 20));
        c.mouse_down(V, (20.0, 20.0));
        c.mouse_move(V, (300.0, 300.0));
        assert_eq!(c.selection(), Rect::new(80, 30, 20, 20));
        c.cancel_drag();
        assert_eq!(c.selection(), Rect::new(10, 10, 20, 20));
    }

    #[test]
    fn clamp_and_fit() {
        let mut c = Crop::new(100, 50);
        c.set_selection(Rect::new(-10, -10, 500, 500));
        assert_eq!(c.selection(), Rect::new(0, 0, 100, 50));
        let f = fit(View { x: 0.0, y: 0.0, w: 400.0, h: 400.0 }, 200, 100);
        assert_eq!(f, View { x: 100.0, y: 150.0, w: 200.0, h: 100.0 }, "키우지 않는다");
        assert_eq!(ratio_height(50, 200, 100), 25);
    }
}
