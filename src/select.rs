//! 선택 도구: 판서(필기·선·도형·텍스트)를 잡아서 이동하고, 모서리 핸들로 크기를 바꾼다.

use crate::*;

#[derive(Clone, Copy)]
enum Drag {
    Move,
    /// 고정점(반대쪽 모서리)과 처음 잡은 모서리
    Scale((f32, f32), (f32, f32)),
}

static mut SEL: Option<usize> = None;
static mut DRAG: Option<(Drag, (f32, f32), Shape, bool)> = None;

fn sel() -> Option<usize> { unsafe { SEL } }

pub fn clear() { unsafe { SEL = None; DRAG = None; } }

fn dpi(a: &App) -> f32 { unsafe { GetDpiForWindow(a.overlay).max(96) as f32 / 96.0 } }

/// 도형의 실제 좌표 범위 (선 두께 제외)
fn raw_bounds(s: &Shape) -> (f32, f32, f32, f32) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &s.pts { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
    (x0, y0, x1, y1)
}

/// 선택 상자 (두께·화살촉 여유 포함)
fn sel_box(s: &Shape) -> (f32, f32, f32, f32) {
    let (x0, y0, x1, y1) = raw_bounds(s);
    let pad = if s.tool == Tool::Text { 4.0 } else {
        s.width / 2.0 + if s.tool == Tool::Arrow { (s.width * 4.0).max(16.0) } else { 0.0 } + 4.0
    };
    (x0 - pad, y0 - pad, x1 + pad, y1 + pad)
}

fn corners(b: (f32, f32, f32, f32)) -> [(f32, f32); 4] {
    [(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)]
}

/// 지금 화면에 표시할 선택 대상 (드래그 중이면 current)
fn shown(a: &App) -> Option<&Shape> {
    if a.tool != Tool::Select { return None; }
    if unsafe { (*std::ptr::addr_of!(DRAG)).is_some() } { return a.current.as_ref(); }
    sel().and_then(|i| a.shapes.get(i)).map(|r| &**r)
}

/// 부분 갱신에 포함할 영역
pub fn overlay_bounds(a: &App) -> Option<(f32, f32, f32, f32)> {
    let s = shown(a)?;
    let b = sel_box(s);
    let m = 8.0 * dpi(a);
    Some((b.0 - m, b.1 - m, b.2 + m, b.3 + m))
}

/// 선택 상자와 핸들 그리기
pub fn draw_overlay(a: &App, pm: &mut PixmapMut, t: Transform) {
    let Some(s) = shown(a) else { return };
    let k = dpi(a);
    let b = sel_box(s);
    let blue = Color::from_rgba8(0xf3, 0x96, 0x21, 255); // BGRA: #2196f3
    let mut paint = Paint::default();
    paint.anti_alias = true;
    if let Some(r) = Rect::from_ltrb(b.0, b.1, b.2, b.3) {
        let path = PathBuilder::from_rect(r);
        let mut st = stroke_style(1.2 * k);
        st.line_cap = LineCap::Butt;
        st.dash = StrokeDash::new(vec![5.0 * k, 4.0 * k], 0.0);
        paint.set_color(blue);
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
fn transformed(orig: &Shape, drag: Drag, start: (f32, f32), p: (f32, f32)) -> Shape {
    let mut s = orig.clone();
    match drag {
        Drag::Move => {
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            for q in s.pts.iter_mut() { q.0 += dx; q.1 += dy; }
        }
        Drag::Scale(anchor, grab) => {
            let d0 = ((grab.0 - anchor.0).powi(2) + (grab.1 - anchor.1).powi(2)).sqrt().max(1.0);
            let d1 = ((p.0 - anchor.0).powi(2) + (p.1 - anchor.1).powi(2)).sqrt();
            let k = (d1 / d0).clamp(0.05, 50.0);
            for q in s.pts.iter_mut() {
                q.0 = anchor.0 + (q.0 - anchor.0) * k;
                q.1 = anchor.1 + (q.1 - anchor.1) * k;
            }
            if s.tool == Tool::Text {
                s.width = (orig.width * k).clamp(6.0, 600.0);
                fit_text(&mut s);
            }
        }
    }
    s
}

/// 텍스트 상자 크기를 글자 크기에 맞춘다
fn fit_text(s: &mut Shape) {
    let (w, h) = text::measure(s.font, &s.text, s.width);
    let o = s.pts[0];
    s.pts = vec![o, (o.0 + w, o.1 + h)];
}

/// 눌렀을 때: 핸들 → 크기 조절, 도형 → 이동, 빈 곳 → 선택 해제
pub fn down(a: &mut App, p: (f32, f32)) {
    let k = dpi(a);
    let mut drag = None;
    let mut idx = None;
    // 선택된 도형의 핸들 먼저
    if let Some(i) = sel().filter(|&i| i < a.shapes.len()) {
        let b = sel_box(&a.shapes[i]);
        let cs = corners(b);
        let rb = raw_bounds(&a.shapes[i]);
        let rc = corners(rb);
        for (ci, c) in cs.iter().enumerate() {
            if (p.0 - c.0).abs() <= 9.0 * k && (p.1 - c.1).abs() <= 9.0 * k {
                drag = Some(Drag::Scale(rc[(ci + 2) % 4], rc[ci]));
                idx = Some(i);
                break;
            }
        }
        // 상자 안쪽을 잡아도 이동
        if drag.is_none() && p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3 {
            drag = Some(Drag::Move);
            idx = Some(i);
        }
    }
    // 위에 있는 도형부터 검사
    if drag.is_none() {
        if let Some(i) = (0..a.shapes.len()).rev().find(|&i| shape_hit(&a.shapes[i], p, 6.0 * k)) {
            drag = Some(Drag::Move);
            idx = Some(i);
        }
    }
    let (Some(d), Some(i)) = (drag, idx) else {
        clear();
        a.present();
        return;
    };
    unsafe {
        SEL = Some(i);
        a.snapshot();
        let s = std::rc::Rc::unwrap_or_clone(a.shapes.remove(i));
        DRAG = Some((d, p, s.clone(), false));
        a.current = Some(s);
        a.rebuild_base();
        a.present();
    }
}

pub fn drag(a: &mut App, p: (f32, f32)) {
    unsafe {
        let Some((d, start, orig, moved)) = (*std::ptr::addr_of_mut!(DRAG)).as_mut() else { return };
        if !*moved && (p.0 - start.0).abs() + (p.1 - start.1).abs() < 2.0 { return; }
        *moved = true;
        a.current = Some(transformed(orig, *d, *start, p));
    }
    a.present_partial();
}

pub fn up(a: &mut App) {
    unsafe {
        let Some((_, _, _, moved)) = DRAG.take() else { return };
        if let (Some(s), Some(i)) = (a.current.take(), SEL) {
            let i = i.min(a.shapes.len());
            a.shapes.insert(i, std::rc::Rc::new(s));
        }
        // 움직이지 않았으면 되돌리기 기록도 취소
        if !moved { a.undo.pop(); }
    }
    a.rebuild_base();
    a.present();
}

/// 선택된 도형에 현재 색상/크기 적용. 선택이 있으면 true.
pub fn apply_style(a: &mut App, color: bool, size: bool) -> bool {
    let Some(i) = sel().filter(|&i| i < a.shapes.len()) else { return false };
    if a.tool != Tool::Select { return false; }
    a.snapshot();
    let c = a.palette[a.color];
    let px = text::TEXT_SIZES[a.size.min(text::TEXT_SIZES.len() - 1)] * dpi(a);
    let s = std::rc::Rc::make_mut(&mut a.shapes[i]);
    if color { s.color = c; }
    if size {
        if s.tool == Tool::Text { s.width = px; fit_text(s); }
        else if s.tool == Tool::Highlighter { s.width = (SIZES[a.size] * 3.0).max(12.0); }
        else { s.width = SIZES[a.size]; }
    }
    a.rebuild_base();
    a.present();
    true
}

/// 선택된 도형 삭제
pub fn delete(a: &mut App) -> bool {
    let Some(i) = sel().filter(|&i| i < a.shapes.len()) else { return false };
    a.snapshot();
    a.shapes.remove(i);
    clear();
    a.rebuild_base();
    a.present();
    true
}
