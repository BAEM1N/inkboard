//! 영역 캡처: 찍어 둔 화면 위에서 저장할 부분을 끌어서 고른다. 좌표는 판서 모니터의 실제 픽셀이다.
use crate::*;
use std::path::PathBuf;
use tiny_skia::IntRect;

type Pt = (i32, i32);

pub struct Selection {
    hwnd: HWND,
    image: Pixmap,
    /// 고르지 않은 부분에 보일 어두운 화면
    dark: Pixmap,
    view: Surface,
    /// 마지막으로 고른 표시를 그린 자리. 없으면 화면 전체
    drawn: Option<Area>,
    /// 판서를 뺀 배경 (녹화 중일 때)
    bg: Option<Pixmap>,
    path: PathBuf,
    origin: Option<Pt>,
    end: Pt,
}

fn bounds(start: Pt, end: Pt, w: i32, h: i32) -> Option<IntRect> {
    let x = start.0.min(end.0).clamp(0, w);
    let y = start.1.min(end.1).clamp(0, h);
    let right = start.0.max(end.0).clamp(0, w);
    let bottom = start.1.max(end.1).clamp(0, h);
    if right - x < 2 || bottom - y < 2 { return None; }
    IntRect::from_xywh(x, y, (right - x) as u32, (bottom - y) as u32)
}

fn darken(image: &Pixmap) -> Pixmap {
    let mut dark = image.clone();
    for p in dark.data_mut().chunks_exact_mut(4) {
        for c in &mut p[..3] { *c = (*c as u16 * 150 / 255) as u8; }
    }
    dark
}

impl Selection {
    fn rect(&self) -> Option<IntRect> { bounds(self.origin?, self.end, self.view.w, self.view.h) }

    fn render(&mut self) {
        let (w, h) = (self.view.w as f32, self.view.h as f32);
        let whole = (0., 0., w, h);
        let pick = self.rect();
        // 크기 표시는 고른 부분 위에, 자리가 없으면 아래에 둔다
        let sel = pick.map(|r| (r.left() as f32, r.top() as f32, r.right() as f32, r.bottom() as f32));
        let tag = sel.map(|r| ((r.0 + 66.).clamp(66., (w - 66.).max(66.)), if r.1 >= 38. { r.1 - 20. } else { (r.3 + 20.).min(h - 18.) }));
        let now = join(sel.map(|r| grow(r, 2.)), tag.map(|t| (t.0 - 66., t.1 - 17., t.0 + 66., t.1 + 17.)));
        let changed = if self.drawn.is_none() || now.is_none() { Some(whole) } else { join(self.drawn, now) };
        self.drawn = now;
        let Some(r) = changed.and_then(|a| clip(a, self.view.w, self.view.h)) else { return };
        self.view.copy(&self.dark, r);
        if let Some(p) = pick { self.view.copy(&self.image, RECT { left: p.left(), top: p.top(), right: p.right(), bottom: p.bottom() }); }
        let mut pm = self.view.canvas();
        if let (Some(p), Some((x, y))) = (pick, tag) {
            outline(&mut pm, Some(PathBuilder::from_rect(p.to_rect())), bgra([157, 184, 255], 255), 2.);
            fill(&mut pm, rrect(x - 65., y - 16., 130., 32., 6.), bgra([23, 28, 38], 240));
            text::draw_str_center(&mut pm, &format!("{} × {}", p.width(), p.height()), x, y, 15., [255; 3]);
        } else {
            fill(&mut pm, rrect(w / 2. - 190., 24., 380., 48., 8.), bgra([23, 28, 38], 240));
            text::draw_str_center(&mut pm, "드래그해서 영역 선택   ·   Esc 취소", w / 2., 48., 17., [255; 3]);
        }
        self.view.show(self.hwnd, None, 255, Some(r));
    }
}

pub unsafe fn begin(a: &mut App, image: Pixmap, bg: Option<Pixmap>, path: PathBuf) {
    let hwnd = window::create("InkboardRegion", "Inkboard 영역 캡처", proc, IDC_CROSS, LAYER, a.overlay);
    let Some(view) = Surface::new(a.w, a.h).filter(|_| !hwnd.is_null()) else {
        if !hwnd.is_null() { DestroyWindow(hwnd); }
        return warn(a.toolbar, "영역 선택 창을 열지 못했습니다.");
    };
    let m = a.monitors[a.mon_idx];
    SetWindowPos(hwnd, HWND_TOPMOST, m.left, m.top, a.w, a.h, SWP_NOACTIVATE);
    let dark = darken(&image);
    let mut sel = Selection { hwnd, image, dark, view, drawn: None, bg, path, origin: None, end: (0, 0) };
    sel.render();
    a.region = Some(sel);
    take_keys();
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
}

pub unsafe fn end(a: &mut App, save: bool) {
    let Some(sel) = a.region.take() else { return };
    if GetCapture() == sel.hwnd { ReleaseCapture(); }
    DestroyWindow(sel.hwnd);
    give_back_keys();
    let Some(r) = sel.rect().filter(|_| save) else { return };
    let Some(image) = sel.image.clone_rect(r) else { return };
    let bg = sel.bg.and_then(|bg| bg.clone_rect(r));
    export::save(a, image, bg, sel.path, (r.x(), r.y()));
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let used = matches!(
        msg,
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_CLOSE | WM_KEYDOWN | WM_KILLFOCUS
            | WM_DISPLAYCHANGE | WM_CAPTURECHANGED
    );
    if !used || !has_app() { return DefWindowProcW(hwnd, msg, w, l); }
    let a = app();
    let Some(s) = a.region.as_mut().filter(|s| s.hwnd == hwnd) else { return DefWindowProcW(hwnd, msg, w, l) };
    let pt = (lo(l) as i32, hi(l) as i32);
    match msg {
        WM_LBUTTONDOWN => {
            (s.origin, s.end) = (Some(pt), pt);
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE if s.origin.is_some() => {
            s.end = pt;
            s.render();
        }
        WM_LBUTTONUP if s.origin.is_some() => {
            s.end = pt;
            end(a, true);
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => end(a, false),
        WM_CLOSE | WM_KILLFOCUS | WM_DISPLAYCHANGE | WM_RBUTTONDOWN | WM_CAPTURECHANGED => end(a, false),
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_drag_and_clip() {
        let r = bounds((110, 45), (20, -5), 100, 60).unwrap();
        assert_eq!((r.x(), r.y(), r.width(), r.height()), (20, 0, 80, 45));
        assert!(bounds((3, 4), (3, 4), 10, 10).is_none());
    }

    /// 바뀐 자리만 다시 그려도 처음부터 그린 화면과 같아야 한다
    #[test]
    fn partial_updates_match_a_full_redraw() {
        let (w, h) = (640, 360);
        let mut image = Pixmap::new(w, h).unwrap();
        for (i, p) in image.data_mut().chunks_exact_mut(4).enumerate() { p.copy_from_slice(&[i as u8, (i / 7) as u8, (i / 640) as u8, 255]); }
        let open = || Selection {
            hwnd: null_mut(), dark: darken(&image), image: image.clone(), view: Surface::new(w as i32, h as i32).unwrap(),
            drawn: None, bg: None, path: PathBuf::new(), origin: None, end: (0, 0),
        };
        let mut s = open();
        s.render();
        s.origin = Some((200, 60));
        for end in [(201, 60), (260, 100), (600, 340), (610, 20), (30, 10), (199, 61), (200, 60), (400, 200)] {
            s.end = end;
            s.render();
            let mut fresh = open();
            (fresh.origin, fresh.end) = (s.origin, end);
            fresh.render();
            assert!(s.view.pixels() == fresh.view.pixels(), "{end:?}");
        }
    }
}
