//! 확대 화면(Windows). 다른 창들의 섬네일을 모니터 밖의 창에 원래 순서대로 겹쳐 우리 창을 뺀 화면을 만들고,
//! 그 창을 읽어 늘린 그림을 일반 레이어 창에 올린다.
use crate::*;
use std::time::{Duration, Instant};
use windows::{
    core::{factory, Interface},
    Graphics::{Capture::*, DirectX::DirectXPixelFormat},
    Win32::{
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, IDXGIDevice}},
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
    },
};
use windows_sys::Win32::Graphics::Dwm::*;

#[derive(Default)]
struct Frame {
    data: Vec<u8>,
    w: usize,
    h: usize,
}

/// 겹쳐 놓은 창 하나: 창, 화면에서의 자리, 섬네일 번호
type Layer = (HWND, RECT, isize);

pub struct Lens {
    /// 섬네일을 겹치는 창
    stage: HWND,
    /// 읽는 모니터
    pub area: RECT,
    exclude: Vec<HWND>,
    layers: Vec<Layer>,
    eye: Option<Eye>,
    frame: Frame,
    /// 마지막으로 읽은 자리
    seen: Option<RECT>,
    out: Option<Surface>,
}

/// 창 하나를 계속 읽는 화면 캡처
struct Eye {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    /// 가장 새 화면
    last: Option<Direct3D11CaptureFrame>,
    /// 읽을 부분만 옮겨 받는 곳과 그 크기
    copy: Option<(ID3D11Texture2D, u32, u32)>,
}

impl Eye {
    unsafe fn new(win: HWND) -> windows::core::Result<Self> {
        let (mut device, mut context) = (None, None);
        // 그래픽 장치를 쓸 수 없으면 소프트웨어로
        [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP].into_iter().map(|kind| {
            D3D11CreateDevice(None, kind, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))
        }).find(|r| r.is_ok()).unwrap_or_else(|| Err(windows::core::Error::empty()))?;
        let (Some(device), Some(context)) = (device, context) else { return Err(windows::core::Error::empty()) };
        let shared: windows::Graphics::DirectX::Direct3D11::IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
        let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(windows::Win32::Foundation::HWND(win as _))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&shared, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture()?;
        Ok(Self { device, context, pool, session, last: None, copy: None })
    }

    /// 새 화면이 와 있으면 받고 true
    fn next(&mut self) -> bool {
        let mut fresh = false;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = self.last.replace(f) { let _ = old.Close(); }
            fresh = true;
        }
        fresh
    }

    /// 가장 새 화면에서 (`x`, `y`)부터 `w`×`h`만큼 꺼낸다.
    unsafe fn read(&mut self, x: u32, y: u32, w: u32, h: u32, to: &mut Frame) -> windows::core::Result<()> {
        let Some(last) = &self.last else { return Err(windows::core::Error::empty()) };
        let screen: ID3D11Texture2D = last.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        if self.copy.as_ref().is_none_or(|c| (c.1, c.2) != (w, h)) {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default()
            };
            let mut t = None;
            self.device.CreateTexture2D(&desc, None, Some(&mut t))?;
            self.copy = t.map(|t| (t, w, h));
        }
        let Some((copy, ..)) = &self.copy else { return Err(windows::core::Error::empty()) };
        let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
        self.context.CopySubresourceRegion(copy, 0, 0, 0, 0, &screen, 0, Some(&part));
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        self.context.Map(copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        (to.w, to.h) = (w as usize, h as usize);
        to.data.resize(to.w * to.h * 4, 0);
        for (i, row) in to.data.chunks_exact_mut(to.w * 4).enumerate() {
            std::ptr::copy_nonoverlapping((m.pData as *const u8).add(i * m.RowPitch as usize), row.as_mut_ptr(), row.len());
        }
        self.context.Unmap(copy, 0);
        Ok(())
    }
}

impl Drop for Eye {
    fn drop(&mut self) {
        if let Some(f) = self.last.take() { let _ = f.Close(); }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Lens {
    /// 모니터 `area`에서 `exclude`를 뺀 화면을 읽을 준비를 한다.
    pub unsafe fn new(exclude: &[HWND], area: RECT) -> Option<Self> {
        unsafe extern "system" fn plain(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, msg, w, l) }
        let stage = window::create("InkboardStage", "", plain, IDC_ARROW, WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, null_mut());
        if stage.is_null() { return None; }
        // 여기서부터는 실패해도 Drop이 정리한다.
        let mut lens = Self { stage, area, exclude: exclude.to_vec(), layers: vec![], eye: None, frame: Frame::default(), seen: None, out: None };
        lens.exclude.push(stage);
        SetLayeredWindowAttributes(stage, 0, 255, LWA_ALPHA);
        lens.wake().then_some(lens)
    }

    /// 창들을 겹쳐 놓고 첫 화면이 올 때까지 기다린다.
    unsafe fn wake(&mut self) -> bool {
        self.park();
        self.stack();
        if let Some(eye) = &mut self.eye { eye.next(); } // 쉬기 전에 온 화면은 버린다
        ShowWindow(self.stage, SW_SHOWNOACTIVATE);
        if smoke::ON { return true; } // 숨은 데스크톱은 화면을 합성하지 않아 읽을 그림이 없다
        if self.eye.is_none() { self.eye = Eye::new(self.stage).ok(); }
        let Some(eye) = &mut self.eye else { return false };
        let start = Instant::now();
        while !eye.next() {
            if start.elapsed() > Duration::from_secs(2) { return false; }
            Sleep(4);
        }
        true
    }

    /// 확대를 껐을 때. 새로 준비하는 데 0.5초쯤 걸려서 창과 캡처는 감춘 채로 남겨 둔다. 감춘 동안에는 화면을 읽지 않는다.
    pub unsafe fn rest(&mut self) {
        ShowWindow(self.stage, SW_HIDE);
        self.clear();
        (self.frame, self.seen, self.out) = (Frame::default(), None, None);
    }

    unsafe fn clear(&mut self) { for (_, _, id) in self.layers.drain(..) { DwmUnregisterThumbnail(id); } }

    /// 창을 모든 모니터의 오른쪽 아래 바깥에 둔다. 모니터가 늘어나도 보이지 않게 읽을 때마다 살핀다.
    unsafe fn park(&self) {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 100;
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN) + 100;
        let r = window_rect(self.stage);
        let (w, h) = (self.area.right - self.area.left, self.area.bottom - self.area.top);
        if (r.left, r.top, r.right - r.left, r.bottom - r.top) != (x, y, w, h) {
            SetWindowPos(self.stage, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }

    /// 지금 보이는 창들을 아래부터 겹친다. 바뀐 층부터만 다시 놓는다.
    unsafe fn stack(&mut self) {
        let mut now: Vec<(HWND, RECT)> = vec![];
        let mut win = GetTopWindow(null_mut());
        for _ in 0..4096 {
            if win.is_null() { break; }
            if !self.exclude.contains(&win) && on_screen(win) {
                let r = visible_rect(win);
                let a = &self.area;
                if r.left < a.right && r.top < a.bottom && r.right > a.left && r.bottom > a.top { now.push((win, r)); }
            }
            win = GetWindow(win, GW_HWNDNEXT);
        }
        now.reverse();
        let same = self.layers.iter().zip(&now).take_while(|(l, n)| l.0 == n.0).count();
        for (_, _, id) in self.layers.drain(same..) { DwmUnregisterThumbnail(id); }
        for (i, (win, r)) in now.into_iter().enumerate() {
            if let Some(l) = self.layers.get_mut(i) {
                if !same_rect(&l.1, &r) && place(l.2, &r, &self.area) { l.1 = r; }
                continue;
            }
            let mut id = 0;
            // 등록하지 못한 창도 번호 0으로 적어 둔다. 그래야 다음번에 순서를 견줄 수 있다
            if DwmRegisterThumbnail(self.stage, win, &mut id) != 0 { id = 0; }
            place(id, &r, &self.area);
            self.layers.push((win, r, id));
        }
    }

    /// 화면의 `r` 부분을 읽는다. 앞 장면과 달라졌으면 `Some(true)`, 읽지 못하면 `None`.
    pub unsafe fn grab(&mut self, r: RECT) -> Option<bool> {
        // 그래픽 드라이버가 다시 시작되면 오류 없이 새 화면만 오지 않는다
        let lost = self.eye.as_ref().is_some_and(|e| e.device.GetDeviceRemovedReason().is_err());
        if lost { (self.eye, self.seen) = (None, None); }
        if lost || IsWindowVisible(self.stage) == 0 {
            if !self.wake() { return None; }
        } else {
            self.park();
            self.stack();
        }
        if smoke::ON {
            let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
            self.frame = Frame { data: vec![128; w * h * 4], w, h };
            return Some(true);
        }
        let eye = self.eye.as_mut()?;
        let fresh = eye.next() || !self.seen.is_some_and(|s| same_rect(&s, &r));
        if !fresh { return Some(false); }
        let (x, y) = (r.left - self.area.left, r.top - self.area.top);
        let (x, y, w, h) = (x.max(0) as u32, y.max(0) as u32, (r.right - r.left) as u32, (r.bottom - r.top) as u32);
        if eye.read(x, y, w, h, &mut self.frame).is_err() {
            // 그래픽 드라이버가 다시 시작됐을 수 있다. 한 번은 새로 준비한다
            self.eye = None;
            if !self.wake() { return None; }
            self.eye.as_mut()?.read(x, y, w, h, &mut self.frame).ok()?;
        }
        self.seen = Some(r);
        Some(true)
    }

    /// 읽은 화면을 `z`배로 늘려 창을 `at`에 올린다. `circle`이 있으면 그 원 안만 보인다.
    /// `off`는 창 왼쪽 위에 놓일 원본 픽셀이다.
    pub fn show(&mut self, win: HWND, at: RECT, z: f32, off: (i32, i32), circle: Option<(i32, i32, i32)>) -> bool {
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        if !self.out.as_ref().is_some_and(|s| (s.w, s.h) == (w, h)) { self.out = Surface::new(w, h); }
        let Some(out) = self.out.as_mut() else { return false };
        scale(&self.frame, out.pixels(), w as usize, z, off);
        if let Some(c) = circle { round(out.pixels(), w as usize, c); }
        out.show(win, Some(POINT { x: at.left, y: at.top }), 255, None)
    }
}

impl Drop for Lens {
    fn drop(&mut self) {
        self.eye = None;
        unsafe {
            self.clear();
            DestroyWindow(self.stage);
        }
    }
}

/// 그림자와 투명한 테두리를 뺀, 눈에 보이는 창의 자리. 섬네일도 이만큼만 담는다
unsafe fn visible_rect(win: HWND) -> RECT {
    let mut r = window_rect(win);
    DwmGetWindowAttribute(win, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut RECT as _, std::mem::size_of::<RECT>() as u32);
    r
}

/// 섬네일을 `r` 자리에 놓는다. 놓지 못하면 false
unsafe fn place(id: isize, r: &RECT, area: &RECT) -> bool {
    let mut p: DWM_THUMBNAIL_PROPERTIES = std::mem::zeroed();
    p.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY;
    p.rcDestination = RECT { left: r.left - area.left, top: r.top - area.top, right: r.right - area.left, bottom: r.bottom - area.top };
    (p.fVisible, p.opacity) = (1, 255);
    DwmUpdateThumbnailProperties(id, &p) == 0
}

/// 출력 픽셀 `i`가 놓이는 원본 위치: (앞 픽셀, 뒤 픽셀, 뒤 픽셀 비율 0~256)
fn at(i: usize, z: f32, len: usize, off: i32) -> (usize, usize, u16) {
    let p = ((i as f32 + 0.5) / z - 0.5 + off as f32).clamp(0., (len - 1) as f32);
    let a = p as usize;
    (a, (a + 1).min(len - 1), ((p - a as f32) * 256.) as u16)
}

#[inline]
fn mix(a: u8, b: u8, t: u16) -> u8 {
    ((a as u16 * (256 - t) + b as u16 * t) >> 8) as u8
}

/// 이중 선형 확대. 결과는 불투명하다. 화면 전체처럼 크면 가로 띠로 나눠 함께 계산한다.
fn scale(f: &Frame, out: &mut [u8], w: usize, z: f32, off: (i32, i32)) {
    let cols: Vec<_> = (0..w).map(|x| at(x, z, f.w, off.0)).collect();
    let h = out.len() / (w * 4);
    if w * h < 500_000 {
        return band(f, out, w, z, &cols, 0, off.1);
    }
    let rows = h.div_ceil(4);
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(rows * w * 4).enumerate() {
            let cols = &cols;
            s.spawn(move || band(f, part, w, z, cols, i * rows, off.1));
        }
    });
}

fn band(f: &Frame, out: &mut [u8], w: usize, z: f32, cols: &[(usize, usize, u16)], first: usize, off: i32) {
    let widen = |y: usize, row: &mut [u8]| {
        let src = &f.data[y * f.w * 4..(y + 1) * f.w * 4];
        for (px, &(a, b, t)) in row.chunks_exact_mut(4).zip(cols) {
            let (p, q) = (&src[a * 4..a * 4 + 4], &src[b * 4..b * 4 + 4]);
            for c in 0..3 { px[c] = mix(p[c], q[c], t); }
            px[3] = 255;
        }
    };
    // 가로로 늘린 원본 두 줄을 재사용한다.
    let (mut top, mut low) = (vec![0u8; w * 4], vec![0u8; w * 4]);
    let mut have = (usize::MAX, usize::MAX);
    for (y, line) in out.chunks_exact_mut(w * 4).enumerate() {
        let (a, b, t) = at(first + y, z, f.h, off);
        if have.0 != a {
            if have.1 == a { std::mem::swap(&mut top, &mut low); } else { widen(a, &mut top); }
            have = (a, usize::MAX);
        }
        if have.1 != b {
            widen(b, &mut low);
            have.1 = b;
        }
        for ((d, &p), &q) in line.iter_mut().zip(&top).zip(&low) { *d = mix(p, q, t); }
    }
}

/// 원 밖을 투명하게, 가장자리 한 픽셀은 부드럽게 하고 원 안쪽에 테두리를 두른다. 밝은 화면과 어두운 화면에서 모두 보이게 바깥은 어둡고 안은 희다(맥은 `show_scaled`).
fn round(out: &mut [u8], w: usize, (cx, cy, r): (i32, i32, i32)) {
    let ring = r as f32 / 70.;
    for (y, line) in out.chunks_exact_mut(w * 4).enumerate() {
        let dy = y as f32 + 0.5 - cy as f32;
        for (x, px) in line.chunks_exact_mut(4).enumerate() {
            let dx = x as f32 + 0.5 - cx as f32;
            let deep = r as f32 - (dx * dx + dy * dy).sqrt();
            let k = (deep + 0.5).clamp(0., 1.);
            if k > 0. && deep < 2. * ring + 0.5 {
                let (white, dark) = ((2. * ring - deep + 0.5).clamp(0., 1.), (ring - deep + 0.5).clamp(0., 1.));
                for (c, d) in px.iter_mut().zip([35., 30., 28.]) {
                    let v = *c as f32 + (255. - *c as f32) * white;
                    *c = (v + (d - v) * dark) as u8;
                }
            }
            if k < 1. {
                for c in px { *c = (*c as f32 * k) as u8; }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        let data: Vec<u8> = (0..40 * 30).flat_map(|i| [(i % 40 * 6) as u8, (i / 40 * 8) as u8, 7, 0]).collect();
        let f = Frame { data, w: 40, h: 30 };
        for z in [1., 1.5, 2., 5., 24.] {
            let (w, h) = ((40. * z) as usize, (30. * z) as usize);
            let mut out = vec![0; w * h * 4];
            scale(&f, &mut out, w, z, (0, 0));
            for (i, px) in out.chunks_exact(4).enumerate() {
                let (sx, sy) = (((i % w) as f32 + 0.5) / z - 0.5, ((i / w) as f32 + 0.5) / z - 0.5);
                assert!((px[0] as f32 - sx.clamp(0., 39.) * 6.).abs() <= 2.);
                assert!((px[1] as f32 - sy.clamp(0., 29.) * 8.).abs() <= 2.);
                assert_eq!((px[2], px[3]), (7, 255));
            }
        }
        // 원본 가운데 일부만 늘릴 때
        let mut out = vec![0; 20 * 20 * 4];
        scale(&f, &mut out, 20, 2., (10, 5));
        assert!((out[0] as i32 - 60).abs() <= 2 && (out[1] as i32 - 40).abs() <= 3);
        let mut out = vec![255u8; 40 * 40 * 4];
        round(&mut out, 40, (20, 20, 15));
        assert_eq!((out[3], out[(20 * 40 + 20) * 4 + 3]), (0, 255));
        // 흰 화면에는 어두운 선이, 검은 화면에는 흰 선이 보인다
        for (back, seen) in [(255u8, 35), (0, 255)] {
            let mut out = [back, back, back, 255].repeat(300 * 300);
            round(&mut out, 300, (150, 150, 140));
            let line: Vec<_> = (0..150).map(|x| [out[(150 * 300 + x) * 4], out[(150 * 300 + x) * 4 + 3]]).collect();
            assert_eq!((line[5], line[149]), ([0, 0], [back, 255]));
            assert!(line[11..16].contains(&[seen, 255]), "{:?}", &line[8..18]);
        }
    }

    /// 모니터 밖의 창으로 실제 화면을 읽는다: cargo test --release -- --ignored live --nocapture
    #[test]
    #[ignore]
    fn live() {
        unsafe {
            CoInitializeEx(null(), 2);
            let area = enum_monitors()[0];
            let (sw, sh) = (area.right - area.left, area.bottom - area.top);
            let t = Instant::now();
            let mut lens = Lens::new(&[], area).expect("lens");
            println!("start {:?}, {} windows", t.elapsed(), lens.layers.len());
            for (name, n) in [("full 1x", sw.min(sh)), ("lens", 141)] {
                let t = Instant::now();
                for i in 0..60 {
                    let (x, y) = (area.left + i % 2, area.top);
                    lens.grab(RECT { left: x, top: y, right: x + n - 1, bottom: y + n - 1 }).expect("frame");
                }
                println!("grab {name} {:?}", t.elapsed() / 60);
            }
            let t = Instant::now();
            for _ in 0..60 { lens.stack(); }
            println!("stack {:?}", t.elapsed() / 60);
            // 같은 자리를 일반 방식으로 읽어 자리와 색 순서를 맞춰 본다.
            Sleep(100);
            lens.seen = None;
            lens.grab(area).expect("frame");
            let mut plain = Surface::new(sw, sh).unwrap();
            let dc = GetDC(null_mut());
            BitBlt(plain.dc(), 0, 0, sw, sh, dc, area.left, area.top, SRCCOPY);
            ReleaseDC(null_mut(), dc);
            let same = plain.pixels().chunks_exact(4).zip(lens.frame.data.chunks_exact(4))
                .filter(|(a, b)| (0..3).all(|c| a[c].abs_diff(b[c]) <= 6)).count();
            println!("same {:.2}%", same as f32 * 100. / (sw * sh) as f32);
            for _ in 0..3 {
                lens.rest();
                let t = Instant::now();
                lens.grab(area).expect("wake");
                println!("wake {:?}", t.elapsed());
            }
            let t = Instant::now();
            drop(lens);
            println!("stop {:?}", t.elapsed());
            // 판서 화면이 바뀌면 이렇게 새로 만든다
            for _ in 0..5 { Lens::new(&[], area).expect("again").grab(area).expect("frame"); }
            // 캡처를 닫자마자 스레드가 COM까지 끝내면 Windows의 정리 작업과 부딪친다. 앱은 프로세스를 바로 끝내므로 괜찮다
            Sleep(1000);
        }
    }
}
