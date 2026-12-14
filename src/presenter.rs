//! Cursor-anchored, click-through presentation windows on the ink monitor.
use crate::*;
#[cfg(windows)]
use windows_sys::Win32::UI::Magnification::*;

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
    shade: HWND,
    host: HWND,
    mag: HWND,
    last: Option<(i32, i32, i32)>,
}

fn source(start: i32, end: i32, cursor: i32, factor: f32) -> (i32, i32) {
    // The physical mouse position stays over the same source pixel.
    let width = ((end - start) as f32 / factor).ceil() as i32;
    let left = (cursor - ((cursor - start) as f32 / factor).round() as i32).min(end - width);
    (left, left + width)
}

#[cfg(windows)]
unsafe fn region(hwnd: HWND, r: HRGN) -> bool {
    if r.is_null() {
        return false;
    }
    if SetWindowRgn(hwnd, r, 1) == 0 {
        DeleteObject(r);
        return false;
    }
    true
}

impl Presenter {
    pub fn active(&self, id: i32) -> bool {
        match id {
            17 => self.spot,
            18 => self.zoom == Zoom::Lens,
            19 => self.zoom == Zoom::Full,
            22 => !self.spot && !self.zoomed(),
            _ => false,
        }
    }
    pub fn next(&self) -> i32 {
        if self.spot {
            18
        } else if self.zoom == Zoom::Lens {
            19
        } else if self.zoom == Zoom::Full {
            22
        } else {
            17
        }
    }
    pub fn zoomed(&self) -> bool {
        self.zoom != Zoom::Off
    }
    fn factor(&self) -> f32 {
        2.0 + self.step as f32 * 0.5
    }
    pub fn label(&self, id: i32) -> String {
        match id {
            17 => "스포트라이트".into(),
            18 => "돋보기".into(),
            19 => "전체화면".into(),
            20 => "−".into(),
            21 => "+".into(),
            22 => "효과 끄기".into(),
            _ if self.spot && self.zoom == Zoom::Off => format!("{}", 140 + self.radius * 20),
            _ => format!("{}×", self.factor()),
        }
    }
    fn change(&mut self, id: i32) {
        match id {
            17 => {
                self.spot = !self.spot;
                self.zoom = Zoom::Off;
            }
            18 => {
                self.spot = false;
                self.zoom = if self.zoom == Zoom::Lens {
                    Zoom::Off
                } else {
                    Zoom::Lens
                }
            }
            19 => {
                self.spot = false;
                self.zoom = if self.zoom == Zoom::Full {
                    Zoom::Off
                } else {
                    Zoom::Full
                };
            }
            20 | 21 => {
                let d = if id == 20 { -1 } else { 1 };
                if self.spot && self.zoom == Zoom::Off {
                    self.radius = (self.radius + d).clamp(-4, 9);
                } else {
                    self.step = (self.step + d).clamp(-1, 6);
                }
            }
            22 => {
                self.spot = false;
                self.zoom = Zoom::Off;
            }
            _ => {}
        }
    }
    #[cfg(windows)]
    unsafe fn create(&mut self, a: &App) -> bool {
        let class = wide("InkboardPresentation");
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.hInstance = instance;
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.lpszClassName = class.as_ptr();
        wc.hbrBackground = GetStockObject(BLACK_BRUSH) as _;
        RegisterClassW(&wc);
        let popup = |alpha| {
            let win = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class.as_ptr(),
                null(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            SetLayeredWindowAttributes(win, 0, alpha, LWA_ALPHA);
            win
        };
        if self.shade.is_null() {
            self.shade = popup(166);
        }
        if self.shade.is_null() {
            return false;
        }
        if self.zoom == Zoom::Off || !self.mag.is_null() {
            return true;
        }
        if MagInitialize() == 0 {
            return false;
        }
        self.host = popup(255);
        self.mag = CreateWindowExW(
            0,
            WC_MAGNIFIERW,
            null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            1,
            1,
            self.host,
            null_mut(),
            instance,
            null(),
        );
        let mut excluded = [
            self.host,
            self.shade,
            a.toolbar,
            a.flyout,
            a.toast,
            a.lesson.hud,
        ];
        if self.mag.is_null()
            || MagSetWindowFilterList(
                self.mag,
                MW_FILTERMODE_EXCLUDE,
                excluded.len() as i32,
                excluded.as_mut_ptr(),
            ) == 0
        {
            DestroyWindow(self.host);
            self.host = null_mut();
            self.mag = null_mut();
            MagUninitialize();
            return false;
        }
        true
    }
    pub unsafe fn raise(&self) {
        for win in [self.shade, self.host] {
            if !win.is_null() && IsWindowVisible(win) != 0 {
                SetWindowPos(
                    win,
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
    pub unsafe fn hide(&mut self) {
        for win in [self.shade, self.host] {
            if !win.is_null() {
                ShowWindow(win, SW_HIDE);
            }
        }
        self.last = None;
    }
    #[cfg(windows)]
    unsafe fn frame(&mut self, a: &App) -> bool {
        let m = a.monitors[a.mon_idx];
        let mut p: POINT = std::mem::zeroed();
        if GetCursorPos(&mut p) == 0 || PtInRect(&m, p) == 0 {
            if self.last.is_some() {
                self.hide();
            }
            return true;
        }
        let (x, y) = (p.x, p.y);
        let r = (140 + self.radius * 20) * GetDpiForWindow(a.toolbar).max(96) as i32 / 96;
        let key = (x, y, r);
        let first = self.last.is_none();
        let changed = self.last != Some(key);
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW;
        if self.spot && changed {
            let (w, h) = (m.right - m.left, m.bottom - m.top);
            let (cx, cy) = (x - m.left, y - m.top);
            let mask = CreateRectRgn(0, 0, w, h);
            let hole = CreateEllipticRgn(cx - r, cy - r, cx + r, cy + r);
            let ok = CombineRgn(mask, mask, hole, RGN_DIFF) != 0;
            DeleteObject(hole);
            if !ok {
                DeleteObject(mask);
                return false;
            }
            if !region(self.shade, mask) {
                return false;
            }
            if first {
                SetWindowPos(self.shade, null_mut(), m.left, m.top, w, h, flags);
            }
        }
        if self.zoom != Zoom::Off {
            let (l, t, bx, by) = if self.zoom == Zoom::Lens {
                (
                    (x - r).max(m.left),
                    (y - r).max(m.top),
                    (x + r).min(m.right),
                    (y + r).min(m.bottom),
                )
            } else {
                (m.left, m.top, m.right, m.bottom)
            };
            let (w, h) = (bx - l, by - t);
            let z = self.factor();
            if first {
                let mut matrix = MAGTRANSFORM {
                    v: [z, 0., 0., 0., z, 0., 0., 0., 1.],
                };
                if MagSetWindowTransform(self.mag, &mut matrix) == 0 {
                    return false;
                }
                SetWindowRgn(self.host, null_mut(), 0);
            }
            if changed {
                if self.zoom == Zoom::Lens
                    && !region(
                        self.host,
                        CreateEllipticRgn(x - l - r, y - t - r, x - l + r, y - t + r),
                    )
                {
                    return false;
                }
                SetWindowPos(self.host, null_mut(), l, t, w, h, flags);
                SetWindowPos(self.mag, null_mut(), 0, 0, w, h, flags);
            }
            let (left, right) = source(l, bx, x, z);
            let (top, bottom) = source(t, by, y, z);
            if MagSetWindowSource(
                self.mag,
                RECT {
                    left,
                    top,
                    right,
                    bottom,
                },
            ) == 0
            {
                return false;
            }
            InvalidateRect(self.mag, null(), 1);
        }
        self.last = Some(key);

        true
    }
    #[cfg(windows)]
    pub unsafe fn destroy(&mut self) {
        if !self.host.is_null() {
            DestroyWindow(self.host);
            MagUninitialize();
        }
        if !self.shade.is_null() {
            DestroyWindow(self.shade);
        }
        *self = Self::default();
    }
}

/// macOS: 스포트라이트는 구멍 뚫린 반투명 레이어, 확대는 ScreenCaptureKit 화면을 잘라 늘린 창
#[cfg(target_os = "macos")]
impl Presenter {
    unsafe fn popup() -> HWND {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            wide("InkboardPresentation").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1,
            null_mut(), null_mut(), GetModuleHandleW(null()), null(),
        )
    }
    unsafe fn create(&mut self, a: &App) -> bool {
        if self.shade.is_null() { self.shade = Self::popup(); }
        if self.shade.is_null() { return false; }
        if self.zoom == Zoom::Off || !self.host.is_null() { return true; }
        self.host = Self::popup();
        let m = a.monitors[a.mon_idx];
        if self.host.is_null() || !zoom_start(m, &[a.overlay]) {
            if !self.host.is_null() { DestroyWindow(self.host); }
            self.host = null_mut();
            return false;
        }
        true
    }
    unsafe fn frame(&mut self, a: &App) -> bool {
        let m = a.monitors[a.mon_idx];
        let mut p: POINT = std::mem::zeroed();
        if GetCursorPos(&mut p) == 0 || PtInRect(&m, p) == 0 {
            if self.last.is_some() { self.hide(); }
            return true;
        }
        let (x, y) = (p.x, p.y);
        let r = (140 + self.radius * 20) * GetDpiForWindow(a.toolbar).max(96) as i32 / 96;
        let key = (x, y, r);
        if self.spot && self.last != Some(key) {
            let (w, h) = (m.right - m.left, m.bottom - m.top);
            let Some(mut pix) = Pixmap::new(w as u32, h as u32) else { return false };
            pix.fill(Color::from_rgba8(0, 0, 0, 166));
            if let Some(c) = PathBuilder::from_circle((x - m.left) as f32, (y - m.top) as f32, r as f32) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.blend_mode = tiny_skia::BlendMode::Clear;
                pix.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
            }
            upload(self.shade, &pix, Some(POINT { x: m.left, y: m.top }));
            if self.last.is_none() { ShowWindow(self.shade, SW_SHOWNOACTIVATE); }
        }
        if self.zoom != Zoom::Off && !self.host.is_null() {
            let z = self.factor();
            let (win, src) = if self.zoom == Zoom::Lens {
                // 원은 항상 커서 중심, 보여 줄 부분은 모니터 안으로 밀어 넣는다
                let half = (r as f32 / z).round() as i32;
                let sx = (x - half).clamp(m.left, (m.right - 2 * half).max(m.left));
                let sy = (y - half).clamp(m.top, (m.bottom - 2 * half).max(m.top));
                (RECT { left: x - r, top: y - r, right: x + r, bottom: y + r },
                 RECT { left: sx, top: sy, right: sx + 2 * half, bottom: sy + 2 * half })
            } else {
                let (left, right) = source(m.left, m.right, x, z);
                let (top, bottom) = source(m.top, m.bottom, y, z);
                (m, RECT { left, top, right, bottom })
            };
            if let Some(img) = zoom_crop(src, m) {
                show_scaled(self.host, img, win, self.zoom == Zoom::Lens);
                if IsWindowVisible(self.host) == 0 { ShowWindow(self.host, SW_SHOWNOACTIVATE); }
            }
        }
        self.last = Some(key);
        true
    }
    pub unsafe fn destroy(&mut self) {
        zoom_stop();
        for w in [self.host, self.shade] { if !w.is_null() { DestroyWindow(w); } }
        *self = Self::default();
    }
}

pub unsafe fn command(a: &mut App, id: i32) {
    let was_zoomed = a.fx.zoomed();
    let mut fx = std::mem::take(&mut a.fx);
    if id != 0 {
        fx.change(id);
        fx.hide();
        KillTimer(a.toolbar, TIMER);
    }
    let enabled = fx.spot || fx.zoom != Zoom::Off;
    let first = fx.last.is_none();
    let ok = !enabled
        || ((id == 0 || (fx.create(a) && SetTimer(a.toolbar, TIMER, 16, None) != 0))
            && fx.frame(a));
    if !ok {
        KillTimer(a.toolbar, TIMER);
        fx.destroy();
        MessageBoxW(
            a.toolbar,
            wide(if cfg!(target_os = "macos") {
                "화면 효과를 시작할 수 없습니다.\n확대 기능은 화면 기록 권한이 필요합니다. 시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹화에서 Inkboard를 켜고 다시 시도하세요."
            } else {
                "화면 효과를 시작할 수 없습니다. Windows 확대 기능과 디스플레이를 확인하세요."
            })
                .as_ptr(),
            wide("Inkboard").as_ptr(),
            MB_ICONWARNING,
        );
    }
    if was_zoomed != fx.zoomed() {
        for (key, vk) in [(101, VK_SUBTRACT), (102, VK_ADD)] {
            if fx.zoomed() {
                RegisterHotKey(a.toolbar, key, 0, vk as u32);
            } else {
                UnregisterHotKey(a.toolbar, key);
            }
        }
    }
    a.fx = fx;
    if first && a.fx.last.is_some() {
        if tray::toolbar_hidden() {
            a.fx.raise();
        } else {
            tray::keep_top(a);
        }
    }
    if id != 0 && matches!(a.fly, Some(Fly::More | Fly::Pointers)) {
        render_flyout();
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
