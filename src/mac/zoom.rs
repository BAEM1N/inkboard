//! 돋보기·전체 화면 확대와 화면 공유 (macOS): ScreenCaptureKit으로 판서 모니터를 계속 받아
//! 필요한 부분만 잘라 클릭이 통과하는 창에 확대해 올린다. 툴바·패널·확대 창 자신은 캡처에서 뺀다.
use super::types::*;
use super::win::*;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize};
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
    /// 받고 있는 디스플레이. 0이면 멈춘 상태
    display: u32,
    exclude: Vec<isize>,
    session: u64,
}
const NEW: State = State { stream: null_mut(), buffer: null_mut(), generation: 0, shown: None, display: 0, exclude: vec![], session: 0 };
static mut ST: [State; 2] = [NEW; 2];
/// 확대에 쓰는 화면과 공유에 쓰는 화면
const ZOOM: usize = 0;
const SHARE: usize = 1;
fn st(k: usize) -> &'static mut State { unsafe { &mut (*std::ptr::addr_of_mut!(ST))[k] } }

/// 화면 기록 권한이 이미 있는지 (묻지 않음)
pub fn screen_access_granted() -> bool { unsafe { CGPreflightScreenCaptureAccess() } }

/// 화면 기록 권한. 없으면 시스템에 요청(설정 안내)하고 false
pub fn screen_access() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() || { CGRequestScreenCaptureAccess(); false } }
}

/// 판서 모니터(픽셀 좌표) 캡처를 시작한다. 이미 그 화면을 받고 있으면 그대로 둔다. 첫 화면은 조금 뒤에 온다.
/// Inkboard 창은 모두 빼고(확대 창이 자기 자신을 다시 확대하지 않게), include 창(판서 레이어)만 넣는다
pub unsafe fn zoom_start(monitor: RECT, include: &[HWND]) -> bool {
    let keep = include.iter().filter_map(|&h| win(h).filter(|w| !w.ns.is_null()).map(|w| { let n: isize = msg_send![w.ns, windowNumber]; n })).collect();
    screen_access() && start(ZOOM, monitor, keep)
}

unsafe fn start(k: usize, monitor: RECT, keep: Vec<isize>) -> bool {
    let Some(display) = display_id(monitor) else { return false };
    if st(k).display == display { return true; }
    stop(k);
    let s = st(k);
    s.session += 1;
    s.display = display;
    s.exclude = keep;
    let session = s.session;
    let block = block2::RcBlock::new(move |content: *mut AnyObject, err: *mut AnyObject| {
        if content.is_null() || !err.is_null() { return start_failed(k, session); }
        let _: *mut AnyObject = msg_send![content, retain];
        let ctx = Box::into_raw(Box::new((k, session, content)));
        dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), ctx as *mut c_void, got_content);
    });
    let _: () = msg_send![class!(SCShareableContent), getShareableContentExcludingDesktopWindows: false,
        onScreenWindowsOnly: false, completionHandler: &*block];
    true
}

fn start_failed(k: usize, session: u64) {
    extern "C" fn failed(ctx: *mut c_void) {
        unsafe {
            let (k, session) = *Box::from_raw(ctx as *mut (usize, u64));
            if session == st(k).session { stop(k); }
        }
    }
    unsafe { dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), Box::into_raw(Box::new((k, session))) as _, failed); }
}

/// 화면 받기를 시작하지 못했는지
pub unsafe fn zoom_failed() -> bool { st(ZOOM).display == 0 }

extern "C" fn got_content(ctx: *mut c_void) {
    unsafe {
        let (k, session, content) = *Box::from_raw(ctx as *mut (usize, u64, *mut AnyObject));
        let s = st(k);
        if session == s.session && s.stream.is_null() && !start_stream(k, content) { stop(k); }
        let _: () = msg_send![content, release];
    }
}

unsafe fn start_stream(k: usize, content: *mut AnyObject) -> bool {
    let s = st(k);
    let displays: *mut AnyObject = msg_send![content, displays];
    let n: usize = msg_send![displays, count];
    let mut display: *mut AnyObject = null_mut();
    for i in 0..n {
        let d: *mut AnyObject = msg_send![displays, objectAtIndex: i];
        let id: u32 = msg_send![d, displayID];
        if id == s.display { display = d; }
    }
    if display.is_null() { return false; }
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
        // 공유할 때는 우리 창도 모두 보인다
        if p == pid && k == ZOOM { let _: () = msg_send![me, addObject: app]; }
    }
    let filter: *mut AnyObject = msg_send![class!(SCContentFilter), alloc];
    let filter: *mut AnyObject = msg_send![filter, initWithDisplay: display, excludingApplications: me, exceptingWindows: keep];
    let (pw, ph) = native_size(s.display);
    let cfg: *mut AnyObject = msg_send![class!(SCStreamConfiguration), new];
    let _: () = msg_send![cfg, setWidth: pw];
    let _: () = msg_send![cfg, setHeight: ph];
    let _: () = msg_send![cfg, setPixelFormat: 0x42475241u32]; // 'BGRA'
    let _: () = msg_send![cfg, setShowsCursor: k == SHARE];
    let _: () = msg_send![cfg, setQueueDepth: 4isize];
    let stream: *mut AnyObject = msg_send![class!(SCStream), alloc];
    let stream: *mut AnyObject = msg_send![stream, initWithFilter: filter, configuration: cfg, delegate: null_mut::<AnyObject>()];
    let _: () = msg_send![filter, release];
    let _: () = msg_send![cfg, release];
    if stream.is_null() { return false; }
    let mut err: *mut AnyObject = null_mut();
    let q = std::ptr::addr_of!(_dispatch_main_q) as *mut AnyObject;
    let ok: bool = msg_send![stream, addStreamOutput: output(), type: 0isize, sampleHandlerQueue: q, error: &mut err];
    if !ok { let _: () = msg_send![stream, release]; return false; }
    let session = s.session;
    let done = block2::RcBlock::new(move |err: *mut AnyObject| {
        if !err.is_null() { start_failed(k, session); }
    });
    s.stream = stream;
    let _: () = msg_send![stream, startCaptureWithCompletionHandler: &*done];
    true
}

pub unsafe fn zoom_stop() { stop(ZOOM); }

/// 공유할 화면을 받기 시작한다. 마우스 커서와 우리 창도 담긴다
pub unsafe fn screen_start(monitor: RECT) -> bool { start(SHARE, monitor, vec![]) }
pub unsafe fn screen_stop() { if st(SHARE).display != 0 { stop(SHARE); } }

/// 새로 받은 화면이 있으면 폭, 높이, BGRA
pub unsafe fn screen_frame() -> Option<(usize, usize, Vec<u8>)> {
    let s = st(SHARE);
    if s.buffer.is_null() || CVPixelBufferLockBaseAddress(s.buffer, 1) != 0 { return None; }
    let (w, h, bpr, base) = (CVPixelBufferGetWidth(s.buffer), CVPixelBufferGetHeight(s.buffer), CVPixelBufferGetBytesPerRow(s.buffer), CVPixelBufferGetBaseAddress(s.buffer));
    let mut data = Vec::with_capacity(w * h * 4);
    if !base.is_null() { for y in 0..h { data.extend_from_slice(std::slice::from_raw_parts(base.add(y * bpr), w * 4)); } }
    CVPixelBufferUnlockBaseAddress(s.buffer, 1);
    CVPixelBufferRelease(s.buffer);
    s.buffer = null_mut();
    (data.len() == w * h * 4 && w > 0).then_some((w, h, data))
}

unsafe fn stop(k: usize) {
    let s = st(k);
    s.session += 1;
    if !s.stream.is_null() {
        let done = block2::RcBlock::new(|_e: *mut AnyObject| {});
        let _: () = msg_send![s.stream, stopCaptureWithCompletionHandler: &*done];
        let _: () = msg_send![s.stream, release];
        s.stream = null_mut();
    }
    if !s.buffer.is_null() { CVPixelBufferRelease(s.buffer); s.buffer = null_mut(); }
    s.display = 0;
    s.shown = None;
}

/// 확대 창을 감췄다가 다시 보일 때. 화면이 그대로여도 그림을 다시 내준다
pub unsafe fn zoom_refresh() { st(ZOOM).shown = None; }

unsafe extern "C-unwind" fn on_sample(_: *mut AnyObject, _: Sel, stream: *mut AnyObject, sb: *mut c_void, kind: isize) {
    if kind != 0 || sb.is_null() { return; }
    let pb = CMSampleBufferGetImageBuffer(sb);
    if pb.is_null() { return; }
    let Some(s) = [ZOOM, SHARE].map(st).into_iter().find(|s| s.stream == stream) else { return };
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

/// 커서 기준으로 원본을 잘라 낸다. 정수 픽셀로 넓힌 만큼 그림도 창 밖까지 그린다.
pub unsafe fn zoom_crop(win: RECT, monitor: RECT, p: POINT, z: f32) -> Option<(Option<*mut CGImage>, NSRect)> {
    let s = st(ZOOM);
    if s.buffer.is_null() { return None; }
    let pb = s.buffer;
    let axis = |start, end, cursor: i32, origin: i32, size: i32, pixels: usize| {
        let k = pixels as f64 / size as f64;
        let at = |v: i32| ((cursor - origin) as f64 + (v - cursor) as f64 / z as f64) * k;
        let a = at(start);
        let (l, r) = (a.floor() as i32, at(end).ceil().min(pixels as f64) as i32);
        let step = z as f64 / k / scale();
        (l, r, (l as f64 - a) * step, (r - l) as f64 * step)
    };
    let (left, right, x, width) = axis(win.left, win.right, p.x, monitor.left, monitor.right - monitor.left, CVPixelBufferGetWidth(pb));
    let (top, bottom, y, height) = axis(win.top, win.bottom, p.y, monitor.top, monitor.bottom - monitor.top, CVPixelBufferGetHeight(pb));
    let src = RECT { left, top, right, bottom };
    let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
    if s.shown == Some((s.generation, src)) { return Some((None, frame)); }
    if CVPixelBufferLockBaseAddress(pb, 1) != 0 { return None; }
    let bpr = CVPixelBufferGetBytesPerRow(pb);
    let base = CVPixelBufferGetBaseAddress(pb);
    let (w, h) = ((right - left) as usize, (bottom - top) as usize);
    let mut img = null_mut();
    if !base.is_null() && w > 0 && h > 0 {
        let mut data = vec![0u8; w * h * 4].into_boxed_slice();
        for y in 0..h {
            let row = base.add((top as usize + y) * bpr + left as usize * 4);
            std::ptr::copy_nonoverlapping(row, data.as_mut_ptr().add(y * w * 4), w * 4);
        }
        let len = data.len();
        let ptr = Box::into_raw(data) as *mut u8;
        let prov = CGDataProviderCreateWithData(null_mut(), ptr as *const c_void, len, Some(free_data));
        img = CGImageCreate(w, h, 8, 32, w * 4, srgb(), 6 | (2 << 12), prov, std::ptr::null(), true, 0);
        CGDataProviderRelease(prov);
    }
    CVPixelBufferUnlockBaseAddress(pb, 1);
    if img.is_null() { return None; }
    s.shown = Some((s.generation, src));
    Some((Some(img), frame))
}
extern "C" fn free_data(_: *mut c_void, data: *const c_void, len: usize) {
    unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(data as *mut u8, len))); }
}

/// 픽셀 좌표 모니터 → CGDirectDisplayID
pub unsafe fn display_id(monitor: RECT) -> Option<u32> {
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
