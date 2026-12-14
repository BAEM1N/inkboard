//! Select a rectangle on an immutable snapshot, in monitor device pixels.
use crate::*;
use std::path::PathBuf;
use tiny_skia::IntRect;
type Pt = (i32, i32);

pub struct Selection {
    hwnd: HWND,
    image: Pixmap,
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
    if right - x < 2 || bottom - y < 2 {
        return None;
    }
    IntRect::from_xywh(x, y, (right - x) as u32, (bottom - y) as u32)
}
impl Selection {
    fn rect(&self) -> Option<IntRect> {
        bounds(
            self.origin?,
            self.end,
            self.image.width() as i32,
            self.image.height() as i32,
        )
    }
    unsafe fn render(&self) {
        let mut preview = self.image.clone();
        let w = preview.width() as f32;
        let h = preview.height() as f32;
        let mut pm = preview.as_mut();
        let shade = |pm: &mut PixmapMut, x, y, w, h| {
            if let Some(r) = Rect::from_xywh(x, y, w, h) {
                fill(pm, Some(PathBuilder::from_rect(r)), bgra([0, 0, 0], 105));
            }
        };
        if let Some(r) = self.rect() {
            let (x, y, rw, rh) = (
                r.x() as f32,
                r.y() as f32,
                r.width() as f32,
                r.height() as f32,
            );
            shade(&mut pm, 0., 0., w, y);
            shade(&mut pm, 0., y + rh, w, h - y - rh);
            shade(&mut pm, 0., y, x, rh);
            shade(&mut pm, x + rw, y, w - x - rw, rh);
            outline(
                &mut pm,
                Rect::from_xywh(x, y, rw, rh).map(PathBuilder::from_rect),
                bgra([157, 184, 255], 255),
                2.,
            );
            let tag_x = (x + 66.).clamp(66., (w - 66.).max(66.));
            let tag_y = if y >= 38. {
                y - 20.
            } else {
                (y + rh + 20.).min(h - 18.)
            };
            fill(
                &mut pm,
                rrect(tag_x - 65., tag_y - 16., 130., 32., 6.),
                bgra([23, 28, 38], 240),
            );
            text::draw_str_center(
                &mut pm,
                &format!("{} × {}", r.width(), r.height()),
                tag_x,
                tag_y,
                15.,
                [255; 3],
            );
        } else {
            shade(&mut pm, 0., 0., w, h);
            fill(
                &mut pm,
                rrect(w / 2. - 190., 24., 380., 48., 8.),
                bgra([23, 28, 38], 240),
            );
            text::draw_str_center(
                &mut pm,
                "드래그해서 영역 선택   ·   Esc 취소",
                w / 2.,
                48.,
                17.,
                [255; 3],
            );
        }
        upload(self.hwnd, &preview, None);
    }
}
pub unsafe fn begin(a: &mut App, image: Pixmap, bg: Option<Pixmap>, path: PathBuf) {
    let m = a.monitors[a.mon_idx];
    let inst = GetModuleHandleW(null());
    let class = wide("InkboardRegion");
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
    wc.lpszClassName = class.as_ptr();
    wc.lpfnWndProc = Some(proc);
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        class.as_ptr(),
        wide("Inkboard 영역 캡처").as_ptr(),
        WS_POPUP,
        m.left,
        m.top,
        a.w,
        a.h,
        null_mut(),
        null_mut(),
        inst,
        null(),
    );
    if hwnd.is_null() {
        MessageBoxW(
            a.toolbar,
            wide("영역 선택 창을 열지 못했습니다.").as_ptr(),
            wide("Inkboard").as_ptr(),
            MB_ICONWARNING,
        );
        return;
    }
    let sel = Selection {
        hwnd,
        image,
        bg,
        path,
        origin: None,
        end: (0, 0),
    };
    sel.render();
    a.region = Some(sel);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
}
pub unsafe fn end(a: &mut App, save: bool) {
    let Some(sel) = a.region.take() else {
        return;
    };
    if GetCapture() == sel.hwnd {
        ReleaseCapture();
    }
    DestroyWindow(sel.hwnd);
    if !save {
        return;
    }
    let Some(r) = sel.rect() else {
        return;
    };
    let Some(image) = sel.image.clone_rect(r) else {
        return;
    };
    let background = match sel.bg {
        Some(bg) => {
            let Some(part) = bg.clone_rect(r) else {
                return;
            };
            Some(part)
        }
        None => None,
    };
    export::save(a, image, background, sel.path, (r.x(), r.y()));
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if !matches!(
        msg,
        WM_LBUTTONDOWN
            | WM_MOUSEMOVE
            | WM_LBUTTONUP
            | WM_RBUTTONDOWN
            | WM_CLOSE
            | WM_KEYDOWN
            | WM_KILLFOCUS
            | WM_DISPLAYCHANGE
            | WM_CAPTURECHANGED
    ) {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let a = app();
    let Some(s) = a.region.as_mut().filter(|s| s.hwnd == hwnd) else {
        return DefWindowProcW(hwnd, msg, w, l);
    };
    let pt = (lo(l) as i32, hi(l) as i32);
    match msg {
        WM_LBUTTONDOWN => {
            s.origin = Some(pt);
            s.end = pt;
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
        WM_CLOSE | WM_KILLFOCUS | WM_DISPLAYCHANGE | WM_RBUTTONDOWN | WM_CAPTURECHANGED => {
            end(a, false)
        }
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
}
