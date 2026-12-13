//! Inkboard 내장 PDF 뷰어 (Inkboard.exe --pdf 파일). 강의용 가벼운 뷰어.
//! Windows 내장 PDF 엔진(Windows.Data.Pdf)으로 렌더링하므로 별도 DLL이 필요 없다.
//!
//! 조작: → ↓ PageDown Space 휠아래 = 다음 / ← ↑ PageUp Backspace 휠위 = 이전
//!       Home/End = 처음/끝, 숫자 + Enter = 페이지 이동, F5/F11 = 전체화면, Esc = 전체화면 해제
//!       Ctrl+O = 열기, 파일을 창에 끌어다 놓아도 열림


use std::ptr::{null, null_mut};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_RENDERED: u32 = WM_APP + 1;
const WM_LOADED: u32 = WM_APP + 2;
const BG: u32 = 0x00201d1c; // 0x00BBGGRR
const CACHE_MAX: usize = 3; // 현재·다음·이전 페이지만 (메모리 절약)

/// 렌더된 페이지 (위에서 아래로, BGRA)
struct Page { w: i32, h: i32, bgra: Vec<u8> }

type Key = (u32, i32, i32); // (페이지, 가용 폭, 가용 높이)

enum Req { Open(String), Render(Key) }

#[derive(Default)]
struct Shared {
    cache: Vec<(Key, Arc<Page>)>,
    count: u32,
    error: Option<String>,
}

impl Shared {
    fn get(&mut self, k: Key) -> Option<Arc<Page>> {
        let i = self.cache.iter().position(|(kk, _)| *kk == k)?;
        let e = self.cache.remove(i);
        let p = e.1.clone();
        self.cache.push(e); // 최근 사용으로
        Some(p)
    }
    fn put(&mut self, k: Key, p: Arc<Page>) {
        self.cache.retain(|(kk, _)| *kk != k);
        self.cache.push((k, p));
        while self.cache.len() > CACHE_MAX { self.cache.remove(0); }
    }
}

struct Ui {
    hwnd: HWND,
    tx: mpsc::Sender<Req>,
    sh: Arc<Mutex<Shared>>,
    path: String,
    doc_id: usize,
    cur: u32,
    count: u32,
    shown: Option<Arc<Page>>,
    full: bool,
    saved_place: WINDOWPLACEMENT,
    osd_until: Instant,
    digits: String,
    wheel: i32,
    font: HFONT,
    font_big: HFONT,
}

static mut UI: *mut Ui = null_mut();
fn ui() -> &'static mut Ui { unsafe { &mut *UI } }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

// ───────────────────────── 렌더링 스레드 ─────────────────────────

fn worker(rx: mpsc::Receiver<Req>, sh: Arc<Mutex<Shared>>, hwnd: isize) {
    use windows::Data::Pdf::PdfDocument;
    unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    let mut doc: Option<PdfDocument> = None;
    let mut doc_path = String::new();
    let mut rendered = 0u32;
    let mut prefetch: Vec<Key> = vec![];
    loop {
        // 할 일이 없으면 요청을 기다리고, 미리 읽을 페이지가 있으면 기다리지 않는다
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
                Req::Open(p) => {
                    prefetch.clear();
                    want = None;
                    let r = open_doc(&p);
                    doc_path = p.clone();
                    rendered = 0;
                    let mut s = sh.lock().unwrap();
                    s.cache.clear();
                    match r {
                        Ok(d) => { s.count = d.PageCount().unwrap_or(0); s.error = None; doc = Some(d); }
                        Err(e) => { s.count = 0; s.error = Some(format!("PDF를 열 수 없습니다.\n{}", e.message())); doc = None; }
                    }
                    drop(s);
                    unsafe { PostMessageW(hwnd as HWND, WM_LOADED, 0, 0); }
                }
                Req::Render(k) => want = Some(k), // 가장 마지막 요청만 처리
            }
        }
        // PDF 엔진이 페이지마다 내부 캐시를 계속 쌓으므로, 일정 페이지마다 문서를 다시 열어 비운다
        if rendered >= 12 && !doc_path.is_empty() {
            rendered = 0;
            doc = None;
            trim();
            if let Ok(d) = open_doc(&doc_path) { doc = Some(d); }
        }
        let Some(d) = &doc else { prefetch.clear(); continue };
        let count = sh.lock().unwrap().count;
        if let Some(k) = want {
            if sh.lock().unwrap().get(k).is_none() {
                if let Some(p) = render(d, k) { sh.lock().unwrap().put(k, Arc::new(p)); rendered += 1; }
            }
            unsafe { PostMessageW(hwnd as HWND, WM_RENDERED, k.0 as usize, 0); }
            // 다음 페이지를 먼저, 그다음 이전 페이지를 미리 렌더
            prefetch.clear();
            if k.0 >= 1 { prefetch.push((k.0 - 1, k.1, k.2)); }
            if k.0 + 1 < count { prefetch.push((k.0 + 1, k.1, k.2)); }
            continue;
        }
        if prefetch.is_empty() { trim(); }
        if let Some(k) = prefetch.pop() {
            if sh.lock().unwrap().cache.iter().all(|(kk, _)| *kk != k) {
                if let Some(p) = render(d, k) { sh.lock().unwrap().put(k, Arc::new(p)); rendered += 1; }
            }
            if prefetch.is_empty() { trim(); }
        }
    }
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

fn open_doc(path: &str) -> windows::core::Result<windows::Data::Pdf::PdfDocument> {
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;
    let file = StorageFile::GetFileFromPathAsync(&windows::core::HSTRING::from(path))?.get()?;
    PdfDocument::LoadFromFileAsync(&file)?.get()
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
        page.RenderWithOptionsToStreamAsync(&stream, &opt)?.get()?;
        let n = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(n)?.get()?;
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
    let stride = (w as usize * bpp + 31) / 32 * 4;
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

// ───────────────────────── 페이지 위치 기억 ─────────────────────────

fn pos_file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Inkboard").join("pdf_pages.txt")
}

fn load_pos(path: &str) -> u32 {
    std::fs::read_to_string(pos_file()).ok()
        .and_then(|s| s.lines().find_map(|l| {
            let (p, n) = l.rsplit_once('\t')?;
            if p.eq_ignore_ascii_case(path) { n.parse().ok() } else { None }
        }))
        .unwrap_or(0)
}

fn save_pos(path: &str, page: u32) {
    if path.is_empty() { return; }
    let f = pos_file();
    let mut lines: Vec<String> = std::fs::read_to_string(&f).unwrap_or_default().lines()
        .filter(|l| l.rsplit_once('\t').map_or(false, |(p, _)| !p.eq_ignore_ascii_case(path)))
        .map(String::from).collect();
    lines.push(format!("{path}\t{page}"));
    let start = lines.len().saturating_sub(200); // 최근 200개 파일만
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(f, lines[start..].join("\n"));
}

// ───────────────────────── 화면 ─────────────────────────

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut r); }
    (r.right - r.left, r.bottom - r.top)
}

fn key_now() -> Key {
    let u = ui();
    let (w, h) = client_size(u.hwnd);
    (u.cur, w.max(1), h.max(1))
}

fn request() {
    let u = ui();
    if u.count == 0 { return; }
    let k = key_now();
    if let Some(p) = u.sh.lock().unwrap().get(k) { u.shown = Some(p); }
    let _ = u.tx.send(Req::Render(k));
    update_title();
    unsafe { InvalidateRect(u.hwnd, null(), 0); }
}

fn go(page: i64) {
    let u = ui();
    if u.count == 0 { return; }
    let p = page.clamp(0, u.count as i64 - 1) as u32;
    if p == u.cur { return; }
    u.cur = p;
    u.shown = None;
    unsafe { crate::pages::publish(u.hwnd, 0, 0, 0, 0); }
    u.osd_until = Instant::now() + Duration::from_millis(1200);
    unsafe { SetTimer(u.hwnd, 1, 1250, None); }
    request();
}

fn update_title() {
    let u = ui();
    let name = std::path::Path::new(&u.path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // 창 제목·작업 표시줄에는 PDF 파일 이름만
    let t = if name.is_empty() { "Inkboard".to_string() } else { name };
    unsafe { SetWindowTextW(u.hwnd, wide(&t).as_ptr()); }
}

fn open_path(path: &str) {
    let u = ui();
    save_pos(&u.path, u.cur);
    let abs = std::path::absolute(path).map(|p| p.display().to_string()).unwrap_or_else(|_| path.to_string());
    u.path = abs.clone();
    u.doc_id = crate::pages::document(&abs);
    unsafe { crate::pages::publish(u.hwnd, 0, 0, 0, 0); }
    u.count = 0;
    u.shown = None;
    u.cur = load_pos(&abs);
    update_title();
    let _ = u.tx.send(Req::Open(abs));
    unsafe { InvalidateRect(u.hwnd, null(), 0); }
}

unsafe fn open_dialog() {
    let mut buf = vec![0u16; 1024];
    let filter: Vec<u16> = "PDF 문서\0*.pdf\0모든 파일\0*.*\0\0".encode_utf16().collect();
    let mut of: OPENFILENAMEW = std::mem::zeroed();
    of.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    of.hwndOwner = ui().hwnd;
    of.lpstrFilter = filter.as_ptr();
    of.lpstrFile = buf.as_mut_ptr();
    of.nMaxFile = buf.len() as u32;
    of.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut of) != 0 {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        open_path(&String::from_utf16_lossy(&buf[..n]));
    }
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

unsafe fn draw_text_center(dc: HDC, font: HFONT, s: &str, r: &mut RECT, color: u32) {
    let old = SelectObject(dc, font);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(dc, w.as_ptr(), w.len() as i32, r, DT_CENTER | DT_VCENTER | DT_WORDBREAK);
    SelectObject(dc, old);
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

    let err = u.sh.lock().unwrap().error.clone();
    if let Some(e) = err {
        let mut r = full;
        draw_text_center(mdc, u.font_big, &e, &mut r, 0x00c8c8c8);
    } else if let Some(p) = &u.shown {
        // 창 크기가 바뀌어 새 렌더를 기다리는 동안엔 기존 그림을 늘려서 보여준다
        let s = (cw as f32 / p.w as f32).min(ch as f32 / p.h as f32);
        let (dw, dh) = ((p.w as f32 * s) as i32, (p.h as f32 * s) as i32);
        let (x, y) = ((cw - dw) / 2, (ch - dh) / 2);
        crate::pages::publish(hwnd, u.doc_id, u.cur, dw, dh);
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
        let mut r = full;
        draw_text_center(mdc, u.font_big, "PDF 파일을 끌어다 놓거나 Ctrl+O로 여세요", &mut r, 0x00a0a0a0);
    }

    // 페이지 번호는 숫자를 입력해 이동할 때만 표시
    if u.count > 0 && !u.digits.is_empty() {
        let t = if u.digits.is_empty() { format!("{} / {}", u.cur + 1, u.count) } else { format!("{} ↵  / {}", u.digits, u.count) };
        let (bw, bh) = (200, 44);
        let r = RECT { left: (cw - bw) / 2, top: ch - bh - 28, right: (cw + bw) / 2, bottom: ch - 28 };
        let br = CreateSolidBrush(0x00303030);
        let rgn = CreateRoundRectRgn(r.left, r.top, r.right, r.bottom, 18, 18);
        FillRgn(mdc, rgn, br);
        DeleteObject(rgn);
        DeleteObject(br);
        let mut rr = r;
        let old = SelectObject(mdc, u.font);
        SetTextColor(mdc, 0x00ffffff);
        SetBkMode(mdc, TRANSPARENT as i32);
        let w: Vec<u16> = t.encode_utf16().collect();
        DrawTextW(mdc, w.as_ptr(), w.len() as i32, &mut rr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(mdc, old);
    }

    BitBlt(hdc, 0, 0, cw, ch, mdc, 0, 0, SRCCOPY);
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
        WM_SIZE => { request(); 0 }
        WM_LOADED => {
            let s = u.sh.lock().unwrap();
            u.count = s.count;
            drop(s);
            if u.cur >= u.count { u.cur = 0; }
            u.osd_until = Instant::now() + Duration::from_millis(1500);
            SetTimer(hwnd, 1, 1550, None);
            request();
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_RENDERED => {
            let k = key_now();
            if wp as u32 == k.0 {
                if let Some(p) = u.sh.lock().unwrap().get(k) { u.shown = Some(p); }
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_TIMER => { KillTimer(hwnd, wp); InvalidateRect(hwnd, null(), 0); 0 }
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
                    if u.digits.pop().is_some() { InvalidateRect(hwnd, null(), 0); } else { go(u.cur as i64 - 1) }
                }
                VK_HOME => go(0),
                VK_END => go(u.count as i64 - 1),
                VK_F5 | VK_F11 => toggle_full(),
                VK_ESCAPE => {
                    if !u.digits.is_empty() { u.digits.clear(); InvalidateRect(hwnd, null(), 0); }
                    else if u.full { toggle_full(); }
                }
                VK_RETURN => {
                    if let Ok(n) = u.digits.parse::<i64>() { go(n - 1); }
                    u.digits.clear();
                    u.osd_until = Instant::now() + Duration::from_millis(1200);
                    SetTimer(hwnd, 1, 1250, None);
                    InvalidateRect(hwnd, null(), 0);
                }
                0x30..=0x39 | 0x60..=0x69 if !ctrl => {
                    let d = if vk >= 0x60 { vk - 0x60 } else { vk - 0x30 };
                    if u.digits.len() < 5 { u.digits.push((b'0' + d as u8) as char); }
                    InvalidateRect(hwnd, null(), 0);
                }
                0x4F if ctrl => open_dialog(), // Ctrl+O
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
        WM_DESTROY => {
            crate::pages::publish(hwnd, 0, 0, 0, 0);
            save_pos(&u.path, u.cur);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 예전 이름(Inkpen)의 설정 폴더를 새 이름으로 옮긴다
#[allow(dead_code)]
pub fn migrate_config() {
    let base = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let (old, new) = (base.join("Inkpen"), base.join("Inkboard"));
    if old.exists() && !new.exists() { let _ = std::fs::rename(old, new); }
}

/// 뷰어 실행. args: [파일] [--at X Y]
pub fn run(args: Vec<String>) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());
        let cls = wide("InkboardPdf");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            hIcon: { let h = LoadIconW(hinst, 1 as *const u16); if h.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { h } },
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        let title = wide("Inkboard");
        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES, cls.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT, CW_USEDEFAULT, 1280, 800, null_mut(), null_mut(), hinst, null(),
        );
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let face = wide("Segoe UI");
        let mk = |pt: i32, weight: i32| CreateFontW(-(pt * dpi / 72), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let (tx, rx) = mpsc::channel();
        let sh = Arc::new(Mutex::new(Shared::default()));
        let sh2 = sh.clone();
        let h = hwnd as isize;
        std::thread::spawn(move || worker(rx, sh2, h));
        UI = Box::into_raw(Box::new(Ui {
            hwnd, tx, sh, path: String::new(), doc_id: 0, cur: 0, count: 0, shown: None, full: false,
            saved_place: std::mem::zeroed(), osd_until: Instant::now(), digits: String::new(), wheel: 0,
            font: mk(14, 600), font_big: mk(13, 400),
        }));
        DragAcceptFiles(hwnd, 1);
        // 최대화된 창으로 시작 (F11: 전체화면)
        let at = args.windows(3).find(|w| w[0] == "--at")
            .and_then(|w| Some((w[1].parse::<i32>().ok()?, w[2].parse::<i32>().ok()?)));
        if let Some((x, y)) = at {
            SetWindowPos(hwnd, null_mut(), x - 640, y - 400, 1280, 800, SWP_NOZORDER);
        }
        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        // 인자: [파일] [--at X Y]  (--at: 그 좌표가 있는 모니터에 띄움, Inkboard에서 열 때 사용)
        
        let mut file = None;
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--at" && i + 2 < args.len() {
                if let (Ok(x), Ok(y)) = (args[i + 1].parse::<i32>(), args[i + 2].parse::<i32>()) {
                    let _ = (x, y);
                }
                i += 3;
            } else { file = Some(args[i].clone()); i += 1; }
        }
        if let Some(p) = file { open_path(&p); }
        update_title();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
