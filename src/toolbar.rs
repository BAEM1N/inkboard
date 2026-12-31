//! 세로 툴바와 옆으로 펼쳐지는 패널: 배치, 창 프로시저, 누름 처리.
use crate::*;

pub const MOUSE_LEAVE: u32 = 0x02A3;
pub const M: f32 = 10.0;   // 그림자 여백
pub const PW: f32 = 44.0;  // 툴바 패널 폭
pub const TBW: f32 = 40.0; // 툴바 버튼 폭
pub const TBH: f32 = 36.0; // 툴바 버튼 높이
pub const BS: f32 = 36.0;  // 패널 버튼 크기
pub const SW: f32 = 19.0;  // 툴바 색상 칸
pub const PICK_W: f32 = 128.0; // 컬러피커 폭

#[derive(Clone, Copy, PartialEq)]
pub enum Fly { Pointers, Shots, Pen, Line, Shape, Size, Color, Board, More, Font, Fonts, Share }

#[derive(Clone, Copy, PartialEq)]
pub enum It { Caption(&'static str, &'static str), Note(&'static str), Track, Sep, Btn(Act), Preview, Qr }

pub type Item = (f32, f32, f32, f32, It);

/// 설정에서 고르는 툴바 크기 배율
pub const UI_SCALES: [f32; 5] = [0.8, 0.9, 1.0, 1.15, 1.3];

pub static UI_SCALE: AtomicUsize = AtomicUsize::new(2);

/// 화면 배율과 설정한 크기를 합친 배율. 툴바와 창의 제목줄이 화면에 함께 들어가게 줄인다.
pub fn tb_scale(hwnd: HWND) -> f32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let scale = dpi as f32 / 96.0 * UI_SCALES[UI_SCALE.load(Relaxed)];
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return scale;
        }
        let height = info.rcMonitor.bottom - info.rcMonitor.top;
        scale.min((height - title(dpi) - 1).max(1) as f32 / tb_items().1)
    }
}

/// 툴바 창 위에 비워 둘 높이. 툴바의 그림자 여백과 합치면 최대화한 창의 제목줄 높이가 되어 닫기 버튼을 가리지 않는다
pub fn title(dpi: i32) -> i32 { dpi * 26 / 96 }

pub unsafe fn set_ui_scale(a: &mut App, i: usize) {
    let was = window_rect(a.toolbar);
    if UI_SCALE.swap(i, Relaxed) == i { return; }
    config::save("toolbar_scale.txt", i.to_string());
    close_fly(a);
    a.refresh_toolbar();
    // 가운데 높이와 가까운 쪽 가장자리를 지킨다. 왼쪽 위를 그대로 두면 줄일 때 화면 위로 치우쳐 창의 닫기 버튼을 가린다
    let (now, m) = (window_rect(a.toolbar), a.monitors[a.mon_idx]);
    let x = if was.left + was.right > m.left + m.right { was.right - (now.right - now.left) } else { was.left };
    let y = (was.top + was.bottom - (now.bottom - now.top)) / 2;
    SetWindowPos(a.toolbar, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
    a.keep_toolbar_inside();
    // 설정 패널을 새 크기로 다시 연다
    pin_fly_at(a, Fly::More, Act::More);
}

pub fn is_pen(t: Tool) -> bool { matches!(t, Tool::Pen | Tool::Highlighter | Tool::Text) }
pub fn is_line(t: Tool) -> bool { matches!(t, Tool::Line | Tool::Dashed | Tool::Arrow) }
pub fn is_shape(t: Tool) -> bool { matches!(t, Tool::Rect | Tool::Ellipse) }

/// 마우스를 올리면 패널이 열리는 버튼
pub fn group_of(act: Act) -> Option<Fly> {
    match act {
        Act::PointerMenu => Some(Fly::Pointers),
        Act::Capture => Some(Fly::Shots),
        Act::PenGroup => Some(Fly::Pen),
        Act::LineGroup => Some(Fly::Line),
        Act::ShapeGroup => Some(Fly::Shape),
        Act::SizeBtn => Some(Fly::Size),
        Act::BoardGroup => Some(Fly::Board),
        Act::Color(CUSTOM_SLOT) => Some(Fly::Color),
        Act::More => Some(Fly::More),
        _ => None,
    }
}

pub fn tb_items() -> (Vec<Item>, f32) {
    let mut v = vec![];
    let bx = M + (PW - TBW) / 2.0;
    let mut y = M + 3.0;
    let groups: [&[Act]; 5] = [
        &[Act::Visible, Act::PointerMenu, Act::Clock],
        &[Act::Tool(Tool::Cursor), Act::Tool(Tool::Select), Act::PenGroup, Act::LineGroup, Act::ShapeGroup, Act::SizeBtn],
        &[Act::BoardGroup, Act::Undo, Act::Redo, Act::Tool(Tool::Eraser), Act::Clear, Act::Capture],
        &[Act::ColorBtn],
        &[Act::More],
    ];
    for (gi, g) in groups.iter().enumerate() {
        if gi > 0 {
            v.push((M + 6.0, y + 3.0, PW - 12.0, 1.0, It::Sep));
            y += 7.0;
        }
        for act in g.iter() {
            if *act == Act::ColorBtn {
                // 색상 8개 (2열 x 4행)
                for r in 0..4 {
                    for c in 0..2 {
                        v.push((bx + c as f32 * (SW + 2.0), y, SW, SW, It::Btn(Act::Color(r * 2 + c))));
                    }
                    y += SW + 2.0;
                }
                y -= 2.0;
                continue;
            }
            v.push((bx, y, TBW, TBH, It::Btn(*act)));
            y += TBH;
        }
    }
    y += 3.0;
    (v, y + M)
}

pub fn tb_size(s: f32) -> (i32, i32) {
    let (_, h) = tb_items();
    (((PW + 2.0 * M) * s).ceil() as i32, (h * s).ceil() as i32)
}

pub fn scale_items(v: Vec<Item>, s: f32) -> Vec<Item> {
    v.into_iter().map(|(x, y, w, h, it)| (x * s, y * s, w * s, h * s, it)).collect()
}

pub fn fly_items(f: Fly, a: &App) -> (Vec<Item>, f32, f32) {
    let b = |act: Act| (It::Btn(act), BS, BS);
    let rows: Vec<Vec<(It, f32, f32)>> = match f {
        Fly::Pointers => vec![vec![b(Act::Effect(17)), b(Act::Effect(18)), b(Act::Effect(19)), b(Act::Effect(22))]],
        Fly::Shots => vec![vec![b(Act::FullShot), b(Act::AreaShot)]],
        Fly::Pen => vec![[Tool::Pen, Tool::Highlighter, Tool::Text].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Line => vec![[Tool::Line, Tool::Dashed, Tool::Arrow].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Shape => vec![[Tool::Rect, Tool::Ellipse].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Size => vec![(0..SIZES.len()).map(|i| (It::Btn(Act::Size(i)), 30.0, BS)).collect()],
        Fly::Board => vec![vec![b(Act::Board(Board::Transparent)), b(Act::Board(Board::White)), b(Act::Board(Board::Dark))]],
        Fly::Color => {
            let cell = (PICK_W - 3.0 * 2.0) / 4.0;
            let mut r: Vec<Vec<(It, f32, f32)>> = (0..4)
                .map(|row| (0..4).map(|c| (It::Btn(Act::Preset(row * 4 + c)), cell, cell)).collect())
                .collect();
            r.push(vec![(It::Btn(Act::Sv), PICK_W, PICK_W * 0.72)]);
            r.push(vec![(It::Btn(Act::Hue), PICK_W, 14.0)]);
            r.push(vec![(It::Preview, PICK_W, 26.0)]);
            r
        }
        Fly::Font => return settings::font_list(),
        Fly::Fonts => return settings::all_fonts(a),
        Fly::Share => return settings::share_panel(a),
        Fly::More => return settings::layout(a),
    };
    let p = 6.0;
    let mut v = vec![];
    let mut y = M + p;
    let mut maxw: f32 = 0.0;
    for (ri, row) in rows.iter().enumerate() {
        if ri == 4 && f == Fly::Color {
            v.push((M + p, y + 3.0, 0.0, 1.0, It::Sep));
            y += 7.0;
        }
        let mut x = M + p;
        let mut rh: f32 = 0.0;
        for (it, w, h) in row {
            v.push((x, y, *w, *h, *it));
            x += w + 2.0;
            rh = rh.max(*h);
        }
        maxw = maxw.max(x - 2.0 - M - p);
        y += rh + if f == Fly::Color && ri >= 4 { 6.0 } else { 2.0 };
    }
    for it in v.iter_mut() {
        if it.4 == It::Sep { it.2 = maxw; }
    }
    (v, maxw + 2.0 * p + 2.0 * M, y - 2.0 + p + M)
}

pub fn find_act(items: &[Item], x: i32, y: i32) -> Option<(Act, f32, f32)> {
    let (x, y) = (x as f32, y as f32);
    items.iter().find_map(|&(lx, ly, w, h, it)| match it {
        It::Btn(a) if x >= lx && x < lx + w && y >= ly && y < ly + h => Some((a, ly, h)),
        _ => None,
    })
}

pub fn item_rect(items: &[Item], act: Act) -> Option<(f32, f32, f32, f32)> {
    items.iter().find_map(|&(x, y, w, h, it)| if it == It::Btn(act) { Some((x, y, w, h)) } else { None })
}

fn draw_items(a: &App, items: Vec<Item>, w: u32, h: u32, s: f32, hover: Option<Act>) -> Option<Pixmap> {
    let mut pix = panel(w, h, s)?;
    for item in scale_items(items, s) {
        let hovered = matches!(item.4, It::Btn(act) if hover == Some(act));
        draw_item(&mut pix.as_mut(), a, item, s, hovered);
    }
    Some(pix)
}

pub unsafe fn render_toolbar(a: &App, pos: Option<POINT>) {
    if a.toolbar.is_null() { return; }
    let s = tb_scale(a.toolbar);
    let (w, h) = tb_size(s);
    if let Some(pix) = draw_items(a, tb_items().0, w as u32, h as u32, s, a.hover) { upload(a.toolbar, &pix, pos); }
    render_flyout(a);
}

pub unsafe fn render_flyout(a: &App) {
    let Some(f) = a.fly else { return };
    let s = tb_scale(a.toolbar);
    let (items, w, h) = fly_items(f, a);
    let pix = draw_items(a, items, (w * s).ceil() as u32, (h * s).ceil() as u32, s, a.fly_hover);
    if let Some(pix) = pix { upload(a.flyout, &pix, Some(a.fly_pos)); }
}

/// 툴바의 `act` 버튼 옆에 패널을 열고, 커서가 벗어나도 닫히지 않게 한다.
pub unsafe fn pin_fly_at(a: &mut App, f: Fly, act: Act) {
    let s = tb_scale(a.toolbar);
    if let Some((_, y, _, h)) = item_rect(&tb_items().0, act) { pin_fly(a, f, y * s, h * s); }
}

unsafe fn pin_fly(a: &mut App, f: Fly, btn_y: f32, btn_h: f32) {
    open_fly(a, f, btn_y, btn_h);
    a.fly_pinned = true;
}

/// `i`번 색상 칸의 색을 고치는 패널을 연다.
unsafe fn pick_color(a: &mut App, i: usize, by: f32, bh: f32) {
    if a.pick_slot != i { close_fly(a); }
    a.pick_slot = i;
    pin_fly(a, Fly::Color, by, bh);
}

fn turn_fonts(a: &mut App, by: i32) { a.font_page = a.font_page.saturating_add_signed(by as isize).min(settings::font_pages() - 1); }

/// 누른 버튼 옆에 패널을 연다. 다른 패널은 닫는다.
unsafe fn open_fly(a: &mut App, f: Fly, btn_y: f32, btn_h: f32) {
    if a.fly == Some(f) { return; }
    close_fly(a);
    if f == Fly::Color { a.pick_hsv = rgb2hsv(a.palette[a.pick_slot]); }
    let s = tb_scale(a.toolbar);
    let (_, w, h) = fly_items(f, a);
    let (fw, fh) = ((w * s).ceil() as i32, (h * s).ceil() as i32);
    let tr = window_rect(a.toolbar);
    let mon = a.monitors[a.mon_idx];
    let (m, gap) = ((M * s) as i32, (4.0 * s) as i32);
    let left_x = tr.left + m - gap - fw + m;
    let x = if left_x + m >= mon.left { left_x } else { tr.right - 2 * m + gap };
    let cy = tr.top + (btn_y + btn_h / 2.0) as i32;
    let y = (cy - fh / 2).clamp(mon.top - m, (mon.bottom - fh + m).max(mon.top - m));
    a.fly = Some(f);
    a.fly_hover = None;
    a.fly_pos = POINT { x, y };
    a.refresh_toolbar(); // 패널도 함께 그린다
    ShowWindow(a.flyout, SW_SHOWNOACTIVATE);
    SetTimer(a.flyout, 2, 100, None);
}

pub unsafe fn close_fly(a: &mut App) {
    a.fly_pinned = false;
    if a.fly.is_none() { return; }
    a.fly = None;
    a.pick_drag = None;
    KillTimer(a.flyout, 2);
    ShowWindow(a.flyout, SW_HIDE);
    a.refresh_toolbar();
}

pub fn pen_if_idle(a: &mut App) {
    // 펜 뒤쪽으로 지우는 동안의 지우개는 잠시 빌려 쓰는 것이라 떼면 원래 도구로 돌아간다
    if a.pen_eraser_restore.is_none() && matches!(a.tool, Tool::Cursor | Tool::Eraser) { a.set_tool(a.pen_kind); }
}

/// 컬러피커 드래그 → 자유색상 칸 갱신
pub unsafe fn pick_update(a: &mut App, act: Act, x: f32, y: f32) {
    let Some(f) = a.fly else { return };
    let items = scale_items(fly_items(f, a).0, tb_scale(a.toolbar));
    let Some((rx, ry, rw, rh)) = item_rect(&items, act) else { return };
    let t = ((x - rx) / rw).clamp(0.0, 1.0);
    let u = ((y - ry) / rh).clamp(0.0, 1.0);
    match act {
        Act::Sv => { a.pick_hsv.1 = t; a.pick_hsv.2 = 1.0 - u; }
        Act::Hue => { a.pick_hsv.0 = t.min(0.999); }
        _ => return,
    }
    let (h, s, v) = a.pick_hsv;
    a.palette[a.pick_slot] = hsv2rgb(h, s, v);
    a.color = a.pick_slot;
    a.refresh_toolbar();
}

pub unsafe fn track_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0,
    };
    TrackMouseEvent(&mut tme);
}

pub unsafe extern "system" fn toolbar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    let items = || scale_items(tb_items().0, tb_scale(hwnd));
    if let Some(r) = tray::handle(a, hwnd, msg, lp) { return r; }
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_NCHITTEST => {
            let mut pt = POINT { x: lo(lp) as i32, y: hi(lp) as i32 };
            ScreenToClient(hwnd, &mut pt);
            if find_act(&items(), pt.x, pt.y).is_none() { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT }
        }
        WM_SETCURSOR => {
            let c = if (lp & 0xffff) as u32 == HTCAPTION { IDC_SIZEALL } else { IDC_HAND };
            SetCursor(LoadCursorW(null_mut(), c));
            1
        }
        WM_MOUSEMOVE => {
            // 버튼 위에서 누른 채 움직이면 툴바 이동. 펜으로 누를 때의 떨림은 넘긴다
            if let Some((_, px, py, _, _)) = a.press {
                if (lo(lp) - px).abs() + (hi(lp) - py).abs() > 6.0 * tb_scale(hwnd) {
                    a.press = None;
                    ReleaseCapture();
                    close_fly(a);
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, ((p.y as u16 as isize) << 16) | (p.x as u16 as isize));
                    return 0;
                }
            }
            let h = find_act(&items(), lo(lp) as i32, hi(lp) as i32);
            if h.map(|x| x.0) != a.hover {
                a.hover = h.map(|x| x.0);
                track_leave(hwnd);
                if let Some((act, by, bh)) = h.filter(|_| !a.fly_pinned && !a.time.open()) {
                    // 마우스를 올리면 옆 패널이 열린다. 색 고르기와 설정은 눌러야 열린다
                    match group_of(act) {
                        Some(f) if f != Fly::Color && f != Fly::More => open_fly(a, f, by, bh),
                        _ => close_fly(a),
                    }
                }
                a.refresh_toolbar();
            }
            0
        }
        MOUSE_LEAVE | WM_NCMOUSEMOVE => {
            if a.hover.is_some() { a.hover = None; a.refresh_toolbar(); }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_NCLBUTTONDOWN => { close_fly(a); DefWindowProcW(hwnd, msg, wp, lp) }
        WM_MOVING => {
            let r = &mut *(lp as *mut RECT);
            let mon = a.monitors[a.mon_idx];
            let mg = (M * tb_scale(hwnd)) as i32;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let x = r.left.clamp(mon.left - mg, (mon.right - w + mg).max(mon.left - mg));
            let y = r.top.clamp(mon.top - mg, (mon.bottom - h + mg).max(mon.top - mg));
            *r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            1
        }
        WM_LBUTTONDOWN => {
            if let Some((act, by, bh)) = find_act(&items(), lo(lp) as i32, hi(lp) as i32) {
                a.press = Some((act, lo(lp), hi(lp), by, bh));
                SetCapture(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            if let Some((act, _, _, by, bh)) = a.press.take() {
                if find_act(&items(), lo(lp) as i32, hi(lp) as i32).map(|x| x.0) == Some(act) {
                    toolbar_click(a, act, by, bh);
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            // 색상 칸 우클릭 → 그 칸의 색 지정
            if let Some((Act::Color(i), by, bh)) = find_act(&items(), lo(lp) as i32, hi(lp) as i32) {
                pick_color(a, i, by, bh);
            }
            0
        }
        WM_TIMER if a.region.is_some() && matches!(wp, lesson::TICK | lesson::FAST | presenter::TIMER) => {
            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 { region::end(a, false); }
            if wp == lesson::TICK { pages::autosave(a); }
            0
        }
        WM_TIMER if wp == lesson::TICK => {
            take_keys();
            export::finish(a, false);
            share::tick(a);
            if a.time.open() { time_screen::tick(a); pages::autosave(a); } else { pages::sync(a); lesson::hud(a); pages::tell(a); save_pdf::finish(a); }
            desk::autosave(a);
            0
        }
        // PDF 뷰어가 쪽을 넘겼다. 다음 TICK을 기다리지 않고 바로 판서를 바꾼다
        pages::WM_PAGE if a.region.is_none() && !a.time.open() => { pages::sync(a); 0 }
        WM_TIMER if wp == lesson::FAST => { lesson::fast(a); 0 }
        WM_TIMER if wp == presenter::TIMER => { presenter::command(a, 0); 0 }
        WM_TIMER => { KillTimer(hwnd, wp); a.saved = false; a.refresh_toolbar(); 0 }
        WM_DPICHANGED => { a.refresh_toolbar(); 0 }
        WM_HOTKEY => { handle_hotkey(a, wp as i32); 0 }
        // 설치 프로그램이 앱을 닫을 때. 저장하지 못한 판서가 있으면 멈추고 알린다
        WM_CLOSE => { a.quit(); 0 }
        // PC를 끄거나 Windows가 앱을 닫을 때. 스스로 정리하지 않으면 저장할 틈 없이 끝난다
        WM_ENDSESSION => { if wp != 0 { DestroyWindow(hwnd); } 0 }
        WM_DESTROY => {
            a.save_all();
            DestroyWindow(a.lesson.hud);
            if !a.time.hwnd.is_null() { DestroyWindow(a.time.hwnd); }
            a.fx.destroy();
            share::stop(a);
            tray::remove(hwnd);
            for (id, _, _) in HOTKEYS { UnregisterHotKey(hwnd, id); }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub unsafe extern "system" fn flyout_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    let items = |a: &App| match a.fly {
        Some(f) => scale_items(fly_items(f, a).0, tb_scale(a.toolbar)),
        None => vec![],
    };
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_HAND)); 1 }
        WM_MOUSEMOVE => {
            if let Some(act) = a.pick_drag { pick_update(a, act, lo(lp), hi(lp)); return 0; }
            let h = find_act(&items(a), lo(lp) as i32, hi(lp) as i32).map(|x| x.0);
            if h != a.fly_hover { a.fly_hover = h; track_leave(hwnd); render_flyout(a); }
            0
        }
        // 휠을 올리면 앞 쪽
        WM_MOUSEWHEEL if a.fly == Some(Fly::Fonts) => {
            turn_fonts(a, if (wp >> 16) as i16 > 0 { -1 } else { 1 });
            render_flyout(a);
            0
        }
        MOUSE_LEAVE => { if a.fly_hover.take().is_some() { render_flyout(a); } 0 }
        WM_LBUTTONDOWN => {
            if let Some((act, _, _)) = find_act(&items(a), lo(lp) as i32, hi(lp) as i32) {
                match act {
                    Act::Sv | Act::Hue => {
                        a.pick_drag = Some(act);
                        SetCapture(hwnd);
                        pick_update(a, act, lo(lp), hi(lp));
                        pen_if_idle(a);
                        return 0;
                    }
                    Act::FullShot | Act::AreaShot => {
                        close_fly(a);
                        a.lesson.area = act == Act::AreaShot;
                        lesson::save_options(a);
                        a.refresh_toolbar();
                        export::capture(a, a.lesson.area);
                        return 0;
                    }
                    Act::Tool(t) => {
                        if is_pen(t) { a.pen_kind = t } else if is_line(t) { a.line_kind = t } else if is_shape(t) { a.shape_kind = t }
                        a.set_tool(t);
                        close_fly(a);
                    }
                    Act::Size(i) => { a.size = i; select::apply_style(a, false, true); pen_if_idle(a); close_fly(a); }
                    Act::Preset(i) => {
                        a.palette[a.pick_slot] = PRESETS[i];
                        a.pick_hsv = rgb2hsv(PRESETS[i]);
                        a.color = a.pick_slot;
                        select::apply_style(a, true, false);
                        save_palette(&a.palette);
                        pen_if_idle(a);
                    }
                    Act::Board(b) => { a.set_board(b); close_fly(a); }
                    Act::ClearDoc if a.pages.view.is_none() => return 0,
                    Act::ClearDoc => { close_fly(a); pages::clear_document(a); return 0; }
                    Act::SaveDoc if a.pages.view.is_none() => return 0,
                    Act::SaveDoc => { close_fly(a); save_pdf::start(a); return 0; }
                    Act::OldLoad if !a.desk.old || a.pages.view.is_some() => return 0,
                    Act::OldLoad => { close_fly(a); desk::restore(a); return 0; }
                    Act::OldErase if !desk::kept(a) => return 0,
                    Act::OldErase => { close_fly(a); desk::erase(a); return 0; }
                    Act::SharePin => { share::toggle_pin(a); return 0; }
                    Act::MonitorPick(i) => { close_fly(a); a.select_monitor(i); }
                    Act::PickFolder => { close_fly(a); pick_capture_dir(a); }
                    Act::OpenFolder => { close_fly(a); open_capture_folder(); }
                    Act::FontPick => {
                        a.font_page = text::current_any().unwrap_or(0) / settings::FONT_ROWS;
                        pin_fly_at(a, Fly::Fonts, Act::More);
                        return 0;
                    }
                    Act::FontAny(i) => text::choose_any(a, i),
                    Act::FontPage(by) => turn_fonts(a, by),
                    Act::ShareMenu => { pin_fly_at(a, Fly::Share, Act::More); return 0; }
                    // 주소가 나오면 패널이 길어지므로 다시 연다
                    Act::ShareOn => { share::toggle(a); close_fly(a); pin_fly_at(a, Fly::Share, Act::More); return 0; }
                    Act::ShareCopy => share::copy(a),
                    Act::ShareBig => { close_fly(a); time_screen::guide(a); return 0; }
                    Act::Shortcuts => { close_fly(a); presenter::command(a, 22); shortcuts::open(a); return 0; }
                    Act::DefaultShot(area) => { a.lesson.area = area; lesson::save_options(a); }
                    Act::Lesson(id) => { lesson::command(a, id); return 0; }
                    Act::Effect(0) => return 0,
                    Act::Effect(id) => {
                        let mode = matches!(id, 17..=19 | 22); // 20, 21은 배율과 조명 크기 조절
                        if mode { close_fly(a); }
                        if !mode || !a.fx.active(id) { handle_hotkey(a, id); }
                        return 0;
                    }
                    Act::OpenPdf => { close_fly(a); open_pdf(a); return 0; }
                    Act::UiScale(i) => { set_ui_scale(a, i); return 0; }
                    Act::FontChoice(i) => text::choose(i),
                    Act::FontMenu => { pin_fly_at(a, Fly::Font, Act::More); return 0; }
                    Act::Back => { pin_fly_at(a, if a.fly == Some(Fly::Fonts) { Fly::Font } else { Fly::More }, Act::More); return 0; }
                    Act::Close => { a.quit(); return 0; }
                    _ => {}
                }
                a.refresh_toolbar();
            }
            0
        }
        WM_LBUTTONUP => {
            if a.pick_drag.take().is_some() {
                ReleaseCapture();
                select::apply_style(a, true, false);
                save_palette(&a.palette);
            }
            0
        }
        WM_TIMER => {
            // 커서가 툴바/패널(및 그 사이)을 벗어나면 닫기
            if a.pick_drag.is_some() || a.fly_pinned { return 0; }
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            let (fr, tr) = (window_rect(hwnd), window_rect(a.toolbar));
            let m = (M * tb_scale(hwnd)) as i32;
            let inside = |r: RECT| p.x >= r.left + m && p.x < r.right - m && p.y >= r.top + m && p.y < r.bottom - m;
            let bridge = RECT { left: fr.left.min(tr.left), top: fr.top, right: fr.right.max(tr.right), bottom: fr.bottom };
            if !(inside(fr) || inside(tr) || inside(bridge)) { close_fly(a); }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub unsafe fn toolbar_click(a: &mut App, act: Act, by: f32, bh: f32) {
    if a.time.open() && act != Act::Clock { time_screen::command(a, 0); }
    // 클릭 = 바로 전환 (이미 선택된 상태면 다음 종류로). 패널은 마우스를 올리면 열림.
    let next = |cur: Tool, list: &[Tool]| list[(list.iter().position(|&t| t == cur).unwrap_or(0) + 1) % list.len()];
    match act {
        Act::PointerMenu => {
            close_fly(a);
            let next = a.fx.next();
            presenter::command(a, next);
        }
        Act::Capture => { close_fly(a); export::capture(a, a.lesson.area); }
        Act::Clock => time_screen::command(a, 1),
        Act::PenGroup => {
            if is_pen(a.tool) { a.pen_kind = next(a.pen_kind, &[Tool::Pen, Tool::Highlighter, Tool::Text]); }
            a.set_tool(a.pen_kind);
        }
        Act::LineGroup => {
            if is_line(a.tool) { a.line_kind = next(a.line_kind, &[Tool::Line, Tool::Dashed, Tool::Arrow]); }
            a.set_tool(a.line_kind);
        }
        Act::ShapeGroup => {
            if is_shape(a.tool) { a.shape_kind = next(a.shape_kind, &[Tool::Rect, Tool::Ellipse]); }
            a.set_tool(a.shape_kind);
        }
        Act::SizeBtn => { a.size = (a.size + 1) % SIZES.len(); select::apply_style(a, false, true); pen_if_idle(a); }
        Act::BoardGroup => {
            let nb = match a.board { Board::Transparent => Board::White, Board::White => Board::Dark, Board::Dark => Board::Transparent };
            a.set_board(nb);
        }
        Act::More => {
            if matches!(a.fly, Some(Fly::More | Fly::Font | Fly::Fonts | Fly::Share)) { close_fly(a); } else { pin_fly(a, Fly::More, by, bh); }
        }
        Act::Color(i) => {
            a.color = i;
            select::apply_style(a, true, false);
            pen_if_idle(a);
            if i == CUSTOM_SLOT && a.fly != Some(Fly::Color) { pick_color(a, i, by, bh); } else { close_fly(a); }
        }
        other => {
            close_fly(a);
            match other {
                Act::Tool(t) => a.set_tool(t),
                Act::Visible => { let v = !a.visible; a.set_visible(v) }
                Act::Undo => a.do_undo(),
                Act::Redo => a.do_redo(),
                Act::Clear => a.clear_all(),
                _ => {}
            }
        }
    }
    a.refresh_toolbar();
}

#[cfg(test)]
#[path = "pictures.rs"]
mod pictures;
