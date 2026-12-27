//! 캡처 그림과 공유 주소를 클립보드에 넣기.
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
    let mut head: BITMAPINFOHEADER = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<BITMAPINFOHEADER>();
    head.biSize = size as u32;
    head.biWidth = w;
    head.biHeight = h; // 아래에서 위로 (호환성)
    head.biPlanes = 1;
    head.biBitCount = 32;
    head.biCompression = BI_RGB;
    head.biSizeImage = bgra.len() as u32;
    let head = unsafe { std::slice::from_raw_parts(&raw const head as *const u8, size) };
    let rows = bgra.chunks_exact((w * 4) as usize).rev();
    unsafe { put(owner, 8 /* CF_DIB */, size + bgra.len(), std::iter::once(head).chain(rows)) }
}

#[cfg(windows)]
pub fn copy_text(owner: HWND, text: &str) -> bool {
    let bytes: Vec<u8> = wide(text).iter().flat_map(|c| c.to_le_bytes()).collect();
    unsafe { put(owner, 13 /* CF_UNICODETEXT */, bytes.len(), std::iter::once(&bytes[..])) }
}

/// `parts`를 이어 `len` 바이트로 넣는다.
#[cfg(windows)]
unsafe fn put<'a>(owner: HWND, kind: u32, len: usize, parts: impl Iterator<Item = &'a [u8]>) -> bool {
    if smoke::keep_clipboard() { return true; }
    let hmem = GlobalAlloc(GMEM_MOVEABLE, len);
    if hmem.is_null() { return false; }
    let mut p = GlobalLock(hmem) as *mut u8;
    if p.is_null() { GlobalFree(hmem); return false; }
    for part in parts {
        std::ptr::copy_nonoverlapping(part.as_ptr(), p, part.len());
        p = p.add(part.len());
    }
    GlobalUnlock(hmem);
    // 다른 프로그램이 클립보드를 잠깐 쥐고 있을 수 있다
    let opened = (0..10).any(|i| {
        if i > 0 { Sleep(20); }
        OpenClipboard(owner) != 0
    });
    let ok = opened && EmptyClipboard() != 0 && !SetClipboardData(kind, hmem).is_null();
    if opened { CloseClipboard(); }
    if !ok { GlobalFree(hmem); }
    ok
}
