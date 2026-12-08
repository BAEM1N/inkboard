//! 캡처 후 화면 오른쪽 아래에 3초간 썸네일을 띄우고 서서히 사라지게 한다.

use crate::*;

const PAD: f32 = 12.0;

/// 캡처 이미지(BGRA, 불투명)로 썸네일 카드 생성
pub fn make_card(bgra: &[u8], w: i32, h: i32, s: f32) -> Option<Pixmap> {
    let src = Pixmap::from_vec(bgra.to_vec(), tiny_skia::IntSize::from_wh(w as u32, h as u32)?)?;
    let tw = 280.0 * s;
    let k = tw / w as f32;
    let th = h as f32 * k;
    let pad = PAD * s;
    let (cw, ch) = (tw + pad * 2.0, th + pad * 2.0);
    let mut card = Pixmap::new(cw.ceil() as u32, ch.ceil() as u32)?;
    let mut pm = card.as_mut();
    // 그림자 + 패널
    for i in 1..=8 {
        let d = i as f32 * s;
        fill(&mut pm, rrect(pad - d, pad - d + 3.0 * s, tw + 2.0 * d, th + 2.0 * d, 10.0 * s + d), col(0, 0, 0, (16 - i) as u8));
    }
    fill(&mut pm, rrect(pad - 4.0 * s, pad - 4.0 * s, tw + 8.0 * s, th + 8.0 * s, 12.0 * s), col(28, 30, 35, 250));
    // 이미지 (둥근 모서리)
    if let Some(path) = rrect(pad, pad, tw, th, 8.0 * s) {
        let pat = tiny_skia::Pattern::new(
            src.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bicubic, 1.0,
            Transform::from_scale(k, k).post_translate(pad, pad),
        );
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = pat;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    outline(&mut pm, rrect(pad, pad, tw, th, 8.0 * s), col(255, 255, 255, 40), 1.0);
    // 저장 완료 배지
    let (bx, by) = (pad + tw - 14.0 * s, pad + 14.0 * s);
    fill(&mut pm, PathBuilder::from_circle(bx, by, 11.0 * s), col(0x2f, 0xa8, 0x4f, 255));
    icon(&mut pm, lucide("check"), &hex(255, 255, 255), bx, by, 14.0 * s);
    Some(card)
}

pub unsafe fn show(a: &mut App, card: Pixmap, path: std::path::PathBuf) {
    let mon = a.monitors[a.mon_idx];
    // 작업 표시줄을 피해 작업 영역 기준으로
    let hm = MonitorFromRect(&mon, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let work = if GetMonitorInfoW(hm, &mut mi) != 0 { mi.rcWork } else { mon };
    let pos = POINT { x: work.right - card.width() as i32 - 12, y: work.bottom - card.height() as i32 - 12 };
    a.toast_path = Some(path);
    a.toast_alpha = 255;
    upload_alpha(a.toast, &card, Some(pos), 255);
    a.toast_pix = Some(card);
    ShowWindow(a.toast, SW_SHOWNOACTIVATE);
    SetWindowPos(a.toast, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    KillTimer(a.toast, 2);
    SetTimer(a.toast, 1, 3000, None);
}

pub unsafe fn hide(a: &mut App) {
    KillTimer(a.toast, 1);
    KillTimer(a.toast, 2);
    ShowWindow(a.toast, SW_HIDE);
    a.toast_pix = None;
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
                } else if let Some(p) = &a.toast_pix {
                    upload_alpha(hwnd, p, None, a.toast_alpha);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            // 클릭하면 캡처 이미지 열기
            if let Some(p) = a.toast_path.clone() {
                let _ = std::process::Command::new("explorer").arg(p).spawn();
            }
            hide(a);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
