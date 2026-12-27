//! 알림 영역(시계 옆) 아이콘: 툴바 숨기기/보이기, 판서 숨기기/보이기, 종료. macOS는 메뉴 막대에 둔다.

use crate::*;
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::*;

pub const WM_TRAY: u32 = WM_APP + 5;
/// 앱을 한 번 더 실행했을 때 먼저 실행된 쪽이 받는 메시지
pub const WM_SHOW: u32 = WM_APP + 6;
const ID_TOOLBAR: usize = 1;
const ID_INK: usize = 2;
const ID_EXIT: usize = 3;

#[cfg(windows)]
static mut TASKBAR_CREATED: u32 = 0;
static mut ICON: HICON = null_mut();

/// 파란 둥근 사각형 위 흰 펜 아이콘 → HICON
unsafe fn make_icon() -> HICON {
    let n = 32u32;
    let Some(mut pix) = Pixmap::new(n, n) else { return null_mut() };
    {
        let mut pm = pix.as_mut();
        fill(&mut pm, rrect(1.0, 1.0, 30.0, 30.0, 8.0), col(0x4a, 0x9f, 0xe0, 255));
        icon(&mut pm, lucide("pen"), &hex(255, 255, 255), 16.0, 16.0, 21.0);
    }
    to_handle(&pix, true, 0, 0)
}

#[cfg(windows)]
unsafe fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

/// 메뉴 막대 아이콘 (macOS). 메뉴는 열 때마다 현재 상태로 만든다
#[cfg(target_os = "macos")]
pub unsafe fn add(_hwnd: HWND) {
    if ICON.is_null() { ICON = make_icon(); }
    status_item(ICON, menu_items, menu_action);
}
#[cfg(target_os = "macos")]
fn menu_items() -> Vec<(String, isize)> {
    let a = app();
    vec![
        ("판서·툴바를 맨 앞으로".into(), 4),
        (if a.toolbar_hidden { "툴바 보이기" } else { "툴바 숨기기" }.into(), ID_TOOLBAR as isize),
        (if a.visible { "판서 숨기기" } else { "판서 보이기" }.into(), ID_INK as isize),
        (String::new(), 0),
        ("종료".into(), ID_EXIT as isize),
    ]
}
#[cfg(target_os = "macos")]
fn menu_action(tag: isize) {
    unsafe {
        let a = app();
        match tag as usize {
            ID_TOOLBAR => toggle(a),
            ID_INK => { let v = !a.visible; a.set_visible(v); }
            ID_EXIT => return a.quit(),
            4 => set_hidden(a, false),
            _ => {}
        }
        a.refresh_toolbar();
    }
}
#[cfg(target_os = "macos")]
pub unsafe fn remove(_hwnd: HWND) { remove_status_item(); }
#[cfg(target_os = "macos")]
pub unsafe fn handle(a: &mut App, _hwnd: HWND, msg: u32, _lp: LPARAM) -> Option<LRESULT> {
    if msg != WM_SHOW { return None; }
    set_hidden(a, false);
    Some(0)
}

#[cfg(windows)]
pub unsafe fn add(hwnd: HWND) {
    if ICON.is_null() { ICON = make_icon(); }
    if TASKBAR_CREATED == 0 { TASKBAR_CREATED = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()); }
    let mut d = nid(hwnd);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = ICON;
    for (i, c) in "Inkboard (클릭: 판서·툴바를 맨 앞으로)".encode_utf16().take(127).enumerate() { d.szTip[i] = c; }
    Shell_NotifyIconW(NIM_ADD, &d);
}

#[cfg(windows)]
pub unsafe fn remove(hwnd: HWND) {
    let d = nid(hwnd);
    Shell_NotifyIconW(NIM_DELETE, &d);
}

unsafe fn set_hidden(a: &mut App, h: bool) {
    a.toolbar_hidden = h;
    if h { close_fly(a); }
    ShowWindow(a.toolbar, if h { SW_HIDE } else { SW_SHOWNOACTIVATE });
    if !h { keep_top(a); }
}

pub unsafe fn toggle(a: &mut App) { set_hidden(a, !a.toolbar_hidden); }

/// 툴바 창 프로시저에서 먼저 처리. 처리했으면 Some
#[cfg(windows)]
pub unsafe fn handle(a: &mut App, hwnd: HWND, msg: u32, lp: LPARAM) -> Option<LRESULT> {
    if msg == TASKBAR_CREATED && msg != 0 { add(hwnd); return Some(0); }
    if msg == WM_SHOW { set_hidden(a, false); return Some(0); }
    if msg != WM_TRAY { return None; }
    match (lp & 0xffff) as u32 {
        // 왼쪽 클릭: 숨겨져 있으면 보이고, 판서와 툴바를 맨 앞으로
        WM_LBUTTONUP => set_hidden(a, false),
        WM_RBUTTONUP | WM_CONTEXTMENU => menu(a, hwnd),
        _ => {}
    }
    Some(0)
}

// ───────────── 메뉴 (Windows) ─────────────

#[cfg(windows)]
const ROW: f32 = 34.0;
#[cfg(windows)]
const WIDTH: f32 = 176.0;
/// 보일 이름과 아이콘. 줄의 순서대로다
#[cfg(windows)]
type Rows = [(usize, &'static str, &'static str); 3];

#[cfg(windows)]
struct Menu { hwnd: HWND, hover: Option<usize>, s: f32 }
#[cfg(windows)]
static mut MENU: Menu = Menu { hwnd: null_mut(), hover: None, s: 1.0 };

#[cfg(windows)]
fn rows(a: &App) -> Rows {
    [
        (ID_TOOLBAR, if a.toolbar_hidden { "툴바 보이기" } else { "툴바 숨기기" }, "ellipsis"),
        (ID_INK, if a.visible { "판서 숨기기" } else { "판서 보이기" }, if a.visible { "eye-off" } else { "eye" }),
        (ID_EXIT, "Inkboard 종료", "power"),
    ]
}

#[cfg(windows)]
pub fn draw_menu(a: &App, hover: Option<usize>, s: f32) -> Option<Pixmap> {
    let mut pix = panel(((WIDTH + 2.0 * M) * s).ceil() as u32, ((3.0 * ROW + 12.0 + 2.0 * M) * s).ceil() as u32, s)?;
    let mut pm = pix.as_mut();
    for (i, (id, label, image)) in rows(a).into_iter().enumerate() {
        let y = (M + 6.0 + i as f32 * ROW) * s;
        if hover == Some(i) { fill(&mut pm, rrect((M + 6.0) * s, y, (WIDTH - 12.0) * s, ROW * s, 7.0 * s), col(255, 255, 255, 18)); }
        let color = if id == ID_EXIT { settings::RED } else { settings::FG };
        let [r, g, b] = if id == ID_EXIT { color } else { settings::MUTED };
        icon(&mut pm, lucide(image), &hex(r, g, b), (M + 24.0) * s, y + ROW / 2.0 * s, 16.0 * s);
        text::draw_ui(&mut pm, label, (M + 43.0) * s, y + ROW / 2.0 * s, 13.5 * s, 0.0, color);
    }
    Some(pix)
}

/// 커서 옆에 메뉴를 띄운다. 다른 곳을 누르거나 Esc를 누르면 닫힌다
#[cfg(windows)]
unsafe fn menu(a: &mut App, owner: HWND) {
    let m = &mut *std::ptr::addr_of_mut!(MENU);
    if !m.hwnd.is_null() { DestroyWindow(m.hwnd); }
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    let hwnd = window::create("InkboardMenu", "Inkboard 메뉴", menu_proc, IDC_ARROW, LAYER, owner);
    if hwnd.is_null() { return; }
    // 그 모니터로 먼저 옮겨야 그 모니터의 배율을 얻는다
    SetWindowPos(hwnd, null_mut(), p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
    *m = Menu { hwnd, hover: None, s: GetDpiForWindow(hwnd).max(96) as f32 / 96.0 };
    let Some(pix) = draw_menu(a, None, m.s) else { DestroyWindow(hwnd); return };
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
    let (w, h, edge, r) = (pix.width() as i32, pix.height() as i32, (M * m.s) as i32, mi.rcMonitor);
    // 아래에 자리가 없으면 커서 위로
    let y = if p.y - edge + h > r.bottom { p.y - h + edge } else { p.y - edge };
    upload(hwnd, &pix, Some(POINT { x: (p.x - edge).min(r.right - w).max(r.left), y: y.max(r.top) }));
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
}

#[cfg(windows)]
unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let m = &mut *std::ptr::addr_of_mut!(MENU);
    if !has_app() || m.hwnd != hwnd { return DefWindowProcW(hwnd, msg, w, l); }
    let was = m.hover;
    let mut pick = None;
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = (lo(l) / m.s - M, hi(l) / m.s - M - 6.0);
            m.hover = ((0.0..WIDTH).contains(&x) && (0.0..3.0 * ROW).contains(&y)).then_some((y / ROW) as usize);
            if msg == WM_MOUSEMOVE { track_leave(hwnd); } else { pick = m.hover; }
        }
        MOUSE_LEAVE => m.hover = None,
        WM_KEYDOWN => match w as u16 {
            VK_UP => m.hover = Some(was.map_or(2, |i| (i + 2) % 3)),
            VK_DOWN => m.hover = Some(was.map_or(0, |i| (i + 1) % 3)),
            VK_RETURN | VK_SPACE => pick = was,
            VK_ESCAPE => { DestroyWindow(hwnd); return 0; }
            _ => {}
        },
        WM_ACTIVATE if w & 0xffff == 0 => { PostMessageW(hwnd, WM_CLOSE, 0, 0); return 0; }
        WM_DESTROY => { m.hwnd = null_mut(); return 0; }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    let a = app();
    if let Some(i) = pick {
        let id = rows(a)[i].0;
        DestroyWindow(hwnd);
        match id {
            ID_TOOLBAR => toggle(a),
            ID_INK => { let v = !a.visible; a.set_visible(v); }
            _ => a.quit(),
        }
    } else if was != m.hover {
        if let Some(pix) = draw_menu(a, m.hover, m.s) { upload(hwnd, &pix, None); }
    }
    0
}
