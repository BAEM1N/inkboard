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

#[cfg(windows)]
unsafe fn menu(a: &mut App, hwnd: HWND) {
    let m = CreatePopupMenu();
    let add_item = |id: usize, s: &str| { AppendMenuW(m, MF_STRING, id, wide(s).as_ptr()); };
    add_item(ID_TOOLBAR, if a.toolbar_hidden { "툴바 보이기" } else { "툴바 숨기기" });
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
        ID_EXIT => a.quit(),
        _ => {}
    }
}
