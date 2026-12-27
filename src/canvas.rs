//! 판서 화면: 확정된 판서를 `base`에 모아 두고, 바뀐 부분만 다시 그려 창에 올린다.
use crate::*;
use std::rc::Rc;

/// 왼쪽, 위, 오른쪽, 아래
pub type Area = (f32, f32, f32, f32);

pub fn join(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (a, b) => a.or(b),
    }
}

/// `w`×`h` 크기의 그림 안에서 `a`가 걸치는 픽셀 범위
pub fn clip(a: Area, w: i32, h: i32) -> Option<RECT> {
    let r = RECT {
        left: (a.0.floor() as i32).clamp(0, w), top: (a.1.floor() as i32).clamp(0, h),
        right: (a.2.ceil() as i32).clamp(0, w), bottom: (a.3.ceil() as i32).clamp(0, h),
    };
    (r.left < r.right && r.top < r.bottom).then_some(r)
}

/// 두 판서 목록에서 서로 다른 도형이 차지하는 영역. 순서만 바뀐 도형도 포함한다.
fn difference(old: &[Rc<Shape>], new: &[Rc<Shape>]) -> Option<Area> {
    let head = old.iter().zip(new).take_while(|(a, b)| Rc::ptr_eq(a, b)).count();
    let (old, new) = (&old[head..], &new[head..]);
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| Rc::ptr_eq(a, b)).count();
    old[..old.len() - tail].iter().chain(&new[..new.len() - tail]).fold(None, |r, s| join(r, Some(ink_area(s))))
}

impl App {
    fn whole(&self) -> Area { (0.0, 0.0, self.w as f32, self.h as f32) }

    /// 확정된 판서 전체를 다시 그린다.
    pub fn rebuild_base(&mut self) {
        self.base.fill(bg_color(self.board));
        let mut pm = self.base.as_mut();
        for s in self.tape.visible(&self.shapes) { draw_shape(&mut pm, s, Transform::identity()); }
        self.dirty = Some(self.whole());
    }

    /// 확정된 판서 가운데 `area` 안만 다시 그린다.
    pub fn rebuild_area(&mut self, area: Area) {
        let Some(r) = clip(area, self.w, self.h) else { return };
        let mut part = Pixmap::new((r.right - r.left) as u32, (r.bottom - r.top) as u32).unwrap();
        part.fill(bg_color(self.board));
        let t = Transform::from_translate(-r.left as f32, -r.top as f32);
        for s in self.tape.visible(&self.shapes) {
            let b = ink_area(s);
            let apart = b.2 < r.left as f32 || b.0 > r.right as f32 || b.3 < r.top as f32 || b.1 > r.bottom as f32;
            if !apart { draw_shape(&mut part.as_mut(), s, t); }
        }
        let (stride, row) = (self.w as usize * 4, (r.right - r.left) as usize * 4);
        for (y, line) in part.data().chunks_exact(row).enumerate() {
            let at = (r.top as usize + y) * stride + r.left as usize * 4;
            self.base.data_mut()[at..at + row].copy_from_slice(line);
        }
        self.dirty = join(self.dirty, Some(area));
    }

    /// 판서 목록이 `old`에서 지금 것으로 바뀌었을 때 달라진 부분만 다시 그린다.
    pub fn rebuild_changes(&mut self, old: &[Rc<Shape>]) {
        if let Some(r) = difference(old, self.tape.visible(&self.shapes)) { self.rebuild_area(r); }
    }

    /// 새 도형을 맨 위에 얹는다.
    pub fn add_shape(&mut self, s: Shape) {
        self.snapshot();
        draw_shape(&mut self.base.as_mut(), &s, Transform::identity());
        self.dirty = join(self.dirty, Some(ink_area(&s)));
        self.shapes.push(Rc::new(s));
    }

    /// 확정 전이라 `base`에 없는 것(그리는 중인 도형, 지우개 고리, 선택 상자)의 영역
    fn live_area(&self) -> Option<Area> {
        let ink = self.current.as_ref().map(ink_area);
        let ring = self.eraser_ring().map(|e| {
            let r = ERASER_R + 3.0;
            (e.0 - r, e.1 - r, e.0 + r, e.1 + r)
        });
        join(join(ink, ring), select::overlay_area(self))
    }

    fn eraser_ring(&self) -> Option<(f32, f32)> { self.eraser_pos.filter(|_| self.tool == Tool::Eraser) }

    pub fn draw_live(&self, pm: &mut PixmapMut) {
        let t = Transform::identity();
        if let Some(s) = &self.current { draw_shape(pm, s, t); }
        select::draw_overlay(self, pm, t);
        if let Some(c) = self.eraser_ring().and_then(|e| PathBuilder::from_circle(e.0, e.1, ERASER_R)) {
            pm.stroke_path(&c, &paint::solid(Color::from_rgba8(128, 128, 128, 200)), &stroke_style(1.5), t, None);
        }
    }

    /// 화면 전체를 새로 올린다.
    pub fn present(&mut self) {
        self.dirty = Some(self.whole());
        self.present_partial();
    }

    pub fn redraw_all(&mut self) { self.rebuild_base(); self.present_partial(); }

    /// 앞서 올린 뒤로 바뀐 부분만 올린다.
    pub fn present_partial(&mut self) {
        if !self.drawing { self.tape.commit(&self.shapes); }
        let live = self.live_area();
        // 직전에 그렸던 자리도 지워야 하므로 함께 다시 올린다
        let area = join(join(self.dirty.take(), self.last_live), live);
        self.last_live = live;
        let Some(r) = area.and_then(|a| clip(a, self.w, self.h)) else { return };
        let Some(mut view) = self.view.take() else { return };
        view.copy(&self.base, r);
        self.draw_live(&mut view.canvas());
        if !view.show(self.overlay, None, 255, Some(r)) {
            let m = self.monitors[self.mon_idx];
            view.show(self.overlay, Some(POINT { x: m.left, y: m.top }), 255, None);
        }
        self.view = Some(view);
    }

    /// 선택된 모니터 크기에 맞게 오버레이와 버퍼를 다시 만든다.
    pub fn setup_monitor(&mut self) {
        unsafe { presenter::command(self, 22); }
        let r = self.monitors[self.mon_idx];
        let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        (self.w, self.h) = (w, h);
        self.base = Pixmap::new(w as u32, h as u32).unwrap();
        self.view = Surface::new(w, h);
        self.last_live = None;
        self.place_overlay();
        self.redraw_all();
    }

    pub fn place_overlay(&self) {
        let r = self.monitors[self.mon_idx];
        unsafe { SetWindowPos(self.overlay, null_mut(), r.left, r.top, self.w, self.h, SWP_NOACTIVATE | SWP_NOZORDER); }
    }
}
