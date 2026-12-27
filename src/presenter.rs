//! 발표 효과: 스포트라이트, 돋보기, 전체화면 확대. 커서를 따라다니고 클릭은 아래 창으로 넘긴다.
use crate::*;

#[cfg(windows)]
#[path = "lens.rs"]
mod lens;

pub const TIMER: usize = 33;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Zoom {
    #[default]
    Off,
    Lens,
    Full,
}

#[derive(Default)]
pub struct Presenter {
    spot: bool,
    zoom: Zoom,
    step: i32,
    radius: i32,
    /// 스포트라이트 바깥을 어둡게 덮는 창
    shade: HWND,
    /// 확대한 화면을 보여 주는 창
    host: HWND,
    #[cfg(windows)]
    lens: Option<lens::Lens>,
    /// 마지막으로 그린 커서 자리와 반경. 없으면 감춘 상태
    last: Option<(i32, i32, i32)>,
}

/// 확대했을 때 보여 줄 원본 범위. 커서 아래의 원본 픽셀은 제자리에 남는다.
#[cfg(any(windows, test))]
fn source(start: i32, end: i32, cursor: i32, factor: f32) -> (i32, i32) {
    let width = ((end - start) as f32 / factor).ceil() as i32;
    let left = (cursor - ((cursor - start) as f32 / factor).round() as i32).min(end - width);
    (left, left + width)
}

impl Presenter {
    pub fn active(&self, id: i32) -> bool {
        match id {
            17 => self.spot,
            18 => self.zoom == Zoom::Lens,
            19 => self.zoom == Zoom::Full,
            22 => !self.enabled(),
            _ => false,
        }
    }
    fn enabled(&self) -> bool { self.spot || self.zoomed() }

    /// 툴바 버튼을 누를 때마다 켤 다음 효과
    pub fn next(&self) -> i32 {
        match self.zoom {
            _ if self.spot => 18,
            Zoom::Lens => 19,
            Zoom::Full => 22,
            Zoom::Off => 17,
        }
    }
    pub fn zoomed(&self) -> bool { self.zoom != Zoom::Off }
    fn factor(&self) -> f32 { 2.0 + self.step as f32 * 0.5 }

    pub fn amount(&self) -> String {
        if self.spot { format!("{}", 140 + self.radius * 20) } else { format!("{}×", self.factor()) }
    }

    pub fn change(&mut self, id: i32) {
        match id {
            17 => (self.spot, self.zoom) = (!self.spot, Zoom::Off),
            18 | 19 => {
                let to = if id == 18 { Zoom::Lens } else { Zoom::Full };
                (self.spot, self.zoom) = (false, if self.zoom == to { Zoom::Off } else { to });
            }
            20 | 21 => {
                let d = if id == 20 { -1 } else { 1 };
                if self.spot { self.radius = (self.radius + d).clamp(-4, 9); } else { self.step = (self.step + d).clamp(-1, 6); }
            }
            22 => (self.spot, self.zoom) = (false, Zoom::Off),
            _ => {}
        }
    }

    /// 겹치는 순서대로
    pub fn windows(&self) -> [HWND; 2] { [self.shade, self.host] }

    pub unsafe fn hide(&mut self) {
        for win in self.windows() {
            if !win.is_null() { ShowWindow(win, SW_HIDE); }
        }
        self.last = None;
    }
}

#[cfg(windows)]
impl Presenter {
    /// 켠 효과에 필요한 창을 만든다. 실패하면 false
    unsafe fn create(&mut self, a: &App) -> bool {
        if self.spot && self.shade.is_null() {
            self.shade = shade_window(a.overlay);
            if self.shade.is_null() { return false; }
        }
        if !self.zoomed() || self.lens.is_some() { return true; }
        // 확대한 그림은 판서와 같은 일반 레이어 창에 그린다. 그래야 화면 공유에도 나온다
        if self.host.is_null() { self.host = picture(a.overlay); }
        if self.host.is_null() { return false; }
        // 효과끼리는 함께 켜지지 않으므로 그림자 창은 뺄 필요가 없다
        self.lens = lens::Lens::new(&[self.host, a.toolbar, a.flyout, a.toast, a.lesson.hud], a.monitors[a.mon_idx]);
        self.lens.is_some()
    }

    unsafe fn frame(&mut self, a: &App) -> bool {
        let m = a.monitors[a.mon_idx];
        let Some(POINT { x, y }) = smoke::cursor(a).filter(|&p| PtInRect(&m, p) != 0) else {
            if self.last.is_some() { self.hide(); }
            return true;
        };
        let r = (140 + self.radius * 20) * GetDpiForWindow(a.toolbar).max(96) as i32 / 96;
        // 판서 화면이 바뀌었으면 그 화면을 다시 읽는다
        if self.lens.as_ref().is_some_and(|l| !same_rect(&l.area, &m)) {
            self.lens = None;
            if !self.create(a) { return false; }
        }
        let first = self.last.is_none();
        let changed = self.last != Some((x, y, r));
        if self.spot && changed && !cut_hole(self.shade, m, (x - m.left, y - m.top), r) { return false; }
        if self.spot && first {
            SetWindowPos(self.shade, null_mut(), m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
        }
        if self.zoomed() {
            let circle = self.zoom == Zoom::Lens;
            let win = if circle {
                RECT { left: (x - r).max(m.left), top: (y - r).max(m.top), right: (x + r).min(m.right), bottom: (y + r).min(m.bottom) }
            } else {
                m
            };
            let z = self.factor();
            let (left, right) = source(win.left, win.right, x, z);
            let (top, bottom) = source(win.top, win.bottom, y, z);
            // 돋보기는 화면 끝에서 창이 잘려도 읽는 크기를 그대로 둔다.
            let (cw, ch) = if circle {
                let n = (2. * r as f32 / z).ceil() as i32 + 1;
                (n.min(m.right - m.left), n.min(m.bottom - m.top))
            } else {
                (right - left, bottom - top)
            };
            let from = POINT { x: left.min(m.right - cw).max(m.left), y: top.min(m.bottom - ch).max(m.top) };
            let Some(lens) = self.lens.as_mut() else { return false };
            let Some(fresh) = lens.grab(RECT { left: from.x, top: from.y, right: from.x + cw, bottom: from.y + ch }) else { return false };
            if (fresh || changed)
                && !lens.show(self.host, win, z, (left - from.x, top - from.y), circle.then_some((x - win.left, y - win.top, r)))
            {
                return false;
            }
            if first { ShowWindow(self.host, SW_SHOWNOACTIVATE); }
        }
        self.last = Some((x, y, r));
        true
    }

    /// 확대하지 않는 동안, 그리고 모니터 배치가 바뀐 순간. 확대가 켜져 있으면 다음 장면에서 다시 준비한다
    pub unsafe fn rest(&mut self) { if let Some(lens) = &mut self.lens { lens.rest(); } }

    pub unsafe fn destroy(&mut self) {
        for win in self.windows() {
            if !win.is_null() { DestroyWindow(win); }
        }
        *self = Self::default();
    }
}

/// 화면을 반투명한 검정으로 덮는 창. 밝게 남길 원은 `cut_hole`로 뚫는다.
#[cfg(windows)]
unsafe fn shade_window(owner: HWND) -> HWND {
    let (class, instance) = (wide("InkboardShade"), GetModuleHandleW(null()));
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.hInstance = instance;
    wc.lpfnWndProc = Some(DefWindowProcW);
    wc.lpszClassName = class.as_ptr();
    wc.hbrBackground = GetStockObject(BLACK_BRUSH) as _;
    RegisterClassW(&wc);
    let win = CreateWindowExW(
        LAYER | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1,
        owner, null_mut(), instance, null(),
    );
    SetLayeredWindowAttributes(win, 0, 166, LWA_ALPHA);
    win
}

#[cfg(windows)]
unsafe fn cut_hole(win: HWND, m: RECT, (cx, cy): (i32, i32), r: i32) -> bool {
    let area = CreateRectRgn(0, 0, m.right - m.left, m.bottom - m.top);
    let hole = CreateEllipticRgn(cx - r, cy - r, cx + r, cy + r);
    let ok = CombineRgn(area, area, hole, RGN_DIFF) != 0 && SetWindowRgn(win, area, 1) != 0;
    DeleteObject(hole);
    if !ok { DeleteObject(area); } // 성공하면 창이 갖는다
    ok
}

/// macOS: 스포트라이트는 구멍 뚫린 반투명 레이어, 확대는 ScreenCaptureKit 화면을 잘라 늘린 창
#[cfg(target_os = "macos")]
impl Presenter {
    unsafe fn create(&mut self, a: &App) -> bool {
        if self.spot && self.shade.is_null() {
            self.shade = picture(a.overlay);
            if self.shade.is_null() { return false; }
        }
        if !self.zoomed() { return true; }
        if self.host.is_null() { self.host = picture(a.overlay); }
        !self.host.is_null() && zoom_start(a.monitors[a.mon_idx], &[a.overlay])
    }

    unsafe fn frame(&mut self, a: &App) -> bool {
        if self.zoomed() && zoom_failed() { return false; }
        let m = a.monitors[a.mon_idx];
        let Some(POINT { x, y }) = smoke::cursor(a).filter(|&p| PtInRect(&m, p) != 0) else {
            if self.last.is_some() { self.hide(); }
            return true;
        };
        let r = (140 + self.radius * 20) * GetDpiForWindow(a.toolbar).max(96) as i32 / 96;
        let key = (x, y, r);
        if self.spot && self.last != Some(key) {
            let (w, h) = (m.right - m.left, m.bottom - m.top);
            let Some(mut pix) = Pixmap::new(w as u32, h as u32) else { return false };
            pix.fill(Color::from_rgba8(0, 0, 0, 166));
            if let Some(c) = PathBuilder::from_circle((x - m.left) as f32, (y - m.top) as f32, r as f32) {
                let paint = Paint { anti_alias: true, blend_mode: tiny_skia::BlendMode::Clear, ..Default::default() };
                pix.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
            }
            upload(self.shade, &pix, Some(POINT { x: m.left, y: m.top }));
            if self.last.is_none() { ShowWindow(self.shade, SW_SHOWNOACTIVATE); }
        }
        if self.zoom != Zoom::Off && !self.host.is_null() {
            if self.last.is_none() { zoom_refresh(); }
            let z = self.factor();
            let circle = self.zoom == Zoom::Lens;
            let win = if circle {
                RECT { left: (x - r).max(m.left), top: (y - r).max(m.top), right: (x + r).min(m.right), bottom: (y + r).min(m.bottom) }
            } else {
                m
            };
            if let Some((img, frame)) = zoom_crop(win, m, POINT { x, y }, z) {
                if img.is_some() || self.last != Some(key) {
                    show_scaled(self.host, img, frame, win, circle.then_some((x - win.left, y - win.top, r)));
                }
                if IsWindowVisible(self.host) == 0 {
                    ShowWindow(self.host, SW_SHOWNOACTIVATE);
                    keep_top(a); // 같은 높이의 녹화 알림과 시계를 가리지 않게
                }
            }
        }
        self.last = Some(key);
        true
    }
    /// 화면 받기는 확대하는 동안에만 한다. 판서 화면이 바뀌어도 다음에 켤 때 그 화면으로 시작한다
    unsafe fn rest(&mut self) { zoom_stop(); }

    pub unsafe fn destroy(&mut self) {
        zoom_stop();
        for w in [self.host, self.shade] { if !w.is_null() { DestroyWindow(w); } }
        *self = Self::default();
    }
}

/// 효과를 바꾸거나(`id`는 단축키 번호) 커서를 따라 다시 그린다(`id`가 0)
pub unsafe fn command(a: &mut App, id: i32) {
    let was_zoomed = a.fx.zoomed();
    let mut fx = std::mem::take(&mut a.fx);
    if id != 0 {
        fx.change(id);
        fx.hide();
        KillTimer(a.toolbar, TIMER);
        if was_zoomed && !fx.zoomed() { fx.rest(); }
    }
    let first = fx.last.is_none();
    let start = id != 0;
    let ok = !fx.enabled() || ((!start || (fx.create(a) && SetTimer(a.toolbar, TIMER, 16, None) != 0)) && fx.frame(a));
    if !ok {
        KillTimer(a.toolbar, TIMER);
        fx.destroy();
    }
    if was_zoomed != fx.zoomed() {
        for (key, vk) in [(101, VK_SUBTRACT), (102, VK_ADD)] {
            if fx.zoomed() { RegisterHotKey(a.toolbar, key, 0, vk as u32); } else { UnregisterHotKey(a.toolbar, key); }
        }
    }
    a.fx = fx;
    if first && a.fx.last.is_some() { keep_top(a); }
    if !ok {
        a.refresh_toolbar();
        warn(a.toolbar, if cfg!(target_os = "macos") {
            "화면 효과를 시작할 수 없습니다.\n확대 기능은 화면 기록 권한이 필요합니다. 시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹화에서 Inkboard를 켜고 다시 시도하세요."
        } else {
            "화면 효과를 시작할 수 없습니다. 디스플레이 연결과 그래픽 드라이버를 확인하세요."
        });
    } else if start && matches!(a.fly, Some(Fly::More | Fly::Pointers)) {
        render_flyout(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anchor() {
        for start in [-1920, 0, 1920] {
            for x in start..start + 1920 {
                for z in [1.5, 2., 3.5, 5.] {
                    let (l, r) = source(start, start + 1920, x, z);
                    assert!(l >= start && r <= start + 1920);
                    assert!(((x - l) as f32 * z - (x - start) as f32).abs() <= z / 2. + 0.01);
                }
            }
        }
    }
    #[test]
    fn modes() {
        let mut f = Presenter::default();
        assert_eq!(f.next(), 17);
        f.change(17);
        assert_eq!(f.next(), 18);
        f.change(18);
        assert!(!f.active(17) && f.active(18));
        assert_eq!(f.next(), 19);
        f.change(19);
        assert_eq!(f.next(), 22);
        assert!(f.active(19) && !f.active(17) && !f.active(18));
        for _ in 0..20 {
            f.change(21);
        }
        assert_eq!(f.factor(), 5.);
        f.change(22);
        assert_eq!(f.zoom, Zoom::Off);
        assert_eq!(f.next(), 17);
    }
}
