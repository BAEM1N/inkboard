//! 캡처 그림을 클립보드에 넣기.
use crate::*;

#[cfg(target_os = "macos")]
pub fn copy_to_clipboard(_owner: HWND, bgra: &[u8], w: i32, h: i32) -> bool {
    let mut rgba = bgra.to_vec();
    for c in rgba.chunks_exact_mut(4) { c.swap(0, 2); }
    let mut out = vec![];
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let Ok(mut wr) = enc.write_header() else { return false };
        if wr.write_image_data(&rgba).is_err() { return false; }
    }
    unsafe { copy_png(&out) }
}

#[cfg(windows)]
pub fn copy_to_clipboard(owner: HWND, bgra: &[u8], w: i32, h: i32) -> bool {
    if smoke::keep_clipboard() { return true; }
    unsafe {
        let hdr = std::mem::size_of::<BITMAPINFOHEADER>();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, hdr + bgra.len());
        if hmem.is_null() { return false; }
        let p = GlobalLock(hmem) as *mut u8;
        if p.is_null() { GlobalFree(hmem); return false; }
        let mut bih: BITMAPINFOHEADER = std::mem::zeroed();
        bih.biSize = hdr as u32;
        bih.biWidth = w;
        bih.biHeight = h; // 아래에서 위로 (호환성)
        bih.biPlanes = 1;
        bih.biBitCount = 32;
        bih.biCompression = BI_RGB;
        bih.biSizeImage = bgra.len() as u32;
        std::ptr::copy_nonoverlapping(&bih as *const _ as *const u8, p, hdr);
        let row = (w * 4) as usize;
        for (y, line) in bgra.chunks_exact(row).rev().enumerate() {
            std::ptr::copy_nonoverlapping(line.as_ptr(), p.add(hdr + y * row), row);
        }
        GlobalUnlock(hmem);
        // 다른 프로그램이 클립보드를 잠깐 쥐고 있을 수 있다
        let opened = (0..10).any(|i| {
            if i > 0 { Sleep(20); }
            OpenClipboard(owner) != 0
        });
        let ok = opened && EmptyClipboard() != 0 && !SetClipboardData(8 /* CF_DIB */, hmem).is_null();
        if opened { CloseClipboard(); }
        if !ok { GlobalFree(hmem); }
        ok
    }
}
