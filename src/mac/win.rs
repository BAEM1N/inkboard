//! Win32 창 모델을 AppKit 위에 흉내 낸다.
//! - 최상위 창 = 테두리 없는 NSPanel, 내용은 CALayer에 올리는 비트맵(레이어드 창)
//! - 좌표는 Windows처럼 "픽셀": 전 화면 공통 배율 S(가장 큰 backingScaleFactor)를 곱한 값,
//!   기준점은 주 모니터 왼쪽 위
//! - 창 프로시저·타이머·PostMessage·창 끌기·EDIT 컨트롤을 메시지 그대로 전달한다
use super::types::*;
use objc2::encode::{Encoding, RefEncode};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::null_mut;

// ───────────── CoreGraphics / QuartzCore ─────────────

#[repr(C)]
pub struct CGImage { _p: [u8; 0] }
unsafe impl RefEncode for CGImage { const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGImage", &[])); }
#[repr(C)]
pub struct CGColor { _p: [u8; 0] }
unsafe impl RefEncode for CGColor { const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[])); }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGColorSpaceSRGB: *const c_void;
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, cs: *mut c_void, info: u32) -> *mut c_void;
    fn CGBitmapContextCreateImage(ctx: *mut c_void) -> *mut CGImage;
    fn CGImageCreateWithImageInRect(img: *mut CGImage, r: NSRect) -> *mut CGImage;
    fn CGImageRelease(img: *mut CGImage);
    fn CGContextRelease(ctx: *mut c_void);
    fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> *mut CGColor;
    fn CGColorRelease(c: *mut CGColor);
}
#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}

/// BGRA, 알파 곱셈 완료 (tiny-skia 버퍼를 R·B 바꿔 칠한 것과 같은 배치)
pub const BGRA_PREMUL: u32 = 2 | (2 << 12);

pub unsafe fn srgb() -> *mut c_void {
    static mut CS: *mut c_void = null_mut();
    if CS.is_null() { CS = CGColorSpaceCreateWithName(kCGColorSpaceSRGB); }
    CS
}

/// BGRA 버퍼 → CGImage (복사본)
pub unsafe fn cg_image(bits: *mut u8, w: i32, h: i32, info: u32) -> *mut CGImage {
    let ctx = CGBitmapContextCreate(bits as _, w as usize, h as usize, 8, w as usize * 4, srgb(), info);
    if ctx.is_null() { return null_mut(); }
    let img = CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    img
}

// ───────────── 문자열 ─────────────

pub unsafe fn ns_str(s: &str) -> *mut AnyObject {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
}
pub unsafe fn from_ns(s: *mut AnyObject) -> String {
    if s.is_null() { return String::new(); }
    let p: *const c_char = msg_send![s, UTF8String];
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}
pub unsafe fn from_wide(p: PCWSTR) -> String {
    if p.is_null() || (p as usize) < 0x10000 { return String::new(); }
    let mut n = 0;
    while *p.add(n) != 0 { n += 1; }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}
pub unsafe fn ns_color(c: COLORREF, a: f64) -> *mut AnyObject {
    let (r, g, b) = ((c & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, ((c >> 16) & 0xff) as f64 / 255.0);
    msg_send![class!(NSColor), colorWithSRGBRed: r, green: g, blue: b, alpha: a]
}

// ───────────── 화면 좌표 ─────────────

static mut SCALE: f64 = 2.0;
static mut PRIMARY_H: f64 = 0.0;

pub struct Screen { pub frame: NSRect, pub visible: NSRect, pub primary: bool }

pub unsafe fn screens() -> Vec<Screen> {
    let arr: *mut AnyObject = msg_send![class!(NSScreen), screens];
    let n: usize = msg_send![arr, count];
    let mut v = vec![];
    for i in 0..n {
        let s: *mut AnyObject = msg_send![arr, objectAtIndex: i];
        v.push(Screen { frame: msg_send![s, frame], visible: msg_send![s, visibleFrame], primary: i == 0 });
    }
    v
}

/// 화면 구성이 바뀌면 다시 계산한다
pub unsafe fn refresh_screens() {
    let arr: *mut AnyObject = msg_send![class!(NSScreen), screens];
    let n: usize = msg_send![arr, count];
    let mut s = 1.0f64;
    for i in 0..n {
        let scr: *mut AnyObject = msg_send![arr, objectAtIndex: i];
        let f: f64 = msg_send![scr, backingScaleFactor];
        s = s.max(f);
        if i == 0 { let fr: NSRect = msg_send![scr, frame]; PRIMARY_H = fr.size.height; }
    }
    SCALE = s;
}
pub fn scale() -> f64 { unsafe { SCALE } }

/// 화면 구성이 바뀌면서 공통 배율이 달라진 비율. 한 번 물으면 1로 돌아간다
pub unsafe fn take_rescale() -> f64 { std::mem::replace(&mut *std::ptr::addr_of_mut!(RESCALE), 1.0) }
static mut RESCALE: f64 = 1.0;

pub fn px_rect(r: NSRect) -> RECT {
    let (s, h) = unsafe { (SCALE, PRIMARY_H) };
    RECT {
        left: (r.origin.x * s).round() as i32,
        top: ((h - r.origin.y - r.size.height) * s).round() as i32,
        right: ((r.origin.x + r.size.width) * s).round() as i32,
        bottom: ((h - r.origin.y) * s).round() as i32,
    }
}
pub fn ns_rect(r: RECT) -> NSRect {
    let (s, h) = unsafe { (SCALE, PRIMARY_H) };
    NSRect::new(
        NSPoint::new(r.left as f64 / s, h - r.bottom as f64 / s),
        NSSize::new((r.right - r.left).max(1) as f64 / s, (r.bottom - r.top).max(1) as f64 / s),
    )
}
pub fn px_point(p: NSPoint) -> (f64, f64) {
    let (s, h) = unsafe { (SCALE, PRIMARY_H) };
    (p.x * s, (h - p.y) * s)
}
pub unsafe fn mouse_px() -> (f64, f64) {
    let p: NSPoint = msg_send![class!(NSEvent), mouseLocation];
    px_point(p)
}
pub fn pack(x: f64, y: f64) -> LPARAM {
    (((y.round() as i32 as i16 as u16) as isize) << 16) | ((x.round() as i32 as i16 as u16) as isize)
}

// ───────────── GDI 흉내 ─────────────

pub enum Gdi {
    Dib { w: i32, h: i32, bits: *mut u8 },
    Mask,
    Font { face: String, px: f64 },
    Brush(COLORREF),
    Dc { sel: HGDIOBJ, text: COLORREF, bk: COLORREF, fill: Option<COLORREF> },
    Image(*mut AnyObject),
}
pub fn new_gdi(g: Gdi) -> HGDIOBJ { Box::into_raw(Box::new(g)) as HGDIOBJ }
pub unsafe fn gdi<'a>(h: HGDIOBJ) -> Option<&'a mut Gdi> { if h.is_null() { None } else { Some(&mut *(h as *mut Gdi)) } }

pub unsafe fn CreateCompatibleDC(_: HDC) -> HDC { new_gdi(Gdi::Dc { sel: null_mut(), text: 0, bk: 0xffffff, fill: None }) }
pub unsafe fn DeleteDC(dc: HDC) -> BOOL { if !dc.is_null() { drop(Box::from_raw(dc as *mut Gdi)); } 1 }
pub unsafe fn GdiFlush() -> BOOL { 1 }
pub unsafe fn CreateDIBSection(_: HDC, bmi: *const BITMAPINFO, _: u32, bits: *mut *mut c_void, _: HANDLE, _: u32) -> HBITMAP {
    let hd = &(*bmi).bmiHeader;
    let (w, h) = (hd.biWidth.max(1), hd.biHeight.abs().max(1));
    let len = (w as usize) * (h as usize) * 4;
    let mut p: *mut c_void = null_mut();
    if libc::posix_memalign(&mut p, 16384, len.max(16384)) != 0 { return null_mut(); }
    std::ptr::write_bytes(p as *mut u8, 0, len);
    if !bits.is_null() { *bits = p; }
    new_gdi(Gdi::Dib { w, h, bits: p as *mut u8 })
}
pub unsafe fn CreateBitmap(_: i32, _: i32, _: u32, _: u32, _: *const c_void) -> HBITMAP { new_gdi(Gdi::Mask) }
pub unsafe fn SelectObject(dc: HDC, obj: HGDIOBJ) -> HGDIOBJ {
    if let Some(Gdi::Dc { sel, .. }) = gdi(dc) { return std::mem::replace(sel, obj); }
    null_mut()
}
pub unsafe fn DeleteObject(obj: HGDIOBJ) -> BOOL {
    if obj.is_null() { return 0; }
    let g = Box::from_raw(obj as *mut Gdi);
    match *g {
        Gdi::Dib { bits, .. } => libc::free(bits as *mut c_void),
        Gdi::Image(i) => { let _: () = msg_send![i, release]; }
        _ => {}
    }
    1
}
pub unsafe fn CreateSolidBrush(c: COLORREF) -> HBRUSH { new_gdi(Gdi::Brush(c)) }
pub unsafe fn CreateFontW(h: i32, _: i32, _: i32, _: i32, _: i32, _: u32, _: u32, _: u32, _: u32, _: u32, _: u32, _: u32, _: u32, face: PCWSTR) -> HFONT {
    new_gdi(Gdi::Font { face: from_wide(face), px: h.unsigned_abs() as f64 })
}
pub unsafe fn SetTextColor(dc: HDC, c: COLORREF) -> COLORREF {
    if let Some(Gdi::Dc { text, .. }) = gdi(dc) { return std::mem::replace(text, c); }
    0
}
pub unsafe fn SetBkColor(dc: HDC, c: COLORREF) -> COLORREF {
    if let Some(Gdi::Dc { bk, .. }) = gdi(dc) { return std::mem::replace(bk, c); }
    0
}
pub unsafe fn FillRect(dc: HDC, _: *const RECT, br: HBRUSH) -> i32 {
    let c = match gdi(br) { Some(Gdi::Brush(c)) => *c, _ => return 0 };
    if let Some(Gdi::Dc { fill, .. }) = gdi(dc) { *fill = Some(c); }
    1
}

// ───────────── 창 ─────────────

pub struct Win {
    pub proc_: WNDPROC,
    /// GWLP_USERDATA
    data: isize,
    pub ns: *mut AnyObject,
    pub view: *mut AnyObject,
    pub img: *mut AnyObject,
    /// 돋보기 테두리
    ring: *mut AnyObject,
    tracking: *mut AnyObject,
    pub class: String,
    pub ex: u32,
    pub style: u32,
    pub parent: HWND,
    pub id: isize,
    pub rect: RECT,
    pub timers: HashMap<usize, *mut AnyObject>,
    pub props: HashMap<String, isize>,
    pub alive: bool,
    pub edit: bool,
    pub cursor: HCURSOR,
    pub font: HFONT,
    pub level: isize,
}

static mut WINS: Vec<*mut Win> = Vec::new();
struct Class { proc_: WNDPROC, cursor: HCURSOR }
static mut CLASSES: Option<HashMap<String, Class>> = None;
static mut CAPTURE: HWND = null_mut();
static mut DRAG: Option<(HWND, (f64, f64), RECT)> = None;
static mut PRECISE: Option<(f32, f32)> = None;
static mut PASS: bool = false;
static mut QUIT: bool = false;
/// 떠 있는 모달 대화상자의 수
static mut MODAL: u32 = 0;
pub static mut LEVEL: isize = 1000; // NSScreenSaverWindowLevel

/// 창 높이: 판서 레이어가 맨 아래, 그 위에 효과·입력 상자·시계, 툴바·패널·알림. 영역을 고르는 창은 툴바까지 덮는다.
/// 같은 높이에 두면 펜 모드의 판서 레이어가 클릭으로 앞에 나와 툴바 클릭을 가로챈다.
fn level_for(class: &str) -> isize {
    let base = unsafe { LEVEL };
    match class {
        "InkboardOverlay" => base,
        "InkboardToolbar" | "InkboardFlyout" | "InkboardToast" => base + 2,
        "InkboardRegion" | "InkboardNoteBox" => base + 3,
        _ => base + 1,
    }
}

/// 창을 제 높이에 둔다. 모달 대화상자가 떠 있는 동안에는 대화상자를 가리지 않게 일반 높이로 내린다.
unsafe fn apply_level(w: &Win) { let _: () = msg_send![w.ns, setLevel: if MODAL > 0 { 0isize } else { w.level }]; }

fn wins() -> &'static mut Vec<*mut Win> { unsafe { &mut *std::ptr::addr_of_mut!(WINS) } }
fn classes() -> &'static mut HashMap<String, Class> { unsafe { (*std::ptr::addr_of_mut!(CLASSES)).get_or_insert_with(HashMap::new) } }

pub unsafe fn win<'a>(h: HWND) -> Option<&'a mut Win> {
    if h.is_null() || h == HWND_TOPMOST { return None; }
    let p = h as *mut Win;
    if wins().contains(&p) && (*p).alive { Some(&mut *p) } else { None }
}
unsafe fn by_ns(ns: *const AnyObject) -> HWND {
    if ns.is_null() { return null_mut(); }
    wins().iter().copied().find(|&w| (*w).alive && (std::ptr::eq((*w).ns, ns) || std::ptr::eq((*w).view, ns))).map_or(null_mut(), |w| w as HWND)
}
/// 창 프로시저 호출
pub unsafe fn call(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(w) = win(h) else { return 0 };
    match w.proc_ { Some(f) => f(h, msg, wp, lp), None => DefWindowProcW(h, msg, wp, lp) }
}
/// 펜·트랙패드의 소수점 좌표 (오버레이에서 부드러운 획에 쓴다)
pub fn precise() -> Option<(f32, f32)> { unsafe { PRECISE } }

pub unsafe fn RegisterClassW(wc: *const WNDCLASSW) -> u16 {
    let name = from_wide((*wc).lpszClassName);
    classes().insert(name, Class { proc_: (*wc).lpfnWndProc, cursor: (*wc).hCursor });
    1
}
pub unsafe fn RegisterClassExW(_: *const c_void) -> u16 { 1 }

pub unsafe fn DefWindowProcW(h: HWND, msg: u32, wp: WPARAM, _lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTCLIENT as LRESULT,
        WM_MOUSEACTIVATE => MA_ACTIVATE as LRESULT,
        WM_NCLBUTTONDOWN if wp == HTCAPTION as usize => {
            if let Some(w) = win(h) { DRAG = Some((h, mouse_px(), w.rect)); }
            0
        }
        WM_SETCURSOR => {
            if let Some(w) = win(h) { if !w.cursor.is_null() { SetCursor(w.cursor); } }
            0
        }
        WM_CLOSE => { DestroyWindow(h); 0 }
        _ => 0,
    }
}

/// EDIT 기본 프로시저: 키 입력은 NSTextView가 처리하게 넘긴다
unsafe extern "system" fn edit_def(_: HWND, msg: u32, _: WPARAM, _: LPARAM) -> LRESULT {
    if msg == WM_KEYDOWN || msg == WM_CHAR { PASS = true; }
    0
}

pub unsafe fn CreateWindowExW(ex: u32, class: PCWSTR, _title: PCWSTR, style: u32, x: i32, y: i32, w: i32, h: i32,
    parent: HWND, menu: HMENU, _: HINSTANCE, _: *const c_void) -> HWND {
    ensure_app();
    let cname = from_wide(class);
    let rect = RECT { left: x, top: y, right: x + w.max(1), bottom: y + h.max(1) };
    let mut wv = Box::new(Win {
        proc_: None, data: 0, ns: null_mut(), view: null_mut(), img: null_mut(), ring: null_mut(), class: cname.clone(), ex, style, parent,
        id: menu as isize, rect, timers: HashMap::new(), props: HashMap::new(), alive: true, edit: false,
        cursor: null_mut(), font: null_mut(), level: level_for(&cname), tracking: null_mut(),
    });
    if let Some(c) = classes().get(&cname) { wv.proc_ = c.proc_; wv.cursor = c.cursor; }
    if style & WS_CHILD != 0 {
        if cname.eq_ignore_ascii_case("EDIT") {
            if let Some(pw) = win(parent) {
                wv.edit = true;
                wv.proc_ = Some(edit_def);
                let s = scale();
                let fr = NSRect::new(NSPoint::new(x as f64 / s, y as f64 / s), NSSize::new(w as f64 / s, h as f64 / s));
                let tv: *mut AnyObject = msg_send![text_class(), alloc];
                let tv: *mut AnyObject = msg_send![tv, initWithFrame: fr];
                let _: () = msg_send![tv, setRichText: false];
                let _: () = msg_send![tv, setDrawsBackground: true];
                let _: () = msg_send![tv, setAutomaticQuoteSubstitutionEnabled: false];
                let _: () = msg_send![tv, setAutomaticDashSubstitutionEnabled: false];
                let _: () = msg_send![tv, setAutomaticTextReplacementEnabled: false];
                let _: () = msg_send![tv, setAutomaticSpellingCorrectionEnabled: false];
                let _: () = msg_send![tv, setContinuousSpellCheckingEnabled: false];
                let _: () = msg_send![tv, setTextContainerInset: NSSize::new(1.0, 1.0)];
                if style & ES_CENTER as u32 != 0 {
                    // NSTextAlignmentCenter의 값이 Apple Silicon과 Intel에서 다르다
                    let center: isize = if cfg!(target_arch = "x86_64") { 2 } else { 1 };
                    let _: () = msg_send![tv, setAlignment: center];
                }
                let _: () = msg_send![pw.view, addSubview: tv];
                wv.view = tv;
            }
        }
        let p = Box::into_raw(wv);
        wins().push(p);
        return p as HWND;
    }
    // 모든 창이 nonactivatingPanel이다: 판서 중 클릭이 발표 프로그램의 활성을 뺏지 않는다.
    // 키 입력이 필요한 창(텍스트 상자)은 SetForegroundWindow에서 앱 활성화 + 키 창으로 만든다.
    // 키 창이 될 수 있는지는 canBecomeKeyWindow(= WS_EX_NOACTIVATE가 없을 때)가 정한다
    let mask: usize = 1 << 7; // borderless | nonactivatingPanel
    let ns: *mut AnyObject = msg_send![panel_class(), alloc];
    let ns: *mut AnyObject = msg_send![ns, initWithContentRect: ns_rect(rect), styleMask: mask, backing: 2usize, defer: false];
    let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
    let _: () = msg_send![ns, setOpaque: false];
    let _: () = msg_send![ns, setBackgroundColor: clear];
    let _: () = msg_send![ns, setHasShadow: false];
    let _: () = msg_send![ns, setHidesOnDeactivate: false];
    let _: () = msg_send![ns, setReleasedWhenClosed: false];
    let _: () = msg_send![ns, setFloatingPanel: true];
    let _: () = msg_send![ns, setWorksWhenModal: true];
    // 모든 데스크톱·전체 화면 앱 위, 창 순환(⌘`)에서 제외
    let _: () = msg_send![ns, setCollectionBehavior: (1usize | 16 | 64 | 256)];
    let _: () = msg_send![ns, setIgnoresMouseEvents: ex & WS_EX_TRANSPARENT != 0];
    let _: () = msg_send![ns, setAcceptsMouseMovedEvents: true];
    let fr = NSRect::new(NSPoint::new(0.0, 0.0), ns_rect(rect).size);
    let view: *mut AnyObject = msg_send![view_class(), alloc];
    let view: *mut AnyObject = msg_send![view, initWithFrame: fr];
    let _: () = msg_send![view, setWantsLayer: true];
    let layer: *mut AnyObject = msg_send![view, layer];
    let img: *mut AnyObject = msg_send![class!(CALayer), layer];
    let _: *mut AnyObject = msg_send![img, retain];
    let _: () = msg_send![img, setFrame: fr];
    let _: () = msg_send![img, setAutoresizingMask: (2u32 | 16)];
    let _: () = msg_send![img, setContentsScale: scale()];
    let _: () = msg_send![layer, addSublayer: img];
    let _: () = msg_send![ns, setContentView: view];
    let opts: usize = 0x01 | 0x02 | 0x04 | 0x80 | 0x200; // 들어옴/나감, 이동, 커서, 항상, 보이는 영역
    let ta: *mut AnyObject = msg_send![class!(NSTrackingArea), alloc];
    let ta: *mut AnyObject = msg_send![ta, initWithRect: NSRect::ZERO, options: opts, owner: view, userInfo: null_mut::<AnyObject>()];
    let _: () = msg_send![view, addTrackingArea: ta];
    wv.tracking = ta;
    wv.ns = ns;
    apply_level(&wv);
    wv.view = view;
    wv.img = img;
    let p = Box::into_raw(wv);
    wins().push(p);
    if style & WS_VISIBLE != 0 { ShowWindow(p as HWND, SW_SHOW); }
    p as HWND
}

pub unsafe fn DestroyWindow(h: HWND) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    call(h, WM_DESTROY, 0, 0);
    let w = &mut *(w as *mut Win);
    for (_, t) in w.timers.drain() { let _: () = msg_send![t, invalidate]; }
    // 자식부터
    for c in wins().clone() { if (*c).alive && (*c).parent == h && (*c).style & WS_CHILD != 0 { DestroyWindow(c as HWND); } }
    // 늦게 온 메시지가 같은 주소의 새 창으로 가지 않도록 `Win` 기록은 해제하지 않는다
    w.alive = false;
    wins().retain(|&p| p as HWND != h);
    if CAPTURE == h { CAPTURE = null_mut(); }
    if matches!(DRAG, Some((d, _, _)) if d == h) { DRAG = None; }
    if w.edit {
        let _: () = msg_send![w.view, removeFromSuperview];
    } else if !w.ns.is_null() {
        let was_key: bool = msg_send![w.ns, isKeyWindow];
        let _: () = msg_send![w.view, removeTrackingArea: w.tracking];
        let _: () = msg_send![w.ns, orderOut: null_mut::<AnyObject>()];
        let _: () = msg_send![w.ns, close];
        let _: () = msg_send![w.img, setContents: null_mut::<AnyObject>()];
        if was_key { give_back_keys(); }
    }
    // 자기 이벤트를 처리하는 중일 수 있어 그 이벤트가 끝난 뒤에 해제되게 한다
    for obj in [w.tracking, w.img, w.view, w.ns] {
        if !obj.is_null() { let _: *mut AnyObject = msg_send![obj, autorelease]; }
    }
    1
}

/// macOS는 앱을 비활성으로 바꾸면 앞서 쓰던 앱이 키보드를 받으므로 기억할 것이 없다
pub unsafe fn take_keys() {}
/// 입력 창을 닫은 뒤에는 키보드를 원래 앱(발표 프로그램 등)으로 돌려준다
pub unsafe fn give_back_keys() {
    let any_key = wins().iter().any(|&w| (*w).alive && !(*w).ns.is_null() && { let k: bool = msg_send![(*w).ns, isKeyWindow]; k });
    if !any_key {
        let app = ns_app();
        let key: *mut AnyObject = msg_send![app, keyWindow];
        if !key.is_null() { return; }
        let _: () = msg_send![app, deactivate];
    }
}

pub unsafe fn ShowWindow(h: HWND, cmd: i32) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    if w.edit {
        let _: () = msg_send![w.view, setHidden: cmd == SW_HIDE];
        return 1;
    }
    if w.ns.is_null() { return 0; }
    let was: bool = msg_send![w.ns, isVisible];
    match cmd {
        SW_HIDE => { let _: () = msg_send![w.ns, orderOut: null_mut::<AnyObject>()]; }
        _ => {
            if w.ex & WS_EX_LAYERED == 0 { paint_background(h); }
            let _: () = msg_send![w.ns, orderFrontRegardless];
        }
    }
    was as BOOL
}

/// 레이어드가 아닌 창(입력 상자)의 배경색을 WM_ERASEBKGND로 받아 칠한다
unsafe fn paint_background(h: HWND) {
    let Some(w) = win(h) else { return };
    let dc = CreateCompatibleDC(null_mut());
    call(h, WM_ERASEBKGND, dc as WPARAM, 0);
    if let Some(Gdi::Dc { fill: Some(c), .. }) = gdi(dc) {
        let layer: *mut AnyObject = msg_send![w.view, layer];
        let cg = CGColorCreateSRGB((*c & 0xff) as f64 / 255.0, ((*c >> 8) & 0xff) as f64 / 255.0, ((*c >> 16) & 0xff) as f64 / 255.0, 1.0);
        let _: () = msg_send![layer, setBackgroundColor: cg];
        CGColorRelease(cg);
    }
    DeleteDC(dc);
    for c in wins().clone() { if (*c).alive && (*c).edit && (*c).parent == h { edit_colors(c as HWND); } }
}

/// EDIT의 글자색·배경색을 부모의 WM_CTLCOLOREDIT로 받는다
unsafe fn edit_colors(e: HWND) {
    let Some(w) = win(e) else { return };
    let dc = CreateCompatibleDC(null_mut());
    let br = call(w.parent, WM_CTLCOLOREDIT, dc as WPARAM, e as LPARAM);
    if let Some(Gdi::Dc { text, bk, .. }) = gdi(dc) {
        let bg = match gdi(br as HGDIOBJ) { Some(Gdi::Brush(c)) => *c, _ => *bk };
        let fg = ns_color(*text, 1.0);
        let _: () = msg_send![w.view, setTextColor: fg];
        let _: () = msg_send![w.view, setInsertionPointColor: fg];
        let _: () = msg_send![w.view, setBackgroundColor: ns_color(bg, 1.0)];
    }
    DeleteDC(dc);
}

pub unsafe fn IsWindowVisible(h: HWND) -> BOOL {
    match win(h) {
        Some(w) if w.edit => { let hid: bool = msg_send![w.view, isHidden]; (!hid) as BOOL }
        Some(w) if !w.ns.is_null() => { let v: bool = msg_send![w.ns, isVisible]; v as BOOL }
        _ => 0,
    }
}
pub unsafe fn IsIconic(_: HWND) -> BOOL { 0 }

unsafe fn apply_frame(w: &mut Win) {
    if w.edit {
        let s = scale();
        let r = w.rect;
        let fr = NSRect::new(NSPoint::new(r.left as f64 / s, r.top as f64 / s), NSSize::new((r.right - r.left) as f64 / s, (r.bottom - r.top) as f64 / s));
        let _: () = msg_send![w.view, setFrame: fr];
    } else if !w.ns.is_null() {
        let _: () = msg_send![w.ns, setFrame: ns_rect(w.rect), display: false];
    }
}

pub unsafe fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    let mut r = w.rect;
    if flags & SWP_NOMOVE == 0 { let (ww, hh) = (r.right - r.left, r.bottom - r.top); r = RECT { left: x, top: y, right: x + ww, bottom: y + hh }; }
    if flags & SWP_NOSIZE == 0 { r.right = r.left + cx.max(1); r.bottom = r.top + cy.max(1); }
    if r != w.rect { w.rect = r; apply_frame(w); }
    if w.ns.is_null() { return 1; }
    let vis: bool = msg_send![w.ns, isVisible];
    if flags & SWP_SHOWWINDOW != 0 || (after == HWND_TOPMOST && flags & SWP_NOZORDER == 0 && vis) {
        if !vis && w.ex & WS_EX_LAYERED == 0 { paint_background(h); }
        let _: () = msg_send![w.ns, orderFrontRegardless];
    }
    1
}
pub unsafe fn MoveWindow(h: HWND, x: i32, y: i32, cx: i32, cy: i32, _: BOOL) -> BOOL {
    SetWindowPos(h, null_mut(), x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE)
}
/// 창 영역 (화면 픽셀). 자식은 부모 기준 위치를 화면 기준으로 바꿔 준다
pub unsafe fn GetWindowRect(h: HWND, r: *mut RECT) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    let mut rc = w.rect;
    if w.style & WS_CHILD != 0 {
        if let Some(p) = win(w.parent) { rc = RECT { left: rc.left + p.rect.left, top: rc.top + p.rect.top, right: rc.right + p.rect.left, bottom: rc.bottom + p.rect.top }; }
    }
    *r = rc;
    1
}
pub unsafe fn GetClientRect(h: HWND, r: *mut RECT) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    *r = RECT { left: 0, top: 0, right: w.rect.right - w.rect.left, bottom: w.rect.bottom - w.rect.top };
    1
}
pub unsafe fn ScreenToClient(h: HWND, p: *mut POINT) -> BOOL {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r) == 0 { return 0; }
    (*p).x -= r.left; (*p).y -= r.top;
    1
}
pub unsafe fn ClientToScreen(h: HWND, p: *mut POINT) -> BOOL {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r) == 0 { return 0; }
    (*p).x += r.left; (*p).y += r.top;
    1
}
pub unsafe fn GetParent(h: HWND) -> HWND { win(h).map_or(null_mut(), |w| w.parent) }
pub unsafe fn GetWindowLongPtrW(h: HWND, i: i32) -> isize {
    let Some(w) = win(h) else { return 0 };
    match i { GWL_EXSTYLE => w.ex as isize, GWLP_WNDPROC => w.proc_.map_or(0, |f| f as usize as isize), GWLP_USERDATA => w.data, _ => 0 }
}
pub unsafe fn SetWindowLongPtrW(h: HWND, i: i32, v: isize) -> isize {
    let Some(w) = win(h) else { return 0 };
    match i {
        GWL_EXSTYLE => {
            let old = w.ex;
            w.ex = v as u32;
            if !w.ns.is_null() {
                let _: () = msg_send![w.ns, setIgnoresMouseEvents: w.ex & WS_EX_TRANSPARENT != 0];
            }
            old as isize
        }
        GWLP_USERDATA => std::mem::replace(&mut w.data, v),
        GWLP_WNDPROC => {
            let old = w.proc_.map_or(0, |f| f as usize as isize);
            w.proc_ = if v == 0 { None } else { Some(std::mem::transmute::<isize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(v)) };
            old
        }
        _ => 0,
    }
}
pub unsafe fn GetWindowLongW(h: HWND, i: i32) -> i32 { GetWindowLongPtrW(h, i) as i32 }
pub unsafe fn SetWindowLongW(h: HWND, i: i32, v: i32) -> i32 { SetWindowLongPtrW(h, i, v as isize) as i32 }
pub unsafe fn CallWindowProcW(f: WNDPROC, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match f { Some(f) => f(h, msg, wp, lp), None => 0 }
}
pub unsafe fn IsWindow(h: HWND) -> BOOL { win(h).is_some() as BOOL }
pub unsafe fn SendMessageW(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(w) = win(h) {
        if w.edit {
            match msg {
                WM_SETFONT => { w.font = wp as HFONT; apply_font(h); return 0; }
                0x00D3 => return 0, // EM_SETMARGINS
                _ => {}
            }
        }
    }
    call(h, msg, wp, lp)
}
unsafe fn apply_font(h: HWND) {
    let Some(w) = win(h) else { return };
    let Some(Gdi::Font { face, px }) = gdi(w.font) else { return };
    let size = *px / scale();
    let fm: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
    let mut f = crate::mac::built_in_font(face, size);
    if f.is_null() { f = msg_send![fm, fontWithFamily: ns_str(face), traits: 0usize, weight: 5isize, size: size]; }
    if f.is_null() { f = msg_send![class!(NSFont), fontWithName: ns_str(face), size: size]; }
    if f.is_null() { f = msg_send![class!(NSFont), systemFontOfSize: size]; }
    let _: () = msg_send![w.view, setFont: f];
    edit_colors(h);
}

struct Posted { h: HWND, msg: u32, wp: WPARAM, lp: LPARAM }
extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(q: *const c_void, ctx: *mut c_void, f: extern "C" fn(*mut c_void));
}
extern "C" fn run_posted(ctx: *mut c_void) {
    unsafe {
        let p = Box::from_raw(ctx as *mut Posted);
        call(p.h, p.msg, p.wp, p.lp);
    }
}
pub unsafe fn PostMessageW(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> BOOL {
    if win(h).is_none() { return 0; }
    let b = Box::into_raw(Box::new(Posted { h, msg, wp, lp }));
    dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), b as *mut c_void, run_posted);
    1
}

pub unsafe fn SetTimer(h: HWND, id: usize, ms: u32, _: TIMERPROC) -> usize {
    let Some(w) = win(h) else { return 0 };
    if let Some(t) = w.timers.remove(&id) { let _: () = msg_send![t, invalidate]; }
    let block = block2::RcBlock::new(move |_t: *mut AnyObject| { call(h, WM_TIMER, id, 0); });
    let t: *mut AnyObject = msg_send![class!(NSTimer), timerWithTimeInterval: (ms.max(1) as f64 / 1000.0), repeats: true, block: &*block];
    let rl: *mut AnyObject = msg_send![class!(NSRunLoop), mainRunLoop];
    let _: () = msg_send![rl, addTimer: t, forMode: ns_str("kCFRunLoopCommonModes")];
    w.timers.insert(id, t);
    id
}
pub unsafe fn KillTimer(h: HWND, id: usize) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    match w.timers.remove(&id) { Some(t) => { let _: () = msg_send![t, invalidate]; 1 } None => 0 }
}

pub unsafe fn SetCapture(h: HWND) -> HWND { std::ptr::replace(std::ptr::addr_of_mut!(CAPTURE), h) }
pub unsafe fn ReleaseCapture() -> BOOL { CAPTURE = null_mut(); 1 }
pub unsafe fn GetCapture() -> HWND { CAPTURE }
pub unsafe fn TrackMouseEvent(_: *mut TRACKMOUSEEVENT) -> BOOL { 1 }
pub unsafe fn InvalidateRect(_: HWND, _: *const RECT, _: BOOL) -> BOOL { 1 }

pub unsafe fn SetForegroundWindow(h: HWND) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    let ns = if w.edit { win(w.parent).map_or(null_mut(), |p| p.ns) } else { w.ns };
    if ns.is_null() { return 0; }
    // 메뉴 막대 앱은 활성화돼야 키 입력이 온다.
    activate_app();
    let _: () = msg_send![ns, orderFrontRegardless];
    let _: () = msg_send![ns, makeKeyWindow];
    1
}
/// 앱을 앞으로
pub unsafe fn activate_app() {
    let _: () = msg_send![ns_app(), activate];
    let me: *mut AnyObject = msg_send![class!(NSRunningApplication), currentApplication];
    let _: bool = msg_send![me, activateWithOptions: 1usize]; // AllWindows
}
pub unsafe fn SetFocus(h: HWND) -> HWND {
    let Some(w) = win(h) else { return null_mut() };
    let ns = if w.edit { win(w.parent).map_or(null_mut(), |p| p.ns) } else { w.ns };
    if !ns.is_null() { let _: bool = msg_send![ns, makeFirstResponder: w.view]; }
    null_mut()
}
pub unsafe fn GetWindowTextLengthW(h: HWND) -> i32 { text_of(h).encode_utf16().count() as i32 }
pub unsafe fn GetWindowTextW(h: HWND, buf: *mut u16, n: i32) -> i32 {
    let t: Vec<u16> = text_of(h).encode_utf16().collect();
    let k = t.len().min((n - 1).max(0) as usize);
    std::ptr::copy_nonoverlapping(t.as_ptr(), buf, k);
    *buf.add(k) = 0;
    k as i32
}
pub unsafe fn SetWindowTextW(h: HWND, s: PCWSTR) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    if w.edit { let _: () = msg_send![w.view, setString: ns_str(&from_wide(s))]; }
    1
}
unsafe fn text_of(h: HWND) -> String {
    match win(h) { Some(w) if w.edit => { let s: *mut AnyObject = msg_send![w.view, string]; from_ns(s) } _ => String::new() }
}
pub unsafe fn SetPropW(h: HWND, k: PCWSTR, v: HANDLE) -> BOOL {
    match win(h) { Some(w) => { w.props.insert(from_wide(k), v as isize); 1 } None => 0 }
}
pub unsafe fn GetPropW(h: HWND, k: PCWSTR) -> HANDLE { win(h).and_then(|w| w.props.get(&from_wide(k)).copied()).unwrap_or(0) as HANDLE }
pub unsafe fn RemovePropW(h: HWND, k: PCWSTR) -> HANDLE { win(h).and_then(|w| w.props.remove(&from_wide(k))).unwrap_or(0) as HANDLE }
pub unsafe fn FindWindowW(_: PCWSTR, _: PCWSTR) -> HWND { null_mut() }

// ───────────── 레이어드 창 ─────────────

unsafe fn show_image(h: HWND, pos: Option<POINT>, size: SIZE, dc: HDC, alpha: u8) -> BOOL {
    let Some(w) = win(h) else { return 0 };
    if w.ns.is_null() { return 0; }
    let Some(Gdi::Dc { sel, .. }) = gdi(dc) else { return 0 };
    let Some(Gdi::Dib { w: bw, h: bh, bits }) = gdi(*sel) else { return 0 };
    let mut img = cg_image(*bits, *bw, *bh, BGRA_PREMUL);
    if img.is_null() { return 0; }
    if size.cx < *bw || size.cy < *bh {
        let sub = CGImageCreateWithImageInRect(img, NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(size.cx as f64, size.cy as f64)));
        CGImageRelease(img);
        img = sub;
    }
    let r = match pos { Some(p) => RECT { left: p.x, top: p.y, right: p.x + size.cx, bottom: p.y + size.cy }, None => RECT { right: w.rect.left + size.cx, bottom: w.rect.top + size.cy, ..w.rect } };
    let _: () = msg_send![class!(CATransaction), begin];
    let _: () = msg_send![class!(CATransaction), setDisableActions: true];
    let _: () = msg_send![w.img, setContentsScale: scale()];
    let _: () = msg_send![w.img, setContents: img as *mut AnyObject];
    let _: () = msg_send![class!(CATransaction), commit];
    CGImageRelease(img);
    if r != w.rect { w.rect = r; apply_frame(w); }
    let _: () = msg_send![w.ns, setAlphaValue: alpha as f64 / 255.0];
    1
}
pub unsafe fn UpdateLayeredWindow(h: HWND, _: HDC, dst: *const POINT, size: *const SIZE, src: HDC, _: *const POINT, _: COLORREF, blend: *const BLENDFUNCTION, _: u32) -> BOOL {
    let pos = if dst.is_null() { None } else { Some(*dst) };
    let alpha = if blend.is_null() { 255 } else { (*blend).SourceConstantAlpha };
    show_image(h, pos, *size, src, alpha)
}
pub unsafe fn UpdateLayeredWindowIndirect(h: HWND, info: *const UPDATELAYEREDWINDOWINFO) -> BOOL {
    let i = &*info;
    let pos = if i.pptDst.is_null() { None } else { Some(*i.pptDst) };
    let alpha = if i.pblend.is_null() { 255 } else { (*i.pblend).SourceConstantAlpha };
    show_image(h, pos, *i.psize, i.hdcSrc, alpha)
}
/// 확대 창: 새 그림이 없어도 창과 돋보기 원은 커서를 따라간다.
pub unsafe fn show_scaled(h: HWND, img: Option<*mut CGImage>, frame: NSRect, r: RECT, circle: Option<(i32, i32, i32)>) {
    let Some(w) = win(h) else { if let Some(img) = img { CGImageRelease(img); } return };
    let _: () = msg_send![class!(CATransaction), begin];
    let _: () = msg_send![class!(CATransaction), setDisableActions: true];
    if r != w.rect { w.rect = r; apply_frame(w); }
    let frame: NSRect = msg_send![w.view, convertRectToLayer: frame];
    let _: () = msg_send![w.img, setFrame: frame];
    if let Some(img) = img {
        let _: () = msg_send![w.img, setContents: img as *mut AnyObject];
        let _: () = msg_send![w.img, setMinificationFilter: ns_str("trilinear")];
        CGImageRelease(img);
    }
    let layer: *mut AnyObject = msg_send![w.view, layer];
    if let Some((x, y, radius)) = circle {
        let s = scale();
        let rad = radius as f64 / s;
        let fr = NSRect::new(NSPoint::new(x as f64 / s - rad, y as f64 / s - rad), NSSize::new(2.0 * rad, 2.0 * rad));
        let fr: NSRect = msg_send![w.view, convertRectToLayer: fr];
        let mut mask: *mut AnyObject = msg_send![layer, mask];
        if mask.is_null() {
            mask = msg_send![class!(CALayer), layer];
            let black = CGColorCreateSRGB(0.0, 0.0, 0.0, 1.0);
            let _: () = msg_send![mask, setBackgroundColor: black];
            CGColorRelease(black);
            let _: () = msg_send![layer, setMask: mask];
        }
        let _: () = msg_send![mask, setFrame: fr];
        let _: () = msg_send![mask, setCornerRadius: rad];
        // 밝은 화면과 어두운 화면에서 모두 보이게 흰 선 바깥에 어두운 선을 겹친다(Windows는 `lens::round`)
        if w.ring.is_null() {
            let dark: *mut AnyObject = msg_send![class!(CALayer), layer];
            w.ring = msg_send![class!(CALayer), layer];
            for (l, c) in [(w.ring, (1.0, 1.0, 1.0)), (dark, (0.11, 0.118, 0.137))] {
                let color = CGColorCreateSRGB(c.0, c.1, c.2, 1.0);
                let _: () = msg_send![l, setBorderColor: color];
                CGColorRelease(color);
            }
            let _: () = msg_send![w.ring, addSublayer: dark];
            let _: () = msg_send![layer, addSublayer: w.ring];
        }
        let subs: *mut AnyObject = msg_send![w.ring, sublayers];
        let dark: *mut AnyObject = msg_send![subs, firstObject];
        let whole = NSRect::new(NSPoint::new(0.0, 0.0), fr.size);
        for (l, at, width) in [(w.ring, fr, rad / 35.0), (dark, whole, rad / 70.0)] {
            let _: () = msg_send![l, setFrame: at];
            let _: () = msg_send![l, setCornerRadius: rad];
            let _: () = msg_send![l, setBorderWidth: width];
        }
    } else {
        let _: () = msg_send![layer, setMask: null_mut::<AnyObject>()];
    }
    if !w.ring.is_null() { let _: () = msg_send![w.ring, setHidden: circle.is_none()]; }
    let _: () = msg_send![class!(CATransaction), commit];
    let _: () = msg_send![w.ns, setAlphaValue: 1.0f64];
}
pub unsafe fn SetLayeredWindowAttributes(h: HWND, _: COLORREF, alpha: u8, _: u32) -> BOOL {
    match win(h) { Some(w) if !w.ns.is_null() => { let _: () = msg_send![w.ns, setAlphaValue: alpha as f64 / 255.0]; 1 } _ => 0 }
}

// ───────────── 커서 ─────────────

pub unsafe fn LoadCursorW(_: HINSTANCE, id: PCWSTR) -> HCURSOR {
    let c: *mut AnyObject = match id as usize {
        32513 => msg_send![class!(NSCursor), IBeamCursor],
        32515 => msg_send![class!(NSCursor), crosshairCursor],
        32646 => msg_send![class!(NSCursor), openHandCursor],
        32649 => msg_send![class!(NSCursor), pointingHandCursor],
        _ => msg_send![class!(NSCursor), arrowCursor],
    };
    c as HCURSOR
}
pub unsafe fn LoadIconW(_: HINSTANCE, _: PCWSTR) -> HICON { null_mut() }
pub unsafe fn SetCursor(c: HCURSOR) -> HCURSOR {
    if !c.is_null() { let _: () = msg_send![c as *mut AnyObject, set]; }
    null_mut()
}
/// 아이콘(트레이) → NSImage, 커서 → NSCursor
pub unsafe fn CreateIconIndirect(ii: *const ICONINFO) -> HICON {
    let ii = &*ii;
    let Some(Gdi::Dib { w, h, bits }) = gdi(ii.hbmColor) else { return null_mut() };
    let img = cg_image(*bits, *w, *h, BGRA_PREMUL);
    if img.is_null() { return null_mut(); }
    let pt = if ii.fIcon != 0 { 18.0 } else { 24.0 };
    let k = pt / *w as f64;
    let ns: *mut AnyObject = msg_send![class!(NSImage), alloc];
    let ns: *mut AnyObject = msg_send![ns, initWithCGImage: img, size: NSSize::new(pt, *h as f64 * k)];
    CGImageRelease(img);
    if ii.fIcon != 0 { return ns as HICON; }
    let c: *mut AnyObject = msg_send![class!(NSCursor), alloc];
    let c: *mut AnyObject = msg_send![c, initWithImage: ns, hotSpot: NSPoint::new(ii.xHotspot as f64 * k, ii.yHotspot as f64 * k)];
    c as HCURSOR
}

// ───────────── 메시지 루프 ─────────────

pub unsafe fn ns_app() -> *mut AnyObject { msg_send![class!(NSApplication), sharedApplication] }

static mut APP_READY: bool = false;
pub unsafe fn ensure_app() {
    if APP_READY { return; }
    APP_READY = true;
    let app = ns_app();
    let _: bool = msg_send![app, setActivationPolicy: 1isize]; // Accessory: Dock 아이콘 없음
    let _: () = msg_send![class!(NSEvent), setMouseCoalescingEnabled: false];
    refresh_screens();
    // 화면 구성 변경 → 모든 최상위 창에 WM_DISPLAYCHANGE
    let block = block2::RcBlock::new(|_n: *mut AnyObject| {
        let old = SCALE;
        refresh_screens();
        RESCALE *= SCALE / old;
        // 픽셀 자리가 같아도 배율이나 주 화면 높이가 바뀌면 실제 자리는 달라진다
        for w in wins().clone() { if (*w).alive { apply_frame(&mut *w); } }
        for w in wins().clone() { if (*w).alive && !(*w).ns.is_null() { call(w as HWND, WM_DISPLAYCHANGE, 0, 0); } }
    });
    // 로그아웃, 종료 등으로 앱이 끝날 때 → WM_ENDSESSION (저장할 기회)
    let ending = block2::RcBlock::new(|_n: *mut AnyObject| {
        for w in wins().clone() { if (*w).alive && !(*w).ns.is_null() { call(w as HWND, WM_ENDSESSION, 1, 0); } }
    });
    let nc: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
    for (name, block) in [("NSApplicationDidChangeScreenParametersNotification", block), ("NSApplicationWillTerminateNotification", ending)] {
        let _: *mut AnyObject = msg_send![nc, addObserverForName: ns_str(name),
            object: null_mut::<AnyObject>(), queue: null_mut::<AnyObject>(), usingBlock: &*block];
        std::mem::forget(block);
    }
}

pub unsafe fn GetMessageW(_: *mut MSG, _: HWND, _: u32, _: u32) -> BOOL {
    if QUIT { return 0; }
    let app = ns_app();
    let _: () = msg_send![app, setDelegate: app_delegate()];
    let _: () = msg_send![app, run];
    QUIT = true;
    0
}

/// 실행 중인 앱을 Finder나 Launchpad에서 다시 열었다. Windows에서 한 번 더 실행했을 때와 같은 메시지로 알린다
unsafe extern "C-unwind" fn reopened(_: *mut AnyObject, _: Sel, _app: *mut AnyObject, _visible: Bool) -> Bool {
    let toolbar = wins().iter().copied().find(|&w| (*w).alive && (*w).class == "InkboardToolbar");
    if let Some(w) = toolbar { PostMessageW(w as HWND, crate::tray::WM_SHOW, 0, 0); }
    Bool::NO
}
unsafe fn app_delegate() -> *mut AnyObject {
    let mut b = ClassBuilder::new(c"InkboardApp", class!(NSObject)).expect("InkboardApp");
    b.add_method(sel!(applicationShouldHandleReopen:hasVisibleWindows:), reopened as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool);
    msg_send![b.register(), new]
}

pub unsafe fn TranslateMessage(_: *const MSG) -> BOOL { 1 }
pub unsafe fn DispatchMessageW(_: *const MSG) -> LRESULT { 0 }
pub unsafe fn PostQuitMessage(_: i32) {
    QUIT = true;
    let app = ns_app();
    let _: () = msg_send![app, stop: null_mut::<AnyObject>()];
    // run 루프를 깨우는 빈 이벤트
    let ev: *mut AnyObject = msg_send![class!(NSEvent), otherEventWithType: 15usize, location: NSPoint::new(0.0, 0.0),
        modifierFlags: 0usize, timestamp: 0.0f64, windowNumber: 0isize, context: null_mut::<AnyObject>(), subtype: 0i16, data1: 0isize, data2: 0isize];
    let _: () = msg_send![app, postEvent: ev, atStart: true];
}

/// 모달 대화상자를 띄운다.
/// `h`를 닫을 때까지 기다린다. 그동안 다른 창은 눌리지 않는다
pub unsafe fn run_modal(h: HWND) {
    let Some(w) = win(h) else { return };
    let _: isize = msg_send![ns_app(), runModalForWindow: w.ns];
}
pub unsafe fn stop_modal() { let _: () = msg_send![ns_app(), stopModal]; }
pub unsafe fn with_modal<T>(f: impl FnOnce() -> T) -> T {
    let levels = || for &w in wins().iter() { if (*w).alive && !(*w).ns.is_null() { apply_level(&*w); } };
    MODAL += 1;
    levels();
    let r = f();
    MODAL -= 1;
    levels();
    // 대화상자가 떠 있을 때 받은 종료 요청은 대화상자만 닫는다. 앱도 이어서 끝나게 한다
    if QUIT { PostQuitMessage(0); }
    r
}

// ───────────── 이벤트 → 메시지 ─────────────

unsafe fn ev_client(view: *mut AnyObject, ev: *mut AnyObject) -> (f64, f64) {
    let p: NSPoint = msg_send![ev, locationInWindow];
    let lp: NSPoint = msg_send![view, convertPoint: p, fromView: null_mut::<AnyObject>()];
    let s = scale();
    (lp.x * s, lp.y * s)
}

unsafe fn hit_and_cursor(h: HWND, msg: u32) -> u32 {
    let (sx, sy) = mouse_px();
    let ht = call(h, WM_NCHITTEST, 0, pack(sx, sy)) as u32;
    let r = call(h, WM_SETCURSOR, h as WPARAM, (ht as isize) | ((msg as isize) << 16));
    if r == 0 { if let Some(w) = win(h) { if !w.cursor.is_null() { SetCursor(w.cursor); } } }
    ht
}

#[derive(Clone, Copy, PartialEq)]
enum Ev { Down, Drag, Up, Move, RDown, RUp, Exit, Cursor }

unsafe fn mouse(view: *mut AnyObject, ev: *mut AnyObject, kind: Ev) {
    let wnd: *mut AnyObject = msg_send![view, window];
    let h = by_ns(wnd);
    if h.is_null() { return; }
    let (x, y) = ev_client(view, ev);
    PRECISE = Some((x as f32, y as f32));
    let lp = pack(x, y);
    match kind {
        Ev::Down => {
            let ht = hit_and_cursor(h, WM_LBUTTONDOWN);
            if ht == HTCAPTION {
                call(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, pack(mouse_px().0, mouse_px().1));
            } else {
                call(h, WM_LBUTTONDOWN, MK_LBUTTON, lp);
            }
        }
        Ev::Drag => {
            if let Some((dh, start, r0)) = DRAG {
                let (mx, my) = mouse_px();
                let (dx, dy) = ((mx - start.0).round() as i32, (my - start.1).round() as i32);
                let mut r = RECT { left: r0.left + dx, top: r0.top + dy, right: r0.right + dx, bottom: r0.bottom + dy };
                call(dh, WM_MOVING, 0, &mut r as *mut RECT as LPARAM);
                if let Some(w) = win(dh) { w.rect = r; apply_frame(w); }
                return;
            }
            call(h, WM_MOUSEMOVE, MK_LBUTTON, lp);
        }
        Ev::Up => {
            if (*std::ptr::addr_of_mut!(DRAG)).take().is_some() { return; }
            call(h, WM_LBUTTONUP, 0, lp);
        }
        Ev::Move | Ev::Cursor => {
            let ht = hit_and_cursor(h, WM_MOUSEMOVE);
            if kind == Ev::Move {
                if ht == HTCAPTION { call(h, WM_NCMOUSEMOVE, ht as usize, lp); } else { call(h, WM_MOUSEMOVE, 0, lp); }
            }
        }
        Ev::RDown => { call(h, WM_RBUTTONDOWN, 0, lp); }
        Ev::RUp => { call(h, WM_RBUTTONUP, 0, lp); }
        Ev::Exit => { call(h, WM_MOUSELEAVE, 0, 0); }
    }
    PRECISE = None;
}

unsafe extern "C-unwind" fn v_down(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { tablet_eraser(ev); mouse(this, ev, Ev::Down) }
unsafe extern "C-unwind" fn v_drag(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Drag) }
unsafe extern "C-unwind" fn v_up(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Up); ERASER_TIP = false; }
unsafe extern "C-unwind" fn v_move(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Move) }
unsafe extern "C-unwind" fn v_rdown(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::RDown) }
unsafe extern "C-unwind" fn v_rup(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::RUp) }
unsafe extern "C-unwind" fn v_exit(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Exit) }
unsafe extern "C-unwind" fn v_cursor(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Cursor) }
unsafe extern "C-unwind" fn v_enter(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) { mouse(this, ev, Ev::Cursor) }
unsafe extern "C-unwind" fn v_scroll(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let wnd: *mut AnyObject = msg_send![this, window];
    let h = by_ns(wnd);
    let d: f64 = msg_send![ev, scrollingDeltaY];
    let precise: bool = msg_send![ev, hasPreciseScrollingDeltas];
    let delta = if precise { d * 4.0 } else { d * 40.0 };
    let (x, y) = mouse_px();
    call(h, WM_MOUSEWHEEL, ((delta.round() as i32 as i16 as u16) as usize) << 16, pack(x, y));
}
unsafe extern "C-unwind" fn v_key(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let wnd: *mut AnyObject = msg_send![this, window];
    let h = by_ns(wnd);
    let code: u16 = msg_send![ev, keyCode];
    let rep: bool = msg_send![ev, isARepeat];
    let vk = super::os::vk_from_mac(code);
    if vk != 0 { call(h, WM_KEYDOWN, vk as usize, if rep { 1 << 30 } else { 0 }); }
}
/// ⌘나 ⌃와 함께 누른 키는 keyDown보다 먼저 여기로 온다. 단축키 창에서는 메뉴로 넘기지 않고 받아 적는다
unsafe extern "C-unwind" fn v_equiv(this: *mut AnyObject, sel: Sel, ev: *mut AnyObject) -> Bool {
    let wnd: *mut AnyObject = msg_send![this, window];
    let h = by_ns(wnd);
    if h.is_null() || !crate::has_app() || crate::app().keys.editor != h { return Bool::NO; }
    v_key(this, sel, ev);
    Bool::YES
}
unsafe extern "C-unwind" fn v_yes(_: *mut AnyObject, _: Sel) -> Bool { Bool::YES }
unsafe extern "C-unwind" fn v_first_mouse(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> Bool { Bool::YES }

/// 펜 뒤쪽(지우개)으로 누르면 Windows의 펜 지우개 버튼처럼 다룬다
pub static mut ERASER_TIP: bool = false;
unsafe fn tablet_eraser(ev: *mut AnyObject) {
    let sub: i16 = msg_send![ev, subtype];
    // NSEventSubtypeTabletPoint = 1, NSEventSubtypeTabletProximity = 2
    ERASER_TIP = false;
    if sub == 1 || sub == 2 {
        let kind: usize = msg_send![ev, pointingDeviceType];
        ERASER_TIP = kind == 3; // NSPointingDeviceTypeEraser
    }
}

unsafe fn view_class() -> &'static AnyClass {
    static mut CLS: Option<&'static AnyClass> = None;
    if let Some(c) = CLS { return c; }
    let mut b = ClassBuilder::new(c"InkboardView", class!(NSView)).expect("InkboardView");
    type E = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
    for (s, f) in [
        (sel!(mouseDown:), v_down as E), (sel!(mouseDragged:), v_drag as E), (sel!(mouseUp:), v_up as E),
        (sel!(mouseMoved:), v_move as E), (sel!(rightMouseDown:), v_rdown as E), (sel!(rightMouseUp:), v_rup as E),
        (sel!(mouseExited:), v_exit as E), (sel!(mouseEntered:), v_enter as E), (sel!(cursorUpdate:), v_cursor as E),
        (sel!(scrollWheel:), v_scroll as E), (sel!(keyDown:), v_key as E),
    ] { b.add_method(s, f); }
    b.add_method(sel!(performKeyEquivalent:), v_equiv as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool);
    b.add_method(sel!(isFlipped), v_yes as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
    b.add_method(sel!(acceptsFirstResponder), v_yes as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
    b.add_method(sel!(acceptsFirstMouse:), v_first_mouse as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool);
    let c = b.register();
    CLS = Some(c);
    c
}

unsafe extern "C-unwind" fn p_can_key(this: *mut AnyObject, _: Sel) -> Bool {
    let h = by_ns(this);
    Bool::new(win(h).is_some_and(|w| w.ex & WS_EX_NOACTIVATE == 0))
}
unsafe extern "C-unwind" fn p_resign(this: *mut AnyObject, _: Sel) {
    let _: () = msg_send![super(&*this, class!(NSPanel)), resignKeyWindow];
    let h = by_ns(this);
    if !h.is_null() { dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), h, lost_keys); }
}
/// 앱이 활성화되는 동안 잠깐 물러났다가 바로 돌아오기도 하므로, 그 이벤트가 끝나고도 키 창이 아닐 때만 알린다
extern "C" fn lost_keys(h: *mut c_void) {
    unsafe {
        let Some(w) = win(h as HWND) else { return };
        let key: bool = msg_send![w.ns, isKeyWindow];
        if key { return; }
        // 다른 앱으로 옮겨 가도 입력기는 첫 응답자로 남는다
        let first: *mut AnyObject = msg_send![w.ns, firstResponder];
        edit_lost_focus(by_ns(first));
        call(h as HWND, WM_KILLFOCUS, 0, 0);
    }
}
unsafe fn panel_class() -> &'static AnyClass {
    static mut CLS: Option<&'static AnyClass> = None;
    if let Some(c) = CLS { return c; }
    let mut b = ClassBuilder::new(c"InkboardPanel", class!(NSPanel)).expect("InkboardPanel");
    b.add_method(sel!(canBecomeKeyWindow), p_can_key as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
    b.add_method(sel!(resignKeyWindow), p_resign as unsafe extern "C-unwind" fn(*mut AnyObject, Sel));
    let c = b.register();
    CLS = Some(c);
    c
}

// EDIT: 키는 창 프로시저(서브클래스)를 먼저 거치고, 변경·포커스 잃음은 부모에 WM_COMMAND로 알린다
unsafe extern "C-unwind" fn t_key(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let h = by_ns(this);
    let code: u16 = msg_send![ev, keyCode];
    let vk = super::os::vk_from_mac(code);
    PASS = vk == 0;
    if vk != 0 { call(h, WM_KEYDOWN, vk as usize, 0); }
    if PASS { let _: () = msg_send![super(&*this, class!(NSTextView)), keyDown: ev]; }
}
unsafe extern "C-unwind" fn t_changed(this: *mut AnyObject, _: Sel) {
    let _: () = msg_send![super(&*this, class!(NSTextView)), didChangeText];
    let h = by_ns(this);
    if let Some(w) = win(h) { SendMessageW(w.parent, WM_COMMAND, (0x0300usize << 16) | w.id as usize, h as LPARAM); }
}
unsafe extern "C-unwind" fn t_resign(this: *mut AnyObject, _: Sel) -> Bool {
    let r: Bool = msg_send![super(&*this, class!(NSTextView)), resignFirstResponder];
    if r.as_bool() { edit_lost_focus(by_ns(this)); }
    r
}
unsafe fn edit_lost_focus(h: HWND) {
    if let Some(w) = win(h).filter(|w| w.edit) { PostMessageW(w.parent, WM_COMMAND, (0x0200usize << 16) | w.id as usize, h as LPARAM); }
}
unsafe fn text_class() -> &'static AnyClass {
    static mut CLS: Option<&'static AnyClass> = None;
    if let Some(c) = CLS { return c; }
    let mut b = ClassBuilder::new(c"InkboardText", class!(NSTextView)).expect("InkboardText");
    b.add_method(sel!(keyDown:), t_key as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
    b.add_method(sel!(didChangeText), t_changed as unsafe extern "C-unwind" fn(*mut AnyObject, Sel));
    b.add_method(sel!(resignFirstResponder), t_resign as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
    let c = b.register();
    CLS = Some(c);
    c
}
