//! Lucide 아이콘(ISC License, https://lucide.dev)과 도구별 커서.
use crate::*;

pub fn lucide(name: &str) -> &'static str {
    match name {
        "cursor" => r#"<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"/>"#,
        "pen" => r#"<path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/>"#,
        "highlighter" => r#"<path d="m9 11-6 6v3h9l3-3"/><path d="m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"/>"#,
        "type" => r#"<path d="M12 4v16"/><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"/><path d="M9 20h6"/>"#,
        "reset" => r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#,
        "move" => r#"<path d="M12 2v20"/><path d="m15 19-3 3-3-3"/><path d="m19 9 3 3-3 3"/><path d="M2 12h20"/><path d="m5 9-3 3 3 3"/><path d="m9 5 3-3 3 3"/>"#,
        "line" => r#"<path d="M5 19 19 5"/>"#,
        "dashed" => r#"<path d="M5 19l2.5-2.5"/><path d="M10.75 13.25l2.5-2.5"/><path d="M16.5 7.5 19 5"/>"#,
        "square" => r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#,
        "circle" => r#"<circle cx="12" cy="12" r="9"/>"#,
        "arrow" => r#"<path d="M7 7h10v10"/><path d="M7 17 17 7"/>"#,
        "eraser" => r#"<path d="m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21"/><path d="M22 21H7"/><path d="m5 11 9 9"/>"#,
        "eye" => r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#,
        "crop" => r#"<path d="M6 2v14a2 2 0 0 0 2 2h14M2 6h14a2 2 0 0 1 2 2v14"/>"#,
        "scan" => r#"<path d="M4 7V6a2 2 0 0 1 2-2h1m10 0h1a2 2 0 0 1 2 2v1m0 10v1a2 2 0 0 1-2 2h-1m-10 0H6a2 2 0 0 1-2-2v-1"/><circle cx="12" cy="12" r="4"/>"#,
        "zoom-in" => r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.35-4.35M11 8v6M8 11h6"/>"#,
        "clock" => r#"<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>"#,
        "play" => r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#,
        "timer" => r#"<path d="M10 2h4m-2 12 3-3"/><circle cx="12" cy="14" r="8"/>"#,
        "maximize" => r#"<path d="M8 3H3v5m13-5h5v5M3 16v5h5m8 0h5v-5"/>"#,
        "eye-off" => r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>"#,
        "undo" => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>"#,
        "redo" => r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"/>"#,
        "trash" => r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>"#,
        "camera" => r#"<path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3"/>"#,
        "file-text" => r#"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#,
        "link" => r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#,
        "shapes" => r#"<path d="M8.3 10a.7.7 0 0 1-.626-1.079L11.4 3a.7.7 0 0 1 1.198-.043L16.3 8.9a.7.7 0 0 1-.572 1.1Z"/><rect x="3" y="14" width="7" height="7" rx="1"/><circle cx="17.5" cy="17.5" r="3.5"/>"#,
        "film" => r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M7 3v18"/><path d="M3 7.5h4"/><path d="M3 12h18"/><path d="M3 16.5h4"/><path d="M17 3v18"/><path d="M17 7.5h4"/><path d="M17 16.5h4"/>"#,
        "folder" => r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#,
        "monitor" => r#"<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8M12 17v4"/>"#,
        "move-diagonal" => r#"<path d="M11 19H5v-6"/><path d="M13 5h6v6"/><path d="M19 5 5 19"/>"#,
        "minus" => r#"<path d="M5 12h14"/>"#,
        "plus" => r#"<path d="M5 12h14M12 5v14"/>"#,
        "search" => r#"<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>"#,
        "keyboard" => r#"<path d="M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>"#,
        "power" => r#"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"#,
        "chevron-left" => r#"<path d="m15 18-6-6 6-6"/>"#,
        "chevron-right" => r#"<path d="m9 18 6-6-6-6"/>"#,
        "check" => r#"<path d="M20 6 9 17l-5-5"/>"#,
        "ban" => r#"<circle cx="12" cy="12" r="10"/><path d="m4.93 4.93 14.14 14.14"/>"#,
        "download" => r#"<path d="M12 15V3"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/>"#,
        "history" => r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#,
        "lock" => r#"<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
        "share" => r#"<path d="M13 3H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-3"/><path d="M8 21h8"/><path d="M12 17v4"/><path d="m17 8 5-5"/><path d="M17 3h5v5"/>"#,
        "ellipsis" => r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#,
        "square-dashed" => r#"<path d="M5 3a2 2 0 0 0-2 2"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M9 3h1"/><path d="M9 21h1"/><path d="M14 3h1"/><path d="M14 21h1"/><path d="M3 9v1"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M21 14v1"/>"#,
        _ => "",
    }
}

pub fn icon(pm: &mut PixmapMut, body: &str, color: &str, cx: f32, cy: f32, size: f32) {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    );
    if let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &Default::default(), &Default::default()) {
        let k = size / 24.0;
        let t = Transform::from_scale(k, k).post_translate(cx - size / 2.0, cy - size / 2.0);
        resvg::render(&tree, t, pm);
    }
}

pub fn tool_icon(t: Tool) -> &'static str {
    match t {
        Tool::Cursor => "cursor", Tool::Select => "move", Tool::Pen => "pen", Tool::Highlighter => "highlighter", Tool::Text => "type",
        Tool::Line => "line", Tool::Dashed => "dashed", Tool::Rect => "square", Tool::Ellipse => "circle",
        Tool::Arrow => "arrow", Tool::Eraser => "eraser",
    }
}

/// Pixmap → 아이콘(is_icon) 또는 커서(핫스팟 hx, hy)
pub unsafe fn to_handle(pix: &Pixmap, is_icon: bool, hx: u32, hy: u32) -> HICON {
    let (w, h) = (pix.width(), pix.height());
    #[cfg(target_os = "macos")]
    let bgra = pix.data();
    // tiny-skia는 premultiplied → Windows 아이콘은 일반 알파
    #[cfg(windows)]
    let mut bgra = pix.data().to_vec();
    #[cfg(windows)]
    for p in bgra.chunks_exact_mut(4) {
        let al = p[3] as u32;
        if al > 0 && al < 255 { for c in &mut p[..3] { *c = ((*c as u32 * 255 + al / 2) / al).min(255) as u8; } }
    }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w as i32;
    bi.bmiHeader.biHeight = -(h as i32);
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = null_mut();
    let color = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if color.is_null() { return null_mut(); }
    std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    let mask = CreateBitmap(w as i32, h as i32, 1, 1, null());
    let ii = ICONINFO { fIcon: is_icon as i32, xHotspot: hx, yHotspot: hy, hbmMask: mask, hbmColor: color };
    let hi = CreateIconIndirect(&ii);
    DeleteObject(mask);
    DeleteObject(color);
    hi
}

// ───────────── 도구별 커서 ─────────────

static mut CURSORS: [HCURSOR; 3] = [null_mut(); 3];

/// 흰 테두리 + 진한 색 아이콘 커서 (어두운/밝은 배경 모두 잘 보이게)
unsafe fn make_cursor(name: &str, hx: u32, hy: u32) -> HCURSOR {
    let n = 32u32;
    let Some(mut pix) = Pixmap::new(n, n) else { return null_mut() };
    {
        let mut pm = pix.as_mut();
        let white = hex(255, 255, 255);
        for (dx, dy) in [(-1.2, 0.0), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2), (-0.9, -0.9), (0.9, 0.9), (-0.9, 0.9), (0.9, -0.9)] {
            icon(&mut pm, lucide(name), &white, 16.0 + dx, 16.0 + dy, 28.0);
        }
        icon(&mut pm, lucide(name), &hex(0x1f, 0x23, 0x28), 16.0, 16.0, 28.0);
    }
    to_handle(&pix, false, hx, hy)
}

/// 도구에 맞는 커서 (펜·형광펜·지우개는 아이콘 모양, 끝이 핫스팟)
pub unsafe fn cursor_for(t: Tool) -> HCURSOR {
    let c = &mut *std::ptr::addr_of_mut!(CURSORS);
    let (i, name, hx, hy) = match t {
        Tool::Pen => (0, "pen", 5, 27),
        Tool::Highlighter => (1, "highlighter", 5, 26),
        Tool::Eraser => (2, "eraser", 8, 25),
        Tool::Text => return LoadCursorW(null_mut(), IDC_IBEAM),
        Tool::Select => return LoadCursorW(null_mut(), IDC_SIZEALL),
        _ => return LoadCursorW(null_mut(), IDC_CROSS),
    };
    if c[i].is_null() { c[i] = make_cursor(name, hx, hy); }
    if c[i].is_null() { LoadCursorW(null_mut(), IDC_CROSS) } else { c[i] }
}
