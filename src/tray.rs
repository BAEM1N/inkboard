//! 작업 표시줄 알림 영역(시계 옆) 아이콘: 툴바 숨기기/보이기, 판서 숨기기/보이기, 종료.
//! 툴바를 항상 맨 위로 유지하는 것도 여기서 한다.

use crate::*;
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::*;

pub const WM_TRAY: u32 = WM_APP + 5;
pub const TIMER_TOP: usize = 7;
const ID_TOOLBAR: usize = 1;
const ID_INK: usize = 2;
const ID_EXIT: usize = 3;

static mut HIDDEN: bool = false;
static mut TASKBAR_CREATED: u32 = 0;
static mut ICON: HICON = null_mut();

pub fn toolbar_hidden() -> bool { unsafe { HIDDEN } }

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

/// Pixmap → 아이콘(is_icon) 또는 커서(핫스팟 hx, hy)
pub unsafe fn to_handle(pix: &Pixmap, is_icon: bool, hx: u32, hy: u32) -> HICON {
    let (w, h) = (pix.width(), pix.height());
    // tiny-skia는 premultiplied → 아이콘은 일반 알파
    let mut bgra = pix.data().to_vec();
    for p in bgra.chunks_exact_mut(4) {
        let al = p[3] as u32;
        if al > 0 && al < 255 { for k in 0..3 { p[k] = ((p[k] as u32 * 255 + al / 2) / al).min(255) as u8; } }
    }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w as i32;
    bi.bmiHeader.biHeight = -(h as i32);
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let color = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if color.is_null() { return null_mut(); }
    std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    let mask = CreateBitmap(w as i32, h as i32, 1, 1, null());
    let ii = ICONINFO { fIcon: is_icon as i32, xHotspot: hx, yHotspot: hy, hbmMask: mask, hbmColor: color };
    let hi = CreateIconIndirect(&ii);
    DeleteObject(mask);
    DeleteObject(color);
    hi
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
        (if toolbar_hidden() { "툴바 보이기" } else { "툴바 숨기기" }.into(), ID_TOOLBAR as isize),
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
            ID_EXIT => { DestroyWindow(a.toolbar); return; }
            4 => { if HIDDEN { set_hidden(a, false); } else { keep_top(a); } }
            _ => {}
        }
        a.refresh_toolbar();
    }
}
#[cfg(target_os = "macos")]
pub unsafe fn remove(_hwnd: HWND) { remove_status_item(); }
#[cfg(target_os = "macos")]
pub unsafe fn handle(_a: &mut App, _hwnd: HWND, _msg: u32, _lp: LPARAM) -> Option<LRESULT> { None }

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

/// 판서 레이어와 툴바(+열린 패널, 캡처 썸네일)를 맨 위로
pub unsafe fn keep_top(a: &App) {
    if HIDDEN { return; }
    let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    if a.visible { SetWindowPos(a.overlay, HWND_TOPMOST, 0, 0, 0, 0, f); }
    a.fx.raise();
    a.lesson.raise();
    if a.time.open(){SetWindowPos(a.time.hwnd,HWND_TOPMOST,0,0,0,0,f);}
    SetWindowPos(a.toolbar, HWND_TOPMOST, 0, 0, 0, 0, f);
    if a.fly.is_some() { SetWindowPos(a.flyout, HWND_TOPMOST, 0, 0, 0, 0, f); }
    if a.toast_pix.is_some() { SetWindowPos(a.toast, HWND_TOPMOST, 0, 0, 0, 0, f); }
}

pub unsafe fn set_hidden(a: &mut App, h: bool) {
    HIDDEN = h;
    if h {
        close_fly(a);
        ShowWindow(a.toolbar, SW_HIDE);
    } else {
        ShowWindow(a.toolbar, SW_SHOWNOACTIVATE);
        keep_top(a);
    }
}

pub unsafe fn toggle(a: &mut App) { set_hidden(a, !HIDDEN); }

/// 툴바 창 프로시저에서 먼저 처리. 처리했으면 Some
#[cfg(windows)]
pub unsafe fn handle(a: &mut App, hwnd: HWND, msg: u32, lp: LPARAM) -> Option<LRESULT> {
    if msg == TASKBAR_CREATED && msg != 0 { add(hwnd); return Some(0); }
    if msg != WM_TRAY { return None; }
    match (lp & 0xffff) as u32 {
        // 왼쪽 클릭: 숨겨져 있으면 보이고, 판서 레이어·툴바를 맨 앞으로
        WM_LBUTTONUP => { if HIDDEN { set_hidden(a, false); } else { keep_top(a); } }
        WM_RBUTTONUP | WM_CONTEXTMENU => menu(a, hwnd),
        _ => {}
    }
    Some(0)
}

#[cfg(windows)]
unsafe fn menu(a: &mut App, hwnd: HWND) {
    let m = CreatePopupMenu();
    let add_item = |id: usize, s: &str| { AppendMenuW(m, MF_STRING, id, wide(s).as_ptr()); };
    add_item(ID_TOOLBAR, if HIDDEN { "툴바 보이기" } else { "툴바 숨기기" });
    add_item(ID_INK, if a.visible { "판서 숨기기" } else { "판서 보이기" });
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    add_item(ID_EXIT, "종료");
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, hwnd, null());
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(m);
    match cmd as usize {
        ID_TOOLBAR => toggle(a),
        ID_INK => { let v = !a.visible; a.set_visible(v); }
        ID_EXIT => { DestroyWindow(a.toolbar); }
        _ => {}
    }
}

// ───────────── 도구별 커서 ─────────────

static mut CURSORS: [HCURSOR; 3] = [null_mut(); 3];

/// 흰 테두리 + 진한 색 아이콘 커서 (어두운/밝은 배경 모두 잘 보이게)
unsafe fn make_cursor(name: &str, hx: u32, hy: u32) -> HCURSOR {
    let n = 32u32;
    let Some(mut pix) = Pixmap::new(n, n) else { return null_mut() };
    {
        let mut pm = pix.as_mut();
        let white = hex(255, 255, 255);
        for (dx, dy) in [(-1.2, 0.0), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2), (-0.9, -0.9), (0.9, 0.9), (-0.9, 0.9), (0.9, -0.9)] {
            icon(&mut pm, lucide(name), &white, 16.0 + dx, 16.0 + dy, 28.0);
        }
        icon(&mut pm, lucide(name), &hex(0x1f, 0x23, 0x28), 16.0, 16.0, 28.0);
    }
    to_handle(&pix, false, hx, hy)
}

/// 도구에 맞는 커서 (펜·형광펜·지우개는 아이콘 모양, 끝이 핫스팟)
pub unsafe fn cursor_for(t: Tool) -> HCURSOR {
    let c = &mut *std::ptr::addr_of_mut!(CURSORS);
    let (i, name, hx, hy) = match t {
        Tool::Pen => (0, "pen", 5, 27),
        Tool::Highlighter => (1, "highlighter", 5, 26),
        Tool::Eraser => (2, "eraser", 8, 25),
        Tool::Text => return LoadCursorW(null_mut(), IDC_IBEAM),
        Tool::Select => return LoadCursorW(null_mut(), IDC_SIZEALL),
        _ => return LoadCursorW(null_mut(), IDC_CROSS),
    };
    if c[i].is_null() { c[i] = make_cursor(name, hx, hy); }
    if c[i].is_null() { LoadCursorW(null_mut(), IDC_CROSS) } else { c[i] }
}