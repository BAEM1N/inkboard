//! 선택 도구: 판서(필기·선·도형·텍스트)를 잡아서 이동하고, 모서리 핸들로 크기를 바꾼다.
use crate::*;
use std::rc::Rc;

type Pt = (f32, f32);

/// 선택한 도형. 끄는 동안에는 `a.shapes`에서 빼서 `a.current`로 그린다.
#[derive(Default)]
pub struct Picked { index: Option<usize>, drag: Option<Drag> }

struct Drag { kind: Kind, start: Pt, orig: Shape, moved: bool }

#[derive(Clone, Copy)]
enum Kind {
    Move,
    /// 고정점(반대쪽 모서리)과 잡은 모서리. 핸들은 선택 상자에 있어서 실제 모서리와 조금 떨어져 있다
    Scale { anchor: Pt, corner: Pt },
}

impl Picked {
    pub fn clear(&mut self) { *self = Self::default(); }
    fn shape<'a>(&self, shapes: &'a [Rc<Shape>]) -> Option<(usize, &'a Rc<Shape>)> {
        let i = self.index?;
        Some((i, shapes.get(i)?))
    }
}

fn dpi(a: &App) -> f32 { unsafe { GetDpiForWindow(a.overlay).max(96) as f32 / 96.0 } }

/// 선택 상자 (두께·화살촉 여유 포함)
fn sel_box(s: &Shape) -> Area {
    grow(point_area(&s.pts), if s.tool == Tool::Text { 4.0 } else { s.width / 2.0 + arrow_head(s) + 4.0 })
}

fn corners(b: Area) -> [Pt; 4] { [(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)] }

/// 지금 화면에 표시할 선택 대상 (끄는 중이면 current)
fn shown(a: &App) -> Option<&Shape> {
    if a.tool != Tool::Select { return None; }
    if a.picked.drag.as_ref().is_some_and(|d| d.moved) { return a.current.as_ref(); }
    a.picked.shape(&a.shapes).map(|(_, s)| &**s)
}

/// 선택 상자와 핸들이 차지하는 영역
pub fn overlay_area(a: &App) -> Option<Area> { Some(grow(sel_box(shown(a)?), 8.0 * dpi(a))) }

/// 선택 상자와 핸들 그리기
pub fn draw_overlay(a: &App, pm: &mut PixmapMut, t: Transform) {
    let Some(s) = shown(a) else { return };
    let k = dpi(a);
    let b = sel_box(s);
    let blue = Color::from_rgba8(0xf3, 0x96, 0x21, 255); // BGRA: #2196f3
    let mut paint = paint::solid(blue);
    if let Some(r) = Rect::from_ltrb(b.0, b.1, b.2, b.3) {
        let path = PathBuilder::from_rect(r);
        let mut st = stroke_style(1.2 * k);
        st.line_cap = LineCap::Butt;
        st.dash = StrokeDash::new(vec![5.0 * k, 4.0 * k], 0.0);
        pm.stroke_path(&path, &paint, &st, t, None);
    }
    let h = 4.5 * k;
    for c in corners(b) {
        if let Some(r) = Rect::from_ltrb(c.0 - h, c.1 - h, c.0 + h, c.1 + h) {
            let path = PathBuilder::from_rect(r);
            paint.set_color(Color::WHITE);
            pm.fill_path(&path, &paint, FillRule::Winding, t, None);
            paint.set_color(blue);
            pm.stroke_path(&path, &paint, &stroke_style(1.5 * k), t, None);
        }
    }
}

/// 원본 도형에 이동/확대를 적용한 결과
fn transformed(d: &Drag, p: Pt) -> Shape {
    let mut s = d.orig.clone();
    match d.kind {
        Kind::Move => {
            let (dx, dy) = (p.0 - d.start.0, p.1 - d.start.1);
            for q in s.pts.iter_mut() { q.0 += dx; q.1 += dy; }
        }
        Kind::Scale { anchor, corner } => {
            let size = (corner.0 - anchor.0, corner.1 - anchor.1);
            let now = (size.0 + p.0 - d.start.0, size.1 + p.1 - d.start.1);
            let mut k = (now.0.hypot(now.1) / size.0.hypot(size.1).max(1.0)).clamp(0.05, 50.0);
            if s.tool == Tool::Text {
                // PDF 쪽을 늘리거나 줄여 이미 한계를 벗어난 글자는 그 크기까지 둔다
                s.width = (s.width * k).clamp(s.width.min(6.0), s.width.max(MAX_WIDTH));
                k = s.width / d.orig.width;
            }
            for q in s.pts.iter_mut() {
                q.0 = anchor.0 + (q.0 - anchor.0) * k;
                q.1 = anchor.1 + (q.1 - anchor.1) * k;
            }
            if s.tool == Tool::Text { text::fit(&mut s); }
        }
    }
    s
}

/// 누른 자리에서 잡을 것: 선택된 도형의 핸들 → 선택 상자 안쪽 → 위에 있는 도형부터
fn grab(a: &App, p: Pt) -> Option<(usize, Kind)> {
    let k = dpi(a);
    if let Some((i, s)) = a.picked.shape(&a.shapes) {
        let b = sel_box(s);
        let raw = corners(point_area(&s.pts));
        let near = |c: &Pt| (p.0 - c.0).abs() <= 9.0 * k && (p.1 - c.1).abs() <= 9.0 * k;
        if let Some(c) = corners(b).iter().position(near) {
            return Some((i, Kind::Scale { anchor: raw[(c + 2) % 4], corner: raw[c] }));
        }
        if p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3 { return Some((i, Kind::Move)); }
    }
    (0..a.shapes.len()).rev().find(|&i| shape_hit(&a.shapes[i], p, 6.0 * k)).map(|i| (i, Kind::Move))
}

/// 눌렀을 때: 도형을 고른다. 빈 곳이면 선택을 푼다. 끌기 전에는 판서와 되돌리기 기록을 건드리지 않는다.
pub fn down(a: &mut App, p: Pt) {
    a.picked = match grab(a, p) {
        Some((i, kind)) => Picked { index: Some(i), drag: Some(Drag { kind, start: p, orig: (*a.shapes[i]).clone(), moved: false }) },
        None => Picked::default(),
    };
}

/// 끄는 동안 부른다. 화면이 바뀌면 true
pub fn drag(a: &mut App, p: Pt) -> bool {
    let slack = 2.0 * dpi(a);
    let Some(d) = a.picked.drag.as_mut() else { return false };
    if !d.moved {
        if (p.0 - d.start.0).abs() + (p.1 - d.start.1).abs() < slack { return false; }
        d.moved = true;
        let Some(i) = a.picked.index.filter(|&i| i < a.shapes.len()) else { return false };
        a.snapshot();
        let s = a.shapes.remove(i);
        a.rebuild_area(ink_area(&s));
    }
    a.current = a.picked.drag.as_ref().map(|d| transformed(d, p));
    true
}

pub fn up(a: &mut App) {
    if !a.picked.drag.take().is_some_and(|d| d.moved) { return; }
    let (Some(s), Some(i)) = (a.current.take(), a.picked.index) else { return };
    let area = ink_area(&s);
    a.shapes.insert(i.min(a.shapes.len()), Rc::new(s));
    a.rebuild_area(area);
}

/// 선택한 도형에 지금 색이나 굵기를 입힌다. 달라지는 것이 없으면 되돌리기 기록도 남기지 않는다.
pub fn apply_style(a: &mut App, color: bool, size: bool) {
    if a.tool != Tool::Select || a.drawing { return; }
    let Some((i, old)) = a.picked.shape(&a.shapes) else { return };
    let mut s = (**old).clone();
    if color { s.color = a.palette[a.color]; }
    if size {
        if s.tool == Tool::Text {
            s.width = text::TEXT_SIZES[a.size.min(text::TEXT_SIZES.len() - 1)] * dpi(a);
            text::fit(&mut s);
        } else {
            s.width = stroke_width(s.tool, a.size);
        }
    }
    if s.color == old.color && s.width == old.width { return; }
    let area = join(Some(ink_area(old)), Some(ink_area(&s)));
    a.snapshot();
    a.shapes[i] = Rc::new(s);
    if let Some(r) = area { a.rebuild_area(r); }
    a.present_partial();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Box<App> {
        let mut a = App::for_test(400, 300);
        for y in [50.0, 150.0] {
            a.add_shape(Shape { tool: Tool::Line, color: [200, 0, 0], width: 4.0, pts: vec![(40.0, y), (140.0, y)], text: String::new(), font: 0, rich: false });
        }
        a.tool = Tool::Select;
        a
    }

    #[test]
    fn click_keeps_history_and_drag_makes_one_step() {
        let mut a = board();
        a.do_undo();
        a.do_redo();
        a.do_undo();
        assert_eq!((a.shapes.len(), a.redo.len()), (1, 1));
        unsafe {
            overlay::begin(&mut a, (90.0, 50.0), false);
            overlay::finish(&mut a);
        }
        assert_eq!((a.undo.len(), a.redo.len()), (1, 1), "고르기만 해도 다시실행이 사라지면 안 된다");
        unsafe {
            overlay::begin(&mut a, (90.0, 50.0), false);
            for x in [95.0, 120.0, 190.0] { overlay::track(&mut a, (x, 80.0)); }
            assert!(a.shapes.is_empty() && a.current.is_some());
            overlay::finish(&mut a);
        }
        assert_eq!((a.shapes.len(), a.undo.len(), a.redo.len()), (1, 2, 0));
        assert_eq!(a.shapes[0].pts, vec![(140.0, 80.0), (240.0, 80.0)]);
        a.assert_screen();
        a.do_undo();
        assert_eq!(a.shapes[0].pts[0], (40.0, 50.0));
        a.assert_screen();
    }

    /// 화살촉 때문에 핸들이 끝점에서 떨어져 있어도 끈 만큼만 커진다
    #[test]
    fn scaling_follows_the_pointer() {
        let mut a = board();
        a.add_shape(Shape { tool: Tool::Arrow, color: [0; 3], width: 10.0, pts: vec![(100.0, 220.0), (150.0, 220.0)], text: String::new(), font: 0, rich: false });
        a.picked.index = Some(2);
        let b = sel_box(&a.shapes[2]);
        for (dx, end) in [(-6.0, 144.0), (26.0, 170.0)] {
            let from = (b.2 + a.shapes[2].pts[1].0 - 150.0, b.3);
            unsafe {
                overlay::begin(&mut a, from, false);
                overlay::track(&mut a, (from.0 + dx, from.1));
                overlay::finish(&mut a);
            }
            assert_eq!(a.shapes[2].pts, vec![(100.0, 220.0), (end, 220.0)]);
            a.assert_screen();
        }
    }

    /// 글자는 한계까지만 커지고, 그때도 반대쪽 모서리는 제자리에 있다. PDF를 늘려 이미 한계를 넘은 글자는 줄어들지 않는다
    #[test]
    fn text_stops_at_the_limit() {
        for (width, out) in [(100.0, MAX_WIDTH), (768.0, 768.0)] {
            let mut orig = Shape { tool: Tool::Text, color: [0; 3], width, pts: vec![(300.0, 200.0), (0.0, 0.0)], text: "가".into(), font: 0, rich: false };
            text::fit(&mut orig);
            let (corner, anchor) = (orig.pts[0], orig.pts[1]);
            let d = Drag { kind: Kind::Scale { anchor, corner }, start: corner, orig, moved: false };
            let s = transformed(&d, (corner.0 - 9000.0, corner.1 - 9000.0));
            assert_eq!(s.width, out);
            assert!((s.pts[1].0 - anchor.0).abs() < 1.0 && (s.pts[1].1 - anchor.1).abs() < 1.0, "{:?} {anchor:?}", s.pts);
        }
    }

    #[test]
    fn style_applies_to_the_picked_shape_once() {
        let mut a = board();
        unsafe {
            overlay::begin(&mut a, (90.0, 150.0), false);
            overlay::finish(&mut a);
        }
        let steps = a.undo.len();
        a.color = 3;
        apply_style(&mut a, true, false);
        apply_style(&mut a, true, false);
        assert_eq!((a.shapes[1].color, a.undo.len()), (a.palette[3], steps + 1));
        a.size = 4;
        apply_style(&mut a, false, true);
        assert_eq!(a.shapes[1].width, SIZES[4]);
        a.assert_screen();
    }

    #[test]
    fn undo_while_dragging_leaves_nothing_behind() {
        let mut a = board();
        unsafe {
            overlay::begin(&mut a, (90.0, 150.0), false);
            overlay::track(&mut a, (200.0, 220.0));
        }
        a.do_undo();
        assert!(!a.drawing && a.current.is_none());
        assert_eq!(a.shapes[1].pts[0], (40.0, 150.0));
        a.assert_screen();
    }
}
