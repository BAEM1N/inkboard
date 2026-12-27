//! 모니터, 키 상태, 전역 단축키(Carbon), 클립보드, 화면 캡처, 대화상자, 글꼴, 메뉴 막대 아이콘.
use super::types::*;
use super::win::*;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSSize;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

// ───────────── 모니터 ─────────────

pub unsafe fn EnumDisplayMonitors(_: HDC, _: *const RECT, cb: MONITORENUMPROC, data: LPARAM) -> BOOL {
    ensure_app();
    let Some(cb) = cb else { return 0 };
    for (i, s) in screens().iter().enumerate() {
        let mut r = px_rect(s.frame);
        cb((i + 1) as HMONITOR, null_mut(), &mut r, data);
    }
    1
}
pub unsafe fn GetMonitorInfoW(m: HMONITOR, mi: *mut MONITORINFO) -> BOOL {
    let list = screens();
    let Some(s) = list.get((m as usize).wrapping_sub(1)) else { return 0 };
    (*mi).rcMonitor = px_rect(s.frame);
    (*mi).rcWork = px_rect(s.visible);
    (*mi).dwFlags = if s.primary { MONITORINFOF_PRIMARY } else { 0 };
    1
}
fn nearest(r: RECT) -> HMONITOR {
    let list = unsafe { screens() };
    let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let mut best = (i64::MAX, 0usize);
    for (i, s) in list.iter().enumerate() {
        let m = px_rect(s.frame);
        let dx = if cx < m.left { m.left - cx } else if cx > m.right { cx - m.right } else { 0 } as i64;
        let dy = if cy < m.top { m.top - cy } else if cy > m.bottom { cy - m.bottom } else { 0 } as i64;
        if dx * dx + dy * dy < best.0 { best = (dx * dx + dy * dy, i); }
    }
    (best.1 + 1) as HMONITOR
}
pub unsafe fn MonitorFromWindow(h: HWND, _: u32) -> HMONITOR {
    let mut r = RECT::default();
    GetWindowRect(h, &mut r);
    nearest(r)
}
pub unsafe fn MonitorFromRect(r: *const RECT, _: u32) -> HMONITOR { nearest(*r) }
pub unsafe fn PtInRect(r: *const RECT, p: POINT) -> BOOL {
    let r = &*r;
    (p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) as BOOL
}
/// 화면 배율에 맞춘 DPI (모든 좌표가 공통 배율 픽셀이라 창마다 같다)
pub unsafe fn GetDpiForWindow(_: HWND) -> u32 { (96.0 * scale()).round() as u32 }
pub unsafe fn SetProcessDpiAwarenessContext(_: DPI_AWARENESS_CONTEXT) -> BOOL { 1 }
pub unsafe fn GetCursorPos(p: *mut POINT) -> BOOL {
    let (x, y) = mouse_px();
    *p = POINT { x: x.round() as i32, y: y.round() as i32 };
    1
}

/// 화면 픽셀 위치를 덮는 맨 앞 일반 창(우리 앱 창 제외): (프로세스, 창 번호, 테두리 포함 영역 픽셀)
pub unsafe fn front_window_at(p: POINT) -> Option<(i32, isize, RECT)> {
    let arr = CGWindowListCopyWindowInfo(1 | 16, 0) as *mut AnyObject; // 화면에 보이는 것, 바탕화면 제외
    if arr.is_null() { return None; }
    let n: usize = msg_send![arr, count];
    let me = std::process::id() as i32;
    let s = scale();
    let num = |d: *mut AnyObject, k: &str| -> f64 {
        let v: *mut AnyObject = msg_send![d, objectForKey: ns_str(k)];
        if v.is_null() { -1.0 } else { let f: f64 = msg_send![v, doubleValue]; f }
    };
    let mut found = None;
    for i in 0..n {
        let d: *mut AnyObject = msg_send![arr, objectAtIndex: i];
        if num(d, "kCGWindowLayer") != 0.0 { continue; }
        let pid = num(d, "kCGWindowOwnerPID") as i32;
        if pid == me { continue; }
        let alpha = num(d, "kCGWindowAlpha");
        if alpha == 0.0 { continue; }
        let b: *mut AnyObject = msg_send![d, objectForKey: ns_str("kCGWindowBounds")];
        if b.is_null() { continue; }
        let r = RECT {
            left: (num(b, "X") * s).round() as i32, top: (num(b, "Y") * s).round() as i32,
            right: ((num(b, "X") + num(b, "Width")) * s).round() as i32, bottom: ((num(b, "Y") + num(b, "Height")) * s).round() as i32,
        };
        if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom {
            found = Some((pid, num(d, "kCGWindowNumber") as isize, r));
            break;
        }
    }
    let _: () = msg_send![arr, release];
    found
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" { fn CGWindowListCopyWindowInfo(opt: u32, rel: u32) -> *mut c_void; }

// ───────────── 키 ─────────────

/// (Windows 가상 키, macOS 키 코드)
const KEYS: &[(u16, u16)] = &[
    (0x41, 0), (0x53, 1), (0x44, 2), (0x46, 3), (0x48, 4), (0x47, 5), (0x5A, 6), (0x58, 7), (0x43, 8), (0x56, 9),
    (0x42, 11), (0x51, 12), (0x57, 13), (0x45, 14), (0x52, 15), (0x59, 16), (0x54, 17), (0x31, 18), (0x32, 19),
    (0x33, 20), (0x34, 21), (0x36, 22), (0x35, 23), (0xBB, 24), (0x39, 25), (0x37, 26), (0xBD, 27), (0x38, 28),
    (0x30, 29), (0xDD, 30), (0x4F, 31), (0x55, 32), (0xDB, 33), (0x49, 34), (0x50, 35), (0x0D, 36), (0x4C, 37),
    (0x4A, 38), (0xDE, 39), (0x4B, 40), (0xBA, 41), (0xDC, 42), (0xBC, 43), (0xBF, 44), (0x4E, 45), (0x4D, 46),
    (0xBE, 47), (0x09, 48), (0x20, 49), (0xC0, 50), (0x08, 51), (0x1B, 53),
    (0x70, 122), (0x71, 120), (0x72, 99), (0x73, 118), (0x74, 96), (0x75, 97), (0x76, 98), (0x77, 100),
    (0x78, 101), (0x79, 109), (0x7A, 103), (0x7B, 111), (0x7C, 105), (0x7D, 107), (0x7E, 113), (0x7F, 106),
    (0x80, 64), (0x81, 79), (0x82, 80), (0x83, 90),
    (0x25, 123), (0x27, 124), (0x28, 125), (0x26, 126), (0x24, 115), (0x23, 119), (0x21, 116), (0x22, 121), (0x2E, 117),
    (0x6D, 78), (0x6B, 69), (0x6A, 67), (0x6F, 75), (0x6E, 65), (VK_RETURN, 76),
    (0x60, 82), (0x61, 83), (0x62, 84), (0x63, 85), (0x64, 86), (0x65, 87), (0x66, 88), (0x67, 89), (0x68, 91), (0x69, 92),
];
pub fn vk_from_mac(code: u16) -> u16 { KEYS.iter().find(|k| k.1 == code).map_or(0, |k| k.0) }
pub fn mac_from_vk(vk: u16) -> Option<u16> { KEYS.iter().find(|k| k.0 == vk).map(|k| k.1) }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" { fn CGEventSourceKeyState(state: i32, key: u16) -> bool; }

fn down(vk: u16) -> bool {
    unsafe {
        let flags: usize = msg_send![class!(NSEvent), modifierFlags];
        match vk {
            VK_SHIFT | 0xA0 | 0xA1 => flags & (1 << 17) != 0,
            VK_CONTROL | 0xA2 | 0xA3 => flags & (1 << 18) != 0,
            VK_MENU | 0xA4 | 0xA5 => flags & (1 << 19) != 0,
            _ => mac_from_vk(vk).is_some_and(|k| CGEventSourceKeyState(0, k)),
        }
    }
}
pub unsafe fn GetKeyState(vk: i32) -> i16 { if down(vk as u16) { -32768 } else { 0 } }
pub unsafe fn GetAsyncKeyState(vk: i32) -> i16 { GetKeyState(vk) }
pub unsafe fn GetMessageExtraInfo() -> LPARAM { 0 }

// ───────────── 전역 단축키 (Carbon) ─────────────

#[repr(C)]
struct EventTypeSpec { class: u32, kind: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId { sig: u32, id: u32 }
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(t: *mut c_void, h: extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32, n: u32,
        list: *const EventTypeSpec, user: *mut c_void, out: *mut *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, mods: u32, id: HotKeyId, t: *mut c_void, opts: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(r: *mut c_void) -> i32;
    fn GetEventParameter(ev: *mut c_void, name: u32, ty: u32, out_ty: *mut u32, size: usize, out_size: *mut usize, data: *mut c_void) -> i32;
}
const fn four(s: &[u8; 4]) -> u32 { (s[0] as u32) << 24 | (s[1] as u32) << 16 | (s[2] as u32) << 8 | s[3] as u32 }
static mut HOTKEYS: Option<HashMap<u32, (HWND, i32, *mut c_void)>> = None;
static mut HANDLER: bool = false;
fn hotkeys() -> &'static mut HashMap<u32, (HWND, i32, *mut c_void)> { unsafe { (*std::ptr::addr_of_mut!(HOTKEYS)).get_or_insert_with(HashMap::new) } }

extern "C" fn on_hotkey(_: *mut c_void, ev: *mut c_void, _: *mut c_void) -> i32 {
    unsafe {
        let mut id = HotKeyId { sig: 0, id: 0 };
        GetEventParameter(ev, four(b"----"), four(b"hkid"), null_mut(), std::mem::size_of::<HotKeyId>(), null_mut(), &mut id as *mut _ as *mut c_void);
        if let Some(&(h, wid, _)) = hotkeys().get(&id.id) { PostMessageW(h, WM_HOTKEY, wid as usize, 0); }
    }
    0
}
fn key_slot(h: HWND, id: i32) -> u32 { ((h as usize as u32) & 0xffff) << 16 | (id as u32 & 0xffff) }

pub unsafe fn RegisterHotKey(h: HWND, id: i32, mods: u32, vk: u32) -> BOOL {
    if !HANDLER {
        HANDLER = true;
        let spec = EventTypeSpec { class: four(b"keyb"), kind: 5 };
        InstallEventHandler(GetApplicationEventTarget(), on_hotkey, 1, &spec, null_mut(), null_mut());
    }
    let Some(code) = mac_from_vk(vk as u16) else { return 0 };
    let mut m = 0u32;
    if mods & MOD_SHIFT != 0 { m |= 1 << 9; }
    if mods & MOD_ALT != 0 { m |= 1 << 11; }
    if mods & MOD_CONTROL != 0 { m |= 1 << 12; }
    if mods & MOD_WIN != 0 { m |= 1 << 8; } // ⌘ Command
    let slot = key_slot(h, id);
    if let Some((_, _, r)) = hotkeys().remove(&slot) { UnregisterEventHotKey(r); }
    let mut r: *mut c_void = null_mut();
    if RegisterEventHotKey(code as u32, m, HotKeyId { sig: four(b"INKB"), id: slot }, GetApplicationEventTarget(), 0, &mut r) != 0 { return 0; }
    hotkeys().insert(slot, (h, id, r));
    1
}
pub unsafe fn UnregisterHotKey(h: HWND, id: i32) -> BOOL {
    match hotkeys().remove(&key_slot(h, id)) { Some((_, _, r)) => { UnregisterEventHotKey(r); 1 } None => 0 }
}

// ───────────── 기타 시스템 ─────────────

pub unsafe fn GetModuleHandleW(_: PCWSTR) -> HMODULE { 1 as HMODULE }
pub unsafe fn CoInitializeEx(_: *const c_void, _: u32) -> i32 { 0 }
pub unsafe fn Sleep(ms: u32) {
    // 창 변경(숨김·투명도)을 화면에 먼저 반영한 뒤 기다린다
    let _: () = msg_send![class!(CATransaction), flush];
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}
pub unsafe fn GetLocalTime(t: *mut SYSTEMTIME) {
    let mut tv: libc::timeval = std::mem::zeroed();
    libc::gettimeofday(&mut tv, null_mut());
    let mut tm: libc::tm = std::mem::zeroed();
    libc::localtime_r(&tv.tv_sec, &mut tm);
    *t = SYSTEMTIME {
        wYear: (tm.tm_year + 1900) as u16, wMonth: (tm.tm_mon + 1) as u16, wDayOfWeek: tm.tm_wday as u16, wDay: tm.tm_mday as u16,
        wHour: tm.tm_hour as u16, wMinute: tm.tm_min as u16, wSecond: tm.tm_sec as u16, wMilliseconds: (tv.tv_usec / 1000) as u16,
    };
}
static mut LAST_ERROR: u32 = 0;
pub unsafe fn GetLastError() -> u32 { LAST_ERROR }
/// 한 번만 실행: 설정 폴더의 잠금 파일. 따로 실행하는 PDF 뷰어가 잠금을 물려받지 않게 한다
pub unsafe fn CreateMutexW(_: *const c_void, _: BOOL, _: PCWSTR) -> HANDLE {
    let dir = app_data().join("Inkboard");
    let _ = std::fs::create_dir_all(&dir);
    let path = std::ffi::CString::new(dir.join(".lock").to_string_lossy().as_bytes()).unwrap_or_default();
    let fd = libc::open(path.as_ptr(), libc::O_CREAT | libc::O_RDWR | libc::O_CLOEXEC, 0o600);
    LAST_ERROR = if fd >= 0 && libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) == 0 { 0 } else { ERROR_ALREADY_EXISTS };
    fd as isize as HANDLE
}
pub unsafe fn RegisterWindowMessageW(_: PCWSTR) -> u32 { 0 }

pub fn app_data() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join("Library").join("Application Support")
}
/// Windows 코드가 쓰는 APPDATA·USERPROFILE을 macOS 위치로 맞춘다
pub fn init_env() {
    std::env::set_var("APPDATA", app_data());
    if let Ok(h) = std::env::var("HOME") { std::env::set_var("USERPROFILE", h); }
}
pub fn open_path(p: &Path) { let _ = std::process::Command::new("open").arg(p).spawn(); }

pub unsafe fn MessageBoxW(_: HWND, text: PCWSTR, caption: PCWSTR, flags: u32) -> i32 {
    let ask = flags & MB_YESNO != 0;
    let pressed = alert(&from_wide(caption), &from_wide(text), flags & MB_ICONWARNING != 0, if ask { &["아니요", "예"] } else { &["확인"] });
    if !ask { 1 } else if pressed == 1 { IDYES } else { IDNO }
}
/// 누른 버튼의 번호를 돌려준다. Enter를 누르면 첫 버튼이다.
pub unsafe fn alert(title: &str, text: &str, warn: bool, buttons: &[&str]) -> isize {
    with_modal(|| {
        let a: *mut AnyObject = msg_send![class!(NSAlert), new];
        let _: () = msg_send![a, setMessageText: ns_str(title)];
        let _: () = msg_send![a, setInformativeText: ns_str(text)];
        let _: () = msg_send![a, setAlertStyle: if warn { 0usize } else { 1usize }];
        for b in buttons { let _: *mut AnyObject = msg_send![a, addButtonWithTitle: ns_str(b)]; }
        crate::mac::activate_app();
        let pressed: isize = msg_send![a, runModal];
        pressed - 1000 // NSAlertFirstButtonReturn
    })
}

/// AppleScript 대화상자 (색·폴더·파일 고르기). 취소하면 None
pub fn osascript(script: &str) -> Option<String> {
    let out = unsafe { with_modal(|| std::process::Command::new("osascript").arg("-e").arg(script).output()) }.ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn quote(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }
pub fn choose_color(_: HWND, c: [u8; 3]) -> Option<[u8; 3]> {
    let s = osascript(&format!("choose color default color {{{}, {}, {}}}", c[0] as u32 * 257, c[1] as u32 * 257, c[2] as u32 * 257))?;
    let v: Vec<u32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 3).then(|| [(v[0] / 257) as u8, (v[1] / 257) as u8, (v[2] / 257) as u8])
}
pub fn choose_folder(_: HWND, start: &Path) -> Option<String> {
    let _ = std::fs::create_dir_all(start);
    osascript(&format!("POSIX path of (choose folder with prompt \"{}\" default location (POSIX file \"{}\"))", quote("캡처 저장 폴더 선택"), quote(&start.to_string_lossy())))
        .map(|s| s.trim_end_matches('/').to_string())
}
pub fn choose_pdf(_: HWND) -> Option<String> {
    osascript("POSIX path of (choose file with prompt \"판서할 PDF를 고르세요\" of type {\"com.adobe.pdf\"})")
}
pub fn choose_font(_: HWND, _current: &str) -> Option<String> { choose_from("판서 글꼴을 고르세요", &font_families()) }
fn choose_from(prompt: &str, items: &[String]) -> Option<String> {
    let list: Vec<String> = items.iter().map(|s| format!("\"{}\"", quote(s))).collect();
    let r = osascript(&format!("choose from list {{{}}} with prompt \"{}\"", list.join(", "), quote(prompt)))?;
    (r != "false").then_some(r)
}

// ───────────── 클립보드 ─────────────

pub unsafe fn copy_png(png: &[u8]) -> bool {
    let pb: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
    let _: isize = msg_send![pb, clearContents];
    let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: png.as_ptr() as *const c_void, length: png.len()];
    let ok: bool = msg_send![pb, setData: data, forType: ns_str("public.png")];
    ok
}

// ───────────── 화면 캡처 ─────────────

/// 화면 영역(픽셀)을 BGRA로 읽는다. 처음에는 "화면 기록" 권한을 묻는다
pub fn capture_screen(r: RECT) -> Option<Vec<u8>> {
    let s = scale();
    let tmp = std::env::temp_dir().join(format!("inkboard-shot-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let arg = format!("{},{},{},{}", r.left as f64 / s, r.top as f64 / s, (r.right - r.left) as f64 / s, (r.bottom - r.top) as f64 / s);
    let ok = std::process::Command::new("screencapture").args(["-x", "-t", "png", "-R", &arg]).arg(&tmp).status().ok()?.success();
    if !ok { return None; }
    let png = tiny_skia::Pixmap::load_png(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    let png = png?;
    let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
    let img = if png.width() == w && png.height() == h { png } else {
        let mut out = tiny_skia::Pixmap::new(w, h)?;
        let sx = w as f32 / png.width() as f32;
        let sy = h as f32 / png.height() as f32;
        out.draw_pixmap(0, 0, png.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() },
            tiny_skia::Transform::from_scale(sx, sy), None);
        out
    };
    let mut v = img.take();
    for p in v.chunks_exact_mut(4) { p.swap(0, 2); p[3] = 255; }
    Some(v)
}

// ───────────── 글꼴 ─────────────

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontManagerCreateFontDescriptorFromData(data: *mut AnyObject) -> *mut c_void;
    fn CTFontCreateWithFontDescriptor(d: *mut c_void, size: f64, m: *const c_void) -> *mut AnyObject;
    fn CTFontCreateWithName(name: *mut AnyObject, size: f64, m: *const c_void) -> *mut c_void;
    fn CTFontCopyAttribute(font: *mut c_void, attr: *const c_void) -> *mut AnyObject;
    fn CTFontCopyFamilyName(font: *mut c_void) -> *mut AnyObject;
    static kCTFontURLAttribute: *const c_void;
}
/// 내장 글꼴
static mut BUILT_IN: *mut c_void = null_mut();

/// 내장 글꼴을 입력 상자에서 쓸 수 있게 읽어 둔다
pub unsafe fn AddFontMemResourceEx(p: *const c_void, len: u32, _: *const c_void, n: *mut u32) -> HANDLE {
    let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: p, length: len as usize];
    BUILT_IN = CTFontManagerCreateFontDescriptorFromData(data);
    if !n.is_null() { *n = !BUILT_IN.is_null() as u32; }
    1 as HANDLE
}
/// 내장 글꼴이면 그 `NSFont`. 다른 글꼴이면 null
pub unsafe fn built_in_font(face: &str, size: f64) -> *mut AnyObject {
    if face != crate::text::DEFAULT_FACE || BUILT_IN.is_null() { return null_mut(); }
    let f = CTFontCreateWithFontDescriptor(BUILT_IN, size, std::ptr::null());
    if f.is_null() { f } else { msg_send![f, autorelease] }
}
/// 글꼴 이름 → (파일, 컬렉션 번호). 번호는 알 수 없어 0 (TTC는 첫 글꼴)
pub fn font_file(face: &str) -> Option<(PathBuf, u32)> {
    unsafe {
        let f = CTFontCreateWithName(ns_str(face), 12.0, std::ptr::null());
        if f.is_null() { return None; }
        // Create와 Copy로 받은 것은 우리가 놓아준다
        let own = |o: *mut AnyObject| -> *mut AnyObject { if o.is_null() { o } else { msg_send![o, autorelease] } };
        own(f as _);
        let fam = from_ns(own(CTFontCopyFamilyName(f)));
        if !fam.eq_ignore_ascii_case(face) && !face.to_lowercase().starts_with(&fam.to_lowercase()) { return None; }
        let url = own(CTFontCopyAttribute(f, kCTFontURLAttribute));
        if url.is_null() { return None; }
        let p: *mut AnyObject = msg_send![url, path];
        let path = PathBuf::from(from_ns(p));
        path.exists().then_some((path, 0))
    }
}
pub fn font_families() -> Vec<String> {
    unsafe {
        let fm: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
        let arr: *mut AnyObject = msg_send![fm, availableFontFamilies];
        let n: usize = msg_send![arr, count];
        (0..n).map(|i| { let s: *mut AnyObject = msg_send![arr, objectAtIndex: i]; from_ns(s) }).filter(|s| !s.starts_with('.')).collect()
    }
}

// ───────────── 메뉴 막대 아이콘 ─────────────

/// 메뉴에 보일 (이름, 번호). 이름이 비면 가름줄
type MenuItems = fn() -> Vec<(String, isize)>;
static mut MENU_ITEMS: Option<MenuItems> = None;
static mut MENU_ACTION: Option<fn(isize)> = None;
static mut STATUS: *mut AnyObject = null_mut();

unsafe extern "C-unwind" fn m_update(_: *mut AnyObject, _: Sel, menu: *mut AnyObject) {
    let _: () = msg_send![menu, removeAllItems];
    let Some(items) = MENU_ITEMS else { return };
    let target = menu_target();
    for (title, tag) in items() {
        let item: *mut AnyObject = if title.is_empty() {
            msg_send![class!(NSMenuItem), separatorItem]
        } else {
            let it: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
            let it: *mut AnyObject = msg_send![it, initWithTitle: ns_str(&title), action: sel!(inkboardMenu:), keyEquivalent: ns_str("")];
            let _: () = msg_send![it, setTarget: target];
            let _: () = msg_send![it, setTag: tag];
            it
        };
        let _: () = msg_send![menu, addItem: item];
    }
}
unsafe extern "C-unwind" fn m_action(_: *mut AnyObject, _: Sel, item: *mut AnyObject) {
    let tag: isize = msg_send![item, tag];
    if let Some(f) = MENU_ACTION { f(tag); }
}
unsafe fn menu_target() -> *mut AnyObject {
    static mut T: *mut AnyObject = null_mut();
    if !T.is_null() { return T; }
    let mut b = ClassBuilder::new(c"InkboardMenuTarget", class!(NSObject)).expect("InkboardMenuTarget");
    b.add_method(sel!(menuNeedsUpdate:), m_update as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
    b.add_method(sel!(inkboardMenu:), m_action as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
    let c: &AnyClass = b.register();
    T = msg_send![c, new];
    T
}
/// 메뉴 막대에 아이콘을 둔다. 메뉴는 열 때마다 items()로 다시 만든다
pub unsafe fn status_item(icon: HICON, items: fn() -> Vec<(String, isize)>, action: fn(isize)) {
    MENU_ITEMS = Some(items);
    MENU_ACTION = Some(action);
    if !STATUS.is_null() { return; }
    let bar: *mut AnyObject = msg_send![class!(NSStatusBar), systemStatusBar];
    let it: *mut AnyObject = msg_send![bar, statusItemWithLength: -1.0f64];
    let _: *mut AnyObject = msg_send![it, retain];
    let btn: *mut AnyObject = msg_send![it, button];
    if !icon.is_null() {
        let _: () = msg_send![icon as *mut AnyObject, setSize: NSSize::new(18.0, 18.0)];
        let _: () = msg_send![btn, setImage: icon as *mut AnyObject];
    } else {
        let _: () = msg_send![btn, setTitle: ns_str("Ink")];
    }
    let _: () = msg_send![btn, setToolTip: ns_str("Inkboard")];
    let menu: *mut AnyObject = msg_send![class!(NSMenu), new];
    let _: () = msg_send![menu, setDelegate: menu_target()];
    let _: () = msg_send![it, setMenu: menu];
    STATUS = it;
}
pub unsafe fn remove_status_item() {
    if STATUS.is_null() { return; }
    let bar: *mut AnyObject = msg_send![class!(NSStatusBar), systemStatusBar];
    let _: () = msg_send![bar, removeStatusItem: STATUS];
    STATUS = null_mut();
}
