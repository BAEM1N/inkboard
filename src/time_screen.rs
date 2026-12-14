//! Full-monitor clock and countdown. Use monotonic time for the timer, UTC+9 for the clock.
use crate::*;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Mode {
    #[default]
    Closed,
    Clock,
    Timer,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Clock,
    Timer,
    Close,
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
}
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
                if self.since.is_some() {
                    self.left = self.remaining();
                    self.since = None;
                } else if self.preset > 0 {
                    if self.left.is_zero() {
                        self.reset();
                    }
                    self.since = Some(Instant::now());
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
    unsafe fn create(&mut self) {
        if !self.hwnd.is_null() {
            return;
        }
        let class = wide("InkboardTime");
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        self.hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class.as_ptr(),
            wide("Inkboard · 시계와 타이머").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
    }
    unsafe fn paint(&mut self, m: RECT, force: bool) {
        if !self.open() {
            return;
        }
        let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
        let secs = rounded(self.remaining());
        if secs == 0 {
            self.left = Duration::ZERO;
            self.since = None;
        }
        let value = if self.timer() {
            format!("{:02}:{:02}", secs / 60, secs % 60)
        } else {
            kst(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs())
        };
        if !force && value == self.last {
            return;
        }
        self.last = value.clone();
        let mut pix = Pixmap::new(w as u32, h as u32).unwrap();
        pix.fill(bgra([15, 19, 27], 255));
        let mut pm = pix.as_mut();
        let scale = (w / 1100.).min(h / 760.);
        let x = w * 0.5;
        let y = h * 0.5;
        let normal = [235, 239, 247];
        let muted = [162, 175, 199];
        let blue = [157, 184, 255];
        let panel = [35, 43, 57];
        self.hits.clear();
        let mut button = |pm: &mut PixmapMut,
                          act: Action,
                          cx: f32,
                          cy: f32,
                          bw: f32,
                          bh: f32,
                          label: &str,
                          fg,
                          bg,
                          px: f32| {
            let r = Rect::from_xywh(
                cx - bw * scale / 2.,
                cy - bh * scale / 2.,
                bw * scale,
                bh * scale,
            )
            .unwrap();
            fill(
                pm,
                rrect(r.left(), r.top(), r.width(), r.height(), 12. * scale),
                bgra(bg, 255),
            );
            text::draw_str_center(pm, label, cx, cy, px * scale, fg);
            self.hits.push((r, act));
        };
        let timer = self.mode == Mode::Timer;
        for (i, action, label, on) in [
            (-1., Action::Clock, "현재 시간", !timer),
            (1., Action::Timer, "타이머", timer),
        ] {
            button(
                &mut pm,
                action,
                x + i * 82. * scale,
                72. * scale,
                154.,
                54.,
                label,
                if on { [15, 19, 27] } else { normal },
                if on { blue } else { panel },
                21.,
            );
        }
        button(
            &mut pm,
            Action::Close,
            w - 119. * scale,
            72. * scale,
            124.,
            54.,
            "닫기  Esc",
            normal,
            panel,
            19.,
        );
        if !timer {
            text::draw_str_center(
                &mut pm,
                "한국 표준시   KST",
                x,
                y - 156. * scale,
                28. * scale,
                blue,
            );
            text::draw_str_center(&mut pm, &value, x, y + 12. * scale, 185. * scale, normal);
            text::draw_str_center(
                &mut pm,
                "시계 버튼을 한 번 더 누르면 타이머로 전환됩니다",
                x,
                h - 92. * scale,
                20. * scale,
                muted,
            );
        } else {
            let running = self.since.is_some();
            let editing = !running && (self.focus.is_some() || secs == self.preset as u64);
            let ended = secs == 0 && self.preset > 0;
            let status = if ended {
                "시간 종료"
            } else if running {
                "남은 시간"
            } else if editing {
                "분과 초를 선택해 시간을 설정하세요"
            } else {
                "일시정지"
            };
            let colour = if ended { [255, 132, 119] } else { blue };
            text::draw_str_center(&mut pm, status, x, y - 215. * scale, 25. * scale, colour);
            let cy = y - 20. * scale;
            if editing {
                for (dx, act, step, n, unit) in [
                    (-223., Action::Minutes, 60, self.preset / 60, "분"),
                    (223., Action::Seconds, 1, self.preset % 60, "초"),
                ] {
                    let cx = x + dx * scale;
                    let selected = self.focus == Some(act);
                    button(
                        &mut pm,
                        act,
                        cx,
                        cy,
                        378.,
                        200.,
                        &format!("{n:02}"),
                        if selected { blue } else { normal },
                        if selected { [30, 54, 94] } else { panel },
                        if n > 99 { 163. } else { 184. },
                    );
                    text::draw_str_center(&mut pm, unit, cx, cy - 142. * scale, 26. * scale, muted);
                    for sign in [-1, 1] {
                        button(
                            &mut pm,
                            Action::Adjust(step * sign),
                            cx + sign as f32 * 68. * scale,
                            cy + 153. * scale,
                            120.,
                            62.,
                            if sign == 1 { "+" } else { "−" },
                            normal,
                            panel,
                            36.,
                        );
                    }
                }
                text::draw_str_center(&mut pm, ":", x, cy, 86. * scale, muted);
            } else {
                text::draw_str_center(
                    &mut pm,
                    &value,
                    x,
                    cy,
                    if secs >= 6000 { 229. } else { 276. } * scale,
                    if ended { colour } else { normal },
                );
            }
            let start = if running {
                "일시정지"
            } else if ended {
                "다시 시작"
            } else if !editing {
                "계속"
            } else {
                "시작"
            };
            button(
                &mut pm,
                Action::Start,
                x - 80. * scale,
                y + 265. * scale,
                302.,
                82.,
                start,
                [15, 19, 27],
                if self.preset > 0 { blue } else { muted },
                30.,
            );
            button(
                &mut pm,
                Action::Reset,
                x + 160. * scale,
                y + 265. * scale,
                146.,
                82.,
                "초기화",
                normal,
                panel,
                22.,
            );
        }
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
    a.time.paint(a.monitors[a.mon_idx], false);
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
        _ if !a.time.open() => Action::Clock,
        _ if timer => Action::Close,
        _ => Action::Timer,
    };
    apply(a, action);
}
unsafe fn apply(a: &mut App, action: Action) {
    close_fly(a);
    let was = a.time.open();
    if a.drawing {
        return;
    }
    if !was && action != Action::Close {
        text::commit_text(a);
        presenter::command(a, 22);
        a.time.create();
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
        a.time.paint(a.monitors[a.mon_idx], true);
        if !was {
            ShowWindow(a.time.hwnd, SW_SHOW);
            SetForegroundWindow(a.time.hwnd);
        }
        SetFocus(a.time.hwnd);
        if !tray::toolbar_hidden() {
            SetWindowPos(
                a.toolbar,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    } else if was {
        ShowWindow(a.time.hwnd, SW_HIDE);
        tray::keep_top(a);
    }
    a.refresh_toolbar();
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if !matches!(msg, WM_CLOSE | WM_LBUTTONDOWN | WM_KEYDOWN | WM_SETCURSOR) {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let a = app();
    let state = &mut a.time;
    match msg {
        WM_CLOSE => apply(a, Action::Close),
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
            state.paint(a.monitors[a.mon_idx], true);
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
        t.set(0);
        t.act(Action::Start);
        assert!(t.since.is_none());
    }
}
