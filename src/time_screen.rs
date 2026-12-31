//! 화면 전체를 덮는 시계와 카운트다운, 화면 공유 안내(QR 코드와 주소). 위쪽을 누르면 문구를 쓸 수 있다. 남은 시간은 PC 시계가 바뀌어도 흔들리지 않게 재고, 시계는 한국 시간이다.
use crate::*;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Mode {
    #[default]
    Closed,
    Clock,
    Timer,
    /// 화면 공유 안내
    Guide,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Clock,
    Timer,
    Guide,
    Close,
    /// 위쪽 문구를 고친다
    Note,
    Minutes,
    Seconds,
    Adjust(i32),
    Start,
    Reset,
}

#[derive(Default)]
pub struct TimeScreen {
    pub hwnd: HWND,
    mode: Mode,
    preset: u32,
    left: Duration,
    since: Option<Instant>,
    focus: Option<Action>,
    digits: u8,
    last: String,
    hits: Vec<(Rect, Action)>,
    notes: Notes,
    /// 문구를 쓰는 상자
    pub note_win: HWND,
    note_edit: HWND,
    note_font: HFONT,
    note_brush: HBRUSH,
    /// 마우스가 움직인 때와 자리. 문구가 비었으면 잠깐만 쓸 자리를 알려 준다
    moved: Option<Instant>,
    mouse: (f32, f32),
}
const FILE: &str = "screen_notes.json";
const BACK: [u8; 3] = [15, 19, 27];
const INK: [u8; 3] = [235, 239, 247];

/// 시계와 타이머가 함께 쓰는 문구, 공유 안내에 쓰는 과정명
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Notes { time: String, guide: String }

/// 문구 자리의 가운데 높이, 글자 크기, 칸의 높이. 화면 가운데가 기준이고 세로 760이 화면 높이다
fn note_place(guide: bool) -> (f32, f32, f32) { if guide { (-292., 64., 140.) } else { (-265., 56., 150.) } }
fn kst(unix: u64) -> String {
    let s = (unix + 9 * 3600) % 86400;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn rounded(d: Duration) -> u64 {
    d.as_secs() + u64::from(d.subsec_nanos() > 0)
}
impl TimeScreen {
    pub fn new() -> Self {
        Self {
            preset: 300,
            left: Duration::from_secs(300),
            notes: config::read(FILE).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            ..Self::default()
        }
    }
    pub fn open(&self) -> bool {
        self.mode != Mode::Closed
    }
    pub fn timer(&self) -> bool {
        self.mode == Mode::Timer
    }
    fn remaining(&self) -> Duration {
        self.left
            .saturating_sub(self.since.map_or(Duration::ZERO, |t| t.elapsed()))
    }
    fn reset(&mut self) {
        self.since = None;
        self.left = Duration::from_secs(self.preset as u64);
        self.focus = None;
    }
    fn set(&mut self, value: u32) {
        self.preset = value.min(180 * 60 + 59);
        self.left = Duration::from_secs(self.preset as u64);
        self.since = None;
    }
    fn digit(&mut self, n: u32) {
        if self.since.is_some() || !self.timer() {
            return;
        }
        let minute = self.focus != Some(Action::Seconds);
        if self.focus.is_none() {
            self.focus = Some(Action::Minutes);
            self.digits = 0;
        }
        let (m, s) = (self.preset / 60, self.preset % 60);
        let old = if minute { m } else { s };
        let next = if self.digits == 0 { n } else { 10 * old + n };
        if next > if minute { 180 } else { 59 } {
            return;
        }
        self.set(if minute { next * 60 + s } else { 60 * m + next });
        self.digits += 1;
        if minute && (self.digits == 3 || next > 18 || (self.digits == 2 && next < 10)) {
            self.focus = Some(Action::Seconds);
            self.digits = 0;
        }
        if !minute && self.digits == 2 {
            self.digits = 0;
        }
    }
    fn act(&mut self, action: Action) {
        self.digits = 0;
        match action {
            Action::Clock => {
                self.mode = Mode::Clock;
                self.focus = None;
            }
            Action::Timer => {
                self.mode = Mode::Timer;
                self.focus = None;
            }
            Action::Guide => {
                self.mode = Mode::Guide;
                self.focus = None;
            }
            Action::Close => {
                self.mode = Mode::Closed;
                self.focus = None;
            }
            Action::Minutes | Action::Seconds if self.since.is_none() => self.focus = Some(action),
            Action::Adjust(delta) if self.since.is_none() => {
                self.set(self.preset.saturating_add_signed(delta));
                self.focus = None;
            }
            Action::Start => {
                self.focus = None;
                self.left = self.remaining();
                // 닫아 둔 사이에 끝났으면 멈추는 것이 아니라 처음부터 다시 잰다
                if self.since.take().is_none() || self.left.is_zero() {
                    if self.left.is_zero() {
                        self.reset();
                    }
                    self.since = (self.preset > 0).then(Instant::now);
                }
            }
            Action::Reset => self.reset(),
            _ => {}
        }
    }
    fn find(&self, x: f32, y: f32) -> Option<Action> {
        self.hits
            .iter()
            .find(|(r, _)| x >= r.left() && x < r.right() && y >= r.top() && y < r.bottom())
            .map(|p| p.1)
    }
    fn note(&mut self) -> &mut String { if self.mode == Mode::Guide { &mut self.notes.guide } else { &mut self.notes.time } }

    /// 문구가 비어 있고 마우스가 막 움직였으면 쓸 자리를 알려 준다
    fn hint(&mut self) -> bool { self.note_win.is_null() && self.note().is_empty() && self.moved.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) }

    /// 문구, 숫자, 아이콘만 그린다. 공유 안내에는 `share`의 QR 코드와 주소를 넣는다.
    fn draw(&mut self, w: f32, h: f32, secs: u64, value: &str, share: &share::Share) -> Pixmap {
        let mut pix = Pixmap::new(w as u32, h as u32).unwrap();
        pix.fill(bgra(BACK, 255));
        let mut pm = pix.as_mut();
        let scale = (w / 1100.).min(h / 760.);
        let (x, y) = (w * 0.5, h * 0.5);
        let normal = INK;
        let muted = [162, 175, 199];
        let blue = [157, 184, 255];
        let panel = [35, 43, 57];
        self.hits.clear();
        let (dy, px, tall) = note_place(self.mode == Mode::Guide);
        let (note, hint) = (self.note().clone(), self.hint());
        self.hits.push((Rect::from_xywh(w * 0.05, y + (dy - tall / 2.) * scale, w * 0.9, tall * scale).unwrap(), Action::Note));
        if !note.is_empty() && self.note_win.is_null() {
            text::draw_lines(&mut pm, &note, (x, y + dy * scale), px * scale, (w * 0.9, tall * scale), normal);
        } else if hint {
            let label = if self.mode == Mode::Guide { "여기를 눌러 과정명 입력" } else { "여기를 눌러 문구 입력" };
            text::draw_ui(&mut pm, label, x, y + dy * scale, 24. * scale, 0.5, [107, 118, 138]);
        }
        if self.mode == Mode::Guide {
            let size = 370. * scale;
            share.draw_qr(&mut pm, (x - size / 2., y - size / 2. - 5. * scale, size), 16. * scale);
            text::draw_ui(&mut pm, value, x, y + 235. * scale, 56. * scale, 0.5, normal);
            if let Some(pin) = share.pin() {
                text::draw_ui(&mut pm, &format!("암호 {pin}"), x, y + 292. * scale, 38. * scale, 0.5, blue);
                text::draw_ui(&mut pm, "휴대전화로 찍으면 암호를 묻지 않습니다", x, y + 336. * scale, 23. * scale, 0.5, muted);
                return pix;
            }
            text::draw_ui(&mut pm, "휴대전화로 찍거나 브라우저에 주소를 입력하면 이 화면이 보입니다", x, y + 300. * scale, 23. * scale, 0.5, muted);
            return pix;
        }
        if !self.timer() {
            text::draw_str_center(&mut pm, value, x, y, 230. * scale, normal);
            return pix;
        }
        let hits = &mut self.hits;
        let mut button = |pm: &mut PixmapMut, act, cx: f32, cy: f32, bw: f32, bh: f32, bg| {
            let (bw, bh) = (bw * scale, bh * scale);
            let r = Rect::from_xywh(cx - bw / 2., cy - bh / 2., bw, bh).unwrap();
            fill(pm, rrect(r.left(), r.top(), bw, bh, 12. * scale), bgra(bg, 255));
            hits.push((r, act));
        };
        let running = self.since.is_some();
        let ended = secs == 0 && self.preset > 0;
        let editing = !running && !ended && (self.focus.is_some() || secs == self.preset as u64);
        let by = y + 265. * scale;
        if editing {
            let cy = y - 40. * scale;
            for (dx, act, step, n) in [
                (-223., Action::Minutes, 60, self.preset / 60),
                (223., Action::Seconds, 1, self.preset % 60),
            ] {
                let cx = x + dx * scale;
                let selected = self.focus == Some(act);
                button(&mut pm, act, cx, cy, 378., 200., if selected { [30, 54, 94] } else { panel });
                text::draw_str_center(
                    &mut pm,
                    &format!("{n:02}"),
                    cx,
                    cy,
                    if n > 99 { 163. } else { 184. } * scale,
                    if selected { blue } else { normal },
                );
                for sign in [-1, 1] {
                    let (bx, sy) = (cx + sign as f32 * 68. * scale, cy + 153. * scale);
                    button(&mut pm, Action::Adjust(step * sign), bx, sy, 120., 62., panel);
                    let mark = if sign == 1 { "+" } else { "−" };
                    text::draw_str_center(&mut pm, mark, bx, sy, 36. * scale, normal);
                }
            }
            text::draw_str_center(&mut pm, ":", x, cy, 86. * scale, muted);
            let on = self.preset > 0;
            button(&mut pm, Action::Start, x, by, 302., 82., if on { blue } else { panel });
            icon(&mut pm, lucide("play"), if on { "#0f131b" } else { "#a2afc7" }, x, by, 40. * scale);
            return pix;
        }
        text::draw_str_center(
            &mut pm,
            value,
            x,
            y,
            if secs >= 6000 { 229. } else { 276. } * scale,
            if ended {
                [255, 132, 119]
            } else if running {
                normal
            } else {
                muted
            },
        );
        if !running && !ended {
            for (dx, act, name) in [(-52., Action::Start, "play"), (52., Action::Reset, "reset")] {
                let cx = x + dx * scale;
                button(&mut pm, act, cx, by, 88., 72., panel);
                icon(&mut pm, lucide(name), "#ebeff7", cx, by, 32. * scale);
            }
        }
        // 화면 아무 곳이나: 가는 중이면 멈춤, 멈췄으면 계속, 끝났으면 시간 설정으로
        hits.push((
            Rect::from_xywh(0., 0., w, h).unwrap(),
            if ended { Action::Reset } else { Action::Start },
        ));
        pix
    }
    unsafe fn paint(&mut self, m: RECT, share: &share::Share, force: bool) {
        if !self.open() {
            return;
        }
        let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
        let secs = rounded(self.remaining());
        if secs == 0 {
            self.left = Duration::ZERO;
            self.since = None;
        }
        let value = if self.mode == Mode::Guide {
            share.url().to_string()
        } else if self.timer() {
            format!("{:02}:{:02}", secs / 60, secs % 60)
        } else {
            kst(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs())
        };
        let key = format!("{value}{}{:?}", self.hint(), share.pin());
        if !force && key == self.last {
            return;
        }
        self.last = key;
        let pix = self.draw(w, h, secs, &value, share);
        upload(
            self.hwnd,
            &pix,
            Some(POINT {
                x: m.left,
                y: m.top,
            }),
        );
    }
}
pub unsafe fn tick(a: &mut App) {
    // 공유를 껐으면 안내도 닫는다
    if a.time.mode == Mode::Guide && !a.share.on() { return apply(a, Action::Close); }
    a.time.paint(a.monitors[a.mon_idx], &a.share, false);
}
/// 화면 공유의 QR 코드와 주소를 전체 화면으로 보여 준다.
pub unsafe fn guide(a: &mut App) {
    a.time.moved = Some(Instant::now());
    apply(a, Action::Guide);
}
/// 판서 화면이 바뀌면 그 화면으로 따라간다.
pub unsafe fn follow(a: &mut App) {
    end_note(a);
    a.time.paint(a.monitors[a.mon_idx], &a.share, true);
}
pub unsafe fn command(a: &mut App, id: i32) {
    let timer = a.time.timer();
    let action = match id {
        26 if a.time.mode == Mode::Clock => Action::Close,
        26 => Action::Clock,
        27 if timer => Action::Close,
        27 => Action::Timer,
        28 => Action::Start,
        0 => Action::Close,
        _ if !a.time.open() || a.time.mode == Mode::Guide => Action::Clock,
        _ if timer => Action::Close,
        _ => Action::Timer,
    };
    apply(a, action);
}
unsafe fn apply(a: &mut App, action: Action) {
    end_note(a);
    if action == Action::Note { return begin_note(a); }
    close_fly(a);
    a.settle();
    let was = a.time.open();
    if !was && action != Action::Close {
        text::commit_text(a);
        presenter::command(a, 22);
        if a.time.hwnd.is_null() {
            a.time.hwnd = window::create("InkboardTime", "Inkboard · 시계와 타이머", proc, IDC_ARROW, LAYER, a.overlay);
        }
        if a.time.hwnd.is_null() {
            return;
        }
        if action == Action::Start {
            a.time.act(Action::Timer);
        }
    }
    if action == Action::Start {
        a.time.mode = Mode::Timer;
    }
    a.time.act(action);
    if a.time.open() {
        a.time.paint(a.monitors[a.mon_idx], &a.share, true);
        if !was {
            take_keys();
            ShowWindow(a.time.hwnd, SW_SHOW);
            SetForegroundWindow(a.time.hwnd);
        }
        SetFocus(a.time.hwnd);
        keep_top(a);
    } else if was {
        ShowWindow(a.time.hwnd, SW_HIDE);
        give_back_keys();
        keep_top(a);
        pages::sync(a);
    }
    a.refresh_toolbar();
}
// ───────────── 문구 쓰기 ─────────────

/// 문구 자리에 입력 상자를 띄운다. Enter는 줄바꿈이고 Esc를 누르거나 바깥을 누르면 끝난다.
unsafe fn begin_note(a: &mut App) {
    let t = &mut a.time;
    let m = a.monitors[a.mon_idx];
    let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
    let scale = (w / 1100.).min(h / 760.);
    let (dy, px, tall) = note_place(t.mode == Mode::Guide);
    let (bw, bh) = ((w * 0.8) as i32, (tall * scale) as i32);
    let win = window::create("InkboardNoteBox", "", note_proc, IDC_IBEAM, WS_EX_TOPMOST | WS_EX_TOOLWINDOW, t.hwnd);
    if win.is_null() { return; }
    SetWindowPos(win, null_mut(), m.left + (w as i32 - bw) / 2, m.top + (h / 2. + (dy - tall / 2.) * scale) as i32, bw, bh, SWP_NOACTIVATE | SWP_NOZORDER);
    let edit = CreateWindowExW(
        0, wide("EDIT").as_ptr(), null(),
        WS_CHILD | WS_VISIBLE | (ES_CENTER | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
        2, 2, bw - 4, bh - 4, win, null_mut(), GetModuleHandleW(null()), null(),
    );
    t.note_font = CreateFontW(-((px * 0.8 * scale) as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(&text::current_face()).as_ptr());
    t.note_brush = CreateSolidBrush(rgb(BACK[0], BACK[1], BACK[2]));
    (t.note_win, t.note_edit) = (win, edit);
    SendMessageW(edit, WM_SETFONT, t.note_font as WPARAM, 1);
    SetWindowTextW(edit, wide(&t.note().replace('\n', "\r\n")).as_ptr());
    SendMessageW(edit, 0x00B1 /* EM_SETSEL */, i32::MAX as WPARAM, i32::MAX as LPARAM);
    text::hook(edit);
    t.paint(m, &a.share, true);
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
}

/// 쓰던 문구를 저장하고 상자를 닫는다.
unsafe fn end_note(a: &mut App) {
    let t = &mut a.time;
    if t.note_win.is_null() { return; }
    let text = text::get_text(t.note_edit).trim().to_string();
    let win = std::mem::replace(&mut t.note_win, null_mut());
    t.note_edit = null_mut();
    SetFocus(t.hwnd);
    DestroyWindow(win);
    DeleteObject(std::mem::replace(&mut t.note_font, null_mut()));
    DeleteObject(std::mem::replace(&mut t.note_brush, null_mut()));
    if *t.note() != text {
        *t.note() = text;
        config::save(FILE, serde_json::to_vec(&t.notes).unwrap_or_default());
    }
    t.moved = None;
    t.paint(a.monitors[a.mon_idx], &a.share, true);
}

unsafe extern "system" fn note_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if !has_app() || app().time.note_win != hwnd { return DefWindowProcW(hwnd, msg, w, l); }
    let a = app();
    match msg {
        WM_CTLCOLOREDIT => {
            SetTextColor(w as HDC, rgb(INK[0], INK[1], INK[2]));
            SetBkColor(w as HDC, rgb(BACK[0], BACK[1], BACK[2]));
            a.time.note_brush as LRESULT
        }
        WM_ERASEBKGND => {
            // 파란 테두리
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let b = CreateSolidBrush(rgb(0x4f, 0x7c, 0xff));
            FillRect(w as HDC, &r, b);
            DeleteObject(b);
            1
        }
        WM_COMMAND => { if (w >> 16) & 0xffff == 0x0200 { PostMessageW(hwnd, text::WM_COMMIT, 0, 0); } 0 } // EN_KILLFOCUS
        text::WM_COMMIT => { end_note(a); 0 }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if !has_app() || !matches!(msg, WM_CLOSE | WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_KEYDOWN | WM_SETCURSOR | WM_ACTIVATE) {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let a = app();
    let state = &mut a.time;
    match msg {
        WM_CLOSE => apply(a, Action::Close),
        // 활성 창이 되면 Windows가 툴바보다 위로 올린다
        WM_ACTIVATE => {
            if w & 0xffff != 0 { keep_top(a); }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_SETCURSOR => {
            let mut p: POINT = std::mem::zeroed();
            GetCursorPos(&mut p);
            ScreenToClient(hwnd, &mut p);
            SetCursor(LoadCursorW(
                null_mut(),
                if state.find(p.x as f32, p.y as f32).is_some() {
                    IDC_HAND
                } else {
                    IDC_ARROW
                },
            ));
            return 1;
        }
        WM_MOUSEMOVE => {
            // 창이 새로 그려져도 같은 자리의 이동 메시지가 온다
            if std::mem::replace(&mut state.mouse, (lo(l), hi(l))) != (lo(l), hi(l)) { state.moved = Some(Instant::now()); }
        }
        WM_LBUTTONDOWN => {
            if let Some(action) = state.find(lo(l), hi(l)) {
                apply(a, action);
            }
        }
        WM_KEYDOWN => {
            let key = w as u16;
            if key == VK_ESCAPE {
                apply(a, Action::Close);
                return 0;
            }
            if !state.timer() {
                return 0;
            }
            match key {
                VK_RETURN | VK_SPACE if (l & (1 << 30)) == 0 => {
                    apply(a, Action::Start);
                    return 0;
                }
                VK_TAB | VK_LEFT | VK_RIGHT => state.act(
                    if key == VK_LEFT || (key == VK_TAB && state.focus == Some(Action::Seconds)) {
                        Action::Minutes
                    } else {
                        Action::Seconds
                    },
                ),
                VK_UP | VK_DOWN => {
                    let field = state.focus.unwrap_or(Action::Minutes);
                    let step = if field == Action::Minutes { 60 } else { 1 };
                    state.act(Action::Adjust(if key == VK_UP { step } else { -step }));
                    state.act(field);
                }
                VK_BACK if state.since.is_none() => {
                    let seconds = state.focus == Some(Action::Seconds);
                    let n = if seconds {
                        state.preset % 60
                    } else {
                        state.preset / 60
                    };
                    state.set(if seconds {
                        state.preset / 60 * 60 + n / 10
                    } else {
                        n / 10 * 60 + state.preset % 60
                    });
                    state.digits = 0;
                }
                0x30..=0x39 => state.digit((key - 0x30) as u32),
                0x60..=0x69 => state.digit((key - 0x60) as u32),
                _ => return 0,
            }
            state.paint(a.monitors[a.mon_idx], &a.share, true);
        }
        _ => {}
    }
    0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display() {
        assert_eq!(kst(53999), "23:59:59");
        assert_eq!(kst(54000), "00:00:00");
        assert_eq!(rounded(Duration::from_millis(10)), 1);
    }
    #[test]
    fn countdown() {
        let mut t = TimeScreen::new();
        t.act(Action::Timer);
        t.act(Action::Minutes);
        t.digit(1);
        t.digit(2);
        t.act(Action::Seconds);
        t.digit(3);
        t.digit(4);
        assert_eq!(t.preset, 754);
        t.act(Action::Start);
        t.since = Some(Instant::now() - Duration::from_secs(5));
        t.act(Action::Start);
        assert_eq!(rounded(t.left), 749);
        t.act(Action::Reset);
        assert_eq!(rounded(t.left), 754);
        // 닫아 둔 사이에 끝났으면 한 번에 다시 시작한다
        t.act(Action::Start);
        t.since = Some(Instant::now() - Duration::from_secs(800));
        t.act(Action::Start);
        assert!(t.since.is_some() && rounded(t.remaining()) == 754);
        t.set(0);
        t.act(Action::Start);
        assert!(t.since.is_none());
    }
    #[test]
    fn screens() {
        let mut t = TimeScreen::new();
        let dir = std::env::var("INKBOARD_SHOTS").ok();
        let shot = |t: &mut TimeScreen, name: &str, value: &str| {
            let secs = rounded(t.remaining());
            let mut pix = t.draw(1280., 720., secs, value, &share::Share::sample(0));
            for p in pix.data_mut().chunks_exact_mut(4) { p.swap(0, 2); }
            if let Some(d) = &dir { pix.save_png(format!("{d}/{name}.png")).unwrap(); }
        };
        t.act(Action::Clock);
        shot(&mut t, "clock", "11:20:35");
        assert_eq!((t.find(640., 100.), t.find(640., 400.)), (Some(Action::Note), None));
        t.moved = Some(Instant::now());
        shot(&mut t, "clock_hint", "11:20:35");
        t.notes = Notes { time: "쉬는 시간\n10시 50분에 다시 시작합니다".into(), guide: "생성형 AI 실습 과정\n오전 9시에 시작합니다".into() };
        shot(&mut t, "clock_note", "11:20:35");
        t.act(Action::Guide);
        shot(&mut t, "guide", "http://192.168.0.24:48420");
        t.notes.guide = "아주 긴 과정명도 화면 밖으로 나가지 않고 줄어든다 ".repeat(4);
        shot(&mut t, "guide_long", "http://192.168.0.24:48420");
        t.act(Action::Timer);
        shot(&mut t, "set", "05:00");
        assert_eq!(t.find(640., 611.), Some(Action::Start));
        t.act(Action::Start);
        assert!(t.since.is_some());
        shot(&mut t, "run", "04:59");
        assert_eq!(t.find(10., 10.), Some(Action::Start));
        t.since = Some(Instant::now() - Duration::from_secs(5));
        t.act(Action::Start);
        shot(&mut t, "pause", "04:55");
        assert_eq!(t.find(689., 611.), Some(Action::Reset));
        t.left = Duration::ZERO;
        shot(&mut t, "end", "00:00");
        assert_eq!(t.find(10., 10.), Some(Action::Reset));
    }
}
