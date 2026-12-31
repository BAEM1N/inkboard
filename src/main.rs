#![cfg_attr(windows, windows_subsystem = "windows")]
// 공용 코드 가운데 Windows에서만 쓰는 부분이 있다
#![cfg_attr(target_os = "macos", allow(dead_code))]
//! Inkboard — 가벼운 화면 판서 앱. 앱 상태(`App`)와 그 상태를 바꾸는 기본 동작, 시작 순서를 둔다.

use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapMut, Rect, Stroke, StrokeDash,
    Transform,
};
use sys::*;
use {
    canvas::*, clipboard::*, config::*, dialogs::*, hotkeys::*, icons::*, ink::*, monitor::*, overlay::*, paint::*,
    surface::*, toolbar::*, window::*,
};

mod sys;
#[cfg(target_os = "macos")]
mod mac;

#[cfg_attr(target_os = "macos", allow(unused))]
mod alert;
mod canvas;
mod clipboard;
mod config;
mod correct;
mod desk;
mod diag;
mod dialogs;
mod documents;
mod export;
mod hotkeys;
mod icons;
mod ink;
mod lesson;
mod markup;
mod monitor;
mod overlay;
mod pages;
mod paint;
#[cfg(windows)]
mod pdf;
#[cfg(target_os = "macos")]
#[path = "pdf_mac.rs"]
mod pdf;
mod presenter;
mod region;
mod save_pdf;
mod select;
mod settings;
mod share;
mod shortcuts;
mod smoke;
mod surface;
mod tape;
mod text;
mod time_screen;
mod toast;
mod toolbar;
#[cfg(windows)]
mod touch;
mod tray;
mod window;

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
    /// 마크다운과 수식을 모양으로 보인다. 1.2까지 쓴 글자는 쓴 그대로 둔다
    #[serde(default)]
    rich: bool,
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
    Tool(Tool), Color(usize), Size(usize), Board(Board), Visible, Preset(usize),
    Undo, Redo, Capture, FullShot, AreaShot, PointerMenu, Clock, MonitorPick(usize), Clear, ClearDoc, Close, OpenFolder,
    LineGroup, ShapeGroup, SizeBtn, ColorBtn, More, BoardGroup, PickFolder,
    PenGroup, Sv, Hue, FontPick, FontMenu, FontChoice(usize), Back, OpenPdf, Shortcuts, DefaultShot(bool), Lesson(i32), Effect(i32), UiScale(usize),
    /// 깔려 있는 글꼴과 그 목록의 쪽 넘기기(0은 쪽 번호)
    FontAny(usize), FontPage(i32), ShareMenu, ShareOn, ShareCopy, ShareBig, SharePin,
    /// 판서를 담은 PDF 저장, 지난 판서 불러오기와 지우기
    SaveDoc, OldLoad, OldErase,
}

struct App {
    // 창
    overlay: HWND,
    toolbar: HWND,
    flyout: HWND,
    toast: HWND,
    monitors: Vec<RECT>,
    /// 지금 판서하는 화면의 번호
    mon_idx: usize,
    home: monitor::Home,
    // 화면 버퍼
    w: i32,
    h: i32,
    /// 확정된 판서
    base: Pixmap,
    /// 창에 올리는 그림
    view: Option<Surface>,
    /// 마지막으로 올린 뒤 `base`에서 바뀐 부분
    dirty: Option<Area>,
    /// 마지막으로 올린, 아직 확정 전인 도형과 선택 상자의 자리
    last_live: Option<Area>,
    // 판서. 도형을 Rc로 나눠 가지므로 되돌리기 기록은 메모리를 거의 쓰지 않는다
    shapes: Vec<Rc<Shape>>,
    undo: Vec<Vec<Rc<Shape>>>,
    redo: Vec<Vec<Rc<Shape>>>,
    current: Option<Shape>,
    picked: select::Picked,
    drawing: bool,
    input: overlay::Input,
    erased_this_drag: bool,
    eraser_pos: Option<(f32, f32)>,
    /// 펜 뒤쪽으로 지우는 동안, 떼면 돌아갈 도구
    pen_eraser_restore: Option<Tool>,
    // 도구
    tool: Tool,
    pen_kind: Tool,
    line_kind: Tool,
    shape_kind: Tool,
    color: usize,
    size: usize,
    palette: [[u8; 3]; 8],
    board: Board,
    visible: bool,
    // 툴바와 패널
    toolbar_hidden: bool,
    hover: Option<Act>,
    press: Option<(Act, f32, f32, f32, f32)>,
    /// 캡처를 저장한 직후 버튼에 체크를 띄우는 동안
    saved: bool,
    /// 툴바에 그린 되돌리기, 다시실행의 가능 여부
    history: (bool, bool),
    fly: Option<Fly>,
    fly_pinned: bool,
    fly_pos: POINT,
    fly_hover: Option<Act>,
    /// 색 패널이 고치는 칸
    pick_slot: usize,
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
    /// 고치고 있는 글자 도형
    text_old: Option<Rc<Shape>>,
    // 캡처 썸네일
    toast_card: Option<Surface>,
    toast_alpha: u8,
    toast_path: Option<std::path::PathBuf>,
    // 기능별 상태
    fx: presenter::Presenter,
    keys: shortcuts::Keys,
    pages: pages::Pages,
    desk: desk::Desk,
    saving: Option<save_pdf::Job>,
    tape: tape::Tape,
    export: Option<export::Job>,
    /// 저장하지 못한 GIF를 다시 저장할지 묻는 중
    export_asking: bool,
    region: Option<region::Selection>,
    lesson: lesson::Lesson,
    time: time_screen::TimeScreen,
    share: share::Share,
    /// 모든 글꼴 목록에서 보고 있는 쪽
    font_page: usize,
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

impl App {
    /// 창을 붙이기 전의 처음 상태
    fn new(monitors: Vec<RECT>) -> Box<App> {
        let mut home = Home::load();
        Box::new(App {
            overlay: null_mut(), toolbar: null_mut(), flyout: null_mut(), toast: null_mut(),
            mon_idx: home.find(&monitors), monitors, home,
            w: 1, h: 1, base: Pixmap::new(1, 1).unwrap(), view: None, dirty: None, last_live: None,
            shapes: vec![], undo: vec![], redo: vec![], current: None, picked: Default::default(),
            drawing: false, input: Default::default(), erased_this_drag: false, eraser_pos: None, pen_eraser_restore: None,
            tool: Tool::Pen, pen_kind: Tool::Pen, line_kind: Tool::Line, shape_kind: Tool::Rect,
            color: 6, size: 2, palette: load_palette(), board: Board::Transparent, visible: true,
            toolbar_hidden: false, hover: None, press: None, saved: false, history: (false, false),
            fly: None, fly_pinned: false, fly_pos: POINT { x: 0, y: 0 }, fly_hover: None, pick_slot: CUSTOM_SLOT, pick_hsv: (0.0, 0.0, 0.0), pick_drag: None,
            text_win: null_mut(), text_edit: null_mut(), text_font: null_mut(), text_brush: null_mut(),
            text_origin: (0.0, 0.0), text_px: 20.0, text_color: [0, 0, 0], text_old: None,
            toast_card: None, toast_alpha: 0, toast_path: None,
            fx: Default::default(), keys: shortcuts::Keys::load(), pages: Default::default(), desk: Default::default(), saving: None, tape: Default::default(),
            export: None, export_asking: false, region: None, lesson: Default::default(), time: time_screen::TimeScreen::new(),
            share: Default::default(), font_page: 0,
        })
    }

    /// 긋거나 끌던 것이 있으면 지금 자리에서 마무리한다.
    fn settle(&mut self) { unsafe { overlay::finish(self); } }

    /// 판서를 고치는 명령 앞에 부른다. 긋던 획과 쓰던 글자를 확정하고, 그 사이에 넘긴 PDF 쪽의 판서로 맞춘다.
    fn ready(&mut self) {
        self.settle();
        unsafe {
            text::commit_text(self);
            pages::sync(self);
        }
    }

    /// 지금 판서와 되돌리기 기록, 녹화에 있는 도형을 모두 고친다.
    fn remap(&mut self, f: impl Fn(&mut Shape)) {
        let steps = self.undo.iter_mut().chain(&mut self.redo).flatten();
        remap(self.shapes.iter_mut().chain(steps).chain(self.tape.ink_mut()), f);
    }

    fn edited(&mut self) {
        if self.tape.playing.is_some() { self.tape.cancel_playback(); self.rebuild_base(); }
        self.tape.pending = self.tape.recording.is_some();
        let dirty = if self.pages.view.is_some() { &mut self.pages.dirty } else { &mut self.desk.dirty };
        *dirty = Some(std::time::Instant::now());
    }

    /// 판서를 바꾸기 직전 상태를 되돌리기 기록에 남긴다.
    fn snapshot(&mut self) {
        self.edited();
        self.undo.push(self.shapes.clone());
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
    }

    fn do_undo(&mut self) {
        self.ready();
        if let Some(prev) = self.undo.pop() {
            let now = self.replace_shapes(prev);
            self.redo.push(now);
            self.refresh_toolbar();
        }
    }

    fn do_redo(&mut self) {
        self.ready();
        if let Some(next) = self.redo.pop() {
            let now = self.replace_shapes(next);
            self.undo.push(now);
            self.refresh_toolbar();
        }
    }

    fn replace_shapes(&mut self, new: Vec<Rc<Shape>>) -> Vec<Rc<Shape>> {
        self.picked.clear();
        self.edited();
        let old = std::mem::replace(&mut self.shapes, new);
        self.rebuild_changes(&old);
        self.present_partial();
        old
    }

    fn clear_all(&mut self) {
        self.ready();
        if self.shapes.is_empty() { return; }
        self.picked.clear();
        self.snapshot();
        self.shapes.clear();
        if self.lesson.gif { self.tape.start(&self.shapes); }
        self.redraw_all();
        self.refresh_toolbar();
    }

    fn set_tool(&mut self, t: Tool) {
        self.settle();
        if t != Tool::Text { unsafe { text::commit_text(self); } }
        if t != Tool::Select { self.picked.clear(); }
        self.tool = t;
        unsafe {
            let ex = GetWindowLongPtrW(self.overlay, GWL_EXSTYLE) as u32;
            let ex = if t == Tool::Cursor { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
            SetWindowLongPtrW(self.overlay, GWL_EXSTYLE, ex as isize);
        }
        if t != Tool::Cursor && !self.visible { self.set_visible(true); }
        self.present_partial();
        self.refresh_toolbar();
    }

    fn set_visible(&mut self, v: bool) {
        self.settle();
        self.visible = v;
        unsafe {
            ShowWindow(self.overlay, if v { SW_SHOWNOACTIVATE } else { SW_HIDE });
            keep_top(self);
        }
        if v { self.present(); }
        self.refresh_toolbar();
    }

    fn set_board(&mut self, b: Board) {
        self.board = b;
        if self.pages.view.is_none() { self.desk.dirty = Some(std::time::Instant::now()); }
        self.redraw_all();
        self.refresh_toolbar();
    }

    /// 사용자가 판서할 화면을 골랐을 때
    fn select_monitor(&mut self, i: usize) {
        let list = enum_monitors();
        if list.is_empty() { return; }
        let i = i.min(list.len() - 1);
        self.home.choose(list[i]);
        // 잠시 옮겨 와 있던 화면을 고른 것이면 기억만 한다
        if !same_rect(&list[i], &self.monitors[self.mon_idx]) { self.move_to_monitor(list, i); }
    }

    /// 모니터가 붙거나 빠지거나 해상도가 바뀌었을 때
    fn displays_changed(&mut self) {
        // 모니터 밖에 둔 확대용 창이 새 배치에서 화면 안에 들어올 수 있다
        #[cfg(windows)]
        unsafe { self.fx.rest(); }
        let list = enum_monitors();
        // 모두 꺼진 순간에는 그대로 둔다. 다시 켜지면 또 알려 온다
        if list.is_empty() { return; }
        #[cfg(target_os = "macos")]
        let scaled = self.follow_scale();
        #[cfg(windows)]
        let scaled = false;
        let i = self.home.find(&list);
        if !scaled && same_rect(&list[i], &self.monitors[self.mon_idx]) {
            // 판서하는 화면은 그대로다. Windows가 옮겨 놓았을 수 있는 창만 제자리에 둔다
            let reopen = self.fly == Some(Fly::More) && list.len() != self.monitors.len();
            (self.monitors, self.mon_idx) = (list, i);
            self.place_overlay();
            self.keep_toolbar_inside();
            self.refresh_toolbar();
            // 설정 패널의 높이는 모니터 수에 따라 달라진다
            if reopen { unsafe { close_fly(self); pin_fly_at(self, Fly::More, Act::More); } }
            unsafe { keep_top(self); }
            // 같은 자리에 다른 화면이 와 있으면 그 화면을 확대한다
            #[cfg(target_os = "macos")]
            unsafe { if self.fx.zoomed() && !zoom_start(self.monitors[i], &[self.overlay]) { presenter::command(self, 22); } }
        } else {
            self.move_to_monitor(list, i);
        }
    }

    /// 가장 촘촘한 화면이 붙거나 빠져 좌표의 배율이 달라졌으면 판서를 그만큼 키우고 true
    #[cfg(target_os = "macos")]
    fn follow_scale(&mut self) -> bool {
        let k = unsafe { take_rescale() };
        if k == 1.0 { return false; }
        self.settle();
        unsafe { text::commit_text(self); }
        self.tape.cancel_playback();
        pages::rescale(self, k as f32);
        true
    }

    /// 목록의 `i`번 화면으로 판서 레이어와 툴바를 옮긴다.
    fn move_to_monitor(&mut self, list: Vec<RECT>, i: usize) {
        self.settle();
        unsafe { text::commit_text(self); }
        // 재생 중이면 멈추므로, 판서를 다시 그리기 전에 한다
        if self.lesson.gif && !same_rect(&list[i], &self.monitors[self.mon_idx]) { self.tape.start(&self.shapes); }
        (self.monitors, self.mon_idx) = (list, i);
        self.setup_monitor();
        self.place_toolbar();
        unsafe {
            time_screen::follow(self);
            keep_top(self);
        }
    }

    /// 툴바를 선택된 모니터의 오른쪽 가운데에 둔다. 열려 있던 패널은 자리가 맞지 않으므로 닫는다.
    fn place_toolbar(&mut self) {
        let r = self.monitors[self.mon_idx];
        unsafe {
            close_fly(self);
            // 먼저 해당 모니터로 옮겨서 그 모니터의 DPI를 얻는다
            SetWindowPos(self.toolbar, null_mut(), r.left + 10, r.top + 10, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
            let (w, h) = tb_size(tb_scale(self.toolbar));
            let x = r.right - w - 8;
            // 자리가 있으면 최대화한 창의 닫기 버튼을 가리지 않게 제목줄 아래에 둔다
            let (room, title) = (((r.bottom - r.top) - h).max(0), title(GetDpiForWindow(self.toolbar).max(96) as i32));
            let y = r.top + (room / 2).max(title.min(room));
            render_toolbar(self, Some(POINT { x, y }));
        }
    }

    /// 툴바가 판서 화면 밖으로 나갔으면 제자리에 다시 둔다.
    fn keep_toolbar_inside(&mut self) {
        let (r, m) = (unsafe { window_rect(self.toolbar) }, self.monitors[self.mon_idx]);
        let edge = (M * tb_scale(self.toolbar)).ceil() as i32; // 그림자는 화면 밖에 걸쳐도 된다
        if r.left < m.left - edge || r.top < m.top - edge || r.right > m.right + edge || r.bottom > m.bottom + edge {
            self.place_toolbar();
        }
    }

    fn refresh_toolbar(&mut self) {
        self.history = (!self.undo.is_empty(), !self.redo.is_empty());
        unsafe { render_toolbar(self, None); }
    }

    /// 되돌리기, 다시실행 버튼을 쓸 수 있는지가 바뀌었을 때만 툴바를 다시 그린다.
    fn refresh_history(&mut self) {
        if self.history != (!self.undo.is_empty(), !self.redo.is_empty()) { self.refresh_toolbar(); }
    }

    /// 캡처 버튼에 저장했다는 체크를 잠깐 띄운다.
    fn show_saved(&mut self) {
        self.saved = true;
        self.refresh_toolbar();
        unsafe { SetTimer(self.toolbar, 1, 2500, None); }
    }

    /// 사용자가 종료를 눌렀을 때
    unsafe fn quit(&mut self) {
        self.ready();
        if pages::may_quit(self) { DestroyWindow(self.toolbar); }
    }

    /// 끝내기 전에 저장할 것: 쓰던 글자와 획, PDF 판서, 저장 중인 GIF, 재생 기록
    unsafe fn save_all(&mut self) {
        region::end(self, false);
        text::commit_text(self);
        self.settle();
        // PC를 끌 때는 시간이 몇 초뿐이라 오래 걸리는 GIF보다 판서를 먼저 저장한다
        pages::flush(self);
        desk::save(self);
        export::finish(self, true);
        self.tape.commit(&self.shapes);
        self.tape.stop();
    }
}

fn main() {
    init_env();
    config::migrate();
    diag::catch_crash();
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--pdf") {
        let (file, at) = viewer_args(args);
        return pdf::run(file, at);
    }
    if first.as_deref() == Some("--save-pdf") { std::process::exit(save_pdf::run(args)); }
    unsafe { run(first.as_deref() == Some("--share")); }
}

/// `Inkboard --pdf [파일] [--at X Y]`: 내장 PDF 뷰어를 별도 프로세스로 실행한다. X, Y는 띄울 모니터 안의 한 점이다.
fn viewer_args(mut args: impl Iterator<Item = String>) -> (Option<String>, Option<(i32, i32)>) {
    let (mut file, mut at) = (None, None);
    while let Some(arg) = args.next() {
        if arg != "--at" { file = Some(arg); continue; }
        let (x, y) = (args.next(), args.next());
        at = x.zip(y).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    }
    (file, at)
}

/// `share`이면 화면 공유를 켠 채로 시작한다 (`Inkboard --share`).
unsafe fn run(share: bool) {
    CreateMutexW(null(), 0, wide(&smoke::instance()).as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        // 이미 실행 중이면 숨겨 둔 툴바를 띄우고 끝낸다
        let first = FindWindowW(wide("InkboardToolbar").as_ptr(), null());
        if !first.is_null() { PostMessageW(first, tray::WM_SHOW, 0, 0); }
        return;
    }
    CoInitializeEx(null(), 0x2);
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    text::init_fonts();
    load_ui_scale();

    let monitors = enum_monitors();
    if monitors.is_empty() { return warn(null_mut(), "연결된 모니터를 찾지 못했습니다."); }
    let layer = |class, f, cursor, owner| window::create(class, "Inkboard", f, cursor, LAYER | WS_EX_NOACTIVATE, owner);
    let mut a = App::new(monitors);
    a.overlay = layer("InkboardOverlay", overlay_proc, IDC_CROSS, null_mut());
    a.toolbar = layer("InkboardToolbar", toolbar_proc, IDC_HAND, a.overlay);
    a.flyout = layer("InkboardFlyout", flyout_proc, IDC_HAND, a.toolbar);
    a.toast = layer("InkboardToast", toast::toast_proc, IDC_HAND, a.overlay);
    a.lesson.hud = picture(a.overlay);
    // 펜 길게 누르기, 탭 표시, 플릭 끄기
    SetPropW(a.overlay, wide("MicrosoftTabletPenServiceProperty").as_ptr(), (0x1 | 0x8 | 0x10 | 0x10000) as _);
    APP = Box::into_raw(a);
    let a = app();

    lesson::restore_options(a);
    desk::start(a);
    a.setup_monitor();
    if a.lesson.gif { a.tape.start(&a.shapes); }
    diag::init(a);
    ShowWindow(a.overlay, SW_SHOWNOACTIVATE);
    a.place_toolbar();
    ShowWindow(a.toolbar, SW_SHOWNOACTIVATE);
    keep_top(a);
    tray::add(a.toolbar);
    a.present();
    SetTimer(a.toolbar, lesson::TICK, 100, None);
    shortcuts::register(a);
    // macOS: 캡처와 확대에 필요한 화면 기록 권한을 처음 실행할 때 묻는다 (한 번만 뜬다)
    #[cfg(target_os = "macos")]
    screen_access();
    if share { share::toggle(a); a.refresh_toolbar(); }

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

#[cfg(test)]
impl App {
    /// 창 없이 화면 하나로 시작한 상태. 실제 설정과 열려 있는 PDF 뷰어는 건드리지 않는다.
    fn for_test(w: i32, h: i32) -> Box<App> {
        let mut a = App::new(vec![RECT { left: 0, top: 0, right: w, bottom: h }]);
        a.pages.disabled = true;
        a.setup_monitor();
        a
    }

    /// 바뀐 부분만 고쳐 그린 화면이 처음부터 다시 그린 화면과 같은지 본다. 잘린 곡선은 가장자리 농도가 눈에 안 띌 만큼 달라질 수 있다.
    fn assert_screen(&mut self) {
        let mut full = Pixmap::new(self.w as u32, self.h as u32).unwrap();
        full.fill(bg_color(self.board));
        for s in self.tape.visible(&self.shapes) { draw_shape(&mut full.as_mut(), s, Transform::identity()); }
        self.draw_live(&mut full.as_mut());
        let w = self.w as usize;
        let shown = self.view.as_mut().unwrap().pixels();
        let gap = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        let off: Vec<_> = shown.chunks_exact(4).zip(full.data().chunks_exact(4)).enumerate().filter(|(_, (a, b))| a != b).collect();
        if let Some((i, (a, b))) = off.iter().max_by_key(|(_, (a, b))| gap(a, b)) {
            assert!(gap(a, b) <= 64 && off.len() * 500 < shown.len() / 4, "{}개 픽셀이 다르다. 가장 다른 자리 ({}, {}): {a:?} ≠ {b:?}", off.len(), i % w, i / w);
        }
    }
}

#[cfg(test)]
mod tests {
    /// 코드 안내에서 빠진 파일이 없게 한다
    #[test]
    fn every_file_is_in_the_guide() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let guide = std::fs::read_to_string(root.join("docs/ARCHITECTURE.md")).unwrap();
        for dir in ["", "mac/", "bin/"] {
            for f in std::fs::read_dir(root.join("src").join(dir)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()) {
                assert!(!f.ends_with(".rs") || guide.contains(&format!("| `{dir}{f}` |")), "docs/ARCHITECTURE.md에 {dir}{f}를 적어야 한다");
            }
        }
    }

    use super::*;

    #[test]
    fn viewer_arguments() {
        let parse = |s: &[&str]| viewer_args(s.iter().map(|s| s.to_string()));
        assert_eq!(parse(&["C:\\강의 자료.pdf", "--at", "-1280", "3600"]), (Some("C:\\강의 자료.pdf".into()), Some((-1280, 3600))));
        assert_eq!(parse(&["--at", "1"]), (None, None));
        assert_eq!(parse(&["a.pdf"]), (Some("a.pdf".into()), None));
    }
}
