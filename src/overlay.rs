//! 판서 레이어 창: 펜과 마우스 입력을 획으로 바꾼다.
use crate::*;
use std::time::{Duration, Instant};

type Pt = (f32, f32);

fn dist(a: Pt, b: Pt) -> f32 { ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() }

/// 누르고 있는 동안과 막 뗀 뒤에 필요한 값
#[derive(Default)]
pub struct Input {
    #[cfg(windows)]
    gate: touch::Gate,
    /// 누른 시각과, 펜으로 눌렀는지
    down: Option<(Instant, bool)>,
    /// 마지막 획을 뗀 시각과 자리
    up: Option<(Instant, Pt)>,
    smooth: Smooth,
}

impl Input {
    fn pen(&self) -> bool { matches!(self.down, Some((_, true))) }
    fn held(&self) -> Duration { self.down.map_or(Duration::MAX, |(t, _)| t.elapsed()) }
}

/// 필기 보정: 튀는 점을 버리고, 느리게 그을수록 많이 다듬는다.
#[derive(Default)]
struct Smooth { raw: Pt, out: Pt, held: Option<Pt> }

impl Smooth {
    fn start(p: Pt) -> Self { Self { raw: p, out: p, held: None } }

    fn push(&mut self, p: Pt) -> Option<Pt> {
        // 한 샘플(약 4ms) 사이에 이만큼 넘게 움직이면 비정상 점으로 의심
        const JUMP: f32 = 60.0;
        if let Some(h) = self.held.take() {
            // 다음 점이 원래 자리 근처로 돌아왔으면 튄 점이라 버리고, 아니면 실제로 빠르게 움직인 것이다
            if dist(p, self.raw) >= JUMP * 0.5 { (self.raw, self.out) = (h, h); }
        }
        if dist(p, self.raw) > JUMP { self.held = Some(p); return None; }
        // 느릴수록 많이, 빠를수록 적게 다듬는다 (지연 최소화)
        let k = (0.45 + dist(p, self.out) / 12.0).min(1.0);
        self.out = (self.out.0 + (p.0 - self.out.0) * k, self.out.1 + (p.1 - self.out.1) * k);
        self.raw = p;
        Some(self.out)
    }

    /// 다듬느라 덜 따라간 마지막 자리. 튄 점인지 가리는 중이었으면 없다.
    fn end(&self) -> Option<Pt> { self.held.is_none().then_some(self.raw) }
}

pub unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    diag::overlay_msg(a, msg, wp, lp);
    let t = Instant::now();
    let r = handle(hwnd, msg, wp, lp, a);
    diag::slow(msg, t.elapsed());
    r
}

unsafe fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, a: &mut App) -> LRESULT {
    let at = || precise().unwrap_or((lo(lp), hi(lp)));
    match msg {
        // 펜/터치: 마우스 변환(길게 누르기 지연 등)을 거치지 않고 직접 처리
        #[cfg(windows)]
        WM_POINTERUPDATE | WM_POINTERDOWN | WM_POINTERUP => return pointer(hwnd, msg, wp, lp, a),
        WM_POINTERACTIVATE => return 3, // PA_NOACTIVATE
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => { SetCursor(cursor_for(a.tool)); return 1; }
        WM_LBUTTONDOWN if !from_touch() => begin(a, at(), false),
        // 펜으로 긋는 중에 끼어든 마우스 신호는 버린다
        WM_MOUSEMOVE if a.drawing && !a.input.pen() && !from_touch() => {
            // 왼쪽 버튼이 이미 떨어졌으면 '뗌' 신호를 놓친 것
            if cfg!(windows) && wp & 1 == 0 { finish(a); } else if track(a, at()) { a.present_partial(); }
        }
        WM_LBUTTONUP if a.drawing && !a.input.pen() => finish(a),
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {}
        WM_DISPLAYCHANGE => a.displays_changed(),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

#[cfg(windows)]
unsafe fn pointer(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, a: &mut App) -> LRESULT {
    use windows_sys::Win32::UI::Input::Pointer::*;
    let id = (wp & 0xffff) as u32;
    let mut ty = 0;
    GetPointerType(id, &mut ty);
    // 손바닥과 손가락은 판서하지 않는다 (펜·마우스만)
    if ty == PT_TOUCH { return 0; }
    if ty != PT_PEN { return DefWindowProcW(hwnd, msg, wp, lp); }
    let mut pen: POINTER_PEN_INFO = std::mem::zeroed();
    if GetPointerPenInfo(id, &mut pen) == 0 {
        // 펜 정보를 읽지 못하면 자리를 알 수 없다. 뗀 신호일 때만 획을 끝낸다
        if msg == WM_POINTERUP && a.input.pen() { finish(a); }
        return 0;
    }
    let info = pen.pointerInfo;
    // 펜의 고해상도 좌표(HIMETRIC)를 화면 픽셀(소수점)로 변환
    let mon = a.monitors[a.mon_idx];
    let mut dev: RECT = std::mem::zeroed();
    let mut disp: RECT = std::mem::zeroed();
    let fine = GetPointerDeviceRects(info.sourceDevice, &mut dev, &mut disp) != 0 && dev.right > dev.left && dev.bottom > dev.top;
    let at = |i: &POINTER_INFO| -> Pt {
        let (px, py) = (i.ptPixelLocation.x as f32, i.ptPixelLocation.y as f32);
        let mut p = (px, py);
        if fine {
            let x = disp.left as f32 + (i.ptHimetricLocation.x - dev.left) as f32 * (disp.right - disp.left) as f32 / (dev.right - dev.left) as f32;
            let y = disp.top as f32 + (i.ptHimetricLocation.y - dev.top) as f32 * (disp.bottom - disp.top) as f32 / (dev.bottom - dev.top) as f32;
            // 이상한 값이면 정수 좌표 사용
            if (x - px).abs() < 3.0 && (y - py).abs() < 3.0 { p = (x, y); }
        }
        (p.0 - mon.left as f32, p.1 - mon.top as f32)
    };
    // 떠 있는 펜의 약한 '닿음' 신호를 거른다
    let force = if pen.penMask & PEN_MASK_PRESSURE != 0 { pen.pressure } else { u32::MAX };
    let ev = match msg { WM_POINTERDOWN => touch::Event::Down, WM_POINTERUPDATE => touch::Event::Move, _ => touch::Event::Up };
    let contact = info.pointerFlags & POINTER_FLAG_INCONTACT != 0;
    let writing = a.drawing && a.input.pen();
    let down = match a.input.gate.step(ev, contact, writing, force, touch::min()) {
        touch::Step::Pass => ev == touch::Event::Down,
        touch::Step::Start => true,
        touch::Step::Stop => { diag::log("   stroke ended: light pressure"); finish(a); return 0; }
        touch::Step::Drop => { diag::log(&format!("   light contact ignored: pressure={force}")); return 0; }
    };
    if down {
        if a.drawing { diag::log("   stroke closed without pen up"); finish(a); }
        // 펜 뒤쪽(지우개)으로 누르면 임시로 지우개
        if pen.penFlags & (PEN_FLAG_INVERTED | PEN_FLAG_ERASER) != 0 && a.tool != Tool::Eraser {
            a.pen_eraser_restore = Some(a.tool);
            a.tool = Tool::Eraser;
        }
        begin(a, at(&info), true);
    } else if ev == touch::Event::Up || !contact {
        // 펜이 떠 있는데 획이 남아 있으면 '뗌' 신호를 놓친 것이라 이어 그리지 않고 끝낸다
        if writing { finish(a); }
    } else if writing {
        // 메시지 사이에 합쳐진 중간 좌표까지 모두 사용 (오래된 것부터)
        let mut n = info.historyCount.clamp(1, 256);
        let mut past: Vec<POINTER_INFO> = vec![std::mem::zeroed(); n as usize];
        let changed = if n > 1 && GetPointerInfoHistory(id, &mut n, past.as_mut_ptr()) != 0 {
            past.truncate(n as usize);
            past.iter().rev().filter(|i| i.pointerFlags & POINTER_FLAG_INCONTACT != 0).fold(false, |c, i| track(a, at(i)) | c)
        } else {
            track(a, at(&info))
        };
        if changed { a.present_partial(); }
    }
    0
}

/// 누름: 지금 도구의 동작을 시작한다.
pub unsafe fn begin(a: &mut App, p: Pt, pen: bool) {
    // 앞 획의 '뗌'을 놓쳤으면 버리지 않고 먼저 마무리한다
    a.settle();
    pages::sync(a);
    if a.tape.playing.is_some() { a.tape.cancel_playback(); a.redraw_all(); }
    if a.fly_pinned { close_fly(a); }
    // 펜 뒤쪽(지우개)으로 누르면 임시로 지우개 (macOS 태블릿)
    #[cfg(target_os = "macos")]
    if ERASER_TIP && a.tool != Tool::Eraser && a.tool != Tool::Cursor {
        a.pen_eraser_restore = Some(a.tool);
        a.tool = Tool::Eraser;
    }
    if a.tool != Tool::Text { text::commit_text(a); }
    a.input.down = Some((Instant::now(), pen));
    match a.tool {
        Tool::Cursor => return,
        Tool::Text => { text::begin_text(a, p); return; }
        Tool::Select => select::down(a, p),
        Tool::Eraser => { a.erased_this_drag = false; erase_at(a, p); }
        t => {
            let pts = if freehand(t) { vec![p] } else { vec![p, p] };
            a.input.smooth = Smooth::start(p);
            a.current = Some(Shape { tool: t, color: a.palette[a.color], width: stroke_width(t, a.size), pts, text: String::new(), font: 0, rich: false });
        }
    }
    SetCapture(a.overlay);
    a.drawing = true;
    a.present_partial();
}

fn freehand(t: Tool) -> bool { matches!(t, Tool::Pen | Tool::Highlighter) }

/// 누른 채 움직임. 화면에 올릴 것이 생기면 true
pub unsafe fn track(a: &mut App, p: Pt) -> bool {
    if a.tool == Tool::Eraser { erase_at(a, p); return true; }
    if a.tool == Tool::Select { return select::drag(a, p); }
    let Some(s) = a.current.as_mut() else { return false };
    if freehand(s.tool) {
        let Some(q) = a.input.smooth.push(p) else { return false };
        let l = s.pts[s.pts.len() - 1];
        if (q.0 - l.0).abs() + (q.1 - l.1).abs() < 0.6 { return false; }
        s.pts.push(q);
    } else {
        s.pts[1] = if key_down(VK_SHIFT) { snap(s.tool, s.pts[0], p) } else { p };
    }
    true
}

/// Shift: 선은 수평·수직·45도로, 도형은 정사각형과 정원으로
fn snap(t: Tool, from: Pt, p: Pt) -> Pt {
    let (dx, dy) = (p.0 - from.0, p.1 - from.1);
    if matches!(t, Tool::Rect | Tool::Ellipse) {
        let m = dx.abs().max(dy.abs());
        return (from.0 + m * dx.signum(), from.1 + m * dy.signum());
    }
    let step = std::f32::consts::FRAC_PI_4;
    let ang = (dy.atan2(dx) / step).round() * step;
    let len = dx.hypot(dy);
    (from.0 + len * ang.cos(), from.1 + len * ang.sin())
}

/// 뗌: 그리던 것을 확정하고, 펜 뒤쪽 지우개로 바뀐 도구를 되돌린다.
pub unsafe fn finish(a: &mut App) {
    if !a.drawing { return; }
    a.drawing = false;
    ReleaseCapture();
    a.eraser_pos = None;
    if a.tool == Tool::Select { select::up(a); } else if let Some(s) = a.current.take() { commit(a, s); }
    if let Some(t) = a.pen_eraser_restore.take() { a.tool = t; }
    a.present_partial();
    a.refresh_history();
}

/// 획을 판서에 더한다. 펜이나 버튼이 떨려서 생긴 점은 버린다.
fn commit(a: &mut App, mut s: Shape) {
    let (held, tiny) = (a.input.held(), s.pts.len() <= 2);
    if freehand(s.tool) {
        // 펜을 뗀 직후 같은 자리에 아주 짧게 다시 닿아 생기는 점
        let again = a.input.up.is_some_and(|(t, q)| {
            t.elapsed().as_millis() < 120 && (s.pts[0].0 - q.0).abs() + (s.pts[0].1 - q.1).abs() < 10.0
        });
        if tiny && again && held.as_millis() < 25 { diag::log("   bounce dot dropped"); return; }
        if let Some(end) = a.input.smooth.end() {
            let l = s.pts[s.pts.len() - 1];
            if (end.0 - l.0).abs() + (end.1 - l.1).abs() >= 0.6 { s.pts.push(end); }
        }
        a.input.up = Some((Instant::now(), a.input.smooth.raw));
    } else if dist(s.pts[0], s.pts[1]) < 3.0 {
        return; // 선과 도형은 끌지 않고 누르기만 하면 그리지 않는다
    }
    // 마우스로 흉내 낸 펜 입력에서 1~2ms 만에 눌렀다 떼는 잡음 (진짜 펜 입력은 그대로)
    if s.pts.len() <= 2 && !a.input.pen() && held.as_millis() < 12 { diag::log("   chatter click dropped"); return; }
    diag::stroke_end(s.pts.len());
    if s.tool == Tool::Pen && a.lesson.correct { correct::apply(&mut s); }
    a.add_shape(s);
}

fn erase_at(a: &mut App, p: Pt) {
    // 이전 위치에서 현재 위치까지 촘촘히 검사
    let from = a.eraser_pos.replace(p).unwrap_or(p);
    let steps = (dist(p, from) / 4.0).ceil().max(1.0) as usize;
    let probes: Vec<Pt> = (0..=steps)
        .map(|i| { let t = i as f32 / steps as f32; (from.0 + (p.0 - from.0) * t, from.1 + (p.1 - from.1) * t) })
        .collect();
    let path = grow(point_area(&probes), ERASER_R);
    let hit = |s: &Shape| {
        let b = ink_area(s);
        b.0 <= path.2 && b.2 >= path.0 && b.1 <= path.3 && b.3 >= path.1 && probes.iter().any(|&q| shape_hit(s, q, ERASER_R))
    };
    if !a.shapes.iter().any(|s| hit(s)) { return; }
    a.picked.clear(); // 도형이 빠지면 순서가 밀려 다른 도형을 가리키게 된다
    if !a.erased_this_drag { a.snapshot(); a.erased_this_drag = true; }
    let old = a.shapes.clone();
    a.shapes.retain(|s| !hit(s));
    a.rebuild_changes(&old);
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn stroke(a: &mut App, pen: bool, pts: &[Pt]) {
        begin(a, pts[0], pen);
        a.input.down = Some((Instant::now() - Duration::from_millis(200), pen));
        for &p in &pts[1..] { track(a, p); a.present_partial(); }
        finish(a);
    }
    fn line(y: f32) -> Vec<Pt> { (0..20).map(|i| (20.0 + 6.0 * i as f32, y)).collect() }

    /// 필압이 약해져 획이 먼저 끝난 뒤 '뗌'이 와도, 이어서 마우스로 그은 획이 남아야 한다
    #[test]
    fn mouse_stroke_right_after_a_pen_stroke() {
        unsafe {
            let mut a = App::for_test(300, 200);
            stroke(&mut a, true, &line(40.0));
            finish(&mut a); // 이미 끝난 뒤에 온 '뗌'
            assert_eq!(a.shapes.len(), 1);
            let lp = |x: i32, y: i32| (y as isize) << 16 | x as isize;
            handle(null_mut(), WM_LBUTTONDOWN, 1, lp(20, 90), &mut a);
            assert!(!a.input.pen());
            for i in 1..20 { handle(null_mut(), WM_MOUSEMOVE, 1, lp(20 + 6 * i, 90), &mut a); }
            handle(null_mut(), WM_LBUTTONUP, 0, lp(134, 90), &mut a);
            assert_eq!(a.shapes.len(), 2);
            assert!(a.shapes[1].pts.len() > 10, "마우스 이동이 버려졌다");
            a.assert_screen();
        }
    }

    #[test]
    fn mouse_signals_do_not_touch_a_pen_stroke() {
        unsafe {
            let mut a = App::for_test(300, 200);
            begin(&mut a, (20.0, 40.0), true);
            for p in line(40.0) { track(&mut a, p); }
            let n = a.current.as_ref().unwrap().pts.len();
            handle(null_mut(), WM_MOUSEMOVE, 0, 0x0010_0010, &mut a);
            handle(null_mut(), WM_LBUTTONUP, 0, 0x0010_0010, &mut a);
            assert!(a.drawing && a.current.as_ref().unwrap().pts.len() == n);
            // 펜을 뗀 신호를 놓친 채 새로 눌러도 앞 획은 남는다
            begin(&mut a, (20.0, 120.0), false);
            assert_eq!((a.shapes.len(), a.drawing), (1, true));
            finish(&mut a);
        }
    }

    /// 선택한 채로 펜 뒤쪽으로 지우면 다른 도형이 선택되지 않아야 한다
    #[test]
    fn erasing_clears_the_selection() {
        unsafe {
            let mut a = App::for_test(300, 200);
            for y in [40.0, 90.0, 140.0] { stroke(&mut a, true, &line(y)); }
            a.tool = Tool::Select;
            stroke(&mut a, true, &[(60.0, 90.0)]);
            assert!(select::overlay_area(&a).is_some());
            (a.pen_eraser_restore, a.tool) = (Some(Tool::Select), Tool::Eraser);
            stroke(&mut a, true, &[(60.0, 40.0)]);
            assert!(a.tool == Tool::Select && a.shapes.len() == 2);
            assert!(select::overlay_area(&a).is_none());
            a.assert_screen();
        }
    }

    /// 재생 중에 화면이 바뀌면 재생을 멈추고 판서를 모두 보여야 한다
    #[test]
    fn display_change_during_replay_shows_all_ink() {
        unsafe {
            let mut a = App::for_test(300, 200);
            a.lesson.gif = true;
            a.tape.start(&[]);
            for y in [40.0, 90.0, 140.0] { stroke(&mut a, true, &line(y)); }
            assert!(a.tape.play());
            a.redraw_all();
            assert!(a.tape.visible(&a.shapes).len() < 3);
            a.move_to_monitor(vec![RECT { left: 0, top: 0, right: 400, bottom: 260 }], 0);
            assert!(a.tape.playing.is_none() && (a.w, a.h) == (400, 260));
            a.assert_screen();
        }
    }

    #[test]
    fn stray_dots_are_dropped() {
        unsafe {
            let mut a = App::for_test(300, 200);
            stroke(&mut a, true, &line(40.0));
            begin(&mut a, (135.0, 41.0), true);
            finish(&mut a);
            assert_eq!(a.shapes.len(), 1, "뗀 자리에 바로 다시 닿은 점");
            begin(&mut a, (135.0, 120.0), true);
            finish(&mut a);
            assert_eq!(a.shapes.len(), 2, "다른 자리에 찍은 점은 남는다");
            a.tool = Tool::Arrow;
            stroke(&mut a, false, &[(50.0, 50.0), (51.0, 50.0)]);
            assert_eq!(a.shapes.len(), 2, "끌지 않은 화살표");
            stroke(&mut a, false, &[(50.0, 50.0), (90.0, 90.0)]);
            assert_eq!(a.shapes.len(), 3);
            a.assert_screen();
        }
    }

    #[test]
    fn partial_updates_match_a_full_redraw() {
        unsafe {
            let mut a = App::for_test(500, 400);
            for (i, t) in [Tool::Pen, Tool::Highlighter, Tool::Line, Tool::Dashed, Tool::Arrow, Tool::Rect, Tool::Ellipse].iter().cycle().take(28).enumerate() {
                a.tool = *t;
                a.color = i % 8;
                a.size = i % 5;
                let (x, y) = ((i * 67 % 400) as f32, (i * 41 % 330) as f32);
                stroke(&mut a, i % 2 == 0, &(0..15).map(|k| (x + 6.3 * k as f32, y + 40.0 * (k as f32 * 0.5).sin().abs())).collect::<Vec<_>>());
                a.assert_screen();
            }
            assert_eq!(a.shapes.len(), 28);
            a.tool = Tool::Eraser;
            stroke(&mut a, true, &(0..30).map(|k| (10.0 + 15.0 * k as f32, 100.0)).collect::<Vec<_>>());
            let left = a.shapes.len();
            assert!(left < 28 && left > 0, "{left}");
            a.assert_screen();
            for _ in 0..6 { a.do_undo(); a.assert_screen(); }
            for _ in 0..6 { a.do_redo(); a.assert_screen(); }
            assert_eq!(a.shapes.len(), left);
            a.set_board(Board::White);
            a.assert_screen();
            a.clear_all();
            a.assert_screen();
            a.do_undo();
            assert_eq!(a.shapes.len(), left);
            a.assert_screen();
        }
    }

    #[test]
    fn eraser_tip_returns_to_the_tool() {
        unsafe {
            let mut a = App::for_test(300, 200);
            stroke(&mut a, true, &line(40.0));
            (a.pen_eraser_restore, a.tool) = (Some(Tool::Pen), Tool::Eraser);
            stroke(&mut a, true, &[(60.0, 20.0), (60.0, 60.0)]);
            assert!(a.shapes.is_empty() && a.tool == Tool::Pen && a.eraser_pos.is_none());
            a.assert_screen();
            // 지우는 동안 색이나 굵기를 바꿔도 쓰던 도구로 돌아간다
            (a.pen_eraser_restore, a.tool) = (Some(Tool::Rect), Tool::Eraser);
            begin(&mut a, (60.0, 20.0), true);
            pen_if_idle(&mut a);
            assert!(a.drawing);
            finish(&mut a);
            assert!(a.tool == Tool::Rect);
        }
    }

    #[test]
    fn jumping_points_are_ignored() {
        let mut s = Smooth::start((0.0, 0.0));
        assert!(s.push((5.0, 0.0)).is_some());
        assert!(s.push((200.0, 0.0)).is_none() && s.end().is_none());
        let back = s.push((8.0, 0.0)).unwrap();
        assert!(back.0 < 9.0);
        // 계속 멀어지면 실제로 빠르게 움직인 것
        s.push((100.0, 0.0));
        assert!(s.push((150.0, 0.0)).unwrap().0 > 100.0);
        assert_eq!(s.end(), Some((150.0, 0.0)));
    }
}
