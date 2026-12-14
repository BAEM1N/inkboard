//! 텍스트 도구: 입력 상자(EDIT) + fontdue 렌더링. 기본 글꼴은 Monoplex KR (OFL).

use crate::*;

static MONOPLEX: &[u8] = include_bytes!("../assets/fonts/MonoplexKR-Regular.ttf");
pub const DEFAULT_FACE: &str = "Monoplex KR";
/// 굵기 단계별 글자 크기(px, 100% 배율 기준)
pub const TEXT_SIZES: [f32; 5] = [16.0, 20.0, 28.0, 36.0, 48.0];

static mut FONTS: Vec<(String, fontdue::Font)> = Vec::new();
static mut CUR_FONT: usize = 0;
static mut OLD_EDIT_PROC: isize = 0;
const WM_COMMIT: u32 = WM_APP + 1;

static mut LOADED: bool = false;

/// 글꼴 목록. 한글 글꼴은 읽는 데 메모리를 많이 쓰므로 텍스트를 처음 쓸 때 읽는다.
fn fonts() -> &'static mut Vec<(String, fontdue::Font)> {
    unsafe {
        if !LOADED {
            LOADED = true;
            load_fonts();
        }
        &mut *std::ptr::addr_of_mut!(FONTS)
    }
}
pub fn faces() -> Vec<String> { fonts().iter().map(|f| f.0.clone()).collect() }
pub fn restore_face(name: &str) -> usize {
    if let Some(i) = fonts().iter().position(|f| f.0 == name) { return i; }
    resolve_font_file(name).and_then(|(path,i)| load_font_file(name, &path, i)).unwrap_or(0)
}

pub fn cur_font() -> usize { unsafe { CUR_FONT } }
pub fn cur_face() -> String {
    // 이름만 필요할 때는 글꼴 파일을 읽지 않는다
    unsafe { if !LOADED { return saved_face().unwrap_or_else(|| DEFAULT_FACE.into()); } }
    fonts().get(cur_font()).map(|f| f.0.clone()).unwrap_or_else(|| DEFAULT_FACE.into())
}

fn font_cfg() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("Inkboard").join("font.txt")
}

fn saved_face() -> Option<String> {
    let s = std::fs::read_to_string(font_cfg()).ok()?;
    s.trim().split('|').next().map(String::from)
}

pub fn init_fonts() {
    unsafe {
        // 입력 상자(GDI)에서도 쓸 수 있게 프로세스 전용으로 등록 (가벼움)
        let mut n = 0u32;
        AddFontMemResourceEx(MONOPLEX.as_ptr() as _, MONOPLEX.len() as u32, null(), &mut n);
    }
}

fn load_fonts() {
    if let Ok(f) = fontdue::Font::from_bytes(MONOPLEX, fontdue::FontSettings::default()) {
        unsafe { (*std::ptr::addr_of_mut!(FONTS)).push((DEFAULT_FACE.into(), f)); }
    }
    // 저장된 글꼴
    if let Ok(s) = std::fs::read_to_string(font_cfg()) {
        let mut it = s.trim().splitn(3, '|');
        if let (Some(face), Some(path), Some(idx)) = (it.next(), it.next(), it.next()) {
            if let Some(i) = load_font_file(face, std::path::Path::new(path), idx.parse().unwrap_or(0)) {
                unsafe { CUR_FONT = i; }
            }
        }
    }
}
fn load_font_file(face: &str, path: &std::path::Path, index: u32) -> Option<usize> {
    let bytes = std::fs::read(path).ok()?;
    let settings = fontdue::FontSettings { collection_index: index, ..Default::default() };
    let f = fontdue::Font::from_bytes(bytes, settings).ok()?;
    fonts().push((face.to_string(), f));
    Some(fonts().len() - 1)
}

/// 글꼴 이름 → 파일 경로 (CoreText)
#[cfg(target_os = "macos")]
fn resolve_font_file(face: &str) -> Option<(std::path::PathBuf, u32)> { font_file(face) }

/// 레지스트리에서 글꼴 이름 → 파일 경로(+컬렉션 인덱스) 찾기
#[cfg(windows)]
fn resolve_font_file(face: &str) -> Option<(std::path::PathBuf, u32)> {
    use windows_sys::Win32::System::Registry::*;
    let sub = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts");
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let face_l = face.to_lowercase();
    let mut best: Option<(u8, std::path::PathBuf, u32)> = None;
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut key: HKEY = null_mut();
            if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 { continue; }
            let mut i = 0u32;
            loop {
                let mut name = [0u16; 512];
                let mut nlen = name.len() as u32;
                let mut data = [0u16; 1024];
                let mut dlen = (data.len() * 2) as u32;
                let mut ty = 0u32;
                if RegEnumValueW(key, i, name.as_mut_ptr(), &mut nlen, null(), &mut ty, data.as_mut_ptr() as *mut u8, &mut dlen) != 0 { break; }
                i += 1;
                let name = String::from_utf16_lossy(&name[..nlen as usize]);
                let file = String::from_utf16_lossy(&data[..(dlen as usize / 2)]).trim_end_matches('\0').to_string();
                let base = name.split(" (").next().unwrap_or("").to_lowercase();
                for (idx, part) in base.split(" & ").enumerate() {
                    let part = part.trim();
                    let score = if part == face_l { 3 } else if part == format!("{face_l} regular") { 2 } else if part.starts_with(&face_l) { 1 } else { 0 };
                    if score == 0 { continue; }
                    if best.as_ref().map_or(true, |b| score > b.0) {
                        let p = if file.contains('\\') { std::path::PathBuf::from(&file) } else { std::path::PathBuf::from(&windir).join("Fonts").join(&file) };
                        best = Some((score, p, idx as u32));
                    }
                }
            }
            RegCloseKey(key);
        }
    }
    best.map(|b| (b.1, b.2))
}

/// 설정 → 글꼴 바꾸기 (설치된 글꼴 목록에서 고른다)
#[cfg(target_os = "macos")]
pub unsafe fn pick_font(a: &mut App) {
    close_fly(a);
    let Some(face) = choose_from("판서 글꼴을 고르세요", &font_families()) else { return };
    use_face(a, face);
}

/// 설정 → 글꼴 바꾸기
#[cfg(windows)]
pub unsafe fn pick_font(a: &mut App) {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    close_fly(a);
    let mut lf: LOGFONTW = std::mem::zeroed();
    let face: Vec<u16> = cur_face().encode_utf16().collect();
    for (i, c) in face.iter().take(31).enumerate() { lf.lfFaceName[i] = *c; }
    lf.lfHeight = -20;
    let mut cf: CHOOSEFONTW = std::mem::zeroed();
    cf.lStructSize = std::mem::size_of::<CHOOSEFONTW>() as u32;
    cf.hwndOwner = a.toolbar;
    cf.lpLogFont = &mut lf;
    cf.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_NOSIZESEL | CF_NOSTYLESEL | CF_NOSCRIPTSEL;
    if ChooseFontW(&mut cf) == 0 { return; }
    let len = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    let face = String::from_utf16_lossy(&lf.lfFaceName[..len]);
    use_face(a, face);
}

unsafe fn use_face(a: &mut App, face: String) {
    match resolve_font_file(&face) {
        Some((path, idx)) => match load_font_file(&face, &path, idx) {
            Some(i) => {
                CUR_FONT = i;
                let cfg = font_cfg();
                if let Some(d) = cfg.parent() { let _ = std::fs::create_dir_all(d); }
                let _ = std::fs::write(cfg, format!("{}|{}|{}", face, path.display(), idx));
            }
            None => msg(&format!("'{face}' 글꼴 파일을 읽지 못했습니다.")),
        },
        None => msg(&format!("'{face}' 글꼴 파일을 찾지 못했습니다.\n다른 글꼴을 선택해 주세요.")),
    }
    a.refresh_toolbar();
}

/// 설정 → 기본 글꼴(Monoplex KR)로
pub fn reset_font(a: &mut App) {
    unsafe { CUR_FONT = 0; close_fly(a); }
    let _ = std::fs::remove_file(font_cfg());
    a.refresh_toolbar();
}

unsafe fn msg(s: &str) {
    let m = wide(s);
    let t = wide("Inkboard");
    MessageBoxW(app().toolbar, m.as_ptr(), t.as_ptr(), MB_ICONWARNING);
}

fn line_metrics(f: &fontdue::Font, px: f32) -> (f32, f32) {
    match f.horizontal_line_metrics(px) {
        Some(m) => (m.ascent, m.new_line_size.max(px)),
        None => (px * 0.8, px * 1.3),
    }
}

/// 텍스트 크기 (폭, 높이)
pub fn measure(font: usize, text: &str, px: f32) -> (f32, f32) {
    let Some((_, f)) = fonts().get(font) else { return (0.0, 0.0) };
    let (_, lh) = line_metrics(f, px);
    let mut w: f32 = 0.0;
    let mut n = 0;
    for line in text.split('\n') {
        n += 1;
        let lw: f32 = line.chars().map(|c| f.metrics(c, px).advance_width).sum();
        w = w.max(lw);
    }
    (w, n as f32 * lh)
}

/// 텍스트 도형 그리기 (안티앨리어싱 커버리지를 직접 합성)
pub fn draw_text(pm: &mut PixmapMut, s: &Shape, t: Transform) {
    let fl = fonts();
    if fl.is_empty() || s.pts.is_empty() { return; }
    draw_with_font(pm, s, t, &fl[s.font.min(fl.len() - 1)].1);
}

pub fn copy_font(i: usize) -> Option<fontdue::Font> {
    let fl = fonts();
    fl.get(i).or_else(|| fl.first()).map(|(_, f)| f.clone())
}

pub fn draw_with_font(pm: &mut PixmapMut, s: &Shape, t: Transform, f: &fontdue::Font) {
    let px = s.width;
    let (ascent, lh) = line_metrics(f, px);
    let (ox, oy) = (s.pts[0].0 + t.tx, s.pts[0].1 + t.ty);
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    let col = [s.color[2] as u32, s.color[1] as u32, s.color[0] as u32]; // BGRA
    for (li, line) in s.text.split('\n').enumerate() {
        let base = oy + ascent + li as f32 * lh;
        let mut pen = ox;
        for ch in line.chars() {
            let (m, bm) = f.rasterize(ch, px);
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (base - m.height as f32 - m.ymin as f32).round() as i32;
            for yy in 0..m.height {
                let py = gy + yy as i32;
                if py < 0 || py >= h { continue; }
                for xx in 0..m.width {
                    let pxx = gx + xx as i32;
                    if pxx < 0 || pxx >= w { continue; }
                    let cov = bm[yy * m.width + xx] as u32;
                    if cov == 0 { continue; }
                    let i = ((py * w + pxx) * 4) as usize;
                    for k in 0..3 {
                        data[i + k] = ((col[k] * cov + data[i + k] as u32 * (255 - cov)) / 255) as u8;
                    }
                    data[i + 3] = ((255 * cov + data[i + 3] as u32 * (255 - cov)) / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
    }
}

// ───────────── 입력 상자 ─────────────

fn box_colors(a: &App, c: [u8; 3]) -> (u32, u32) {
    let fg = rgb(c[0], c[1], c[2]);
    let light = (c[0] as u32 + c[1] as u32 + c[2] as u32) > 600;
    let bg = if a.board == Board::Dark { rgb(0x1e, 0x29, 0x2f) } else if light { rgb(0x30, 0x33, 0x38) } else { rgb(255, 255, 255) };
    (fg, bg)
}

pub unsafe fn begin_text(a: &mut App, p: (f32, f32)) {
    commit_text(a);
    let s = GetDpiForWindow(a.overlay).max(96) as f32 / 96.0;
    let px = TEXT_SIZES[a.size.min(TEXT_SIZES.len() - 1)] * s;
    let color = a.palette[a.color];
    a.text_origin = p;
    a.text_px = px;
    a.text_color = color;
    let mon = a.monitors[a.mon_idx];
    let hinst = GetModuleHandleW(null());
    let cls = wide("InkboardTextBox");
    let edit_cls = wide("EDIT");
    let empty = wide("");
    let win = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW, cls.as_ptr(), empty.as_ptr(), WS_POPUP,
        mon.left + p.0 as i32 - 4, mon.top + p.1 as i32 - 3, 100, 40, a.overlay, null_mut(), hinst, null(),
    );
    let edit = CreateWindowExW(
        0, edit_cls.as_ptr(), empty.as_ptr(),
        WS_CHILD | WS_VISIBLE | (ES_MULTILINE | ES_AUTOHSCROLL | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
        2, 2, 96, 36, win, null_mut(), hinst, null(),
    );
    let face = wide(&cur_face());
    let font = CreateFontW(-(px.round() as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
    SendMessageW(edit, 0x00D3 /* EM_SETMARGINS */, 3, 0);
    OLD_EDIT_PROC = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as usize as isize);
    let (_, bg) = box_colors(a, color);
    a.text_brush = CreateSolidBrush(bg);
    a.text_win = win;
    a.text_edit = edit;
    a.text_font = font;
    resize_box(a);
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
}

unsafe fn get_text(edit: HWND) -> String {
    let n = GetWindowTextLengthW(edit);
    let mut buf = vec![0u16; n as usize + 1];
    let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..got as usize]).replace("\r\n", "\n")
}

unsafe fn resize_box(a: &mut App) {
    if a.text_win.is_null() { return; }
    let t = get_text(a.text_edit);
    let (w, h) = measure(cur_font(), if t.is_empty() { " " } else { &t }, a.text_px);
    let bw = (w + a.text_px * 1.5).max(a.text_px * 5.0) as i32 + 10;
    let bh = h.max(a.text_px * 1.3) as i32 + 8;
    SetWindowPos(a.text_win, HWND_TOPMOST, 0, 0, bw, bh, SWP_NOMOVE | SWP_NOACTIVATE);
    MoveWindow(a.text_edit, 2, 2, bw - 4, bh - 4, 1);
}

/// 입력 중인 텍스트를 판서로 확정
pub unsafe fn commit_text(a: &mut App) {
    if a.text_win.is_null() { return; }
    let text = get_text(a.text_edit);
    let win = a.text_win;
    a.text_win = null_mut();
    a.text_edit = null_mut();
    DestroyWindow(win);
    if !a.text_font.is_null() { DeleteObject(a.text_font); a.text_font = null_mut(); }
    if !a.text_brush.is_null() { DeleteObject(a.text_brush); a.text_brush = null_mut(); }
    let text = text.trim_end().to_string();
    if text.is_empty() { return; }
    let font = cur_font();
    let (w, h) = measure(font, &text, a.text_px);
    let o = a.text_origin;
    let s = Shape { tool: Tool::Text, color: a.text_color, width: a.text_px, pts: vec![o, (o.0 + w, o.1 + h)], text, font };
    a.snapshot();
    draw_shape(&mut a.base.as_mut(), &s, Transform::identity());
    a.shapes.push(std::rc::Rc::new(s));
    a.present();
    a.refresh_toolbar();
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN if wp as u16 == VK_ESCAPE || (wp as u16 == VK_RETURN && key_down(VK_CONTROL)) => {
            PostMessageW(GetParent(hwnd), WM_COMMIT, 0, 0);
            return 0;
        }
        WM_CHAR if wp == 0x1B || (wp == 0x0A && key_down(VK_CONTROL)) => return 0,
        _ => {}
    }
    let old: WNDPROC = std::mem::transmute(OLD_EDIT_PROC);
    CallWindowProcW(old, hwnd, msg, wp, lp)
}

pub unsafe extern "system" fn textbox_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    match msg {
        WM_CTLCOLOREDIT => {
            let (fg, bg) = box_colors(a, a.text_color);
            SetTextColor(wp as HDC, fg);
            SetBkColor(wp as HDC, bg);
            a.text_brush as LRESULT
        }
        WM_ERASEBKGND => {
            // 파란 테두리
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let b = CreateSolidBrush(rgb(0x4f, 0x7c, 0xff));
            FillRect(wp as HDC, &r, b);
            DeleteObject(b);
            1
        }
        WM_COMMAND => {
            let code = ((wp >> 16) & 0xffff) as u32;
            if code == 0x0300 { resize_box(a); }            // EN_CHANGE
            if code == 0x0200 { PostMessageW(hwnd, WM_COMMIT, 0, 0); } // EN_KILLFOCUS
            0
        }
        WM_COMMIT => { if a.text_win == hwnd { commit_text(a); } 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ───────────── 글꼴 선택 패널 ─────────────

/// (표시 이름, 글꼴 이름) — 설치된 것만 패널에 나온다
const CANDIDATES: &[(&str, &str)] = &[
    ("Monoplex KR", DEFAULT_FACE),
    ("맑은 고딕", "Malgun Gothic"),
    ("Pretendard", "Pretendard"),
    ("본고딕 (Noto Sans KR)", "Noto Sans KR"),
    ("나눔고딕", "NanumGothic"),
    ("나눔스퀘어", "NanumSquare"),
    ("나눔명조", "NanumMyeongjo"),
    ("나눔손글씨 펜", "Nanum Pen"),
    ("IBM Plex Sans KR", "IBM Plex Sans KR"),
    ("SUIT", "SUIT"),
    ("D2Coding", "D2Coding"),
    ("굴림", "Gulim"),
    ("바탕", "Batang"),
    ("Segoe UI", "Segoe UI"),
    ("Consolas", "Consolas"),
    ("Apple SD 산돌고딕 Neo", "Apple SD Gothic Neo"),
    ("애플명조", "AppleMyungjo"),
    ("Helvetica Neue", "Helvetica Neue"),
    ("Menlo", "Menlo"),
];

static mut AVAIL: Option<Vec<(&'static str, usize, String, String, u32)>> = None;

/// 설치된 후보 글꼴 (표시 이름, FONTS 번호, 이름, 파일, 인덱스). 처음 열 때 한 번 읽는다.
fn avail() -> &'static Vec<(&'static str, usize, String, String, u32)> {
    unsafe {
        let slot = &mut *std::ptr::addr_of_mut!(AVAIL);
        slot.get_or_insert_with(|| {
            let mut v = vec![];
            for &(label, face) in CANDIDATES {
                if face == DEFAULT_FACE { v.push((label, 0, face.to_string(), String::new(), 0)); continue; }
                let Some((path, idx)) = resolve_font_file(face) else { continue };
                // 이미 읽은 글꼴이면 재사용
                let fi = fonts().iter().position(|f| f.0 == face).or_else(|| load_font_file(face, &path, idx));
                if let Some(fi) = fi { v.push((label, fi, face.to_string(), path.display().to_string(), idx)); }
            }
            v
        })
    }
}

pub fn avail_count() -> usize { avail().len() }
pub fn is_current(i: usize) -> bool { avail().get(i).map_or(false, |f| f.1 == cur_font()) }

/// 패널에서 글꼴 고르기
pub fn choose(a: &mut App, i: usize) {
    let Some((_, fi, face, path, idx)) = avail().get(i) else { return };
    unsafe { CUR_FONT = *fi; }
    let cfg = font_cfg();
    if *fi == 0 {
        let _ = std::fs::remove_file(cfg);
    } else {
        if let Some(d) = cfg.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(cfg, format!("{}|{}|{}", face, path, idx));
    }
    a.refresh_toolbar();
}

/// 기본 글꼴로 짧은 글자를 가운데 정렬해 그린다
pub fn draw_str_center(pm: &mut PixmapMut, label: &str, cx: f32, cy: f32, px: f32, color: [u8; 3]) {
    let fl = fonts();
    let Some((_, f)) = fl.first() else { return };
    let (w, _) = measure(0, label, px);
    let (asc, _) = line_metrics(f, px);
    let desc = f.horizontal_line_metrics(px).map_or(px * 0.2, |m| -m.descent);
    let s = Shape { tool: Tool::Text, color, width: px, pts: vec![(cx - w / 2.0, cy - (asc + desc) / 2.0)], text: label.to_string(), font: 0 };
    draw_text(pm, &s, Transform::identity());
}

/// 패널 한 줄 그리기: 글꼴 이름을 그 글꼴로 미리 보여준다
pub fn draw_label(pm: &mut PixmapMut, i: Option<usize>, x: f32, cy: f32, px: f32, color: [u8; 3]) {
    let (label, fi) = match i {
        Some(i) => match avail().get(i) { Some(f) => (f.0.to_string(), f.1), None => return },
        None => ("다른 글꼴 찾기…".to_string(), 0),
    };
    let fl = fonts();
    let Some((_, f)) = fl.get(fi) else { return };
    let (asc, _) = line_metrics(f, px);
    let desc = f.horizontal_line_metrics(px).map_or(px * 0.2, |m| -m.descent);
    let top = cy - (asc + desc) / 2.0;
    let s = Shape { tool: Tool::Text, color, width: px, pts: vec![(x, top)], text: label, font: fi };
    draw_text(pm, &s, Transform::identity());
}