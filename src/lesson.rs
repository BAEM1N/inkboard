use crate::*;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
pub const TICK: usize = 41;
pub const FAST: usize = 42;

#[derive(Default)]
pub struct Lesson {
    pub hud: HWND,
    pub pointer: HWND,
    pub fading: Vec<(Instant, Shape)>,
    pub fade: bool,
    pub correct: bool,
    seconds: u64,
    pub laser: bool,
    trail: Vec<(Instant, POINT)>,
    clock: bool,
    timer: bool,
    minutes: u64,
    left: Duration,
    start: Option<Instant>,
    last: String,
}
fn kst(unix: u64) -> String {
    let s = (unix + 9 * 3600) % 86400;
    format!("KST {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn countdown(d: Duration) -> String {
    let s = d.as_secs() + u64::from(d.subsec_nanos() > 0);
    format!("{:02}:{:02}", s / 60, s % 60)
}
fn opacity(age: Duration, seconds: u64) -> u8 {
    ((seconds as f32 - age.as_secs_f32()).clamp(0., 1.) * 255.) as u8
}
unsafe fn window() -> HWND {
    CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    )
}
unsafe fn show(h: HWND, p: &Pixmap, x: i32, y: i32) {
    upload(h, p, Some(POINT { x, y }));
    SetWindowPos(
        h,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}
fn dot(pm: &mut PixmapMut, x: f32, y: f32, r: f32, c: Color) {
    fill(pm, PathBuilder::from_circle(x, y, r), c);
}
impl Lesson {
    pub unsafe fn new() -> Self {
        Self {
            hud: window(),
            pointer: window(),
            minutes: 5,
            left: Duration::from_secs(300),
            seconds: 3,
            ..Self::default()
        }
    }
    pub unsafe fn raise(&self) {
        for w in [self.hud, self.pointer] {
            if IsWindowVisible(w) != 0 {
                SetWindowPos(
                    w,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
    pub fn draw(&self, pm: &mut PixmapMut, t: Transform) {
        for (born, s) in &self.fading {
            draw_alpha(pm, s, t, opacity(born.elapsed(), self.seconds));
        }
    }
    fn remaining(&self) -> Duration {
        self.left
            .saturating_sub(self.start.map_or(Duration::ZERO, |t| t.elapsed()))
    }
    fn reset(&mut self) {
        self.start = None;
        self.left = Duration::from_secs(self.minutes * 60);
    }
    unsafe fn draw_pointer(&mut self, m: RECT, scale: f32) {
        let mut p: POINT = std::mem::zeroed();
        if !self.laser || GetCursorPos(&mut p) == 0 || PtInRect(&m, p) == 0 {
            self.trail.clear();
            ShowWindow(self.pointer, SW_HIDE);
            return;
        }
        let range = (220. * scale) as i32;
        self.trail.retain(|(t, q)| {
            t.elapsed().as_millis() < 320 && (q.x - p.x).abs() < range && (q.y - p.y).abs() < range
        });
        if let Some((_, q)) = self.trail.last() {
            if q.x == p.x && q.y == p.y && self.trail.len() == 1 {
                return;
            }
        }
        let (mut l, mut r, mut top, mut b) = (p.x, p.x, p.y, p.y);
        for (_, q) in &self.trail {
            l = l.min(q.x);
            r = r.max(q.x);
            top = top.min(q.y);
            b = b.max(q.y);
        }
        let pad = (17. * scale).ceil() as i32;
        l = (l - pad).max(m.left);
        top = (top - pad).max(m.top);
        let mut pix = Pixmap::new(
            ((r + pad).min(m.right) - l) as u32,
            ((b + pad).min(m.bottom) - top) as u32,
        )
        .unwrap();
        let mut pm = pix.as_mut();
        self.trail.push((Instant::now(), p));
        for pair in self.trail.windows(2) {
            let (t, q) = pair[0];
            let to = pair[1].1;
            let f = (1. - t.elapsed().as_secs_f32() / 0.32).clamp(0., 1.);
            let mut path = PathBuilder::new();
            path.move_to((q.x - l) as f32, (q.y - top) as f32);
            path.line_to((to.x - l) as f32, (to.y - top) as f32);
            if let Some(line) = path.finish() {
                let mut paint = Paint::default();
                paint.set_color(bgra([255, 45, 35], (220. * f) as u8));
                pm.stroke_path(
                    &line,
                    &paint,
                    &stroke_style((1. + 5. * f) * scale),
                    Transform::identity(),
                    None,
                );
            }
        }
        let (x, y) = ((p.x - l) as f32, (p.y - top) as f32);
        for (radius, c) in [
            (15., bgra([255, 30, 20], 56)),
            (9., bgra([255, 255, 255], 230)),
            (7., bgra([245, 28, 25], 255)),
            (2.5, bgra([255; 3], 255)),
        ] {
            dot(&mut pm, x, y, radius * scale, c);
        }
        show(self.pointer, &pix, l, top);
    }
}
pub fn label(a: &App, id: i32) -> (String, bool) {
    let f = &a.lesson;
    let rec = a.tape.recording.is_some();
    let play = a.tape.playing.is_some();
    let running = f.start.is_some();
    let (s, on) = match id {
        23 => ("사라지는 펜", f.fade),
        24 => ("레이저", f.laser),
        25 => ("도형 보정", f.correct),
        26 => ("KST 시계", f.clock),
        27 => ("타이머 표시", f.timer),
        28 => (
            if running {
                "일시정지"
            } else if f.left.is_zero() {
                "다시 시작"
            } else {
                "시작 / 계속"
            },
            running,
        ),
        29 => (
            if rec {
                "녹화 종료"
            } else {
                "판서 녹화"
            },
            rec,
        ),
        30 => (
            if play {
                "재생 중지"
            } else {
                "최근 재생"
            },
            play,
        ),
        31 => ("초기화", false),
        32 => ("PDF 자동 연동", !a.pages.disabled),
        33 => ("− 1분", false),
        34 => ("+ 1분", false),
        35..=38 => return (format!("{}초", id - 33), f.seconds == id as u64 - 33),
        39 => return (format!("{}분", f.minutes), false),
        40..=44 => {
            let n = [1, 5, 10, 15, 30][id as usize - 40];
            return (format!("{}분", n), n == f.minutes);
        }
        _ => ("설정으로", false),
    };
    (s.into(), on)
}
pub fn rows() -> Vec<Vec<(It, f32, f32)>> {
    let row = |ids: &[i32]| {
        ids.iter()
            .map(|&id| (It::Btn(Act::Lesson(id)), 300. / ids.len() as f32 - 2., 34.))
            .collect()
    };
    vec![
        row(&[23, 24, 25]),
        row(&[35, 36, 37, 38]),
        row(&[26, 27]),
        row(&[40, 41, 42, 43, 44]),
        row(&[33, 39, 34]),
        row(&[28, 31]),
        row(&[29, 30]),
        row(&[32, 45]),
    ]
}
pub unsafe fn hud(a: &mut App) {
    let m = a.monitors[a.mon_idx];
    let f = &mut a.lesson;
    if a.export.is_none()
        && !f.clock
        && !f.timer
        && f.start.is_none()
        && a.tape.recording.is_none()
        && a.tape.playing.is_none()
        && f.last.is_empty()
    {
        return;
    }
    let mut lines = vec![];
    if f.clock {
        lines.push(kst(SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()));
    }
    let left = f.remaining();
    let ended = left.is_zero();
    if ended && f.start.is_some() {
        f.left = Duration::ZERO;
        f.start = None;
        if a.fly == Some(Fly::Lesson) {
            render_flyout();
        }
    }
    if f.timer {
        let tag = if ended {
            "종료"
        } else if f.start.is_some() {
            "남은 시간"
        } else {
            "정지"
        };
        lines.push(format!("{} {}", tag, countdown(left)));
    }
    if a.export.is_some() {
        lines.push("GIF 저장 중".into());
    }
    if a.tape.recording.is_some() {
        lines.push("● 판서 녹화 중".to_owned());
    }
    if a.tape.playing.is_some() {
        lines.push("▶ 판서 재생 중".to_owned());
    }
    if lines.is_empty() {
        if IsWindowVisible(f.hud) != 0 {
            ShowWindow(f.hud, SW_HIDE);
        }
        f.last.clear();
        return;
    }
    let scale = GetDpiForWindow(a.toolbar).max(96) as f32 / 96.;
    let key = format!("{}:{}:{}:{}", m.left, m.top, scale, lines.join("|"));
    if key == f.last {
        return;
    }
    f.last = key;
    let w = 212. * scale;
    let h = (12. + lines.len() as f32 * 36.) * scale;
    let mut pix = Pixmap::new(w.ceil() as u32, h.ceil() as u32).unwrap();
    let mut pm = pix.as_mut();
    fill(
        &mut pm,
        rrect(0., 0., w, h, 10. * scale),
        bgra([23, 28, 38], 230),
    );
    for (i, line) in lines.iter().enumerate() {
        let color = if line.starts_with("종료") || line.contains("녹화") {
            [255, 120, 110]
        } else if line.starts_with("KST") {
            [255; 3]
        } else {
            [157, 184, 255]
        };
        text::draw_str_center(
            &mut pm,
            line,
            w / 2.,
            (24. + 36. * i as f32) * scale,
            22. * scale,
            color,
        );
    }
    let pad = (16. * scale) as i32;
    show(f.hud, &pix, m.left + pad, m.top + pad);
}
pub unsafe fn fast(a: &mut App) {
    if a.lesson.laser {
        a.lesson.draw_pointer(
            a.monitors[a.mon_idx],
            GetDpiForWindow(a.toolbar).max(96) as f32 / 96.,
        );
    }
    if !a.lesson.fading.is_empty() {
        let secs = a.lesson.seconds;
        let repaint = a
            .lesson
            .fading
            .iter()
            .any(|(t, _)| t.elapsed().as_secs() >= secs - 1);
        a.lesson
            .fading
            .retain(|(t, _)| t.elapsed().as_secs() < secs);
        if repaint {
            a.present();
        }
    }
    if let Some(t) = a.tape.playing {
        if a.tape.advance(t.elapsed()) {
            a.redraw_all();
        }
        if a.tape.playing.is_none() {
            hud(a);
            if a.fly == Some(Fly::Lesson) {
                render_flyout();
            }
        }
    }
    if !a.lesson.laser && a.lesson.fading.is_empty() && a.tape.playing.is_none() {
        KillTimer(a.toolbar, FAST);
    }
}
pub unsafe fn command(a: &mut App, id: i32) {
    if a.drawing {
        return;
    }
    text::commit_text(a);
    let f = &mut a.lesson;
    match id {
        23 => {
            f.fade = !f.fade;
            if f.fade {
                a.pen_kind = Tool::Pen;
                a.set_tool(Tool::Pen);
            }
        }
        24 => {
            f.laser = !f.laser;
            if !f.laser {
                f.trail.clear();
                ShowWindow(f.pointer, SW_HIDE);
            }
        }
        25 => f.correct = !f.correct,
        26 => f.clock = !f.clock,
        27 => f.timer = !f.timer,
        28 => {
            f.timer = true;
            if f.start.is_some() {
                f.left = f.remaining();
                f.start = None;
            } else {
                if f.left.is_zero() {
                    f.reset();
                }
                f.start = Some(Instant::now());
            }
        }
        29 | 30 => {
            select::clear();
            if id == 29 && a.tape.recording.is_none() {
                a.tape.start(&a.shapes);
            } else if id == 30 && a.tape.playing.is_none() {
                if !a.tape.play() {
                    MessageBoxW(
                        a.toolbar,
                        wide("재생할 녹화가 없습니다. 먼저 판서 녹화를 시작하세요.").as_ptr(),
                        wide("Inkboard").as_ptr(),
                        MB_ICONINFORMATION,
                    );
                }
                if !a.visible {
                    a.set_visible(true);
                }
            } else {
                a.tape.stop();
            }
            a.redraw_all();
        }
        31 => {
            f.reset();
            f.timer = true;
        }
        32 => {
            a.pages.disabled = !a.pages.disabled;
            pages::sync(a);
        }
        33 | 34 | 40..=44 => {
            f.minutes = match id {
                33 => (f.minutes - 1).max(1),
                34 => (f.minutes + 1).min(180),
                _ => [1, 5, 10, 15, 30][id as usize - 40],
            };
            f.reset();
            f.timer = true;
        }
        35..=38 => {
            f.seconds = (id - 33) as u64;
        }
        _ => {}
    }
    if a.lesson.laser || a.tape.playing.is_some() {
        SetTimer(a.toolbar, FAST, 20, None);
    }
    hud(a);
    if a.fly == Some(Fly::Lesson) {
        render_flyout();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_retains_remaining_time() {
        let mut f = Lesson {
            minutes: 5,
            ..Lesson::default()
        };
        f.reset();
        assert_eq!(f.remaining(), Duration::from_secs(300));
        f.start = Some(Instant::now() - Duration::from_secs(30));
        f.left = f.remaining();
        f.start = None;
        assert_eq!(countdown(f.remaining()), "04:30");
        f.start = Some(Instant::now() - Duration::from_secs(360));
        assert_eq!(f.remaining(), Duration::ZERO);
    }
    #[test]
    fn korean_clock() {
        assert_eq!(kst(0), "KST 09:00:00");
        assert_eq!(kst(53999), "KST 23:59:59");
        assert_eq!(kst(54000), "KST 00:00:00");
    }
    #[test]
    fn countdown_and_fade() {
        assert_eq!(countdown(Duration::from_millis(59001)), "01:00");
        assert_eq!(countdown(Duration::ZERO), "00:00");
        assert_eq!(opacity(Duration::from_secs(2), 3), 255);
        assert_eq!(opacity(Duration::from_millis(2500), 3), 127);
        assert_eq!(opacity(Duration::from_secs(3), 3), 0);
    }
}
