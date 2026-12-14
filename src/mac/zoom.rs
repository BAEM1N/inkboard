//! 돋보기·전체 화면 확대 (macOS): ScreenCaptureKit으로 판서 모니터를 계속 받아
//! 필요한 부분만 잘라 클릭이 통과하는 창에 확대해 올린다. 툴바·패널·확대 창 자신은 캡처에서 뺀다.
use super::types::*;
use super::win::*;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use std::ffi::c_void;
use std::ptr::null_mut;

#[link(name = "ScreenCaptureKit", kind = "framework")]
extern "C" {}
#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetImageBuffer(sb: *mut c_void) -> *mut c_void;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVPixelBufferRetain(pb: *mut c_void) -> *mut c_void;
    fn CVPixelBufferRelease(pb: *mut c_void);
    fn CVPixelBufferLockBaseAddress(pb: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(pb: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(pb: *mut c_void) -> *mut u8;
    fn CVPixelBufferGetBytesPerRow(pb: *mut c_void) -> usize;
    fn CVPixelBufferGetWidth(pb: *mut c_void) -> usize;
    fn CVPixelBufferGetHeight(pb: *mut c_void) -> usize;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGDataProviderCreateWithData(info: *mut c_void, data: *const c_void, size: usize,
        release: Option<extern "C" fn(*mut c_void, *const c_void, usize)>) -> *mut c_void;
    fn CGDataProviderRelease(p: *mut c_void);
    fn CGImageCreate(w: usize, h: usize, bpc: usize, bpp: usize, bpr: usize, cs: *mut c_void, info: u32,
        provider: *mut c_void, decode: *const f64, interpolate: bool, intent: i32) -> *mut CGImage;
}
extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(q: *const c_void, ctx: *mut c_void, f: extern "C" fn(*mut c_void));
}

struct State {
    stream: *mut AnyObject,
    buffer: *mut c_void,
    generation: u64,
    shown: Option<(u64, RECT)>,
    display: u32,
    exclude: Vec<isize>,
    session: u64,
}
static mut ST: State = State { stream: null_mut(), buffer: null_mut(), generation: 0, shown: None, display: 0, exclude: vec![], session: 0 };
fn st() -> &'static mut State { unsafe { &mut *std::ptr::addr_of_mut!(ST) } }

/// 화면 기록 권한이 이미 있는지 (묻지 않음)
pub fn screen_access_granted() -> bool { unsafe { CGPreflightScreenCaptureAccess() } }

/// 화면 기록 권한. 없으면 시스템에 요청(설정 안내)하고 false
pub fn screen_access() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() || { CGRequestScreenCaptureAccess(); false } }
}

/// 판서 모니터(픽셀 좌표) 캡처를 시작한다. 첫 화면은 조금 뒤에 온다.
/// Inkboard 창은 모두 빼고(확대 창이 자기 자신을 다시 확대하지 않게), include 창(판서 레이어)만 넣는다
pub unsafe fn zoom_start(monitor: RECT, include: &[HWND]) -> bool {
    if !screen_access() { return false; }
    zoom_stop();
    let Some(display) = display_id(monitor) else { return false };
    let s = st();
    s.session += 1;
    s.display = display;
    s.exclude = include.iter().filter_map(|&h| win(h).filter(|w| !w.ns.is_null()).map(|w| { let n: isize = msg_send![w.ns, windowNumber]; n })).collect();
    let session = s.session;
    let block = block2::RcBlock::new(move |content: *mut AnyObject, _err: *mut AnyObject| {
        if content.is_null() { return; }
        let _: *mut AnyObject = msg_send![content, retain];
        let ctx = Box::into_raw(Box::new((session, content)));
        dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), ctx as *mut c_void, got_content);
    });
    let _: () = msg_send![class!(SCShareableContent), getShareableContentExcludingDesktopWindows: false,
        onScreenWindowsOnly: false, completionHandler: &*block];
    true
}

extern "C" fn got_content(ctx: *mut c_void) {
    unsafe {
        let (session, content) = *Box::from_raw(ctx as *mut (u64, *mut AnyObject));
        let s = st();
        if session == s.session && s.stream.is_null() { start_stream(content); }
        let _: () = msg_send![content, release];
    }
}

unsafe fn start_stream(content: *mut AnyObject) {
    let s = st();
    let displays: *mut AnyObject = msg_send![content, displays];
    let n: usize = msg_send![displays, count];
    let mut display: *mut AnyObject = null_mut();
    for i in 0..n {
        let d: *mut AnyObject = msg_send![displays, objectAtIndex: i];
        let id: u32 = msg_send![d, displayID];
        if id == s.display { display = d; }
    }
    if display.is_null() { return; }
    let windows: *mut AnyObject = msg_send![content, windows];
    let n: usize = msg_send![windows, count];
    let keep: *mut AnyObject = msg_send![class!(NSMutableArray), array];
    for i in 0..n {
        let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
        let id: u32 = msg_send![w, windowID];
        if s.exclude.contains(&(id as isize)) { let _: () = msg_send![keep, addObject: w]; }
    }
    let apps: *mut AnyObject = msg_send![content, applications];
    let n: usize = msg_send![apps, count];
    let me: *mut AnyObject = msg_send![class!(NSMutableArray), array];
    let pid = std::process::id() as i32;
    for i in 0..n {
        let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
        let p: i32 = msg_send![app, processID];
        if p == pid { let _: () = msg_send![me, addObject: app]; }
    }
    let filter: *mut AnyObject = msg_send![class!(SCContentFilter), alloc];
    let filter: *mut AnyObject = msg_send![filter, initWithDisplay: display, excludingApplications: me, exceptingWindows: keep];
    let (pw, ph) = native_size(s.display);
    let cfg: *mut AnyObject = msg_send![class!(SCStreamConfiguration), new];
    let _: () = msg_send![cfg, setWidth: pw];
    let _: () = msg_send![cfg, setHeight: ph];
    let _: () = msg_send![cfg, setPixelFormat: 0x42475241u32]; // 'BGRA'
    let _: () = msg_send![cfg, setShowsCursor: false];
    let _: () = msg_send![cfg, setQueueDepth: 4isize];
    let stream: *mut AnyObject = msg_send![class!(SCStream), alloc];
    let stream: *mut AnyObject = msg_send![stream, initWithFilter: filter, configuration: cfg, delegate: null_mut::<AnyObject>()];
    let mut err: *mut AnyObject = null_mut();
    let q = std::ptr::addr_of!(_dispatch_main_q) as *mut AnyObject;
    let ok: bool = msg_send![stream, addStreamOutput: output(), type: 0isize, sampleHandlerQueue: q, error: &mut err];
    if !ok { return; }
    let done = block2::RcBlock::new(|_e: *mut AnyObject| {});
    let _: () = msg_send![stream, startCaptureWithCompletionHandler: &*done];
    s.stream = stream;
}

pub unsafe fn zoom_stop() {
    let s = st();
    s.session += 1;
    if !s.stream.is_null() {
        let done = block2::RcBlock::new(|_e: *mut AnyObject| {});
        let _: () = msg_send![s.stream, stopCaptureWithCompletionHandler: &*done];
        let _: () = msg_send![s.stream, release];
        s.stream = null_mut();
    }
    if !s.buffer.is_null() { CVPixelBufferRelease(s.buffer); s.buffer = null_mut(); }
    s.shown = None;
}

unsafe extern "C-unwind" fn on_sample(_: *mut AnyObject, _: Sel, _stream: *mut AnyObject, sb: *mut c_void, kind: isize) {
    if kind != 0 || sb.is_null() { return; }
    let pb = CMSampleBufferGetImageBuffer(sb);
    if pb.is_null() { return; }
    let s = st();
    if s.stream.is_null() { return; }
    CVPixelBufferRetain(pb);
    if !s.buffer.is_null() { CVPixelBufferRelease(s.buffer); }
    s.buffer = pb;
    s.generation += 1;
}

unsafe fn output() -> *mut AnyObject {
    static mut OUT: *mut AnyObject = null_mut();
    if !OUT.is_null() { return OUT; }
    let mut b = ClassBuilder::new(c"InkboardStreamOutput", class!(NSObject)).expect("InkboardStreamOutput");
    if let Some(p) = AnyProtocol::get(c"SCStreamOutput") { b.add_protocol(p); }
    b.add_method(sel!(stream:didOutputSampleBuffer:ofType:),
        on_sample as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut c_void, isize));
    let c: &AnyClass = b.register();
    OUT = msg_send![c, new];
    OUT
}

/// 모니터의 최신 화면에서 src(픽셀, 절대 좌표) 부분을 잘라 낸다. 화면도 범위도 그대로면 None
pub unsafe fn zoom_crop(src: RECT, monitor: RECT) -> Option<*mut CGImage> {
    let s = st();
    if s.buffer.is_null() || s.shown == Some((s.generation, src)) { return None; }
    let pb = s.buffer;
    if CVPixelBufferLockBaseAddress(pb, 1) != 0 { return None; }
    let (bw, bh, bpr) = (CVPixelBufferGetWidth(pb) as f64, CVPixelBufferGetHeight(pb) as f64, CVPixelBufferGetBytesPerRow(pb));
    let base = CVPixelBufferGetBaseAddress(pb);
    let (mw, mh) = ((monitor.right - monitor.left) as f64, (monitor.bottom - monitor.top) as f64);
    let fx = |x: i32| (((x - monitor.left) as f64 / mw) * bw).round().clamp(0.0, bw) as usize;
    let fy = |y: i32| (((y - monitor.top) as f64 / mh) * bh).round().clamp(0.0, bh) as usize;
    let (l, t, r, b) = (fx(src.left), fy(src.top), fx(src.right), fy(src.bottom));
    let (w, h) = (r.saturating_sub(l), b.saturating_sub(t));
    let mut img = null_mut();
    if !base.is_null() && w > 0 && h > 0 {
        let mut data = vec![0u8; w * h * 4].into_boxed_slice();
        for y in 0..h {
            let row = base.add((t + y) * bpr + l * 4);
            std::ptr::copy_nonoverlapping(row, data.as_mut_ptr().add(y * w * 4), w * 4);
        }
        let len = data.len();
        let ptr = Box::into_raw(data) as *mut u8;
        let prov = CGDataProviderCreateWithData(null_mut(), ptr as *const c_void, len, Some(free_data));
        img = CGImageCreate(w, h, 8, 32, w * 4, srgb(), 6 | (2 << 12), prov, std::ptr::null(), true, 0);
        CGDataProviderRelease(prov);
    }
    CVPixelBufferUnlockBaseAddress(pb, 1);
    s.shown = Some((s.generation, src));
    (!img.is_null()).then_some(img)
}
extern "C" fn free_data(_: *mut c_void, data: *const c_void, len: usize) {
    unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(data as *mut u8, len))); }
}

/// 픽셀 좌표 모니터 → CGDirectDisplayID
unsafe fn display_id(monitor: RECT) -> Option<u32> {
    let arr: *mut AnyObject = msg_send![class!(NSScreen), screens];
    let n: usize = msg_send![arr, count];
    for i in 0..n {
        let scr: *mut AnyObject = msg_send![arr, objectAtIndex: i];
        let fr: objc2_foundation::NSRect = msg_send![scr, frame];
        if px_rect(fr) == monitor {
            let dd: *mut AnyObject = msg_send![scr, deviceDescription];
            let num: *mut AnyObject = msg_send![dd, objectForKey: ns_str("NSScreenNumber")];
            let id: u32 = msg_send![num, unsignedIntValue];
            return Some(id);
        }
    }
    None
}
/// 그 디스플레이의 실제 픽셀 크기 (점 × 배율)
unsafe fn native_size(id: u32) -> (usize, usize) {
    let arr: *mut AnyObject = msg_send![class!(NSScreen), screens];
    let n: usize = msg_send![arr, count];
    for i in 0..n {
        let scr: *mut AnyObject = msg_send![arr, objectAtIndex: i];
        let dd: *mut AnyObject = msg_send![scr, deviceDescription];
        let num: *mut AnyObject = msg_send![dd, objectForKey: ns_str("NSScreenNumber")];
        let sid: u32 = msg_send![num, unsignedIntValue];
        if sid == id {
            let fr: objc2_foundation::NSRect = msg_send![scr, frame];
            let k: f64 = msg_send![scr, backingScaleFactor];
            return ((fr.size.width * k).round() as usize, (fr.size.height * k).round() as usize);
        }
    }
    (1920, 1080)
}
