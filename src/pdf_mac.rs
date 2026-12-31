//! Inkboard 내장 PDF 뷰어 (macOS, `Inkboard --pdf 파일`). Windows판과 같은 조작의 가벼운 강의용 뷰어.
//! macOS 내장 PDF 엔진(CoreGraphics)으로 그리며, 판서 앱과 따로 도는 일반 앱 창이다.
//!
//! 조작: → ↓ PageDown Space 휠아래 = 다음 / ← ↑ PageUp ⌫ 휠위 = 이전
//!       Home/End = 처음/끝, 숫자 + Return = 페이지 이동, F5/F11·⌃⌘F·두 번 클릭 = 전체 화면, Esc = 전체 화면 해제
//!       ⌘O = 열기, ⌘W = 닫기, 파일을 창에 끌어다 놓아도 열림
//!
//! 판서 앱과는 설정 폴더의 `pdfview/<프로세스 번호>` 파일로만 이어진다: 창 번호, 문서 ID, 쪽, 쪽이 놓인 위치.
use crate::*;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::{mpsc, Arc, Mutex};

const CACHE_MAX: usize = 3; // 현재·다음·이전 쪽만

#[repr(C)]
#[derive(Clone, Copy)]
struct CGAffineTransform { a: f64, b: f64, c: f64, d: f64, tx: f64, ty: f64 }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPDFDocumentCreateWithURL(url: *const c_void) -> *mut c_void;
    fn CGPDFDocumentRelease(doc: *mut c_void);
    fn CGPDFDocumentGetNumberOfPages(doc: *mut c_void) -> usize;
    fn CGPDFDocumentIsUnlocked(doc: *mut c_void) -> bool;
    fn CGPDFDocumentGetPage(doc: *mut c_void, n: usize) -> *mut c_void;
    fn CGPDFPageGetBoxRect(page: *mut c_void, kind: i32) -> NSRect;
    fn CGPDFPageGetRotationAngle(page: *mut c_void) -> i32;
    fn CGPDFPageGetDrawingTransform(page: *mut c_void, kind: i32, r: NSRect, rotate: i32, keep: bool) -> CGAffineTransform;
    fn CGContextConcatCTM(ctx: *mut c_void, t: CGAffineTransform);
    fn CGContextScaleCTM(ctx: *mut c_void, sx: f64, sy: f64);
    fn CGContextDrawPDFPage(ctx: *mut c_void, page: *mut c_void);
    fn CGContextSetRGBFillColor(ctx: *mut c_void, r: f64, g: f64, b: f64, a: f64);
    fn CGContextFillRect(ctx: *mut c_void, r: NSRect);
    fn CGContextSetInterpolationQuality(ctx: *mut c_void, q: i32);
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, cs: *mut c_void, info: u32) -> *mut c_void;
    fn CGBitmapContextCreateImage(ctx: *mut c_void) -> *mut CGImage;
    fn CGContextRelease(ctx: *mut c_void);
    fn CGImageRelease(img: *mut CGImage);
    fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> *mut CGColor;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(alloc: *const c_void, buf: *const u8, len: isize, dir: bool) -> *const c_void;
    fn CFRelease(p: *const c_void);
}
extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(q: *const c_void, ctx: *mut c_void, f: extern "C" fn(*mut c_void));
}

/// 그린 쪽 (CGImage 소유)
struct Page { w: usize, h: usize, img: *mut CGImage }
unsafe impl Send for Page {}
unsafe impl Sync for Page {}
impl Drop for Page { fn drop(&mut self) { unsafe { CGImageRelease(self.img) } } }

type Key = (u32, i32, i32); // (쪽, 가용 폭, 가용 높이) 픽셀
enum Req { Open(u64, String), Render(u64, Key) }

#[derive(Default)]
struct Shared { serial: u64, cache: Vec<(Key, Arc<Page>)>, count: u32, error: Option<String> }
impl Shared {
    fn get(&mut self, k: Key) -> Option<Arc<Page>> {
        let i = self.cache.iter().position(|(kk, _)| *kk == k)?;
        let e = self.cache.remove(i);
        let p = e.1.clone();
        self.cache.push(e);
        Some(p)
    }
    fn put(&mut self, k: Key, p: Arc<Page>) {
        self.cache.retain(|(kk, _)| *kk != k);
        self.cache.push((k, p));
        while self.cache.len() > CACHE_MAX { self.cache.remove(0); }
    }
}

// ───────────────────────── 렌더링 스레드 ─────────────────────────

enum Note { Loaded, Rendered(Key) }
fn notify(serial: u64, n: Note) {
    extern "C" fn run(ctx: *mut c_void) {
        let (serial, n) = unsafe { *Box::from_raw(ctx as *mut (u64, Note)) };
        if serial != ui().serial { return; }
        unsafe {
            match n { Note::Loaded => loaded(), Note::Rendered(k) => rendered(k) }
        }
    }
    unsafe { dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q), Box::into_raw(Box::new((serial, n))) as *mut c_void, run); }
}

struct Doc(*mut c_void);
impl Drop for Doc { fn drop(&mut self) { unsafe { CGPDFDocumentRelease(self.0) } } }

fn open_doc(path: &str) -> Result<Doc, String> {
    unsafe {
        let b = path.as_bytes();
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), b.as_ptr(), b.len() as isize, false);
        if url.is_null() { return Err("파일 경로를 읽을 수 없습니다.".into()); }
        let doc = CGPDFDocumentCreateWithURL(url);
        CFRelease(url);
        if doc.is_null() { return Err(format!("PDF 파일이 아니거나 손상되었습니다. ({path})")); }
        let doc = Doc(doc);
        if !CGPDFDocumentIsUnlocked(doc.0) { return Err("암호가 걸린 PDF는 열 수 없습니다.".into()); }
        Ok(doc)
    }
}

fn render(doc: &Doc, k: Key) -> Option<Page> {
    unsafe {
        let page = CGPDFDocumentGetPage(doc.0, k.0 as usize + 1);
        if page.is_null() { return None; }
        let r = CGPDFPageGetBoxRect(page, 1); // CropBox
        let rot = CGPDFPageGetRotationAngle(page).rem_euclid(360);
        let (ew, eh) = if rot == 90 || rot == 270 { (r.size.height, r.size.width) } else { (r.size.width, r.size.height) };
        if ew <= 0.0 || eh <= 0.0 { return None; }
        let s = (k.1 as f64 / ew).min(k.2 as f64 / eh);
        let (w, h) = ((ew * s).round().max(1.0) as usize, (eh * s).round().max(1.0) as usize);
        let ctx = CGBitmapContextCreate(null_mut(), w, h, 8, 0, srgb(), 6 | (2 << 12)); // 불투명 BGRA
        if ctx.is_null() { return None; }
        CGContextSetRGBFillColor(ctx, 1.0, 1.0, 1.0, 1.0);
        CGContextFillRect(ctx, NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w as f64, h as f64)));
        CGContextSetInterpolationQuality(ctx, 3);
        CGContextScaleCTM(ctx, w as f64 / ew, h as f64 / eh);
        // 원래 크기에서는 확대가 없으므로 회전·여백 보정만 맡긴다
        let t = CGPDFPageGetDrawingTransform(page, 1, NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(ew, eh)), 0, true);
        CGContextConcatCTM(ctx, t);
        CGContextDrawPDFPage(ctx, page);
        let img = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        (!img.is_null()).then_some(Page { w, h, img })
    }
}

fn worker(rx: mpsc::Receiver<Req>, sh: Arc<Mutex<Shared>>) {
    let mut doc: Option<Doc> = None;
    let mut serial = 0;
    let mut prefetch: Vec<Key> = vec![];
    loop {
        let first = if prefetch.is_empty() {
            match rx.recv() { Ok(m) => Some(m), Err(_) => return }
        } else {
            rx.try_recv().ok()
        };
        let mut want: Option<Key> = None;
        let mut msgs: Vec<Req> = first.into_iter().collect();
        while let Ok(m) = rx.try_recv() { msgs.push(m); }
        for m in msgs {
            match m {
                Req::Open(id, p) => {
                    serial = id;
                    prefetch.clear();
                    want = None;
                    let r = open_doc(&p);
                    let mut s = sh.lock().unwrap();
                    s.serial = serial;
                    s.cache.clear();
                    match r {
                        Ok(d) => { s.count = unsafe { CGPDFDocumentGetNumberOfPages(d.0) } as u32; s.error = None; doc = Some(d); }
                        Err(e) => { s.count = 0; s.error = Some(format!("PDF를 열 수 없습니다.\n{e}")); doc = None; }
                    }
                    drop(s);
                    notify(serial, Note::Loaded);
                }
                Req::Render(id, k) => if id == serial { want = Some(k); },
            }
        }
        let Some(d) = &doc else { prefetch.clear(); continue };
        let count = sh.lock().unwrap().count;
        if let Some(k) = want {
            if sh.lock().unwrap().get(k).is_none() {
                if let Some(p) = render(d, k) { sh.lock().unwrap().put(k, Arc::new(p)); }
            }
            notify(serial, Note::Rendered(k));
            prefetch.clear();
            if k.0 >= 1 { prefetch.push((k.0 - 1, k.1, k.2)); }
            if k.0 + 1 < count { prefetch.push((k.0 + 1, k.1, k.2)); }
            continue;
        }
        if let Some(k) = prefetch.pop() {
            if sh.lock().unwrap().cache.iter().all(|(kk, _)| *kk != k) {
                if let Some(p) = render(d, k) { sh.lock().unwrap().put(k, Arc::new(p)); }
            }
        }
    }
}

// ───────────────────────── 판서 앱과 연결 ─────────────────────────

fn state_dir() -> PathBuf { config::dir().join("pdfview") }

/// 열린 뷰어들이 알린 화면 상태: (프로세스, 창 번호, 문서 ID, 쪽(1부터), 쪽 위치 x, y, 폭, 높이 — 창 왼쪽 위 기준 점 단위)
pub struct Published { pub pid: i32, pub wid: isize, pub id: usize, pub page: usize, pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

pub fn published() -> Vec<Published> {
    let Ok(dir) = std::fs::read_dir(state_dir()) else { return vec![] };
    let mut out = vec![];
    for e in dir.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        if unsafe { libc::kill(pid, 0) } != 0 { let _ = std::fs::remove_file(e.path()); continue; }
        let Ok(s) = std::fs::read_to_string(e.path()) else { continue };
        let v: Vec<&str> = s.split_whitespace().collect();
        if v.len() != 8 { continue; }
        let f = |i: usize| v[i].parse::<f64>().unwrap_or(-1.0);
        let (Ok(wid), Ok(id), Ok(page)) = (v[0].parse(), usize::from_str_radix(v[1], 16), v[2].parse()) else { continue };
        if id == 0 || page == 0 || f(5) <= 0.0 || f(6) <= 0.0 { continue; }
        out.push(Published { pid, wid, id, page, x: f(3), y: f(4), w: f(5), h: f(6) });
    }
    out
}

// ───────────────────────── 창 ─────────────────────────

struct Ui {
    win: *mut AnyObject,
    view: *mut AnyObject,
    page: *mut AnyObject,
    msg: *mut AnyObject,
    osd: *mut AnyObject,
    osd_text: *mut AnyObject,
    tx: mpsc::Sender<Req>,
    sh: Arc<Mutex<Shared>>,
    serial: u64,
    path: String,
    doc_id: usize,
    cur: u32,
    count: u32,
    /// 화면에 보이는 쪽. 쪽을 넘겨도 새 그림이 나올 때까지는 앞 쪽을 그대로 둔다
    shown: Option<(u32, Arc<Page>)>,
    digits: String,
    wheel: f64,
    swiped: bool,
    last_state: String,
    retry: bool,
}
static mut UI: Option<Ui> = None;
fn ui() -> &'static mut Ui { unsafe { (*std::ptr::addr_of_mut!(UI)).as_mut().expect("pdf ui") } }

unsafe fn backing() -> f64 { let k: f64 = msg_send![ui().win, backingScaleFactor]; k.max(1.0) }
unsafe fn bounds() -> NSRect { msg_send![ui().view, bounds] }

unsafe fn key_now() -> Key {
    let u = ui();
    let (b, k) = (bounds(), backing());
    (u.cur, ((b.size.width * k) as i32).max(1), ((b.size.height * k) as i32).max(1))
}

unsafe fn request() {
    let u = ui();
    if u.count == 0 { redraw(); return; }
    let k = key_now();
    let mut s = u.sh.lock().unwrap();
    if s.serial != u.serial { return; }
    if let Some(p) = s.get(k) { u.shown = Some((k.0, p)); }
    drop(s);
    let _ = u.tx.send(Req::Render(u.serial, k));
    redraw();
}

unsafe fn go(page: i64) {
    let u = ui();
    if u.count == 0 { return; }
    let p = page.clamp(0, u.count as i64 - 1) as u32;
    if p != u.cur { u.cur = p; request(); }
}

unsafe fn update_title() {
    let u = ui();
    let name = std::path::Path::new(&u.path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let t = if name.is_empty() { "Inkboard PDF".to_string() } else { name };
    let _: () = msg_send![u.win, setTitle: ns_str(&t)];
}

unsafe fn open_path(path: &str) {
    let u = ui();
    remember();
    let abs = std::path::absolute(path).map(|p| p.display().to_string()).unwrap_or_else(|_| path.to_string());
    // 명령줄 파일은 AppKit도 한 번 더 열어 달라고 보낸다. 열지 못했던 파일은 다시 연다
    let failed = { let s = u.sh.lock().unwrap(); s.serial == u.serial && s.error.is_some() };
    if abs == u.path && !failed { return; }
    u.serial += 1;
    u.path = abs.clone();
    u.doc_id = documents::open(null_mut(), &abs);
    u.count = 0;
    u.shown = None;
    u.cur = pages::last_page(&abs);
    update_title();
    let _ = u.tx.send(Req::Open(u.serial, abs.clone()));
    let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: ns_str(&abs)];
    let dc: *mut AnyObject = msg_send![class!(NSDocumentController), sharedDocumentController];
    let _: () = msg_send![dc, noteNewRecentDocumentURL: url];
    redraw();
}

/// 어디까지 봤는지 남긴다. 열지 못한 파일이면 앞서 남긴 쪽을 그대로 둔다
unsafe fn remember() {
    let u = ui();
    if u.count > 0 { pages::save_last_page(&u.path, u.cur); }
}

unsafe fn loaded() {
    let u = ui();
    let s = u.sh.lock().unwrap();
    if s.serial != u.serial { return; }
    u.count = s.count;
    drop(s);
    if u.cur >= u.count { u.cur = 0; }
    request();
}
unsafe fn rendered(k: Key) {
    if k != key_now() { return; }
    let u = ui();
    let mut s = u.sh.lock().unwrap();
    if s.serial != u.serial { return; }
    // 그리지 못한 쪽이면 앞 쪽을 지워 빈 화면으로 둔다
    u.shown = s.get(k).map(|p| (k.0, p));
    drop(s);
    redraw();
}

unsafe fn cg(r: f64, g: f64, b: f64, a: f64) -> *mut CGColor { CGColorCreateSRGB(r, g, b, a) }

/// 레이어 갱신: 쪽 그림(가운데 맞춤), 안내 글, 쪽 번호 입력 표시
unsafe fn redraw() {
    let u = ui();
    let b = bounds();
    let k = backing();
    let _: () = msg_send![class!(CATransaction), begin];
    let _: () = msg_send![class!(CATransaction), setDisableActions: true];
    let s = u.sh.lock().unwrap();
    let err = if s.serial == u.serial { s.error.clone() } else { None };
    drop(s);
    let mut text = String::new();
    let mut page_rect = None;
    if let Some(e) = err {
        text = e;
    } else if let Some((_, p)) = &u.shown {
        // 창 크기가 바뀌어 새 그림을 기다리는 동안엔 기존 그림을 늘려 보여 준다
        let s = (b.size.width * k / p.w as f64).min(b.size.height * k / p.h as f64);
        let (dw, dh) = (p.w as f64 * s / k, p.h as f64 * s / k);
        let r = NSRect::new(NSPoint::new(((b.size.width - dw) / 2.0).round(), ((b.size.height - dh) / 2.0).round()), NSSize::new(dw, dh));
        let _: () = msg_send![u.page, setContents: p.img as *mut AnyObject];
        let _: () = msg_send![u.page, setFrame: r];
        page_rect = Some(r);
    } else if u.path.is_empty() {
        text = "PDF 파일을 끌어다 놓거나 ⌘O로 여세요".into();
    }
    let _: () = msg_send![u.page, setHidden: page_rect.is_none()];
    let _: () = msg_send![u.msg, setString: ns_str(&text)];
    let _: () = msg_send![u.msg, setFrame: NSRect::new(NSPoint::new(40.0, b.size.height / 2.0 - 40.0), NSSize::new((b.size.width - 80.0).max(10.0), 80.0))];
    let _: () = msg_send![u.msg, setContentsScale: k];
    // 쪽 번호는 숫자를 입력해 이동할 때만
    let show_osd = u.count > 0 && !u.digits.is_empty();
    let _: () = msg_send![u.osd, setHidden: !show_osd];
    if show_osd {
        let _: () = msg_send![u.osd, setFrame: NSRect::new(NSPoint::new((b.size.width - 200.0) / 2.0, 28.0), NSSize::new(200.0, 44.0))];
        let _: () = msg_send![u.osd_text, setString: ns_str(&format!("{} ↵  / {}", u.digits, u.count))];
        let _: () = msg_send![u.osd_text, setContentsScale: k];
    }
    let _: () = msg_send![class!(CATransaction), commit];
    publish(page_rect);
}

/// 판서 앱에 지금 보이는 쪽의 위치를 알린다 (창 왼쪽 위 기준, 점)
unsafe fn publish(page: Option<NSRect>) {
    let u = ui();
    let file = state_dir().join(std::process::id().to_string());
    let state = match (page, &u.shown) {
        (Some(r), Some((shown, _))) if u.count > 0 && !u.path.is_empty() => {
            let wr: NSRect = msg_send![u.view, convertRect: r, toView: null_mut::<AnyObject>()];
            let fr: NSRect = msg_send![u.win, frame];
            let wid: isize = msg_send![u.win, windowNumber];
            format!("{} {:x} {} {:.2} {:.2} {:.2} {:.2} {}", wid, u.doc_id, shown + 1, wr.origin.x,
                fr.size.height - wr.origin.y - wr.size.height, wr.size.width, wr.size.height, std::process::id())
        }
        _ => String::new(),
    };
    if state == u.last_state { return; }
    if !state.is_empty() {
        let _ = std::fs::create_dir_all(state_dir());
        let tmp = file.with_extension("tmp");
        if std::fs::write(&tmp, &state).and_then(|_| std::fs::rename(&tmp, &file)).is_ok() {
            u.last_state = state;
            return;
        }
        let _ = std::fs::remove_file(tmp);
    }
    // 폴더에 쓸 수 없어도 기존 파일을 비울 수 있으면 옛 쪽과의 연결을 끊는다.
    if std::fs::remove_file(&file).or_else(|e| {
        use std::os::unix::fs::OpenOptionsExt;
        if e.kind() == std::io::ErrorKind::NotFound { return Ok(()); }
        std::fs::OpenOptions::new().write(true).truncate(true).custom_flags(libc::O_NOFOLLOW).open(&file).map(|_| ())
    }).is_ok() {
        u.last_state.clear();
        if state.is_empty() { return; }
    }
    if !u.retry {
        u.retry = true;
        let block = block2::RcBlock::new(|_t: *mut AnyObject| {
            if ui().retry { ui().retry = false; redraw(); }
        });
        let _: *mut AnyObject = msg_send![class!(NSTimer), scheduledTimerWithTimeInterval: 0.5f64, repeats: false, block: &*block];
    }
}

unsafe fn cleanup() {
    remember();
    ui().serial += 1;
    publish(None);
    ui().retry = false;
}

#[link(name = "UniformTypeIdentifiers", kind = "framework")]
extern "C" {}

unsafe fn open_dialog() {
    let panel: *mut AnyObject = msg_send![class!(NSOpenPanel), openPanel];
    let pdf: *mut AnyObject = msg_send![class!(UTType), typeWithIdentifier: ns_str("com.adobe.pdf")];
    let types: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: pdf];
    let _: () = msg_send![panel, setAllowedContentTypes: types];
    let _: () = msg_send![panel, setAllowsMultipleSelection: false];
    let r: isize = msg_send![panel, runModal];
    if r == 1 {
        let url: *mut AnyObject = msg_send![panel, URL];
        let p: *mut AnyObject = msg_send![url, path];
        open_path(&from_ns(p));
    }
}

unsafe fn toggle_full() {
    let _: () = msg_send![ui().win, toggleFullScreen: null_mut::<AnyObject>()];
}
unsafe fn is_full() -> bool {
    let m: usize = msg_send![ui().win, styleMask];
    m & (1 << 14) != 0
}

// ── 뷰: 키·휠·두 번 클릭·끌어 놓기 ──
unsafe extern "C-unwind" fn v_key(_: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let u = ui();
    let code: u16 = msg_send![ev, keyCode];
    let vk = vk_from_mac(code);
    match vk {
        VK_RIGHT | VK_DOWN | VK_NEXT | VK_SPACE => go(u.cur as i64 + 1),
        VK_LEFT | VK_UP | VK_PRIOR => go(u.cur as i64 - 1),
        VK_BACK => { if u.digits.pop().is_some() { redraw(); } else { go(u.cur as i64 - 1) } }
        VK_HOME => go(0),
        VK_END => go(u.count as i64 - 1),
        VK_F5 | VK_F11 => toggle_full(),
        VK_ESCAPE => {
            if !u.digits.is_empty() { u.digits.clear(); redraw(); } else if is_full() { toggle_full(); }
        }
        VK_RETURN => {
            if let Ok(n) = u.digits.parse::<i64>() { go(n - 1); }
            u.digits.clear();
            redraw();
        }
        0x30..=0x39 | 0x60..=0x69 => {
            let d = if vk >= 0x60 { vk - 0x60 } else { vk - 0x30 };
            if u.digits.len() < 5 { u.digits.push((b'0' + d as u8) as char); }
            redraw();
        }
        _ => {}
    }
}
unsafe extern "C-unwind" fn v_scroll(_: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let u = ui();
    let dy: f64 = msg_send![ev, scrollingDeltaY];
    let precise: bool = msg_send![ev, hasPreciseScrollingDeltas];
    if precise {
        // 트랙패드: 관성 스크롤은 무시하고, 한 번 쓸 때 한 쪽
        let momentum: usize = msg_send![ev, momentumPhase];
        let phase: usize = msg_send![ev, phase];
        if momentum != 0 { return; }
        if phase == 1 { u.wheel = 0.0; u.swiped = false; } // 손가락이 닿음
        if u.swiped { return; }
        u.wheel += dy;
        let step = if u.wheel >= 60.0 { -1 } else if u.wheel <= -60.0 { 1 } else { 0 };
        if step != 0 {
            u.wheel = 0.0;
            u.swiped = phase != 0; // 단계 정보가 없는 장치는 계속 넘긴다
            go(u.cur as i64 + step);
        }
    } else if dy > 0.0 {
        go(u.cur as i64 - 1);
    } else if dy < 0.0 {
        go(u.cur as i64 + 1);
    }
}
unsafe extern "C-unwind" fn v_down(_: *mut AnyObject, _: Sel, ev: *mut AnyObject) {
    let n: isize = msg_send![ev, clickCount];
    if n == 2 { toggle_full(); }
}
unsafe extern "C-unwind" fn v_open(_: *mut AnyObject, _: Sel, _: *mut AnyObject) { open_dialog(); }
unsafe extern "C-unwind" fn v_yes(_: *mut AnyObject, _: Sel) -> Bool { Bool::YES }
unsafe extern "C-unwind" fn v_drag_enter(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> usize { 1 } // 복사
unsafe extern "C-unwind" fn v_drop(_: *mut AnyObject, _: Sel, info: *mut AnyObject) -> Bool {
    let pb: *mut AnyObject = msg_send![info, draggingPasteboard];
    let classes: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: class!(NSURL)];
    let urls: *mut AnyObject = msg_send![pb, readObjectsForClasses: classes, options: null_mut::<AnyObject>()];
    if urls.is_null() { return Bool::NO; }
    let n: usize = msg_send![urls, count];
    if n == 0 { return Bool::NO; }
    let url: *mut AnyObject = msg_send![urls, objectAtIndex: 0usize];
    let p: *mut AnyObject = msg_send![url, path];
    open_path(&from_ns(p));
    Bool::YES
}
unsafe fn view_class() -> &'static AnyClass {
    let mut b = ClassBuilder::new(c"InkboardPdfView", class!(NSView)).expect("InkboardPdfView");
    type E = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
    for (s, f) in [
        (sel!(keyDown:), v_key as E), (sel!(scrollWheel:), v_scroll as E), (sel!(mouseDown:), v_down as E),
        (sel!(openDocument:), v_open as E),
    ] { b.add_method(s, f); }
    b.add_method(sel!(acceptsFirstResponder), v_yes as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
    b.add_method(sel!(draggingEntered:), v_drag_enter as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize);
    b.add_method(sel!(performDragOperation:), v_drop as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool);
    b.register()
}

// ── 앱·창 위임: 크기 변경, 닫힘, 종료 ──
unsafe extern "C-unwind" fn d_resize(_: *mut AnyObject, _: Sel, _: *mut AnyObject) { request(); }
unsafe extern "C-unwind" fn d_close(_: *mut AnyObject, _: Sel, _: *mut AnyObject) { cleanup(); }
unsafe extern "C-unwind" fn d_last(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> Bool { Bool::YES }
unsafe extern "C-unwind" fn d_open_file(_: *mut AnyObject, _: Sel, _: *mut AnyObject, file: *mut AnyObject) -> Bool {
    // AppKit은 명령줄 인자(--at 좌표 포함)도 파일로 넘기므로 PDF 파일만 받는다
    let p = from_ns(file);
    let ok = p.to_lowercase().ends_with(".pdf") && std::path::Path::new(&p).is_file();
    if ok { open_path(&p); }
    Bool::new(ok)
}
unsafe fn delegate() -> *mut AnyObject {
    let mut b = ClassBuilder::new(c"InkboardPdfDelegate", class!(NSObject)).expect("InkboardPdfDelegate");
    type E = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
    for (s, f) in [
        (sel!(windowDidResize:), d_resize as E), (sel!(windowDidChangeBackingProperties:), d_resize as E),
        (sel!(windowWillClose:), d_close as E), (sel!(applicationWillTerminate:), d_close as E),
    ] { b.add_method(s, f); }
    b.add_method(sel!(applicationShouldTerminateAfterLastWindowClosed:), d_last as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool);
    b.add_method(sel!(application:openFile:), d_open_file as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject) -> Bool);
    let c: &AnyClass = b.register();
    msg_send![c, new]
}

unsafe fn menu_item(menu: *mut AnyObject, title: &str, action: Sel, key: &str, mods: usize) {
    let it: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
    let it: *mut AnyObject = msg_send![it, initWithTitle: ns_str(title), action: action, keyEquivalent: ns_str(key)];
    if mods != 0 { let _: () = msg_send![it, setKeyEquivalentModifierMask: mods]; }
    let _: () = msg_send![menu, addItem: it];
}
unsafe fn submenu(bar: *mut AnyObject, title: &str) -> *mut AnyObject {
    let top: *mut AnyObject = msg_send![class!(NSMenuItem), new];
    let m: *mut AnyObject = msg_send![class!(NSMenu), alloc];
    let m: *mut AnyObject = msg_send![m, initWithTitle: ns_str(title)];
    let _: () = msg_send![top, setSubmenu: m];
    let _: () = msg_send![bar, addItem: top];
    m
}
unsafe fn build_menu(app: *mut AnyObject) {
    let bar: *mut AnyObject = msg_send![class!(NSMenu), new];
    let m = submenu(bar, "Inkboard PDF");
    menu_item(m, "Inkboard PDF 가리기", sel!(hide:), "h", 0);
    menu_item(m, "Inkboard PDF 종료", sel!(terminate:), "q", 0);
    let f = submenu(bar, "파일");
    menu_item(f, "열기…", sel!(openDocument:), "o", 0);
    menu_item(f, "닫기", sel!(performClose:), "w", 0);
    let v = submenu(bar, "보기");
    menu_item(v, "전체 화면", sel!(toggleFullScreen:), "f", (1 << 18) | (1 << 20));
    let w = submenu(bar, "윈도우");
    menu_item(w, "최소화", sel!(performMiniaturize:), "m", 0);
    let _: () = msg_send![app, setMainMenu: bar];
    let _: () = msg_send![app, setWindowsMenu: w];
}

unsafe fn text_layer(size: f64, gray: f64) -> *mut AnyObject {
    let t: *mut AnyObject = msg_send![class!(CATextLayer), layer];
    let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: size];
    let _: () = msg_send![t, setFont: font as *const c_void];
    let _: () = msg_send![t, setFontSize: size];
    let _: () = msg_send![t, setForegroundColor: cg(gray, gray, gray, 1.0)];
    let _: () = msg_send![t, setAlignmentMode: ns_str("center")];
    let _: () = msg_send![t, setWrapped: true];
    t
}

/// 뷰어 실행. `at`은 띄울 모니터 안의 한 점(픽셀)
pub fn run(file: Option<String>, at: Option<(i32, i32)>) {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: bool = msg_send![app, setActivationPolicy: 0isize]; // 일반 앱 (Dock·⌘Tab)
        refresh_screens();
        build_menu(app);
        let dlg = delegate();
        let _: () = msg_send![app, setDelegate: dlg];

        // 판서 모니터의 작업 영역을 꽉 채운 창 (⌃⌘F: 전체 화면)
        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        let n: usize = msg_send![screens, count];
        let mut target: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        if let Some((x, y)) = at {
            let p = ns_rect(RECT { left: x, top: y, right: x + 1, bottom: y + 1 }).origin;
            for i in 0..n {
                let s: *mut AnyObject = msg_send![screens, objectAtIndex: i];
                let f: NSRect = msg_send![s, frame];
                if p.x >= f.origin.x && p.x < f.origin.x + f.size.width && p.y >= f.origin.y - 1.0 && p.y < f.origin.y + f.size.height {
                    target = s;
                }
            }
        }
        let frame: NSRect = if target.is_null() { NSRect::new(NSPoint::new(100.0, 100.0), NSSize::new(1280.0, 800.0)) } else { msg_send![target, visibleFrame] };
        let win: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let win: *mut AnyObject = msg_send![win, initWithContentRect: frame, styleMask: (1usize | 2 | 4 | 8), backing: 2usize, defer: false];
        let _: () = msg_send![win, setFrame: frame, display: false];
        let _: () = msg_send![win, setCollectionBehavior: 128usize]; // 전체 화면 가능
        // 제목줄도 어둡게
        let dark: *mut AnyObject = msg_send![class!(NSAppearance), appearanceNamed: ns_str("NSAppearanceNameDarkAqua")];
        let _: () = msg_send![win, setAppearance: dark];
        let _: () = msg_send![win, setReleasedWhenClosed: false];
        let _: () = msg_send![win, setDelegate: dlg];
        let _: () = msg_send![win, setMinSize: NSSize::new(320.0, 240.0)];
        let bg = ns_color(0x00201d1c, 1.0);
        let _: () = msg_send![win, setBackgroundColor: bg];

        let view: *mut AnyObject = msg_send![view_class(), alloc];
        let view: *mut AnyObject = msg_send![view, initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), frame.size)];
        let _: () = msg_send![view, setWantsLayer: true];
        let root: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![root, setBackgroundColor: cg(0x1c as f64 / 255.0, 0x1d as f64 / 255.0, 0x20 as f64 / 255.0, 1.0)];
        let page: *mut AnyObject = msg_send![class!(CALayer), layer];
        let _: () = msg_send![page, setMagnificationFilter: ns_str("linear")];
        let _: () = msg_send![page, setMinificationFilter: ns_str("trilinear")];
        let _: () = msg_send![root, addSublayer: page];
        let msg = text_layer(17.0, 0.63);
        let _: () = msg_send![root, addSublayer: msg];
        let osd: *mut AnyObject = msg_send![class!(CALayer), layer];
        let _: () = msg_send![osd, setBackgroundColor: cg(0.19, 0.19, 0.19, 1.0)];
        let _: () = msg_send![osd, setCornerRadius: 12.0f64];
        let _: () = msg_send![osd, setHidden: true];
        let osd_text = text_layer(17.0, 1.0);
        let _: () = msg_send![osd_text, setFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(200.0, 33.0))];
        let _: () = msg_send![osd, addSublayer: osd_text];
        let _: () = msg_send![root, addSublayer: osd];
        let types: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: ns_str("public.file-url")];
        let _: () = msg_send![view, registerForDraggedTypes: types];
        let _: () = msg_send![view, setAutoresizingMask: (2usize | 16)];
        let _: () = msg_send![win, setContentView: view];
        let _: Bool = msg_send![win, makeFirstResponder: view];

        let (tx, rx) = mpsc::channel();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let sh2 = sh.clone();
        std::thread::spawn(move || worker(rx, sh2));
        UI = Some(Ui {
            win, view, page, msg, osd, osd_text, tx, sh, path: String::new(), doc_id: 0, cur: 0, count: 0,
            shown: None, digits: String::new(), wheel: 0.0, swiped: false, last_state: String::new(), serial: 0, retry: false,
        });
        if let Some(p) = file { open_path(&p); }
        update_title();
        redraw();
        let _: () = msg_send![win, makeKeyAndOrderFront: null_mut::<AnyObject>()];
        crate::mac::activate_app();
        let _: () = msg_send![app, run];
    }
}

