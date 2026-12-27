//! 캡처 후 화면 오른쪽 아래에 3초간 썸네일을 띄우고 서서히 사라지게 한다.

use crate::*;

const PAD: f32 = 12.0;

/// 캡처한 그림으로 썸네일 카드를 만든다. 길쭉한 그림도 정해진 크기 안에 맞춘다.
pub fn make_card(shot: &Pixmap, s: f32) -> Option<Surface> {
    let (w, h) = (shot.width() as f32, shot.height() as f32);
    let k = (280.0 * s / w).min(210.0 * s / h);
    let (iw, ih) = (w * k, h * k);
    // 아주 가늘어도 표시와 클릭할 자리는 남긴다
    let (tw, th) = (iw.max(64.0 * s), ih.max(40.0 * s));
    let pad = PAD * s;
    let mut card = Pixmap::new((tw + pad * 2.0).ceil() as u32, (th + pad * 2.0).ceil() as u32)?;
    let mut pm = card.as_mut();
    // 그림자 + 패널
    for i in 1..=8 {
        let d = i as f32 * s;
        fill(&mut pm, rrect(pad - d, pad - d + 3.0 * s, tw + 2.0 * d, th + 2.0 * d, 10.0 * s + d), col(0, 0, 0, (16 - i) as u8));
    }
    fill(&mut pm, rrect(pad - 4.0 * s, pad - 4.0 * s, tw + 8.0 * s, th + 8.0 * s, 12.0 * s), col(28, 30, 35, 250));
    // 이미지 (둥근 모서리)
    let (x, y) = (pad + (tw - iw) / 2.0, pad + (th - ih) / 2.0);
    if let Some(path) = rrect(x, y, iw, ih, (8.0 * s).min(iw / 2.0).min(ih / 2.0)) {
        let paint = paint::shaded(tiny_skia::Pattern::new(
            shot.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bicubic, 1.0,
            Transform::from_scale(k, k).post_translate(x, y),
        ));
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    outline(&mut pm, rrect(pad, pad, tw, th, 8.0 * s), col(255, 255, 255, 40), 1.0);
    // 저장 완료 배지
    let (bx, by) = (pad + tw - 14.0 * s, pad + 14.0 * s);
    fill(&mut pm, PathBuilder::from_circle(bx, by, 11.0 * s), col(0x2f, 0xa8, 0x4f, 255));
    icon(&mut pm, lucide("check"), &hex(255, 255, 255), bx, by, 14.0 * s);
    Surface::of(&card)
}

pub unsafe fn show(a: &mut App, card: Surface, path: std::path::PathBuf) {
    let mon = a.monitors[a.mon_idx];
    // 작업 표시줄을 피해 작업 영역 기준으로
    let hm = MonitorFromRect(&mon, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let work = if GetMonitorInfoW(hm, &mut mi) != 0 { mi.rcWork } else { mon };
    card.show(a.toast, Some(POINT { x: work.right - card.w - 12, y: work.bottom - card.h - 12 }), 255, None);
    a.toast_card = Some(card);
    a.toast_path = Some(path);
    a.toast_alpha = 255;
    ShowWindow(a.toast, SW_SHOWNOACTIVATE);
    raise(a.toast);
    KillTimer(a.toast, 2);
    SetTimer(a.toast, 1, 3000, None);
}

pub unsafe fn hide(a: &mut App) {
    KillTimer(a.toast, 1);
    KillTimer(a.toast, 2);
    ShowWindow(a.toast, SW_HIDE);
    a.toast_card = None;
}

pub unsafe extern "system" fn toast_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_HAND)); 1 }
        WM_TIMER => {
            if wp == 1 {
                // 3초 후 페이드 아웃 시작
                KillTimer(hwnd, 1);
                SetTimer(hwnd, 2, 30, None);
            } else if wp == 2 {
                a.toast_alpha = a.toast_alpha.saturating_sub(24);
                if a.toast_alpha == 0 {
                    hide(a);
                } else if let Some(card) = &a.toast_card {
                    card.show(hwnd, None, a.toast_alpha, None);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            // 클릭하면 캡처 이미지 열기
            if let Some(p) = a.toast_path.take() { open_path(&p); }
            hide(a);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_size_is_bounded() {
        for (w, h) in [(2560, 1440), (2, 1400), (1400, 2), (30, 20)] {
            let card = make_card(&Pixmap::new(w, h).unwrap(), 2.0).unwrap();
            assert!((64..=610).contains(&card.w) && (64..=470).contains(&card.h), "{w}x{h} → {}x{}", card.w, card.h);
        }
    }
}
