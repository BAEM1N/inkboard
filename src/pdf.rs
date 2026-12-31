//! Inkboard 내장 PDF 뷰어 (Inkboard.exe --pdf 파일). 강의용 가벼운 뷰어.
//! Windows 내장 PDF 엔진(Windows.Data.Pdf)으로 렌더링하므로 별도 DLL이 필요 없다.
//!
//! 조작: → ↓ PageDown Space 휠아래 = 다음 / ← ↑ PageUp Backspace 휠위 = 이전
//!       Home/End = 처음/끝, 숫자 + Enter = 페이지 이동, F5/F11 = 전체화면, Esc = 전체화면 해제
//!       Ctrl+O = 열기, 파일을 창에 끌어다 놓아도 열림
use crate::*;
use std::sync::{mpsc, Arc, Mutex};
use windows_sys::Win32::{Graphics::Dwm::*, UI::Shell::*};

const WM_RENDERED: u32 = WM_APP + 1;
const WM_LOADED: u32 = WM_APP + 2;
const BG: u32 = 0x00231e1c; // 0x00BBGGRR
const CACHE_MAX: usize = 3; // 현재·다음·이전 페이지만 (메모리 절약)
/// 이만큼 그릴 때마다 문서를 다시 연다. PDF 엔진이 페이지마다 내부 캐시를 계속 쌓기 때문이다
const REOPEN: u32 = 12;

/// 렌더된 페이지 (위에서 아래로, BGRA)
struct Page { w: i32, h: i32, bgra: Vec<u8> }

type Key = (u32, i32, i32); // (페이지, 가용 폭, 가용 높이)
type Stamp = Option<(u64, std::time::SystemTime)>;

enum Req { Open(u32, String), Render(u32, Key) }

#[derive(Default)]
struct Shared {
    gen: u32,
    stamp: Stamp,
    cache: Vec<(Key, Arc<Page>)>,
    count: u32,
    error: Option<String>,
}

impl Shared {
    fn reset(&mut self) -> u32 {
        *self = Self { gen: self.gen + 1, ..Self::default() };
        self.gen
    }
    fn current(&mut self, gen: u32) -> Option<&mut Self> {
        (self.gen == gen).then_some(self)
    }
    fn loaded(&mut self, count: u32, stamp: Stamp) {
        // 같은 판본인지 모를 때도 앞서 그린 쪽을 버린다
        if self.count > 0 && (stamp.is_none() || self.stamp != stamp || self.count != count) { self.reset(); }
        self.count = count;
        self.stamp = stamp;
    }
    fn get(&mut self, k: Key) -> Option<Arc<Page>> {
        let i = self.cache.iter().position(|(kk, _)| *kk == k)?;
        let e = self.cache.remove(i);
        let p = e.1.clone();
        self.cache.push(e); // 최근 사용으로
        Some(p)
    }
    fn put(&mut self, gen: u32, k: Key, p: Arc<Page>) {
        if self.gen != gen { return; }
        self.cache.retain(|(kk, _)| *kk != k);
        self.cache.push((k, p));
        while self.cache.len() > CACHE_MAX { self.cache.remove(0); }
    }
}

struct Ui {
    hwnd: HWND,
    tx: mpsc::Sender<Req>,
    sh: Arc<Mutex<Shared>>,
    gen: u32,
    path: String,
    doc_id: usize,
    cur: u32,
    count: u32,
    /// 화면에 보이는 쪽. 쪽을 넘겨도 새 그림이 나올 때까지는 앞 쪽을 그대로 둔다
    shown: Option<(u32, Arc<Page>)>,
    /// 지금 쪽을 그리지 못했다
    failed: bool,
    full: bool,
    saved_place: WINDOWPLACEMENT,
    digits: String,
    wheel: i32,
}

impl Ui {
    fn loaded(&mut self, prev: u32, gen: u32) -> bool {
        let s = self.sh.lock().unwrap();
        if self.gen != prev || s.gen != gen { return false; }
        self.count = s.count;
        if prev != gen {
            // 보던 파일이 바뀌었다. 새 그림이 나올 때까지 보던 그림을 그대로 둔다
            self.gen = gen;
            self.cur = self.cur.min(s.count.saturating_sub(1));
        } else if self.cur >= s.count { self.cur = 0; }
        self.failed = false;
        true
    }
    fn rendered(&mut self, gen: u32, k: Key) -> bool {
        if self.gen != gen { return false; }
        let mut sh = self.sh.lock().unwrap();
        let Some(s) = sh.current(gen) else { return false };
        self.shown = s.get(k).map(|p| (k.0, p));
        self.failed = self.shown.is_none();
        true
    }
}

static mut UI: *mut Ui = null_mut();
fn ui() -> &'static mut Ui { unsafe { &mut *UI } }

// ───────────────────────── 렌더링 스레드 ─────────────────────────

fn worker(rx: mpsc::Receiver<Req>, sh: Arc<Mutex<Shared>>, hwnd: isize) {
    use windows::Data::Pdf::PdfDocument;
    unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    let mut doc: Option<PdfDocument> = None;
    let mut doc_path = String::new();
    let mut gen = 0;
    let mut rendered = 0u32;
    let mut prefetch: Vec<Key> = vec![];
    loop {
        // 할 일이 없으면 요청을 기다리고, 미리 읽을 페이지가 있으면 기다리지 않는다
        let first = if prefetch.is_empty() {
            match rx.recv() { Ok(m) => Some(m), Err(_) => return }
        } else {
            rx.try_recv().ok()
        };
        let mut opening = false;
        let mut want: Option<Key> = None;
        let mut msgs: Vec<Req> = first.into_iter().collect();
        while let Ok(m) = rx.try_recv() { msgs.push(m); }
        for m in msgs {
            match m {
                Req::Open(n, p) => { opening = true; doc_path = p; gen = n; }
                Req::Render(n, k) => if n == gen { want = Some(k); } // 가장 마지막 요청만 처리
            }
        }
        if opening || rendered >= REOPEN {
            rendered = 0;
            let r = open_doc(&doc_path);
            if opening || r.is_ok() { doc = None; }
            let mut sh = sh.lock().unwrap();
            let Some(s) = sh.current(gen) else { prefetch.clear(); continue };
            match r {
                Ok((d, count, stamp)) => { s.loaded(count, stamp); doc = Some(d); }
                Err(e) if opening => s.error = Some(format!("PDF를 열 수 없습니다.\n{}", e.message())),
                Err(_) => {} // 다시 열 수 없으면 열려 있는 문서를 계속 쓴다
            }
            let prev = gen;
            gen = s.gen;
            drop(sh);
            if !opening { trim(); }
            if opening || prev != gen {
                // 창에서 새 쪽 수에 맞춰 다시 요청한다
                prefetch.clear();
                unsafe { PostMessageW(hwnd as HWND, WM_LOADED, prev as usize, gen as isize); }
                continue;
            }
        }
        let Some(d) = &doc else { prefetch.clear(); continue };
        let count = sh.lock().unwrap().count;
        if let Some(k) = want {
            let ready = sh.lock().unwrap().get(k).is_some() || draw(d, gen, k, &sh, &mut rendered);
            unsafe { PostMessageW(hwnd as HWND, WM_RENDERED, (gen as usize) << 32 | k.0 as usize, (k.1 as isize) << 32 | k.2 as isize); }
            // 다음 페이지를 먼저, 그다음 이전 페이지를 미리 렌더
            prefetch.clear();
            if !ready { continue; }
            if k.0 >= 1 { prefetch.push((k.0 - 1, k.1, k.2)); }
            if k.0 + 1 < count { prefetch.push((k.0 + 1, k.1, k.2)); }
            continue;
        }
        if prefetch.is_empty() { trim(); }
        if let Some(k) = prefetch.pop() {
            if sh.lock().unwrap().cache.iter().all(|(kk, _)| *kk != k) { draw(d, gen, k, &sh, &mut rendered); }
            if prefetch.is_empty() { trim(); }
        }
    }
}

/// 한 쪽을 그려 둔다. 그리지 못하면 false. 다음 요청 때는 문서를 다시 열고 그린다
fn draw(doc: &windows::Data::Pdf::PdfDocument, gen: u32, k: Key, sh: &Mutex<Shared>, rendered: &mut u32) -> bool {
    let Some(page) = render(doc, k).filter(|_| !smoke::bad_page(k.0)) else { *rendered = REOPEN; return false };
    *rendered += 1;
    sh.lock().unwrap().put(gen, k, Arc::new(page));
    true
}

/// 할 일이 끝나면 쓰지 않는 메모리를 운영체제에 돌려준다
fn trim() {
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        HeapCompact(GetProcessHeap(), 0);
        SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
    }
}

fn stamp(path: &str) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

fn open_doc(path: &str) -> windows::core::Result<(windows::Data::Pdf::PdfDocument, u32, Stamp)> {
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;
    let before = stamp(path);
    let file = StorageFile::GetFileFromPathAsync(&windows::core::HSTRING::from(path))?.join()?;
    let d = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let count = d.PageCount()?;
    Ok((d, count, before.filter(|_| before == stamp(path))))
}

fn render(doc: &windows::Data::Pdf::PdfDocument, k: Key) -> Option<Page> {
    use windows::Data::Pdf::PdfPageRenderOptions;
    use windows::Graphics::Imaging::BitmapEncoder;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    let r = (|| -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(k.0)?;
        let sz = page.Size()?;
        let s = (k.1 as f32 / sz.Width).min(k.2 as f32 / sz.Height);
        let (w, h) = ((sz.Width * s).round().max(1.0) as u32, (sz.Height * s).round().max(1.0) as u32);
        let opt = PdfPageRenderOptions::new()?;
        opt.SetDestinationWidth(w)?;
        opt.SetDestinationHeight(h)?;
        opt.SetBitmapEncoderId(BitmapEncoder::BmpEncoderId()?)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &opt)?.join()?;
        let n = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(n)?.join()?;
        let mut buf = vec![0u8; n as usize];
        reader.ReadBytes(&mut buf)?;
        // 엔진이 잡고 있는 페이지/스트림 자원을 바로 해제
        let _ = reader.Close();
        let _ = stream.Close();
        let _ = page.Close();
        Ok(buf)
    })();
    decode_bmp(&r.ok()?)
}

fn decode_bmp(b: &[u8]) -> Option<Page> {
    if b.len() < 54 || &b[0..2] != b"BM" { return None; }
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let off = u32_at(10) as usize;
    let w = u32_at(18) as i32;
    let h = u32_at(22) as i32;
    let bpp = u16::from_le_bytes([b[28], b[29]]) as usize;
    if w <= 0 || h == 0 || (bpp != 24 && bpp != 32) { return None; }
    let (ah, top_down) = (h.abs(), h < 0);
    let stride = (w as usize * bpp).div_ceil(32) * 4;
    let bypp = bpp / 8;
    if b.len() < off + stride * ah as usize { return None; }
    let mut out = vec![0u8; (w * ah * 4) as usize];
    for y in 0..ah as usize {
        let sy = if top_down { y } else { ah as usize - 1 - y };
        let row = &b[off + sy * stride..];
        let dst = &mut out[y * w as usize * 4..(y + 1) * w as usize * 4];
        for x in 0..w as usize {
            let s = &row[x * bypp..x * bypp + 3];
            dst[x * 4] = s[0];
            dst[x * 4 + 1] = s[1];
            dst[x * 4 + 2] = s[2];
            dst[x * 4 + 3] = 255;
        }
    }
    Some(Page { w, h: ah, bgra: out })
}

// ───────────────────────── 화면 ─────────────────────────

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut r); }
    (r.right - r.left, r.bottom - r.top)
}

fn key_now(u: &Ui) -> Key {
    let (w, h) = client_size(u.hwnd);
    (u.cur, w.max(1), h.max(1))
}

fn redraw(u: &Ui) { unsafe { InvalidateRect(u.hwnd, null(), 0); } }

fn request() {
    let u = ui();
    if u.count == 0 { return; }
    let k = key_now(u);
    u.failed = false;
    if let Some(p) = u.sh.lock().unwrap().current(u.gen).and_then(|s| s.get(k)) { u.shown = Some((k.0, p)); }
    let _ = u.tx.send(Req::Render(u.gen, k));
    redraw(u);
}

fn go(page: i64) {
    let u = ui();
    if u.count == 0 { return; }
    let p = page.clamp(0, u.count as i64 - 1) as u32;
    if p != u.cur { u.cur = p; request(); }
}

/// 어디까지 봤는지 남긴다. 열지 못한 파일이면 앞서 남긴 쪽을 그대로 둔다
fn remember() {
    let u = ui();
    if u.count > 0 { pages::save_last_page(&u.path, u.cur); }
}

fn open_path(path: &str) {
    remember();
    let path = std::path::absolute(path).map_or_else(|_| path.to_string(), |p| p.display().to_string());
    // 묻는 창이 떠 있는 동안에도 보던 문서를 그려야 하므로, 답을 받은 뒤에 바꾼다
    let doc_id = documents::open(ui().hwnd, &path);
    let u = ui();
    u.gen = u.sh.lock().unwrap().reset();
    (u.path, u.doc_id) = (path, doc_id);
    u.cur = pages::last_page(&u.path);
    u.count = 0;
    u.shown = None;
    u.failed = false;
    // 창 제목과 작업 표시줄에는 파일 이름만
    let name = std::path::Path::new(&u.path).file_name().map_or("Inkboard".into(), |s| s.to_string_lossy());
    unsafe {
        pages::unpublish(u.hwnd);
        SetWindowTextW(u.hwnd, wide(&name).as_ptr());
    }
    let _ = u.tx.send(Req::Open(u.gen, u.path.clone()));
    redraw(u);
}

unsafe fn toggle_full() {
    let u = ui();
    let hwnd = u.hwnd;
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    if !u.full {
        u.saved_place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        GetWindowPlacement(hwnd, &mut u.saved_place);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_OVERLAPPEDWINDOW) as i32);
        let r = mi.rcMonitor;
        SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED);
        u.full = true;
    } else {
        SetWindowLongW(hwnd, GWL_STYLE, (style | WS_OVERLAPPEDWINDOW) as i32);
        SetWindowPlacement(hwnd, &u.saved_place);
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        u.full = false;
    }
}

/// 쪽 대신 보여 주는 안내. 여러 줄일 수 있고 가운데에 둔다
fn message(text: &str, max: f32, s: f32) -> Option<Pixmap> {
    let px = 16.0 * s;
    let lines = alert::wrap(text, max.max(120.0 * s), |t| text::ui_width(t, px));
    let w = lines.iter().map(|l| text::ui_width(l, px)).fold(1.0, f32::max);
    let mut pix = Pixmap::new(w.ceil() as u32 + 2, (lines.len() as f32 * 26.0 * s).ceil() as u32)?;
    for (i, line) in lines.iter().enumerate() {
        text::draw_ui(&mut pix.as_mut(), line, w / 2.0 + 1.0, (13.0 + 26.0 * i as f32) * s, px, 0.5, settings::MUTED);
    }
    Some(pix)
}

/// 옮겨 갈 쪽 번호
fn badge(digits: &str, count: u32, s: f32) -> Option<Pixmap> {
    let (label, px) = (format!("{digits} / {count}"), 16.0 * s);
    let w = text::ui_width(&label, px) + (36.0 + 2.0 * M) * s;
    let mut pix = panel(w.ceil() as u32, ((40.0 + 2.0 * M) * s).ceil() as u32, s)?;
    text::draw_ui(&mut pix.as_mut(), &label, w / 2.0, (M + 20.0) * s, px, 0.5, settings::FG);
    Some(pix)
}

/// 그림의 아래쪽 가운데를 (`x`, `y`)에 둔다
unsafe fn put(dc: HDC, pix: Option<Pixmap>, x: i32, y: i32) {
    let Some(p) = pix.and_then(|p| Surface::of(&p)) else { return };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    GdiAlphaBlend(dc, x - p.w / 2, y - p.h, p.w, p.h, p.dc(), 0, 0, p.w, p.h, blend);
}

unsafe fn paint(hwnd: HWND) {
    let u = ui();
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let (cw, ch) = client_size(hwnd);
    let mdc = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, cw.max(1), ch.max(1));
    let old = SelectObject(mdc, bmp);
    let full = RECT { left: 0, top: 0, right: cw, bottom: ch };
    let brush = CreateSolidBrush(BG);
    FillRect(mdc, &full, brush);
    DeleteObject(brush);

    let mut shown = None;
    let s = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let tell = |text: &str| {
        let pix = message(text, (cw as f32 - 80.0 * s).min(640.0 * s), s);
        let h = pix.as_ref().map_or(0, |p| p.height() as i32);
        put(mdc, pix, cw / 2, (ch + h) / 2);
    };
    let err = u.sh.lock().unwrap().current(u.gen).and_then(|s| s.error.clone());
    if let Some(e) = err {
        tell(&e);
    } else if let Some((page, p)) = &u.shown {
        // 창 크기가 바뀌어 새 렌더를 기다리는 동안엔 기존 그림을 늘려서 보여준다
        let s = (cw as f32 / p.w as f32).min(ch as f32 / p.h as f32);
        let (dw, dh) = ((p.w as f32 * s) as i32, (p.h as f32 * s) as i32);
        let (x, y) = ((cw - dw) / 2, (ch - dh) / 2);
        shown = Some((*page, dw, dh));
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = p.w;
        bi.bmiHeader.biHeight = -p.h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        if dw == p.w && dh == p.h {
            SetDIBitsToDevice(mdc, x, y, p.w as u32, p.h as u32, 0, 0, 0, p.h as u32, p.bgra.as_ptr() as _, &bi, DIB_RGB_COLORS);
        } else {
            SetStretchBltMode(mdc, HALFTONE);
            StretchDIBits(mdc, x, y, dw, dh, 0, 0, p.w, p.h, p.bgra.as_ptr() as _, &bi, DIB_RGB_COLORS, SRCCOPY);
        }
    } else if u.path.is_empty() {
        tell("PDF 파일을 끌어다 놓거나 Ctrl+O로 여세요");
    } else if u.failed {
        tell(&format!("{}쪽을 표시할 수 없습니다.", u.cur + 1));
    }

    // 페이지 번호는 숫자를 입력해 이동할 때만 표시
    if u.count > 0 && !u.digits.is_empty() {
        put(mdc, badge(&u.digits, u.count, s), cw / 2, ch - (18.0 * s) as i32);
    }

    BitBlt(hdc, 0, 0, cw, ch, mdc, 0, 0, SRCCOPY);
    // 화면에 나온 다음에 알린다. 먼저 알리면 앞 쪽을 보고 시작한 획이 새 쪽에 들어간다
    if let Some((page, w, h)) = shown { pages::publish(hwnd, u.doc_id, page, w, h); }
    SelectObject(mdc, old);
    DeleteObject(bmp);
    DeleteDC(mdc);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if UI.is_null() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let u = ui();
    match msg {
        WM_PAINT => { paint(hwnd); 0 }
        WM_ERASEBKGND => 1,
        WM_SIZE => { if wp != SIZE_MINIMIZED as usize { request(); } 0 }
        WM_LOADED => {
            if !u.loaded(wp as u32, lp as u32) { return 0; }
            request();
            redraw(u);
            0
        }
        WM_RENDERED => {
            let k = key_now(u);
            if (wp as u32, (lp >> 32) as i32, lp as i32) == k && u.rendered((wp >> 32) as u32, k) {
                // 그리지 못했으면 앞 쪽의 판서도 내린다. 남겨 두면 새 판서가 앞 쪽에 저장된다
                if u.failed { pages::unpublish(hwnd); }
                redraw(u);
            }
            0
        }
        WM_MOUSEWHEEL => {
            u.wheel += ((wp >> 16) & 0xffff) as i16 as i32;
            while u.wheel >= 120 { u.wheel -= 120; go(u.cur as i64 - 1); }
            while u.wheel <= -120 { u.wheel += 120; go(u.cur as i64 + 1); }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wp as u16;
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            match vk {
                VK_RIGHT | VK_DOWN | VK_NEXT | VK_SPACE => go(u.cur as i64 + 1),
                VK_LEFT | VK_UP | VK_PRIOR => go(u.cur as i64 - 1),
                VK_BACK => {
                    if u.digits.pop().is_some() { redraw(u); } else { go(u.cur as i64 - 1) }
                }
                VK_HOME => go(0),
                VK_END => go(u.count as i64 - 1),
                VK_F5 | VK_F11 => toggle_full(),
                VK_ESCAPE => {
                    if !u.digits.is_empty() { u.digits.clear(); redraw(u); }
                    else if u.full { toggle_full(); }
                }
                VK_RETURN => {
                    if let Ok(n) = u.digits.parse::<i64>() { go(n - 1); }
                    u.digits.clear();
                    redraw(u);
                }
                0x30..=0x39 | 0x60..=0x69 if !ctrl => {
                    let d = if vk >= 0x60 { vk - 0x60 } else { vk - 0x30 };
                    if u.digits.len() < 5 { u.digits.push((b'0' + d as u8) as char); }
                    redraw(u);
                }
                0x4F if ctrl => { if let Some(p) = choose_pdf(hwnd) { open_path(&p); } } // Ctrl+O
                0x57 if ctrl => { DestroyWindow(hwnd); } // Ctrl+W
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            }
            0
        }
        WM_LBUTTONDBLCLK => { toggle_full(); 0 }
        WM_DROPFILES => {
            let hdrop = wp as HDROP;
            let mut buf = vec![0u16; 1024];
            let n = DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as u32);
            DragFinish(hdrop);
            if n > 0 { open_path(&String::from_utf16_lossy(&buf[..n as usize])); }
            0
        }
        WM_ENDSESSION => { if wp != 0 { remember(); } 0 }
        WM_DESTROY => {
            pages::unpublish(hwnd);
            remember();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 뷰어 실행. `at`은 띄울 모니터 안의 한 점
pub fn run(file: Option<String>, at: Option<(i32, i32)>) {
    unsafe {
        // 설치 파일이 열려 있는 뷰어를 알아보는 이름 (installer/inkboard.iss의 AppMutex)
        windows_sys::Win32::System::Threading::CreateMutexW(null(), 0, wide("Local\\InkboardPdfViewer").as_ptr());
        CoInitializeEx(null(), 0x2); // 파일 열기 창에 필요하다
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());
        let cls = wide("InkboardPdf");
        let icon = LoadIconW(hinst, std::ptr::without_provenance(1));
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            hIcon: if icon.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { icon },
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES, cls.as_ptr(), wide("Inkboard").as_ptr(), WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT, CW_USEDEFAULT, 1280, 800, null_mut(), null_mut(), hinst, null(),
        );
        if let Some((x, y)) = at { SetWindowPos(hwnd, null_mut(), x - 640, y - 400, 1280, 800, SWP_NOZORDER | SWP_NOACTIVATE); }
        // 제목줄도 바탕과 같은 색으로. 색을 정할 수 없는 Windows 10에서는 어두운 제목줄이 된다
        for (what, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1), (DWMWA_CAPTION_COLOR, BG)] {
            DwmSetWindowAttribute(hwnd, what as u32, &raw const value as _, 4);
        }
        let (tx, rx) = mpsc::channel();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let (sh2, h) = (sh.clone(), hwnd as isize);
        std::thread::spawn(move || worker(rx, sh2, h));
        UI = Box::into_raw(Box::new(Ui {
            hwnd, tx, sh, gen: 0, path: String::new(), doc_id: 0, cur: 0, count: 0, shown: None, failed: false, full: false,
            saved_place: std::mem::zeroed(), digits: String::new(), wheel: 0,
        }));
        DragAcceptFiles(hwnd, 1);
        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        if let Some(p) = file { open_path(&p); }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // 쪽을 그리는 도중에 보통대로 끝내면 PDF 엔진이 정리하다가 오류를 낸다. 저장할 것은 다 저장했으니 바로 끝낸다
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        TerminateProcess(GetCurrentProcess(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn viewer() -> Ui {
        Ui {
            hwnd: null_mut(), tx: mpsc::channel().0, sh: Arc::default(), gen: 0, path: String::new(), doc_id: 0,
            cur: 0, count: 0, shown: None, failed: false, full: false, saved_place: unsafe { std::mem::zeroed() },
            digits: String::new(), wheel: 0,
        }
    }

    fn page() -> Arc<Page> { Arc::new(Page { w: 1, h: 1, bgra: vec![0; 4] }) }

    #[test]
    fn late_page_and_error() {
        let mut u = viewer();
        let sh = u.sh.clone();
        let k = (0, 800, 600);
        let a = sh.lock().unwrap().reset();
        u.gen = a;
        sh.lock().unwrap().loaded(20, None);
        assert!(u.loaded(a, a));
        u.gen = sh.lock().unwrap().reset();
        u.count = 0;
        let b = u.gen;
        {
            let mut s = sh.lock().unwrap();
            s.put(a, k, page());
            assert!(s.current(a).is_none() && s.get(k).is_none());
        }
        assert!(!u.loaded(a, a) && !u.rendered(a, k));
        assert!(u.shown.is_none() && !u.failed && u.count == 0);
        sh.lock().unwrap().loaded(3, None);
        assert!(u.loaded(b, b));
        assert!(!u.rendered(a, k) && !u.failed);
        assert!(u.rendered(b, k) && u.failed);
        sh.lock().unwrap().put(b, k, page());
        assert!(u.rendered(b, k) && !u.failed && u.shown.is_some());
    }

    #[test]
    fn replaced_pdf() {
        let mut u = viewer();
        let sh = u.sh.clone();
        let stamp = Some((100, UNIX_EPOCH));
        let k = (17, 800, 600);
        let a = sh.lock().unwrap().reset();
        u.gen = a;
        u.cur = k.0;
        sh.lock().unwrap().loaded(20, stamp);
        assert!(u.loaded(a, a));
        sh.lock().unwrap().put(a, k, page());
        sh.lock().unwrap().loaded(20, stamp);
        assert!(u.rendered(a, k) && u.shown.is_some());
        sh.lock().unwrap().loaded(30, Some((120, UNIX_EPOCH)));
        let b = sh.lock().unwrap().gen;
        assert!(!u.rendered(a, k) && !u.failed);
        assert!(u.loaded(a, b) && u.shown.is_some(), "새 그림이 나올 때까지 보던 그림을 둔다");
        assert_eq!((u.cur, u.count), (17, 30));
        assert!(sh.lock().unwrap().get(k).is_none());
        sh.lock().unwrap().loaded(5, stamp);
        let c = sh.lock().unwrap().gen;
        assert!(u.loaded(b, c));
        assert_eq!((u.cur, u.count), (4, 5));
        let mut s = sh.lock().unwrap();
        let later = UNIX_EPOCH + Duration::from_secs(1);
        for stamp in [Some((100, later)), Some((101, later)), None] {
            let prev = s.gen;
            s.loaded(5, stamp);
            assert_ne!(s.gen, prev);
        }
    }
}
