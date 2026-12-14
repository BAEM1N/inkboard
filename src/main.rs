#![cfg_attr(windows, windows_subsystem = "windows")]
// macOS판은 Windows 전용 기능(포인터 메시지·트레이·PDF 연동)을 아직 쓰지 않는다
#![cfg_attr(target_os = "macos", allow(dead_code))]
//! Inkboard — 가벼운 화면 판서 앱 (EpicPen 대체)

use std::ptr::{null, null_mut};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapMut, Rect, Stroke, StrokeDash,
    Transform,
};
use sys::*;

mod sys;
#[cfg(target_os = "macos")]
mod mac;

mod text;
mod toast;
mod diag;
mod select;
mod tray;
#[cfg(windows)]
mod pdf;
#[cfg(target_os = "macos")]
#[path = "pdf_mac.rs"]
mod pdf;
mod presenter;
mod shortcuts;
mod pages;
mod tape;
mod export;
mod region;
mod correct;
mod lesson;
mod settings;
mod time_screen;

// ───────────────────────── 데이터 ─────────────────────────

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
enum Tool { Cursor, Select, Pen, Highlighter, Text, Line, Dashed, Rect, Ellipse, Arrow, Eraser }

#[derive(Clone, Copy, PartialEq)]
enum Board { Transparent, White, Dark }

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Shape {
    tool: Tool,
    color: [u8; 3],
    width: f32,
    pts: Vec<(f32, f32)>,
    /// 텍스트 도형일 때 내용과 글꼴 번호
    text: String,
    font: usize,
}

const PALETTE: [[u8; 3]; 8] = [
    // 강의용: 채도를 낮춰 눈이 덜 피로하고, 어두운 교안·흰 보드 모두에서 잘 보이는 색
    [0xf5, 0xf5, 0xf0], [0x2b, 0x2d, 0x31], [0xe5, 0x53, 0x4b], [0xf2, 0xa9, 0x3b],
    [0xf2, 0xd4, 0x5c], [0x4f, 0xb2, 0x86], [0x4a, 0x9f, 0xe0], [0x9d, 0x7f, 0xe0],
];
const SIZES: [f32; 5] = [1.5, 3.0, 5.0, 8.0, 10.0];
const ERASER_R: f32 = 10.0;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Tool(Tool), Color(usize), Size(usize), Board(Board), Visible, Preset(usize), CustomPick,
    Undo, Redo, Capture, FullShot, AreaShot, PointerMenu, Clock, MonitorPick(usize), Clear, Close, OpenFolder,
    LineGroup, ShapeGroup, SizeBtn, ColorBtn, More, BoardGroup, PickFolder,
    PenGroup, Sv, Hue, FontPick, FontReset, FontMenu, FontChoice(usize), OpenPdf, Shortcuts, DefaultShot(bool), Lesson(i32), Effect(i32), UiScale(usize),
}

struct App {
    fx: presenter::Presenter,
    keys: shortcuts::Keys,
    pages: pages::Pages,
    tape: tape::Tape,
    export: Option<export::Job>,
    region: Option<region::Selection>,
    lesson: lesson::Lesson,
    time: time_screen::TimeScreen,
    overlay: HWND,
    toolbar: HWND,
    monitors: Vec<RECT>,
    mon_idx: usize,
    // 렌더 버퍼
    mem_dc: HDC,
    dib: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
    base: Pixmap,
    // 판서
    // 도형은 Rc로 공유: 되돌리기 기록은 포인터만 복사해서 메모리가 거의 늘지 않는다
    shapes: Vec<std::rc::Rc<Shape>>,
    undo: Vec<Vec<std::rc::Rc<Shape>>>,
    redo: Vec<Vec<std::rc::Rc<Shape>>>,
    current: Option<Shape>,
    drawing: bool,
    last_bounds: Option<(f32, f32, f32, f32)>,
    erased_this_drag: bool,
    eraser_pos: Option<(f32, f32)>,
    // 상태
    tool: Tool,
    color: usize,
    size: usize,
    board: Board,
    visible: bool,
    status: String,
    hover: Option<Act>,
    pen_eraser_restore: Option<Tool>,
    line_kind: Tool,
    shape_kind: Tool,
    palette: [[u8; 3]; 8],
    flyout: HWND,
    fly: Option<Fly>,
    fly_pos: POINT,
    fly_hover: Option<Act>,
    press: Option<(Act, f32, f32, f32, f32)>,
    sub_pt: Option<(f32, f32)>,
    pen_kind: Tool,
    pick_hsv: (f32, f32, f32),
    pick_drag: Option<Act>,
    // 텍스트 입력
    text_win: HWND,
    text_edit: HWND,
    text_font: HFONT,
    text_brush: HBRUSH,
    text_origin: (f32, f32),
    text_px: f32,
    text_color: [u8; 3],
    // 캡처 썸네일
    toast: HWND,
    toast_pix: Option<Pixmap>,
    toast_alpha: u8,
    toast_path: Option<std::path::PathBuf>,
}

static mut APP: *mut App = null_mut();
fn app() -> &'static mut App { unsafe { &mut *APP } }
fn has_app() -> bool { unsafe { !APP.is_null() } }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn rgb(r: u8, g: u8, b: u8) -> u32 { r as u32 | (g as u32) << 8 | (b as u32) << 16 }
fn lo(l: LPARAM) -> f32 { (l & 0xffff) as i16 as f32 }
fn hi(l: LPARAM) -> f32 { ((l >> 16) & 0xffff) as i16 as f32 }
/// 터치에서 변환된 마우스 메시지인지 (MI_WP_SIGNATURE + 터치 비트)
fn from_touch() -> bool { let e = unsafe { GetMessageExtraInfo() } as u32; e & 0xFFFFFF80 == 0xFF515780 }
fn key_down(vk: u16) -> bool { unsafe { GetKeyState(vk as i32) < 0 } }

// ───────────────────────── 렌더링 ─────────────────────────

/// 비트맵은 BGRA 순서라서 R과 B를 바꿔서 칠한다.
fn bgra(c: [u8; 3], a: u8) -> Color { Color::from_rgba8(c[2], c[1], c[0], a) }

fn stroke_style(w: f32) -> Stroke {
    Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
}

fn draw_shape(pm: &mut PixmapMut, s: &Shape, t: Transform) {
    if s.tool == Tool::Text { text::draw_text(pm, s, t); return; }
    let mut paint = Paint::default();
    paint.anti_alias = true;
    // 형광펜은 반투명
    paint.set_color(bgra(s.color, if s.tool == Tool::Highlighter { 96 } else { 255 }));
    let st = stroke_style(s.width);
    let p = &s.pts;
    if p.is_empty() { return; }
    let path = match s.tool {
        Tool::Pen | Tool::Highlighter => {
            if p.len() == 1 {
                if let Some(c) = PathBuilder::from_circle(p[0].0, p[0].1, s.width / 2.0) {
                    pm.fill_path(&c, &paint, FillRule::Winding, t, None);
                }
                return;
            }
            // 중간점 기반 2차 베지어 → 부드러운 곡선
            let mut pb = PathBuilder::new();
            pb.move_to(p[0].0, p[0].1);
            if p.len() == 2 {
                pb.line_to(p[1].0, p[1].1);
            } else {
                for i in 1..p.len() - 1 {
                    let m = ((p[i].0 + p[i + 1].0) / 2.0, (p[i].1 + p[i + 1].1) / 2.0);
                    pb.quad_to(p[i].0, p[i].1, m.0, m.1);
                }
                let l = p[p.len() - 1];
                pb.line_to(l.0, l.1);
            }
            pb.finish()
        }
        Tool::Line | Tool::Dashed => {
            let mut pb = PathBuilder::new();
            pb.move_to(p[0].0, p[0].1);
            let e = p[p.len() - 1];
            pb.line_to(e.0 + 0.01, e.1);
            pb.finish()
        }
        Tool::Arrow => {
            let (a, b) = (p[0], p[p.len() - 1]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0 + 0.01, b.1);
            let ang = (b.1 - a.1).atan2(b.0 - a.0);
            let len = (s.width * 4.0).max(16.0);
            for d in [0.5f32, -0.5] {
                pb.move_to(b.0, b.1);
                pb.line_to(b.0 - len * (ang + d).cos(), b.1 - len * (ang + d).sin());
            }
            pb.finish()
        }
        Tool::Rect => {
            let (a, b) = (p[0], p[p.len() - 1]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, a.1);
            pb.line_to(b.0, b.1);
            pb.line_to(a.0, b.1);
            pb.close();
            pb.finish()
        }
        Tool::Ellipse => {
            let (a, b) = (p[0], p[p.len() - 1]);
            Rect::from_ltrb(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0) + 0.5, a.1.max(b.1) + 0.5)
                .and_then(PathBuilder::from_oval)
        }
        _ => None,
    };
    if let Some(path) = path {
        let mut st = st;
        if s.tool == Tool::Dashed {
            st.line_cap = LineCap::Butt;
            st.dash = StrokeDash::new(vec![(s.width * 3.0).max(8.0), (s.width * 2.0).max(6.0)], 0.0);
        }
        pm.stroke_path(&path, &paint, &st, t, None);
    }
}

fn bg_color(b: Board) -> Color {
    match b {
        // 알파 1: 눈에 안 보이지만 마우스 입력은 받는다
        Board::Transparent => Color::from_rgba8(0, 0, 0, 1),
        Board::White => Color::from_rgba8(255, 255, 255, 255),
        Board::Dark => bgra([0x1e, 0x29, 0x2f], 255),
    }
}

impl App {
    /// 확정된 판서를 캐시 버퍼에 다시 그린다.
    fn rebuild_base(&mut self) {
        self.base.fill(bg_color(self.board));
        let mut pm = self.base.as_mut();
        for s in self.tape.visible(&self.shapes) { draw_shape(&mut pm, s, Transform::identity()); }
    }

    /// 캐시 + 그리는 중인 도형을 화면에 올린다.
    fn present(&mut self) {
        if self.bits.is_null() { return; }
        if !self.drawing { self.tape.commit(&self.shapes); }
        self.last_bounds = None;
        let len = (self.w * self.h * 4) as usize;
        let buf = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        buf.copy_from_slice(self.base.data());
        let mut pm = PixmapMut::from_bytes(buf, self.w as u32, self.h as u32).unwrap();
        if let Some(s) = &self.current { draw_shape(&mut pm, s, Transform::identity()); }
        select::draw_overlay(self, &mut pm, Transform::identity());
        if let (Tool::Eraser, Some(e)) = (self.tool, self.eraser_pos) {
            if let Some(c) = PathBuilder::from_circle(e.0, e.1, ERASER_R) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(128, 128, 128, 200));
                pm.stroke_path(&c, &paint, &stroke_style(1.5), Transform::identity(), None);
            }
        }
        let r = self.monitors[self.mon_idx];
        let dst = POINT { x: r.left, y: r.top };
        let size = SIZE { cx: self.w, cy: self.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            GdiFlush();
            UpdateLayeredWindow(self.overlay, null_mut(), &dst, &size, self.mem_dc, &src, 0, &blend, ULW_ALPHA);
        }
    }

    fn redraw_all(&mut self) { self.rebuild_base(); self.present(); }

    /// 그리는 중인 도형 주변(이전 프레임 영역 포함)만 갱신한다.
    fn present_partial(&mut self) {
        if self.bits.is_null() { return; }
        let mut cur: Option<(f32, f32, f32, f32)> = None;
        fn add(cur: &mut Option<(f32, f32, f32, f32)>, b: (f32, f32, f32, f32)) {
            *cur = Some(match *cur { None => b, Some(c) => (c.0.min(b.0), c.1.min(b.1), c.2.max(b.2), c.3.max(b.3)) });
        }
        if let Some(s) = &self.current {
            let pad = s.width / 2.0 + if s.tool == Tool::Arrow { (s.width * 4.0).max(16.0) } else { 0.0 } + 3.0;
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in &s.pts { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
            add(&mut cur, (x0 - pad, y0 - pad, x1 + pad, y1 + pad));
        }
        if let (Tool::Eraser, Some(e)) = (self.tool, self.eraser_pos) {
            let r = ERASER_R + 3.0;
            add(&mut cur, (e.0 - r, e.1 - r, e.0 + r, e.1 + r));
        }
        if let Some(b) = select::overlay_bounds(self) { add(&mut cur, b); }
        let now = cur;
        if let Some(l) = self.last_bounds { add(&mut cur, l); }
        self.last_bounds = now;
        let Some(b) = cur else { return };
        let x0 = (b.0.floor() as i32).clamp(0, self.w);
        let y0 = (b.1.floor() as i32).clamp(0, self.h);
        let x1 = (b.2.ceil() as i32).clamp(0, self.w);
        let y1 = (b.3.ceil() as i32).clamp(0, self.h);
        let (rw, rh) = (x1 - x0, y1 - y0);
        if rw <= 0 || rh <= 0 { return; }

        // 작은 임시 버퍼에 base 영역 복사 + 도형 그리기
        let mut tmp = Pixmap::new(rw as u32, rh as u32).unwrap();
        let stride = (self.w * 4) as usize;
        let row = (rw * 4) as usize;
        {
            let src = self.base.data();
            let dst = tmp.data_mut();
            for y in 0..rh as usize {
                let so = (y0 as usize + y) * stride + x0 as usize * 4;
                dst[y * row..(y + 1) * row].copy_from_slice(&src[so..so + row]);
            }
        }
        let t = Transform::from_translate(-x0 as f32, -y0 as f32);
        {
            let mut pm = tmp.as_mut();
            if let Some(s) = &self.current { draw_shape(&mut pm, s, t); }
            select::draw_overlay(self, &mut pm, t);
            if let (Tool::Eraser, Some(e)) = (self.tool, self.eraser_pos) {
                if let Some(c) = PathBuilder::from_circle(e.0, e.1, ERASER_R) {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.set_color(Color::from_rgba8(128, 128, 128, 200));
                    pm.stroke_path(&c, &paint, &stroke_style(1.5), t, None);
                }
            }
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) };
        let src = tmp.data();
        for y in 0..rh as usize {
            let o = (y0 as usize + y) * stride + x0 as usize * 4;
            buf[o..o + row].copy_from_slice(&src[y * row..(y + 1) * row]);
        }
        let size = SIZE { cx: self.w, cy: self.h };
        let srcpt = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dirty = RECT { left: x0, top: y0, right: x1, bottom: y1 };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: null_mut(), pptDst: null(), psize: &size, hdcSrc: self.mem_dc, pptSrc: &srcpt,
            crKey: 0, pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: &dirty,
        };
        unsafe {
            GdiFlush();
            if UpdateLayeredWindowIndirect(self.overlay, &info) == 0 {
                // 실패 시 전체 갱신으로 대체
                self.present();
            }
        }
    }

    /// 선택된 모니터 크기에 맞게 오버레이와 버퍼를 다시 만든다.
    fn setup_monitor(&mut self) {
        unsafe { presenter::command(self, 22); }
        let r = self.monitors[self.mon_idx];
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        unsafe {
            if !self.dib.is_null() {
                SelectObject(self.mem_dc, self.old_bmp);
                DeleteObject(self.dib);
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // top-down
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = null_mut();
            self.dib = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            self.bits = bits as *mut u8;
            self.old_bmp = SelectObject(self.mem_dc, self.dib);
            SetWindowPos(self.overlay, HWND_TOPMOST, r.left, r.top, w, h, SWP_NOACTIVATE);
        }
        self.w = w;
        self.h = h;
        self.base = Pixmap::new(w as u32, h as u32).unwrap();
        self.redraw_all();
    }

    fn edited(&mut self) {
        if self.tape.playing.is_some() { self.tape.cancel_playback(); self.rebuild_base(); }
        self.tape.pending = self.tape.recording.is_some();
        if self.pages.view.is_some() { self.pages.dirty = Some(std::time::Instant::now()); }
    }

    fn snapshot(&mut self) {
        self.edited();
        self.undo.push(self.shapes.clone());
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
    }

    fn do_undo(&mut self) {
        select::clear();
        if let Some(prev) = self.undo.pop() {
            self.edited();
            self.redo.push(std::mem::replace(&mut self.shapes, prev));
            self.redraw_all();
        }
    }

    fn do_redo(&mut self) {
        select::clear();
        if let Some(next) = self.redo.pop() {
            self.edited();
            self.undo.push(std::mem::replace(&mut self.shapes, next));
            self.redraw_all();
        }
    }

    fn clear_all(&mut self) {
        if self.shapes.is_empty() { return; }
        select::clear();
        self.snapshot();
        self.shapes.clear();
        if self.lesson.gif { self.tape.start(&self.shapes); }
        self.redraw_all();
    }

    fn set_tool(&mut self, t: Tool) {
        if t != Tool::Text { unsafe { text::commit_text(self); } }
        if t != Tool::Select { select::clear(); }
        self.tool = t;
        self.eraser_pos = None;
        unsafe {
            let ex = GetWindowLongPtrW(self.overlay, GWL_EXSTYLE) as u32;
            let ex = if t == Tool::Cursor { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
            SetWindowLongPtrW(self.overlay, GWL_EXSTYLE, ex as isize);
        }
        if t != Tool::Cursor && !self.visible { self.set_visible(true); }
        self.present();
        self.refresh_toolbar();
    }

    fn set_visible(&mut self, v: bool) {
        self.visible = v;
        unsafe {
            ShowWindow(self.overlay, if v { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if v { self.fx.raise(); self.lesson.raise(); SetWindowPos(self.toolbar, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        }
        if v { self.present(); }
        self.refresh_toolbar();
    }

    fn set_board(&mut self, b: Board) {
        self.board = b;
        self.redraw_all();
        self.refresh_toolbar();
    }

    fn select_monitor(&mut self, i: usize) {
        self.monitors = enum_monitors();
        self.mon_idx = i.min(self.monitors.len() - 1);
        self.setup_monitor();
        if self.lesson.gif {self.tape.start(&self.shapes); }
        self.place_toolbar();
        save_monitor(&self.monitors[self.mon_idx]);
    }

    /// 툴바를 선택된 모니터의 오른쪽 가운데에 둔다.
    fn place_toolbar(&mut self) {
        let r = self.monitors[self.mon_idx];
        unsafe {
            // 먼저 해당 모니터로 옮겨서 그 모니터의 DPI를 얻는다
            SetWindowPos(self.toolbar, HWND_TOPMOST, r.left + 10, r.top + 10, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            let (w, h) = tb_size(tb_scale(self.toolbar));
            let x = r.right - w - 8;
            let y = r.top + ((r.bottom - r.top) - h).max(0) / 2;
            render_toolbar(self.toolbar, Some(POINT { x, y }));
        }
    }

    fn refresh_toolbar(&self) { unsafe { render_toolbar(self.toolbar, None); } }

    fn flash(&mut self, msg: &str) {
        self.status = msg.to_string();
        self.refresh_toolbar();
        unsafe { SetTimer(self.toolbar, 1, 2500, None); }
    }
}

// ───────────────────────── 지우개 (선 단위) ─────────────────────────

fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
    let (x, y) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()
}

fn shape_segments(s: &Shape) -> Vec<((f32, f32), (f32, f32))> {
    let p = &s.pts;
    if p.is_empty() { return vec![]; }
    let (a, b) = (p[0], p[p.len() - 1]);
    match s.tool {
        Tool::Pen | Tool::Highlighter => {
            if p.len() == 1 { vec![(a, a)] } else { p.windows(2).map(|w| (w[0], w[1])).collect() }
        }
        Tool::Rect => vec![(a, (b.0, a.1)), ((b.0, a.1), b), (b, (a.0, b.1)), ((a.0, b.1), a)],
        Tool::Ellipse => {
            let (cx, cy, rx, ry) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0);
            let n = 64;
            let pt = |i: usize| {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                (cx + rx * t.cos(), cy + ry * t.sin())
            };
            (0..n).map(|i| (pt(i), pt(i + 1))).collect()
        }
        _ => vec![(a, b)],
    }
}

fn shape_hit(s: &Shape, p: (f32, f32), r: f32) -> bool {
    if s.tool == Tool::Text {
        let (a, b) = (s.pts[0], s.pts[s.pts.len() - 1]);
        return p.0 >= a.0 - r && p.0 <= b.0 + r && p.1 >= a.1 - r && p.1 <= b.1 + r;
    }
    let lim = r + s.width / 2.0;
    shape_segments(s).iter().any(|&(a, b)| seg_dist(p, a, b) <= lim)
}

fn erase_at(app: &mut App, p: (f32, f32)) {
    // 이전 위치에서 현재 위치까지 촘촘히 검사
    let from = app.eraser_pos.unwrap_or(p);
    let dist = ((p.0 - from.0).powi(2) + (p.1 - from.1).powi(2)).sqrt();
    let steps = (dist / 4.0).ceil().max(1.0) as usize;
    let probes: Vec<(f32, f32)> = (0..=steps)
        .map(|i| { let t = i as f32 / steps as f32; (from.0 + (p.0 - from.0) * t, from.1 + (p.1 - from.1) * t) })
        .collect();
    let hit = app.shapes.iter().any(|s| probes.iter().any(|&q| shape_hit(s, q, ERASER_R)));
    app.eraser_pos = Some(p);
    if hit {
        if !app.erased_this_drag { app.snapshot(); app.erased_this_drag = true; }
        app.shapes.retain(|s| !probes.iter().any(|&q| shape_hit(s, q, ERASER_R)));
        app.rebuild_base();
        app.present();
    } else {
        app.present_partial();
    }
}

// ───────────────────────── 모니터 / 캡처 ─────────────────────────

fn enum_monitors() -> Vec<RECT> {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let v = &mut *(data as *mut Vec<(RECT, bool)>);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut mi) != 0 {
            v.push((mi.rcMonitor, mi.dwFlags & MONITORINFOF_PRIMARY != 0));
        }
        1
    }
    let mut v: Vec<(RECT, bool)> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cb), &mut v as *mut _ as LPARAM); }
    v.sort_by_key(|(r, _)| (r.left, r.top));
    v.into_iter().map(|(r, _)| r).collect()
}

fn primary_index(mons: &[RECT]) -> usize {
    mons.iter().position(|r| r.left == 0 && r.top == 0).unwrap_or(0)
}

#[cfg(target_os = "macos")]
fn copy_to_clipboard(_owner: HWND, bgra: &[u8], w: i32, h: i32) -> bool {
    let mut rgba = bgra.to_vec();
    for c in rgba.chunks_exact_mut(4) { c.swap(0, 2); }
    let mut out = vec![];
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let Ok(mut wr) = enc.write_header() else { return false };
        if wr.write_image_data(&rgba).is_err() { return false; }
    }
    unsafe { copy_png(&out) }
}

#[cfg(windows)]
fn copy_to_clipboard(owner: HWND, bgra: &[u8], w: i32, h: i32) -> bool {
    unsafe {
        let hdr = std::mem::size_of::<BITMAPINFOHEADER>();
        let size = hdr + bgra.len();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, size);
        if hmem.is_null() { return false; }
        let p = GlobalLock(hmem) as *mut u8;
        let mut bih: BITMAPINFOHEADER = std::mem::zeroed();
        bih.biSize = hdr as u32;
        bih.biWidth = w;
        bih.biHeight = h; // bottom-up (호환성)
        bih.biPlanes = 1;
        bih.biBitCount = 32;
        bih.biCompression = BI_RGB;
        bih.biSizeImage = bgra.len() as u32;
        std::ptr::copy_nonoverlapping(&bih as *const _ as *const u8, p, hdr);
        let row = (w * 4) as usize;
        for y in 0..h as usize {
            let src = &bgra[(h as usize - 1 - y) * row..][..row];
            std::ptr::copy_nonoverlapping(src.as_ptr(), p.add(hdr + y * row), row);
        }
        GlobalUnlock(hmem);
        if OpenClipboard(owner) == 0 { GlobalFree(hmem); return false; }
        EmptyClipboard();
        let ok = !SetClipboardData(8 /* CF_DIB */, hmem).is_null();
        CloseClipboard();
        if !ok { GlobalFree(hmem); }
        ok
    }
}

// ───────────────────────── 오버레이 창 ─────────────────────────

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    diag::overlay_msg(msg, wp, lp);
    let r = overlay_inner(hwnd, msg, wp, lp, a);
    r
}

unsafe fn overlay_inner(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, a: &mut App) -> LRESULT {
    match msg {
        // 펜/터치: 마우스 변환(길게 누르기 지연 등)을 거치지 않고 직접 처리
        #[cfg(windows)]
        0x0245 | 0x0246 | 0x0247 => { // WM_POINTERUPDATE / DOWN / UP
            use windows_sys::Win32::UI::Input::Pointer::*;
            const PT_PEN: i32 = 3;
            const PT_TOUCH: i32 = 2;
            let id = (wp & 0xffff) as u32;
            let mut ty: i32 = 0;
            GetPointerType(id, &mut ty as *mut i32 as *mut _);
            // 손바닥/손가락 터치는 판서에서 무시 (펜·마우스만)
            if ty == PT_TOUCH { return 0; }
            if ty != PT_PEN { return DefWindowProcW(hwnd, msg, wp, lp); }
            let mut pt = POINT { x: lo(lp) as i32, y: hi(lp) as i32 };
            ScreenToClient(hwnd, &mut pt);
            let clp = ((pt.y as u16 as isize) << 16) | (pt.x as u16 as isize);
            // 펜의 고해상도 좌표(HIMETRIC)를 화면 픽셀(소수점)로 변환
            let mon = a.monitors[a.mon_idx];
            let mut dev: RECT = std::mem::zeroed();
            let mut disp: RECT = std::mem::zeroed();
            let mut info: POINTER_INFO = std::mem::zeroed();
            GetPointerInfo(id, &mut info);
            let have_rects = GetPointerDeviceRects(info.sourceDevice, &mut dev, &mut disp) != 0
                && dev.right > dev.left && dev.bottom > dev.top;
            let to_px = |pi: &POINTER_INFO| -> (f32, f32) {
                if have_rects {
                    let x = disp.left as f32 + (pi.ptHimetricLocation.x - dev.left) as f32 * (disp.right - disp.left) as f32 / (dev.right - dev.left) as f32;
                    let y = disp.top as f32 + (pi.ptHimetricLocation.y - dev.top) as f32 * (disp.bottom - disp.top) as f32 / (dev.bottom - dev.top) as f32;
                    // 이상한 값이면 정수 좌표 사용
                    if (x - pi.ptPixelLocation.x as f32).abs() < 3.0 && (y - pi.ptPixelLocation.y as f32).abs() < 3.0 {
                        return (x - mon.left as f32, y - mon.top as f32);
                    }
                }
                ((pi.ptPixelLocation.x - mon.left) as f32, (pi.ptPixelLocation.y - mon.top) as f32)
            };
            match msg {
                0x0246 => {
                    // 펜 뒤쪽(지우개)으로 누르면 임시로 지우개
                    if ty == PT_PEN {
                        let mut pi: POINTER_PEN_INFO = std::mem::zeroed();
                        if GetPointerPenInfo(id, &mut pi) != 0 && pi.penFlags & 0x6 != 0 && a.tool != Tool::Eraser {
                            a.pen_eraser_restore = Some(a.tool);
                            a.tool = Tool::Eraser;
                        }
                    }
                    a.sub_pt = Some(to_px(&info));
                    overlay_inner(hwnd, WM_LBUTTONDOWN, 1, clp, a);
                }
                0x0245 => {
                    if a.drawing {
                        // 메시지 사이에 합쳐진 중간 좌표까지 모두 사용 (오래된 것부터)
                        let n = info.historyCount.clamp(1, 256);
                        let mut hist: Vec<POINTER_INFO> = vec![std::mem::zeroed(); n as usize];
                        let mut cnt = n;
                        if n > 1 && GetPointerInfoHistory(id, &mut cnt, hist.as_mut_ptr()) != 0 {
                            for pi in hist[..cnt as usize].iter().rev() {
                                a.sub_pt = Some(to_px(pi));
                                overlay_inner(hwnd, WM_MOUSEMOVE, 1, clp, a);
                            }
                        } else {
                            a.sub_pt = Some(to_px(&info));
                            overlay_inner(hwnd, WM_MOUSEMOVE, 1, clp, a);
                        }
                    }
                }
                _ => {
                    a.sub_pt = Some(to_px(&info));
                    if a.drawing { overlay_inner(hwnd, WM_LBUTTONUP, 0, clp, a); }
                    if let Some(t) = a.pen_eraser_restore.take() { a.tool = t; a.present(); }
                }
            }
            0
        }
        0x024B => 3, // WM_POINTERACTIVATE → PA_NOACTIVATE
        WM_SETCURSOR => {
            SetCursor(tray::cursor_for(a.tool));
            1
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            if a.sub_pt.is_none() && from_touch() { return 0; }
            pages::sync(a);
            if a.tape.playing.is_some() { a.tape.cancel_playback(); a.redraw_all(); }
            let from_pen = a.sub_pt.is_some();
            if FLY_PINNED { close_fly(a); }
            let p = a.sub_pt.take().or_else(precise).unwrap_or((lo(lp), hi(lp)));
            DOWN_AT = Some((std::time::Instant::now(), from_pen));
            // 펜 뒤쪽(지우개)으로 누르면 임시로 지우개 (macOS 태블릿)
            #[cfg(target_os = "macos")]
            if ERASER_TIP && a.tool != Tool::Eraser && a.tool != Tool::Cursor {
                a.pen_eraser_restore = Some(a.tool);
                a.tool = Tool::Eraser;
            }
            text::commit_text(a);
            if a.tool == Tool::Select { SetCapture(hwnd); a.drawing = true; select::down(a, p); return 0; }
            if a.tool == Tool::Text { text::begin_text(a, p); return 0; }
            SetCapture(hwnd);
            a.drawing = true;
            match a.tool {
                Tool::Cursor => {}
                Tool::Eraser => { a.erased_this_drag = false; a.eraser_pos = None; erase_at(a, p); }
                t => {
                    let free = matches!(t, Tool::Pen | Tool::Highlighter);
                    let pts = if free { vec![p] } else { vec![p, p] };
                    let width = if t == Tool::Highlighter { (SIZES[a.size] * 3.0).max(12.0) } else { SIZES[a.size] };
                    filter_reset(p);
                    a.current = Some(Shape { tool: t, color: a.palette[a.color], width, pts, text: String::new(), font: 0 });
                    a.present_partial();
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if !a.drawing { return 0; }
            if a.sub_pt.is_none() && from_touch() { return 0; }
            let mut p = a.sub_pt.take().or_else(precise).unwrap_or((lo(lp), hi(lp)));
            if a.tool == Tool::Eraser { erase_at(a, p); return 0; }
            if a.tool == Tool::Select { select::drag(a, p); return 0; }
            let shift = key_down(VK_SHIFT);
            if let Some(s) = a.current.as_mut() {
                match s.tool {
                    Tool::Pen | Tool::Highlighter => {
                        // 순간적으로 튀는 점은 버리고, 속도에 따라 살짝 다듬는다
                        let Some(q) = filter_point(p) else { return 0 };
                        let l = *s.pts.last().unwrap();
                        if (q.0 - l.0).abs() + (q.1 - l.1).abs() < 0.6 { return 0; }
                        s.pts.push(q);
                    }
                    _ => {
                        let st = s.pts[0];
                        if shift {
                            let (dx, dy) = (p.0 - st.0, p.1 - st.1);
                            match s.tool {
                                Tool::Line | Tool::Arrow => {
                                    // 수평/수직/45도 스냅
                                    let ang = dy.atan2(dx);
                                    let step = std::f32::consts::FRAC_PI_4;
                                    let snapped = (ang / step).round() * step;
                                    let len = (dx * dx + dy * dy).sqrt();
                                    p = (st.0 + len * snapped.cos(), st.1 + len * snapped.sin());
                                }
                                _ => {
                                    let m = dx.abs().max(dy.abs());
                                    p = (st.0 + m * dx.signum(), st.1 + m * dy.signum());
                                }
                            }
                        }
                        s.pts[1] = p;
                    }
                }
            }
            a.present_partial();
            0
        }
        WM_LBUTTONUP => {
            a.sub_pt = None;

            ReleaseCapture();
            a.drawing = false;
            if a.tool == Tool::Select { select::up(a); return 0; }
            // 마우스로 흉내 낸 펜 입력에서 1~2ms 만에 눌렀다 떼는 잡음 클릭은 버림 (진짜 펜 입력은 그대로)
            let chatter = matches!(DOWN_AT, Some((t, false)) if t.elapsed().as_millis() < 12);
            // 펜을 뗀 직후 같은 자리에서 아주 짧게 다시 닿아 생기는 점 (펜 입력)
            let quick = DOWN_AT.map_or(false, |(t, _)| t.elapsed().as_millis() < 25);
            let near_last_up = match (PEN_UP, a.current.as_ref().and_then(|s| s.pts.first().copied())) {
                (Some((t, q)), Some(p0)) => t.elapsed().as_millis() < 120 && (p0.0 - q.0).abs() + (p0.1 - q.1).abs() < 10.0,
                _ => false,
            };
            let tiny = a.current.as_ref().map_or(false, |s| matches!(s.tool, Tool::Pen | Tool::Highlighter) && s.pts.len() <= 2);
            if tiny && quick && near_last_up {
                a.current = None;
                diag::log("   bounce dot dropped");
            }
            // 획 끝: 다듬느라 덜 따라간 마지막 위치까지 이어 준다 (튄 점은 제외)
            if let Some(s) = a.current.as_mut() {
                if matches!(s.tool, Tool::Pen | Tool::Highlighter) {
                    let (end, pending) = filter_end();
                    let l = *s.pts.last().unwrap();
                    if !pending && (end.0 - l.0).abs() + (end.1 - l.1).abs() >= 0.6 { s.pts.push(end); }
                    PEN_UP = Some((std::time::Instant::now(), end));
                }
            }
            if chatter && a.current.as_ref().map_or(false, |s| s.pts.len() <= 2) {
                a.current = None;
                diag::log("   chatter click dropped");
            }
            if let Some(mut s) = a.current.take() {
                diag::stroke_end(s.pts.len());
                if s.tool == Tool::Pen && a.lesson.correct { correct::apply(&mut s); }
                a.snapshot();
                draw_shape(&mut a.base.as_mut(), &s, Transform::identity());
                a.shapes.push(std::rc::Rc::new(s));
            }
            a.eraser_pos = None;
            #[cfg(target_os = "macos")]
            if let Some(t) = a.pen_eraser_restore.take() { a.tool = t; }
            a.present();
            0
        }
        WM_DISPLAYCHANGE => {
            if a.time.open(){time_screen::command(a,0);}
            a.monitors = enum_monitors();
            if a.mon_idx >= a.monitors.len() { a.mon_idx = 0; }
            a.setup_monitor();
            if a.lesson.gif { a.tape.start(&a.shapes); }
            0
        }
        WM_HOTKEY => { handle_hotkey(wp as i32); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

static mut DOWN_AT: Option<(std::time::Instant, bool)> = None;
static mut PEN_UP: Option<(std::time::Instant, (f32, f32))> = None;

// ── 필기 보정: 튀는 점 제거 + 속도 적응형 다듬기 ──
static mut F_RAW: (f32, f32) = (0.0, 0.0);
static mut F_SM: (f32, f32) = (0.0, 0.0);
static mut F_PEND: Option<(f32, f32)> = None;

fn filter_reset(p: (f32, f32)) { unsafe { F_RAW = p; F_SM = p; F_PEND = None; } }

fn filter_point(p: (f32, f32)) -> Option<(f32, f32)> {
    // 한 샘플(약 4ms) 사이에 이만큼 넘게 움직이면 비정상 점으로 의심
    const JUMP: f32 = 60.0;
    let d = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    unsafe {
        if let Some(pd) = F_PEND.take() {
            // 다음 점이 원래 자리 근처로 돌아왔으면 튄 점 → 버림. 아니면 실제로 빠르게 움직인 것
            if d(p, F_RAW) >= JUMP * 0.5 { F_RAW = pd; F_SM = pd; }
        }
        if d(p, F_RAW) > JUMP { F_PEND = Some(p); return None; }
        // 느릴수록 많이, 빠를수록 적게 다듬는다 (지연 최소화)
        let v = d(p, F_SM);
        let k = (0.45 + v / 12.0).min(1.0);
        F_SM = (F_SM.0 + (p.0 - F_SM.0) * k, F_SM.1 + (p.1 - F_SM.1) * k);
        F_RAW = p;
        Some(F_SM)
    }
}

/// (마지막 실제 위치, 튄 점 대기 중인지)
fn filter_end() -> ((f32, f32), bool) { unsafe { let r = (F_RAW, F_PEND.is_some()); F_PEND = None; r } }

// ───────────────────────── 단축키 ─────────────────────────

/// Ctrl+Alt+Shift + 키 (일반 프로그램 단축키와 겹치지 않도록)
const HOTKEYS: [(i32, u16, &str); 29] = [
    (1, b'C' as u16, "전체 화면 캡처"),
    (2, b'D' as u16, "펜/커서"),
    (3, b'V' as u16, "보기"), // H는 다른 프로그램이 사용 중
    (4, b'Z' as u16, "되돌리기"),
    (5, b'Y' as u16, "다시실행"),
    (6, b'P' as u16, "펜"),
    (7, b'E' as u16, "지우개"),
    (8, b'L' as u16, "선"),
    (9, b'R' as u16, "도형"),
    (10, b'X' as u16, "전체삭제"),
    (11, b'B' as u16, "보드"),
    (12, 0xDD, "굵게"),
    (13, 0xDB, "가늘게"),
    (14, 0xBE, "다음 색"),
    (15, 0xBC, "이전 색"),
    (16, b'T' as u16, "툴바 숨기기"),
    (17, b'S' as u16, "스포트라이트"),
    (18, b'M' as u16, "돋보기"),
    (19, b'F' as u16, "화면 확대"),
    (20, 0xBD, "배율 또는 반경 줄이기"),
    (21, 0xBB, "배율 또는 반경 늘리기"),
    (22, b'Q' as u16, "효과 끄기"),
    (25, b'A' as u16, "도형 보정"),
    (26, b'K' as u16, "전체화면 KST 시계"),
    (27, b'U' as u16, "전체화면 타이머"),
    (28, b'G' as u16, "타이머 시작 / 정지"),
    (29, b'N' as u16, "GIF 함께 저장"),
    (30, b'O' as u16, "판서 재생"),
    (31, b'W' as u16, "영역 캡처"),
];

fn handle_hotkey(id: i32) {
    let a = app();
    unsafe {
        match id {
            _ if a.region.is_some() => return,
            26..=28 => time_screen::command(a,id),
            101 if a.fx.zoomed() => presenter::command(a,20),
            102 if a.fx.zoomed() => presenter::command(a,21),
            _ if a.time.open() => return,
            1 | 31 => export::capture(a,id==31),
            2 => a.set_tool(if a.tool == Tool::Cursor { Tool::Pen } else { Tool::Cursor }),
            3 => { let v = !a.visible; a.set_visible(v) }
            4 => a.do_undo(),
            5 => a.do_redo(),
            6 => { a.pen_kind=Tool::Pen; a.set_tool(Tool::Pen); }
            7 => a.set_tool(Tool::Eraser),
            8 => toolbar_click(a, Act::LineGroup, 0.0, 0.0),
            9 => toolbar_click(a, Act::ShapeGroup, 0.0, 0.0),
            10 => a.clear_all(),
            11 => toolbar_click(a, Act::BoardGroup, 0.0, 0.0),
            12 => { a.size = (a.size + 1).min(SIZES.len() - 1); pen_if_idle(a); }
            13 => { a.size = a.size.saturating_sub(1); pen_if_idle(a); }
            14 => { a.color = (a.color + 1) % 8; pen_if_idle(a); }
            15 => { a.color = (a.color + 7) % 8; pen_if_idle(a); }
            16 => tray::toggle(a),
            17..=22 => presenter::command(a,id),
            25 | 29 | 30 => lesson::command(a, id),
            _ => {}
        }
    }
    a.refresh_toolbar();
}
// ───────────────────────── 툴바 ─────────────────────────
// 세로 한 줄(EpicPen과 비슷한 크기) + 마우스를 올리면 옆으로 펼쳐지는 패널.
// Lucide 아이콘 (ISC License, https://lucide.dev)

const MOUSE_LEAVE: u32 = 0x02A3;
const M: f32 = 10.0;   // 그림자 여백
const PW: f32 = 44.0;  // 툴바 패널 폭
const TBW: f32 = 40.0; // 툴바 버튼 폭
const TBH: f32 = 36.0; // 툴바 버튼 높이
const BS: f32 = 36.0;  // 패널 버튼 크기
const SW: f32 = 19.0;  // 툴바 색상 칸
const PICK_W: f32 = 128.0; // 컬러피커 폭

#[derive(Clone, Copy, PartialEq)]
enum Fly { Pointers, Shots, Pen, Line, Shape, Size, Color, Board, More, Font }

#[derive(Clone, Copy, PartialEq)]
enum It { Caption(&'static str), Sep, Btn(Act), Preview }

type Item = (f32, f32, f32, f32, It);

/// 설정에서 고르는 툴바 크기 배율
const UI_SCALES: [f32; 5] = [0.8, 0.9, 1.0, 1.15, 1.3];
static mut UI_SCALE: usize = 2;

fn ui_scale_cfg() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Inkboard").join("toolbar_scale.txt")
}
fn load_ui_scale() {
    if let Ok(s) = std::fs::read_to_string(ui_scale_cfg()) {
        if let Ok(i) = s.trim().parse::<usize>() { if i < UI_SCALES.len() { unsafe { UI_SCALE = i; } } }
    }
}

fn tb_scale(hwnd: HWND) -> f32 {
    unsafe {
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0 * UI_SCALES[UI_SCALE];
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return scale;
        }
        let height = info.rcMonitor.bottom - info.rcMonitor.top;
        scale.min((height - 1).max(1) as f32 / tb_items().1)
    }
}

unsafe fn set_ui_scale(a: &mut App, i: usize) {
    if i == UI_SCALE { return; }
    UI_SCALE = i;
    let f = ui_scale_cfg();
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(f, i.to_string());
    // 툴바가 화면 밖으로 나가면 제자리로
    render_toolbar(a.toolbar, None);
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(a.toolbar, &mut r);
    let m = a.monitors[a.mon_idx];
    if r.bottom > m.bottom || r.right > m.right || r.top < m.top || r.left < m.left { a.place_toolbar(); }
    // 열린 설정 패널도 새 크기로 다시 열기
    let s = tb_scale(a.toolbar);
    if let Some((_, y, _, h)) = item_rect(&tb_items().0, Act::More) {
        close_fly(a);
        open_fly(a, Fly::More, y * s, h * s, false);
        FLY_PINNED = true;
    }
}

fn is_pen(t: Tool) -> bool { matches!(t, Tool::Pen | Tool::Highlighter | Tool::Text) }
fn is_line(t: Tool) -> bool { matches!(t, Tool::Line | Tool::Dashed | Tool::Arrow) }
fn is_shape(t: Tool) -> bool { matches!(t, Tool::Rect | Tool::Ellipse) }

/// 마우스를 올리면 패널이 열리는 버튼
fn group_of(act: Act) -> Option<Fly> {
    match act {
        Act::PointerMenu => Some(Fly::Pointers),
        Act::Capture => Some(Fly::Shots),
        Act::PenGroup => Some(Fly::Pen),
        Act::LineGroup => Some(Fly::Line),
        Act::ShapeGroup => Some(Fly::Shape),
        Act::SizeBtn => Some(Fly::Size),
        Act::BoardGroup => Some(Fly::Board),
        Act::Color(CUSTOM_SLOT) => Some(Fly::Color),
        Act::More => Some(Fly::More),
        _ => None,
    }
}

fn tb_items() -> (Vec<Item>, f32) {
    let mut v = vec![];
    let bx = M + (PW - TBW) / 2.0;
    let mut y = M + 3.0;
    let groups: [&[Act]; 5] = [
        &[Act::Visible, Act::PointerMenu, Act::Clock],
        &[Act::Tool(Tool::Cursor), Act::Tool(Tool::Select), Act::PenGroup, Act::LineGroup, Act::ShapeGroup, Act::SizeBtn],
        &[Act::BoardGroup, Act::Undo, Act::Redo, Act::Tool(Tool::Eraser), Act::Clear, Act::Capture],
        &[Act::ColorBtn],
        &[Act::More],
    ];
    for (gi, g) in groups.iter().enumerate() {
        if gi > 0 {
            v.push((M + 6.0, y + 3.0, PW - 12.0, 1.0, It::Sep));
            y += 7.0;
        }
        for act in g.iter() {
            if *act == Act::ColorBtn {
                // 색상 8개 (2열 x 4행)
                for r in 0..4 {
                    for c in 0..2 {
                        v.push((bx + c as f32 * (SW + 2.0), y, SW, SW, It::Btn(Act::Color(r * 2 + c))));
                    }
                    y += SW + 2.0;
                }
                y -= 2.0;
                continue;
            }
            v.push((bx, y, TBW, TBH, It::Btn(*act)));
            y += TBH;
        }
    }
    y += 3.0;
    (v, y + M)
}

fn tb_size(s: f32) -> (i32, i32) {
    let (_, h) = tb_items();
    (((PW + 2.0 * M) * s).ceil() as i32, (h * s).ceil() as i32)
}

fn scale_items(v: Vec<Item>, s: f32) -> Vec<Item> {
    v.into_iter().map(|(x, y, w, h, it)| (x * s, y * s, w * s, h * s, it)).collect()
}

fn fly_items(f: Fly, a: &App) -> (Vec<Item>, f32, f32) {
    let b = |act: Act| (It::Btn(act), BS, BS);
    let rows: Vec<Vec<(It, f32, f32)>> = match f {
        Fly::Pointers => vec![vec![b(Act::Effect(17)), b(Act::Effect(18)), b(Act::Effect(19)), b(Act::Effect(22))]],
        Fly::Shots => vec![vec![b(Act::FullShot), b(Act::AreaShot)]],
        Fly::Pen => vec![[Tool::Pen, Tool::Highlighter, Tool::Text].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Line => vec![[Tool::Line, Tool::Dashed, Tool::Arrow].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Shape => vec![[Tool::Rect, Tool::Ellipse].iter().map(|t| b(Act::Tool(*t))).collect()],
        Fly::Size => vec![(0..SIZES.len()).map(|i| (It::Btn(Act::Size(i)), 30.0, BS)).collect()],
        Fly::Board => vec![vec![b(Act::Board(Board::Transparent)), b(Act::Board(Board::White)), b(Act::Board(Board::Dark))]],
        Fly::Color => {
            let cell = (PICK_W - 3.0 * 2.0) / 4.0;
            let mut r: Vec<Vec<(It, f32, f32)>> = (0..4)
                .map(|row| (0..4).map(|c| (It::Btn(Act::Preset(row * 4 + c)), cell, cell)).collect())
                .collect();
            r.push(vec![(It::Btn(Act::Sv), PICK_W, PICK_W * 0.72)]);
            r.push(vec![(It::Btn(Act::Hue), PICK_W, 14.0)]);
            r.push(vec![(It::Preview, PICK_W - 50.0, 26.0), (It::Btn(Act::CustomPick), 48.0, 26.0)]);
            r
        }
        Fly::Font => {
            let mut r: Vec<Vec<(It, f32, f32)>> = (0..text::avail_count()).map(|i| vec![(It::Btn(Act::FontChoice(i)), 210.0, 32.0)]).collect();
            r.push(vec![(It::Btn(Act::FontPick), 210.0, 32.0)]);
            r
        }
        Fly::More => return settings::layout(a),
    };
    let p = 6.0;
    let mut v = vec![];
    let mut y = M + p;
    let mut maxw: f32 = 0.0;
    for (ri, row) in rows.iter().enumerate() {
        let sep = (ri == 4 && f == Fly::Color) || (f == Fly::Font && ri + 1 == rows.len());
        if sep {
            v.push((M + p, y + 3.0, 0.0, 1.0, It::Sep));
            y += 7.0;
        }
        let mut x = M + p;
        let mut rh: f32 = 0.0;
        for (it, w, h) in row {
            v.push((x, y, *w, *h, *it));
            x += w + 2.0;
            rh = rh.max(*h);
        }
        maxw = maxw.max(x - 2.0 - M - p);
        y += rh + if f == Fly::Color && ri >= 4 { 6.0 } else { 2.0 };
    }
    for it in v.iter_mut() {
        if it.4 == It::Sep { it.2 = maxw; }
    }
    (v, maxw + 2.0 * p + 2.0 * M, y - 2.0 + p + M)
}

fn find_act(items: &[Item], x: i32, y: i32) -> Option<(Act, f32, f32)> {
    let (x, y) = (x as f32, y as f32);
    items.iter().find_map(|&(lx, ly, w, h, it)| match it {
        It::Btn(a) if x >= lx && x < lx + w && y >= ly && y < ly + h => Some((a, ly, h)),
        _ => None,
    })
}

fn item_rect(items: &[Item], act: Act) -> Option<(f32, f32, f32, f32)> {
    items.iter().find_map(|&(x, y, w, h, it)| if it == It::Btn(act) { Some((x, y, w, h)) } else { None })
}

/// BGRA 버퍼용 색 (R/B 교환)
fn col(r: u8, g: u8, b: u8, a: u8) -> Color { Color::from_rgba8(b, g, r, a) }
/// SVG에 넣을 색 문자열 (역시 R/B 교환)
fn hex(r: u8, g: u8, b: u8) -> String { format!("#{:02x}{:02x}{:02x}", b, g, r) }

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.4477 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + k, x + k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, c: Color) {
    if let Some(p) = path {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(c);
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn outline(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, c: Color, w: f32) {
    if let Some(p) = path {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(c);
        pm.stroke_path(&p, &paint, &stroke_style(w), Transform::identity(), None);
    }
}

fn lucide(name: &str) -> &'static str {
    match name {
        "cursor" => r#"<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"/>"#,
        "pen" => r#"<path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/>"#,
        "highlighter" => r#"<path d="m9 11-6 6v3h9l3-3"/><path d="m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"/>"#,
        "type" => r#"<path d="M12 4v16"/><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"/><path d="M9 20h6"/>"#,
        "font" => r#"<path d="M21 14h-5"/><path d="M16 16v-3.5a2.5 2.5 0 0 1 5 0V16"/><path d="M4.5 13h6"/><path d="m3 16 4.5-9 4.5 9"/>"#,
        "reset" => r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#,
        "move" => r#"<path d="M12 2v20"/><path d="m15 19-3 3-3-3"/><path d="m19 9 3 3-3 3"/><path d="M2 12h20"/><path d="m5 9-3 3 3 3"/><path d="m9 5 3-3 3 3"/>"#,
        "file-text" => r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#,
        "line" => r#"<path d="M5 19 19 5"/>"#,
        "dashed" => r#"<path d="M5 19l2.5-2.5"/><path d="M10.75 13.25l2.5-2.5"/><path d="M16.5 7.5 19 5"/>"#,
        "square" => r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#,
        "circle" => r#"<circle cx="12" cy="12" r="9"/>"#,
        "arrow" => r#"<path d="M7 7h10v10"/><path d="M7 17 17 7"/>"#,
        "eraser" => r#"<path d="m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21"/><path d="M22 21H7"/><path d="m5 11 9 9"/>"#,
        "eye" => r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#,
        "crop" => r#"<path d="M6 2v14a2 2 0 0 0 2 2h14M2 6h14a2 2 0 0 1 2 2v14"/>"#,
        "scan" => r#"<path d="M4 7V6a2 2 0 0 1 2-2h1m10 0h1a2 2 0 0 1 2 2v1m0 10v1a2 2 0 0 1-2 2h-1m-10 0H6a2 2 0 0 1-2-2v-1"/><circle cx="12" cy="12" r="4"/>"#,
        "zoom-in" => r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.35-4.35M11 8v6M8 11h6"/>"#,
        "clock" => r#"<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>"#,
        "timer" => r#"<path d="M10 2h4m-2 12 3-3"/><circle cx="12" cy="14" r="8"/>"#,
        "maximize" => r#"<path d="M8 3H3v5m13-5h5v5M3 16v5h5m8 0h5v-5"/>"#,
        "eye-off" => r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>"#,
        "undo" => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>"#,
        "redo" => r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"/>"#,
        "trash" => r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>"#,
        "camera" => r#"<path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3"/>"#,
        "check" => r#"<path d="M20 6 9 17l-5-5"/>"#,
        "monitor" => r#"<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#,
        "ban" => r#"<circle cx="12" cy="12" r="10"/><path d="m4.93 4.93 14.14 14.14"/>"#,
        "power" => r#"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"#,
        "pipette" => r#"<path d="m2 22 1-1h3l9-9"/><path d="M3 21v-3l9-9"/><path d="m15 6 3.4-3.4a2.1 2.1 0 1 1 3 3L18 9l.4.4a2.1 2.1 0 1 1-3 3l-3.8-3.8a2.1 2.1 0 1 1 3-3l.4.4Z"/>"#,
        "folder-pen" => r#"<path d="M2 11.5V5a2 2 0 0 1 2-2h3.9c.7 0 1.3.3 1.7.9l.8 1.2c.4.6 1 .9 1.7.9H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9.5"/><path d="M11.378 13.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z"/>"#,
        "folder" => r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#,
        "ellipsis" => r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#,
        "square-dashed" => r#"<path d="M5 3a2 2 0 0 0-2 2"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M9 3h1"/><path d="M9 21h1"/><path d="M14 3h1"/><path d="M14 21h1"/><path d="M3 9v1"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M21 14v1"/>"#,
        _ => "",
    }
}

fn icon(pm: &mut PixmapMut, body: &str, color: &str, cx: f32, cy: f32, size: f32) {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    );
    if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) {
        let k = size / 24.0;
        let t = Transform::from_scale(k, k).post_translate(cx - size / 2.0, cy - size / 2.0);
        resvg::render(&tree, t, pm);
    }
}

fn tool_icon(t: Tool) -> &'static str {
    match t {
        Tool::Cursor => "cursor", Tool::Select => "move", Tool::Pen => "pen", Tool::Highlighter => "highlighter", Tool::Text => "type",
        Tool::Line => "line", Tool::Dashed => "dashed", Tool::Rect => "square", Tool::Ellipse => "circle",
        Tool::Arrow => "arrow", Tool::Eraser => "eraser",
    }
}

const CUSTOM_SLOT: usize = 7;

/// 자유색상 패널의 자주 쓰는 색 16개
const PRESETS: [[u8; 3]; 16] = [
    // 무채색 / 따뜻한 색 / 차가운 색 / 보조색 (모두 부드러운 톤)
    [0xff, 0xff, 0xff], [0xbf, 0xc4, 0xcc], [0x6b, 0x72, 0x80], [0x11, 0x14, 0x18],
    [0xf2, 0x8b, 0x82], [0xe5, 0x53, 0x4b], [0xf6, 0xad, 0x55], [0xf2, 0xd4, 0x5c],
    [0x81, 0xc9, 0x95], [0x2e, 0x9e, 0x6e], [0x8a, 0xb4, 0xf8], [0x3b, 0x6f, 0xd8],
    [0xc5, 0x8a, 0xf9], [0x8e, 0x6b, 0xd8], [0xf4, 0x8f, 0xb1], [0xa1, 0x88, 0x7f],
];

fn hsv2rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (x * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn rgb2hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 { 0.0 }
        else if mx == r { ((g - b) / d).rem_euclid(6.0) / 6.0 }
        else if mx == g { ((b - r) / d + 2.0) / 6.0 }
        else { ((r - g) / d + 4.0) / 6.0 };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn fill_rainbow(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, x0: f32, x1: f32) {
    let Some(p) = path else { return };
    let stops: Vec<tiny_skia::GradientStop> = (0..=12)
        .map(|k| { let c = hsv2rgb((k as f32 / 12.0) % 1.0, 1.0, 1.0); tiny_skia::GradientStop::new(k as f32 / 12.0, col(c[0], c[1], c[2], 255)) })
        .collect();
    if let Some(sh) = tiny_skia::LinearGradient::new(
        tiny_skia::Point::from_xy(x0, 0.0), tiny_skia::Point::from_xy(x1, 0.0),
        stops, tiny_skia::SpreadMode::Pad, Transform::identity(),
    ) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = sh;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// 채도/명도 사각형
fn draw_sv(pm: &mut PixmapMut, x: f32, y: f32, w: f32, h: f32, hue: f32, s: f32) {
    let (iw, ih) = (w.ceil().max(1.0) as u32, h.ceil().max(1.0) as u32);
    let Some(mut tmp) = Pixmap::new(iw, ih) else { return };
    let d = tmp.data_mut();
    for yy in 0..ih {
        let v = 1.0 - yy as f32 / (ih - 1).max(1) as f32;
        for xx in 0..iw {
            let c = hsv2rgb(hue, xx as f32 / (iw - 1).max(1) as f32, v);
            let i = ((yy * iw + xx) * 4) as usize;
            d[i] = c[2]; d[i + 1] = c[1]; d[i + 2] = c[0]; d[i + 3] = 255;
        }
    }
    if let Some(path) = rrect(x, y, w, h, 6.0 * s) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = tiny_skia::Pattern::new(tmp.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Nearest, 1.0, Transform::from_translate(x, y));
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_panel(pm: &mut PixmapMut, w: f32, h: f32, s: f32) {
    let (m, pw, ph) = (M * s, w - 2.0 * M * s, h - 2.0 * M * s);
    for i in 1..=8 {
        let d = i as f32 * s;
        fill(pm, rrect(m - d, m - d + 2.0 * s, pw + 2.0 * d, ph + 2.0 * d, 12.0 * s + d), col(0, 0, 0, (14 - i) as u8));
    }
    fill(pm, rrect(m, m, pw, ph, 9.0 * s), col(28, 30, 35, 245));
    outline(pm, rrect(m + 0.5, m + 0.5, pw - 1.0, ph - 1.0, 9.0 * s), col(255, 255, 255, 22), 1.0);
}

/// 툴바와 플라이아웃이 공통으로 쓰는 항목 그리기
fn draw_item(pm: &mut PixmapMut, a: &App, (x, y, bw, bh, it): Item, s: f32, hovered: bool) {
    let (cx, cy) = (x + bw / 2.0, y + bh / 2.0);
    let fg = hex(0xe8, 0xea, 0xed);
    let dim = hex(0x6b, 0x70, 0x78);
    let white = hex(255, 255, 255);
    let accent = col(0x4f, 0x7c, 0xff, 255);
    let hover_bg = col(255, 255, 255, 24);
    let isz = (bw.min(bh) * 0.66).min(24.0 * s);
    let custom = a.palette[CUSTOM_SLOT];
    if a.fly==Some(Fly::More) && settings::draw(pm,a,(x,y,bw,bh,it),s,hovered){return;}
    let act = match it {
        It::Caption(_) => return,
        It::Sep => { fill(pm, Rect::from_xywh(x, y, bw.max(1.0), bh.max(1.0)).map(PathBuilder::from_rect), col(255, 255, 255, 26)); return; }
        It::Preview => {
            fill(pm, rrect(x, y, bw, bh, 5.0 * s), col(custom[0], custom[1], custom[2], 255));
            outline(pm, rrect(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0, 5.0 * s), col(255, 255, 255, 60), 1.0);
            return;
        }
        It::Btn(act) => act,
    };

    // 색상 칸
    let swatch = match act {
        Act::Color(i) => Some((a.palette[i], a.color == i, i == CUSTOM_SLOT)),
        Act::Preset(i) => Some((PRESETS[i], a.color == CUSTOM_SLOT && custom == PRESETS[i], false)),
        _ => None,
    };
    if let Some((c, sel, is_custom)) = swatch {
        let rr = 3.0 * s;
        fill(pm, rrect(x, y, bw, bh, rr), col(c[0], c[1], c[2], 255));
        if is_custom {
            fill_rainbow(pm, rrect(x, y + bh - 3.5 * s, bw, 3.5 * s, 1.5 * s), x, x + bw);
        }
        outline(pm, rrect(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0, rr), col(255, 255, 255, 45), 1.0);
        if hovered && !sel { fill(pm, rrect(x, y, bw, bh, rr), col(255, 255, 255, 50)); }
        if sel {
            outline(pm, rrect(x + 1.0 * s, y + 1.0 * s, bw - 2.0 * s, bh - 2.0 * s, 2.5 * s), col(255, 255, 255, 255), 2.0 * s);
            outline(pm, rrect(x + 2.5 * s, y + 2.5 * s, bw - 5.0 * s, bh - 5.0 * s, 1.5 * s), col(0, 0, 0, 110), 1.0);
        }
        return;
    }
    // 글꼴 목록 한 줄
    if let Act::FontChoice(_) | Act::FontPick = act {
        let i = if let Act::FontChoice(i) = act { Some(i) } else { None };
        let cur = i.map_or(false, text::is_current);
        if cur { fill(pm, rrect(x, y, bw, bh, 6.0 * s), accent); }
        else if hovered { fill(pm, rrect(x, y, bw, bh, 6.0 * s), hover_bg); }
        let tc = if i.is_none() { [0x9a, 0xa0, 0xa8] } else { [0xe8, 0xea, 0xed] };
        text::draw_label(pm, i, x + 12.0 * s, cy, 15.0 * s, if cur { [255, 255, 255] } else { tc });
        if cur { icon(pm, lucide("check"), &white, x + bw - 16.0 * s, cy, 15.0 * s); }
        return;
    }
    if let Act::UiScale(i) = act {
        let cur = unsafe { UI_SCALE } == i;
        if cur { fill(pm, rrect(x, y, bw, bh, 6.0 * s), accent); }
        else if hovered { fill(pm, rrect(x, y, bw, bh, 6.0 * s), hover_bg); }
        let label = format!("{}%", (UI_SCALES[i] * 100.0).round() as i32);
        text::draw_str_center(pm, &label, cx, cy, 11.5 * s, if cur { [255, 255, 255] } else { [0xe8, 0xea, 0xed] });
        return;
    }
    match act {
        Act::Sv => {
            let (h, sat, v) = a.pick_hsv;
            draw_sv(pm, x, y, bw, bh, h, s);
            let (mx, my) = (x + sat * bw, y + (1.0 - v) * bh);
            outline(pm, PathBuilder::from_circle(mx, my, 6.0 * s), col(0, 0, 0, 90), 3.0 * s);
            outline(pm, PathBuilder::from_circle(mx, my, 6.0 * s), col(255, 255, 255, 255), 1.8 * s);
            return;
        }
        Act::Hue => {
            fill_rainbow(pm, rrect(x, y, bw, bh, bh / 2.0), x, x + bw);
            let mx = x + a.pick_hsv.0 * bw;
            let c = hsv2rgb(a.pick_hsv.0, 1.0, 1.0);
            fill(pm, PathBuilder::from_circle(mx, y + bh / 2.0, bh / 2.0 + 2.0 * s), col(c[0], c[1], c[2], 255));
            outline(pm, PathBuilder::from_circle(mx, y + bh / 2.0, bh / 2.0 + 2.0 * s), col(255, 255, 255, 255), 2.0 * s);
            return;
        }
        Act::CustomPick => {
            fill(pm, rrect(x, y, bw, bh, 5.0 * s), if hovered { col(255, 255, 255, 40) } else { col(255, 255, 255, 18) });
            icon(pm, lucide("pipette"), &fg, cx, cy, 14.0 * s);
            return;
        }
        _ => {}
    }

    let active = match act {
        Act::Tool(t) => a.tool == t,
        Act::PointerMenu => (17..=19).any(|i|a.fx.active(i)),
        Act::Clock => a.time.open(),
        Act::FullShot => !a.lesson.area,
        Act::AreaShot => a.lesson.area,
        Act::PenGroup => is_pen(a.tool),
        Act::LineGroup => is_line(a.tool),
        Act::ShapeGroup => is_shape(a.tool),
        Act::Size(i) => a.size == i,
        Act::Board(b) => a.board == b,
        Act::Lesson(id) => lesson::label(a, id).1,
        Act::Effect(id) => a.fx.active(id),
        Act::MonitorPick(i) => a.mon_idx == i,
        _ => false,
    };
    let captured = act == Act::Capture && !a.status.is_empty();
    let flyopen = group_of(act).is_some() && a.fly == group_of(act);
    let close_hot = hovered && act == Act::Close;
    let bg = if active { Some(accent) }
        else if captured { Some(col(0x2f, 0xa8, 0x4f, 255)) }
        else if close_hot { Some(col(0xe5, 0x48, 0x4d, 255)) }
        else if hovered || flyopen { Some(hover_bg) }
        else { None };
    if let Some(bg) = bg { fill(pm, rrect(x + 1.0 * s, y + 1.0 * s, bw - 2.0 * s, bh - 2.0 * s, 6.0 * s), bg); }
    let color = if active || captured || close_hot { white.clone() } else { fg.clone() };

    // 패널이 있는 버튼은 오른쪽 아래 작은 삼각형
    let corner = |pm: &mut PixmapMut| {
        let (rx, ry, k) = (x + bw - 3.0 * s, y + bh - 3.0 * s, 4.0 * s);
        let mut pb = PathBuilder::new();
        pb.move_to(rx, ry);
        pb.line_to(rx - k, ry);
        pb.line_to(rx, ry - k);
        pb.close();
        fill(pm, pb.finish(), if active { col(255, 255, 255, 200) } else { col(255, 255, 255, 110) });
    };
    let board_icon = |pm: &mut PixmapMut, b: Board, color: &str| match b {
        Board::Transparent => icon(pm, lucide("square-dashed"), color, cx, cy, isz),
        Board::White => icon(pm, &format!(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="{}"/>"#, hex(255, 255, 255)), color, cx, cy, isz),
        Board::Dark => icon(pm, &format!(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="{}"/>"#, hex(0x1e, 0x29, 0x2f)), color, cx, cy, isz),
    };

    match act {
        Act::Tool(t) => icon(pm, lucide(tool_icon(t)), &color, cx, cy, isz),
        Act::PenGroup => { icon(pm, lucide(tool_icon(a.pen_kind)), &color, cx, cy, isz); corner(pm); }
        Act::LineGroup => { icon(pm, lucide(tool_icon(a.line_kind)), &color, cx, cy, isz); corner(pm); }
        Act::ShapeGroup => { icon(pm, lucide(tool_icon(a.shape_kind)), &color, cx, cy, isz); corner(pm); }
        Act::SizeBtn => {
            let d = (SIZES[a.size] * 1.1).clamp(3.0, 13.0) * s;
            fill(pm, PathBuilder::from_circle(cx, cy, d / 2.0), col(0xe8, 0xea, 0xed, 255));
            corner(pm);
        }
        Act::Size(i) => {
            let d = (SIZES[i] * 1.1).clamp(3.0, 13.0) * s;
            fill(pm, PathBuilder::from_circle(cx, cy, d / 2.0), col(0xe8, 0xea, 0xed, 255));
        }
        Act::BoardGroup => { board_icon(pm, a.board, &color); corner(pm); }
        Act::Board(b) => board_icon(pm, b, &color),
        Act::Visible => {
            if a.visible { icon(pm, lucide("eye"), &color, cx, cy, isz) }
            else { icon(pm, lucide("eye-off"), &hex(0xff, 0x8a, 0x65), cx, cy, isz) }
        }
        Act::Undo => icon(pm, lucide("undo"), if a.undo.is_empty() { &dim } else { &color }, cx, cy, isz),
        Act::Redo => icon(pm, lucide("redo"), if a.redo.is_empty() { &dim } else { &color }, cx, cy, isz),
        Act::Clear => icon(pm, lucide("trash"), &color, cx, cy, isz),
        Act::PointerMenu => {
            let name=if a.fx.active(19) {"maximize"} else if a.fx.active(18) {"zoom-in"} else {"scan"};
            icon(pm,lucide(name),&color,cx,cy,isz); corner(pm);
        }
        Act::Clock => icon(pm,lucide(if a.time.timer(){"timer"}else{"clock"}),&color,cx,cy,isz),
        Act::Capture => {
            icon(pm, lucide(if captured { "check" } else if a.lesson.area { "crop" } else { "camera" }), &color, cx, cy, isz);corner(pm);
            if a.tape.recording.is_some(){fill(pm,PathBuilder::from_circle(cx+10.*s,cy-9.*s,3.5*s),col(255,85,75,255));}
        }
        Act::FullShot => icon(pm,lucide("camera"),&color,cx,cy,isz),
        Act::AreaShot => icon(pm,lucide("crop"),&color,cx,cy,isz),
        Act::Effect(id @ (17..=19 | 22)) => {
            let name=match id {17=>"scan",18=>"zoom-in",19=>"maximize",_=>"ban"};
            icon(pm,lucide(name),&color,cx,cy,isz);
        }
        Act::MonitorPick(i) => {
            let n = i + 1;
            let mut body = lucide("monitor").to_string();
            let start = 12.0 - (n as f32 - 1.0) * 1.75;
            for k in 0..n {
                body += &format!(r#"<circle cx="{}" cy="10" r="1" fill="{}" stroke="none"/>"#, start + k as f32 * 3.5, color);
            }
            icon(pm, &body, &color, cx, cy, isz);
        }
        Act::OpenFolder => icon(pm, lucide("folder"), &color, cx, cy, isz),
        Act::PickFolder => icon(pm, lucide("folder-pen"), &color, cx, cy, isz),
        Act::FontMenu => icon(pm, lucide("font"), &color, cx, cy, isz),
        Act::Shortcuts | Act::Effect(_) => {
            let label = if let Act::Effect(id) = act { a.fx.label(id) } else { "단축키 설정".into() };
            text::draw_str_center(pm, &label, cx, cy, 13.0 * s, [245, 245, 245]);
        }
        Act::OpenPdf => icon(pm, lucide("file-text"), &color, cx, cy, isz),
        Act::FontReset => icon(pm, lucide("reset"), &color, cx, cy, isz),
        Act::More => icon(pm, lucide("ellipsis"), &color, cx, cy, isz),
        Act::Close => icon(pm, lucide("power"), &color, cx, cy, isz),
        _ => {}
    }
}

unsafe fn upload(hwnd: HWND, pix: &Pixmap, pos: Option<POINT>) { upload_alpha(hwnd, pix, pos, 255) }

unsafe fn upload_alpha(hwnd: HWND, pix: &Pixmap, pos: Option<POINT>, alpha: u8) {
    let (w, h) = (pix.width() as i32, pix.height() as i32);
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let dc = CreateCompatibleDC(null_mut());
    let dib = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if dib.is_null() { DeleteDC(dc); return; }
    std::ptr::copy_nonoverlapping(pix.data().as_ptr(), bits as *mut u8, (w * h * 4) as usize);
    let old = SelectObject(dc, dib);
    let dst = match pos {
        Some(p) => p,
        None => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            POINT { x: r.left, y: r.top }
        }
    };
    let size = SIZE { cx: w, cy: h };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, dc, &src, 0, &blend, ULW_ALPHA);
    SelectObject(dc, old);
    DeleteObject(dib);
    DeleteDC(dc);
}

unsafe fn render_toolbar(hwnd: HWND, pos: Option<POINT>) {
    if !has_app() { return; }
    let a = app();
    let s = tb_scale(hwnd);
    let (w, h) = tb_size(s);
    let Some(mut pix) = Pixmap::new(w as u32, h as u32) else { return };
    let mut pm = pix.as_mut();
    draw_panel(&mut pm, w as f32, h as f32, s);
    for item in scale_items(tb_items().0, s) {
        let hovered = matches!(item.4, It::Btn(act) if a.hover == Some(act));
        draw_item(&mut pm, a, item, s, hovered);
    }
    upload(hwnd, &pix, pos);
    if a.fly.is_some() { render_flyout(); }
}

unsafe fn render_flyout() {
    let a = app();
    let Some(f) = a.fly else { return };
    let s = tb_scale(a.toolbar);
    let (items, w, h) = fly_items(f, a);
    let (pw, ph) = ((w * s).ceil() as u32, (h * s).ceil() as u32);
    let Some(mut pix) = Pixmap::new(pw, ph) else { return };
    let mut pm = pix.as_mut();
    draw_panel(&mut pm, pw as f32, ph as f32, s);
    for item in scale_items(items, s) {
        let hovered = matches!(item.4, It::Btn(act) if a.fly_hover == Some(act));
        draw_item(&mut pm, a, item, s, hovered);
    }
    upload(a.flyout, &pix, Some(a.fly_pos));
}

/// 패널 열기 (toggle=true면 같은 패널이 열려 있을 때 닫음)
unsafe fn open_fly(a: &mut App, f: Fly, btn_y: f32, btn_h: f32, toggle: bool) {
    if a.fly == Some(f) {
        if toggle { close_fly(a); }
        return;
    }
    if f == Fly::Color { a.pick_hsv = rgb2hsv(a.palette[CUSTOM_SLOT]); }
    let s = tb_scale(a.toolbar);
    let (_, w, h) = fly_items(f, a);
    let (fw, fh) = ((w * s).ceil() as i32, (h * s).ceil() as i32);
    let mut tr: RECT = std::mem::zeroed();
    GetWindowRect(a.toolbar, &mut tr);
    let mon = a.monitors[a.mon_idx];
    let (m, gap) = ((M * s) as i32, (4.0 * s) as i32);
    let left_x = tr.left + m - gap - fw + m;
    let x = if left_x + m >= mon.left { left_x } else { tr.right - 2 * m + gap };
    let cy = tr.top + (btn_y + btn_h / 2.0) as i32;
    let y = (cy - fh / 2).clamp(mon.top - m, (mon.bottom - fh + m).max(mon.top - m));
    a.fly = Some(f);
    a.fly_hover = None;
    a.fly_pos = POINT { x, y };
    render_flyout();
    ShowWindow(a.flyout, SW_SHOWNOACTIVATE);
    SetTimer(a.flyout, 2, 100, None);
    a.refresh_toolbar();
}

static mut FLY_PINNED: bool = false;

unsafe fn close_fly(a: &mut App) {
    FLY_PINNED = false;
    if a.fly.is_none() { return; }
    a.fly = None;
    a.pick_drag = None;
    KillTimer(a.flyout, 2);
    ShowWindow(a.flyout, SW_HIDE);
    a.refresh_toolbar();
}

fn pen_if_idle(a: &mut App) {
    if matches!(a.tool, Tool::Cursor | Tool::Eraser) { a.set_tool(a.pen_kind); }
}

#[cfg(target_os = "macos")]
unsafe fn pick_custom_color(a: &mut App, i: usize) {
    close_fly(a);
    if let Some(c) = choose_color(a.palette[i]) {
        a.palette[i] = c;
        a.color = i;
        save_palette(&a.palette);
        pen_if_idle(a);
    }
    a.refresh_toolbar();
}

#[cfg(windows)]
unsafe fn pick_custom_color(a: &mut App, i: usize) {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    static mut CUSTOM: [u32; 16] = [0x00ffffff; 16];
    close_fly(a);
    let c = a.palette[i];
    let mut cc: CHOOSECOLORW = std::mem::zeroed();
    cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = a.toolbar;
    cc.rgbResult = c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
    cc.lpCustColors = std::ptr::addr_of_mut!(CUSTOM) as *mut u32;
    cc.Flags = CC_RGBINIT | CC_FULLOPEN;
    if ChooseColorW(&mut cc) != 0 {
        let v = cc.rgbResult;
        a.palette[i] = [(v & 0xff) as u8, ((v >> 8) & 0xff) as u8, ((v >> 16) & 0xff) as u8];
        a.color = i;
        save_palette(&a.palette);
        pen_if_idle(a);
    }
    a.refresh_toolbar();
}

/// 컬러피커 드래그 → 자유색상 칸 갱신
unsafe fn pick_update(a: &mut App, act: Act, x: f32, y: f32) {
    let Some(f) = a.fly else { return };
    let items = scale_items(fly_items(f, a).0, tb_scale(a.toolbar));
    let Some((rx, ry, rw, rh)) = item_rect(&items, act) else { return };
    let t = ((x - rx) / rw).clamp(0.0, 1.0);
    let u = ((y - ry) / rh).clamp(0.0, 1.0);
    match act {
        Act::Sv => { a.pick_hsv.1 = t; a.pick_hsv.2 = 1.0 - u; }
        Act::Hue => { a.pick_hsv.0 = t.min(0.999); }
        _ => return,
    }
    let (h, s, v) = a.pick_hsv;
    a.palette[CUSTOM_SLOT] = hsv2rgb(h, s, v);
    a.color = CUSTOM_SLOT;
    a.refresh_toolbar();
}

fn open_capture_folder() {
    let dir = capture_dir();
    let _ = std::fs::create_dir_all(&dir);
    open_path(&dir);
}

unsafe fn track_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0,
    };
    TrackMouseEvent(&mut tme);
}

unsafe extern "system" fn toolbar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    let items = || scale_items(tb_items().0, tb_scale(hwnd));
    if let Some(r) = tray::handle(a, hwnd, msg, lp) { return r; }
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_NCHITTEST => {
            let mut pt = POINT { x: lo(lp) as i32, y: hi(lp) as i32 };
            ScreenToClient(hwnd, &mut pt);
            if find_act(&items(), pt.x, pt.y).is_none() { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT }
        }
        WM_SETCURSOR => {
            let c = if (lp & 0xffff) as u32 == HTCAPTION { IDC_SIZEALL } else { IDC_HAND };
            SetCursor(LoadCursorW(null_mut(), c));
            1
        }
        WM_MOUSEMOVE => {
            // 버튼 위에서 누른 채 움직이면 툴바 이동
            if let Some((_, px, py, _, _)) = a.press {
                if (lo(lp) - px).abs() + (hi(lp) - py).abs() > 5.0 {
                    a.press = None;
                    ReleaseCapture();
                    close_fly(a);
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, ((p.y as u16 as isize) << 16) | (p.x as u16 as isize));
                    return 0;
                }
            }
            let h = find_act(&items(), lo(lp) as i32, hi(lp) as i32);
            if h.map(|x| x.0) != a.hover {
                a.hover = h.map(|x| x.0);
                track_leave(hwnd);
                if !FLY_PINNED && !a.time.open() { match h {
                    // 마우스를 올리면 옆 패널 열기
                    Some((act, by, bh)) => match group_of(act) {
                        // 컬러피커·설정은 마우스를 올려도 열지 않고 클릭으로만 연다
                        Some(f) if f != Fly::Color && f != Fly::More => { if a.fly != Some(f) { close_fly(a); open_fly(a, f, by, bh, false); } }
                        _ => close_fly(a),
                    },
                    None => {}
                } }
                a.refresh_toolbar();
            }
            0
        }
        MOUSE_LEAVE | WM_NCMOUSEMOVE => {
            if a.hover.is_some() { a.hover = None; a.refresh_toolbar(); }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_NCLBUTTONDOWN => { close_fly(a); DefWindowProcW(hwnd, msg, wp, lp) }
        WM_MOVING => {
            let r = &mut *(lp as *mut RECT);
            let mon = a.monitors[a.mon_idx];
            let mg = (M * tb_scale(hwnd)) as i32;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let x = r.left.clamp(mon.left - mg, (mon.right - w + mg).max(mon.left - mg));
            let y = r.top.clamp(mon.top - mg, (mon.bottom - h + mg).max(mon.top - mg));
            *r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            1
        }
        WM_LBUTTONDOWN => {
            if let Some((act, by, bh)) = find_act(&items(), lo(lp) as i32, hi(lp) as i32) {
                a.press = Some((act, lo(lp), hi(lp), by, bh));
                SetCapture(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            if let Some((act, _, _, by, bh)) = a.press.take() {
                if find_act(&items(), lo(lp) as i32, hi(lp) as i32).map(|x| x.0) == Some(act) {
                    toolbar_click(a, act, by, bh);
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            // 1~7번 색상 칸 우클릭 → 그 칸의 색 지정
            if let Some((Act::Color(i), by, bh)) = find_act(&items(), lo(lp) as i32, hi(lp) as i32) {
                if i == CUSTOM_SLOT { if a.fly != Some(Fly::Color) { close_fly(a); } open_fly(a, Fly::Color, by, bh, false); FLY_PINNED = true; } else { pick_custom_color(a, i); }
            }
            0
        }
        WM_TIMER if a.region.is_some() && matches!(wp,lesson::TICK|lesson::FAST|presenter::TIMER|tray::TIMER_TOP) => {
            if GetAsyncKeyState(VK_ESCAPE as i32)<0 {region::end(a,false);}
            0
        }
        WM_TIMER if wp == lesson::TICK => {
            export::finish(a,false);
            if a.time.open(){time_screen::tick(a);} else {pages::sync(a);lesson::hud(a);}
            0
        }
        WM_TIMER if wp == lesson::FAST => { lesson::fast(a); 0 }
        WM_TIMER if wp == presenter::TIMER => { presenter::command(a, 0); 0 }
        WM_TIMER if wp == tray::TIMER_TOP => { tray::keep_top(a); 0 }
        WM_TIMER => { KillTimer(hwnd, wp); a.status.clear(); a.refresh_toolbar(); 0 }
        WM_DPICHANGED => { a.refresh_toolbar(); 0 }
        WM_HOTKEY => { handle_hotkey(wp as i32); 0 }
        WM_DESTROY => {
            region::end(a,false);
            text::commit_text(a);
            if a.drawing && a.tool == Tool::Select { select::up(a); }
            export::finish(a, true);
            a.tape.commit(&a.shapes);
            a.tape.stop();
            pages::flush(a);
            DestroyWindow(a.lesson.hud);
            if !a.time.hwnd.is_null(){DestroyWindow(a.time.hwnd);}
            a.fx.destroy();
            tray::remove(hwnd);
            for (id, _, _) in HOTKEYS { UnregisterHotKey(hwnd, id); }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn flyout_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    let items = |a: &App| match a.fly {
        Some(f) => scale_items(fly_items(f, a).0, tb_scale(a.toolbar)),
        None => vec![],
    };
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_HAND)); 1 }
        WM_MOUSEMOVE => {
            if let Some(act) = a.pick_drag { pick_update(a, act, lo(lp), hi(lp)); return 0; }
            let h = find_act(&items(a), lo(lp) as i32, hi(lp) as i32).map(|x| x.0);
            if h != a.fly_hover { a.fly_hover = h; track_leave(hwnd); render_flyout(); }
            0
        }
        MOUSE_LEAVE => { if a.fly_hover.is_some() { a.fly_hover = None; render_flyout(); } 0 }
        WM_LBUTTONDOWN => {
            if let Some((act, _, _)) = find_act(&items(a), lo(lp) as i32, hi(lp) as i32) {
                match act {
                    Act::Sv | Act::Hue => {
                        a.pick_drag = Some(act);
                        SetCapture(hwnd);
                        pick_update(a, act, lo(lp), hi(lp));
                        pen_if_idle(a);
                        return 0;
                    }
                    Act::FullShot | Act::AreaShot => {close_fly(a);a.lesson.area=act==Act::AreaShot;lesson::save_options(a);a.refresh_toolbar();export::capture(a,a.lesson.area);return 0;}
                    Act::Tool(t) => {
                        if is_pen(t) { a.pen_kind = t } else if is_line(t) { a.line_kind = t } else if is_shape(t) { a.shape_kind = t }
                        a.set_tool(t);
                        close_fly(a);
                    }
                    Act::Size(i) => { a.size = i; select::apply_style(a, false, true); pen_if_idle(a); close_fly(a); }
                    Act::Preset(i) => {
                        a.palette[CUSTOM_SLOT] = PRESETS[i];
                        a.pick_hsv = rgb2hsv(PRESETS[i]);
                        a.color = CUSTOM_SLOT;
                        select::apply_style(a, true, false);
                        save_palette(&a.palette);
                        pen_if_idle(a);
                    }
                    Act::CustomPick => {
                        pick_custom_color(a, CUSTOM_SLOT);
                        a.pick_hsv = rgb2hsv(a.palette[CUSTOM_SLOT]);
                    }
                    Act::Board(b) => { a.set_board(b); close_fly(a); }
                    Act::MonitorPick(i) => { close_fly(a); if i != a.mon_idx { a.select_monitor(i); } }
                    Act::PickFolder => { close_fly(a); pick_capture_dir(a); }
                    Act::OpenFolder => { close_fly(a); open_capture_folder(); }
                    Act::FontPick => text::pick_font(a),
                    Act::FontReset => text::reset_font(a),
                    Act::Shortcuts => { close_fly(a); presenter::command(a, 22); shortcuts::open(a); return 0; }
                    Act::DefaultShot(area) => {
                        a.lesson.area=area;
                        lesson::save_options(a);
                        render_flyout();
                    }
                    Act::Lesson(id) => { lesson::command(a, id); return 0; }
                    Act::Effect(0) => return 0,
                    Act::Effect(id) => { if matches!(id,17..=19|22){close_fly(a);if a.fx.active(id){return 0;}} handle_hotkey(id); return 0; }
                    Act::OpenPdf => { close_fly(a); open_pdf(a); return 0; }
                    Act::UiScale(i) => { set_ui_scale(a, i); return 0; }
                    Act::FontChoice(i) => { text::choose(a, i); render_flyout(); return 0; }
                    Act::FontMenu => {
                        // 설정 패널 → 글꼴 패널로 바꿔서 고정
                        let s = tb_scale(a.toolbar);
                        if let Some((_, y, _, h)) = item_rect(&tb_items().0, Act::More) {
                            close_fly(a);
                            open_fly(a, Fly::Font, y * s, h * s, false);
                            FLY_PINNED = true;
                        }
                        return 0;
                    }
                    Act::Close => { DestroyWindow(a.toolbar); return 0; }
                    _ => {}
                }
                a.refresh_toolbar();
            }
            0
        }
        WM_LBUTTONUP => {
            if a.pick_drag.take().is_some() {
                ReleaseCapture();
                save_palette(&a.palette);
            }
            0
        }
        WM_TIMER => {
            // 커서가 툴바/패널(및 그 사이)을 벗어나면 닫기
            if a.pick_drag.is_some() || FLY_PINNED { return 0; }
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            let mut fr: RECT = std::mem::zeroed();
            let mut tr: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut fr);
            GetWindowRect(a.toolbar, &mut tr);
            let m = (M * tb_scale(hwnd)) as i32;
            let inside = |r: RECT| p.x >= r.left + m && p.x < r.right - m && p.y >= r.top + m && p.y < r.bottom - m;
            let bridge = RECT { left: fr.left.min(tr.left), top: fr.top, right: fr.right.max(tr.right), bottom: fr.bottom };
            if !(inside(fr) || inside(tr) || inside(bridge)) { close_fly(a); }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn toolbar_click(a: &mut App, act: Act, by: f32, bh: f32) {
    if a.time.open() && act!=Act::Clock {time_screen::command(a,0);}
    // 클릭 = 바로 전환 (이미 선택된 상태면 다음 종류로). 패널은 마우스를 올리면 열림.
    let next = |cur: Tool, list: &[Tool]| list[(list.iter().position(|&t| t == cur).unwrap_or(0) + 1) % list.len()];
    match act {
        Act::PointerMenu => {
            close_fly(a);
            let next=a.fx.next();
            presenter::command(a,next);
        }
        Act::Capture => {close_fly(a);export::capture(a,a.lesson.area);}
        Act::Clock => time_screen::command(a,1),
        Act::PenGroup => {
            if is_pen(a.tool) { a.pen_kind = next(a.pen_kind, &[Tool::Pen, Tool::Highlighter, Tool::Text]); }
            a.set_tool(a.pen_kind);
        }
        Act::LineGroup => {
            if is_line(a.tool) { a.line_kind = next(a.line_kind, &[Tool::Line, Tool::Dashed, Tool::Arrow]); }
            a.set_tool(a.line_kind);
        }
        Act::ShapeGroup => {
            if is_shape(a.tool) { a.shape_kind = next(a.shape_kind, &[Tool::Rect, Tool::Ellipse]); }
            a.set_tool(a.shape_kind);
        }
        Act::SizeBtn => { a.size = (a.size + 1) % SIZES.len(); select::apply_style(a, false, true); pen_if_idle(a); }
        Act::BoardGroup => {
            let nb = match a.board { Board::Transparent => Board::White, Board::White => Board::Dark, Board::Dark => Board::Transparent };
            a.set_board(nb);
        }
        Act::More => {
            if a.fly.is_some() && FLY_PINNED { close_fly(a); } else { close_fly(a); open_fly(a, Fly::More, by, bh, false); FLY_PINNED = true; }
        }
        Act::Color(i) => {
            a.color = i;
            select::apply_style(a, true, false);
            pen_if_idle(a);
            if i == CUSTOM_SLOT {
                if a.fly == Some(Fly::Color) && FLY_PINNED { close_fly(a); }
                else { if a.fly != Some(Fly::Color) { close_fly(a); } open_fly(a, Fly::Color, by, bh, false); FLY_PINNED = true; }
            } else { close_fly(a); }
        }
        other => {
            close_fly(a);
            match other {
                Act::Tool(t) => a.set_tool(t),
                Act::Visible => { let v = !a.visible; a.set_visible(v) }
                Act::Undo => a.do_undo(),
                Act::Redo => a.do_redo(),

                Act::Clear => a.clear_all(),
                _ => {}
            }
        }
    }
    a.refresh_toolbar();
}

// ───────────────────────── 캡처 저장 위치 ─────────────────────────

fn capture_dir_cfg() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("Inkboard").join("capture_dir.txt")
}

fn capture_dir() -> std::path::PathBuf {
    if let Ok(s) = std::fs::read_to_string(capture_dir_cfg()) {
        let p = std::path::PathBuf::from(s.trim());
        if p.is_dir() { return p; }
    }
    std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into()))
        .join("Pictures").join("Inkboard")
}

/// 설정 → PDF 열기: 내장 PDF 뷰어를 판서 모니터에 띄운다
#[cfg(target_os = "macos")]
unsafe fn open_pdf(a: &mut App) {
    let Some(path) = choose_pdf("판서할 PDF를 고르세요") else { return };
    pdf::open(a, &path);
}

/// 설정 → PDF 열기: 내장 PDF 뷰어를 판서 모니터에 띄운다
#[cfg(windows)]
unsafe fn open_pdf(a: &mut App) {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 1024];
    let filter: Vec<u16> = "PDF 문서\0*.pdf\0\0".encode_utf16().collect();
    let mut of: OPENFILENAMEW = std::mem::zeroed();
    of.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    of.hwndOwner = a.toolbar;
    of.lpstrFilter = filter.as_ptr();
    of.lpstrFile = buf.as_mut_ptr();
    of.nMaxFile = buf.len() as u32;
    of.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut of) == 0 { return; }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let path = String::from_utf16_lossy(&buf[..n]);
    let Ok(me) = std::env::current_exe() else { return };
    // 설치본은 "Inkboard PDF.exe", 개발 빌드는 inkboard-pdf.exe
    let r = a.monitors[a.mon_idx];
    let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    // 내장 뷰어: 자기 자신을 --pdf 로 실행 (판서와 독립된 창)
    let mut cmd = std::process::Command::new(&me);
    cmd.arg("--pdf");
    if cmd.arg(&path).arg("--at").arg(cx.to_string()).arg(cy.to_string()).spawn().is_err() {
        a.flash("PDF 뷰어를 실행하지 못했습니다");
    }
}

unsafe fn pick_capture_dir(a: &mut App) {
    close_fly(a);
    if let Some(path) = modern_folder_picker(a.toolbar, &capture_dir()) {
        let cfg = capture_dir_cfg();
        if let Some(d) = cfg.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(cfg, &path);
        a.status = "saved".into(); // 캡처 버튼 잠깐 체크 표시
        SetTimer(a.toolbar, 1, 1500, None);
    }
    a.refresh_toolbar();
}

#[cfg(target_os = "macos")]
fn modern_folder_picker(_owner: HWND, start: &std::path::Path) -> Option<String> {
    choose_folder("캡처 저장 폴더 선택", start)
}

/// Windows 탐색기 스타일 폴더 선택 창 (IFileOpenDialog + FOS_PICKFOLDERS)
#[cfg(windows)]
fn modern_folder_picker(owner: HWND, start: &std::path::Path) -> Option<String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::*;
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        let _ = dlg.SetTitle(&HSTRING::from("캡처 저장 폴더 선택"));
        let _ = dlg.SetOkButtonLabel(&HSTRING::from("이 폴더 사용"));
        let _ = std::fs::create_dir_all(start);
        let start_w = HSTRING::from(start.as_os_str());
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(start_w.as_ptr()), None) {
            let _ = dlg.SetFolder(&item);
        }
        dlg.Show(windows::Win32::Foundation::HWND(owner as _)).ok()?;
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
// ───────────────────────── 팔레트 저장 ─────────────────────────

fn palette_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("Inkboard").join("palette.txt")
}

fn save_palette(p: &[[u8; 3]; 8]) {
    let path = palette_path();
    if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
    let s: Vec<String> = p.iter().map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect();
    let _ = std::fs::write(path, s.join(","));
}

fn load_palette() -> [[u8; 3]; 8] {
    let mut p = PALETTE;
    if let Ok(s) = std::fs::read_to_string(palette_path()) {
        for (i, h) in s.trim().split(',').take(8).enumerate() {
            if let Ok(v) = u32::from_str_radix(h, 16) {
                p[i] = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
            }
        }
    }
    p
}

// ───────────────────────── 선택 모니터 저장 ─────────────────────────

fn config_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("Inkboard").join("monitor.txt")
}

fn save_monitor(r: &RECT) {
    let p = config_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(p, format!("{},{},{},{}", r.left, r.top, r.right, r.bottom));
}

fn load_monitor(mons: &[RECT]) -> Option<usize> {
    let s = std::fs::read_to_string(config_path()).ok()?;
    let v: Vec<i32> = s.trim().split(',').filter_map(|x| x.parse().ok()).collect();
    if v.len() != 4 { return None; }
    mons.iter().position(|r| r.left == v[0] && r.top == v[1] && r.right == v[2] && r.bottom == v[3])
}

// ───────────────────────── main ─────────────────────────

/// 예전 이름(Inkpen)의 설정 폴더를 새 이름으로 옮긴다
fn migrate_config() {
    let base = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let (old, new) = (base.join("Inkpen"), base.join("Inkboard"));
    if old.exists() && !new.exists() { let _ = std::fs::rename(old, new); }
}

fn main() {
    init_env();
    migrate_config();
    // Inkboard.exe --pdf [파일] : 내장 PDF 뷰어를 별도 창(프로세스)으로 실행
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s == "--pdf").unwrap_or(false) {
        pdf::run(args[1..].to_vec());
        return;
    }
    unsafe {
        // 이미 실행 중이면 종료
        let mname = wide("Local\\InkboardSingleInstance");
        CreateMutexW(null(), 0, mname.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }

        CoInitializeEx(null(), 0x2);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());

        let ov_class = wide("InkboardOverlay");
        let tb_class = wide("InkboardToolbar");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(overlay_proc);
        wc.hInstance = hinst;
        wc.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
        wc.lpszClassName = ov_class.as_ptr();
        RegisterClassW(&wc);
        wc.lpfnWndProc = Some(toolbar_proc);
        wc.lpszClassName = tb_class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);

        RegisterClassW(&wc);

        let monitors = enum_monitors();
        let mon_idx = load_monitor(&monitors).unwrap_or_else(|| primary_index(&monitors));
        let title = wide("Inkboard");

        let overlay = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            ov_class.as_ptr(), title.as_ptr(), WS_POPUP,
            0, 0, 100, 100, null_mut(), null_mut(), hinst, null(),
        );
        let toolbar = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            tb_class.as_ptr(), title.as_ptr(), WS_POPUP,
            0, 0, 200, 400, overlay, null_mut(), hinst, null(),
        );

        // 펜 길게 누르기/탭 피드백/플릭 끄기
        let prop = wide("MicrosoftTabletPenServiceProperty");
        SetPropW(overlay, prop.as_ptr(), (0x1 | 0x8 | 0x10 | 0x10000) as _);
        let fly_class = wide("InkboardFlyout");
        wc.lpfnWndProc = Some(flyout_proc);
        wc.lpszClassName = fly_class.as_ptr();
        RegisterClassW(&wc);
        let flyout = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            fly_class.as_ptr(), title.as_ptr(), WS_POPUP,
            0, 0, 100, 100, toolbar, null_mut(), hinst, null(),
        );
        let toast_class = wide("InkboardToast");
        wc.lpfnWndProc = Some(toast::toast_proc);
        wc.lpszClassName = toast_class.as_ptr();
        RegisterClassW(&wc);
        let toast = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            toast_class.as_ptr(), title.as_ptr(), WS_POPUP,
            0, 0, 10, 10, null_mut(), null_mut(), hinst, null(),
        );
        let tbox_class = wide("InkboardTextBox");
        wc.lpfnWndProc = Some(text::textbox_proc);
        wc.lpszClassName = tbox_class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_IBEAM);
        RegisterClassW(&wc);
        text::init_fonts();
        load_ui_scale();
        let mem_dc = CreateCompatibleDC(null_mut());
        let boxed = Box::new(App {
            pages: pages::Pages::default(), tape: tape::Tape::default(), export: None, region: None, lesson: lesson::Lesson::new(), time: time_screen::TimeScreen::new(),
            fx: presenter::Presenter::default(), keys: shortcuts::Keys::load(),
            overlay, toolbar, monitors, mon_idx,
            mem_dc, dib: null_mut(), old_bmp: null_mut(), bits: null_mut(), w: 1, h: 1,
            base: Pixmap::new(1, 1).unwrap(),
            shapes: vec![], undo: vec![], redo: vec![], current: None,
            drawing: false, last_bounds: None, erased_this_drag: false, eraser_pos: None,
            tool: Tool::Pen, color: 6, size: 2, board: Board::Transparent, visible: true,
            status: String::new(), hover: None, pen_eraser_restore: None,
            line_kind: Tool::Line, shape_kind: Tool::Rect, palette: load_palette(),
            flyout, fly: None, fly_pos: POINT { x: 0, y: 0 }, fly_hover: None, press: None, sub_pt: None,
            pen_kind: Tool::Pen, pick_hsv: (0.0, 0.0, 0.0), pick_drag: None,
            text_win: null_mut(), text_edit: null_mut(), text_font: null_mut(), text_brush: null_mut(),
            text_origin: (0.0, 0.0), text_px: 20.0, text_color: [0, 0, 0],
            toast, toast_pix: None, toast_alpha: 0, toast_path: None,
        });
        APP = Box::into_raw(boxed);
        let a = app();

        lesson::restore_options(a);
        a.setup_monitor();
        if a.lesson.gif { a.tape.start(&a.shapes); }
        diag::init();
        ShowWindow(overlay, SW_SHOWNOACTIVATE);
        a.place_toolbar();
        ShowWindow(toolbar, SW_SHOWNOACTIVATE);
        tray::add(toolbar);
        a.present();

        SetTimer(toolbar, lesson::TICK, 100, None);
        shortcuts::register(a);
        // macOS: 캡처·확대에 필요한 화면 기록 권한을 처음 실행할 때 묻는다 (한 번만 뜬다)
        #[cfg(target_os = "macos")]
        screen_access();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}