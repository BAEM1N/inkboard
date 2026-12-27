//! 레이어 창에 올리는 그림판. BGRA(알파 곱셈 완료) 픽셀을 고친 뒤 바뀐 부분만 창에 보낸다.
use crate::*;

pub struct Surface {
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 { return None; }
        unsafe {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // 위에서 아래로
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = null_mut();
            let dib = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.is_null() || bits.is_null() { return None; }
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() { DeleteObject(dib); return None; }
            let old = SelectObject(dc, dib);
            Some(Self { dc, dib, old, bits: bits as *mut u8, w, h })
        }
    }

    /// 그림을 옮겨 담은 판
    pub fn of(pix: &Pixmap) -> Option<Self> {
        let mut s = Self::new(pix.width() as i32, pix.height() as i32)?;
        s.pixels().copy_from_slice(pix.data());
        Some(s)
    }

    pub fn pixels(&mut self) -> &mut [u8] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize * 4)
        }
    }

    pub fn canvas(&mut self) -> PixmapMut<'_> {
        let (w, h) = (self.w as u32, self.h as u32);
        PixmapMut::from_bytes(self.pixels(), w, h).unwrap()
    }

    /// 같은 크기의 그림에서 `r` 부분만 가져온다.
    pub fn copy(&mut self, from: &Pixmap, r: RECT) {
        debug_assert_eq!((from.width() as i32, from.height() as i32), (self.w, self.h));
        let stride = self.w as usize * 4;
        let (x0, x1) = (r.left as usize * 4, r.right as usize * 4);
        let to = self.pixels();
        for y in r.top as usize..r.bottom as usize {
            let row = y * stride + x0..y * stride + x1;
            to[row.clone()].copy_from_slice(&from.data()[row]);
        }
    }

    /// 창에 올린다. `at`이 없으면 자리를 그대로 두고, `dirty`가 있으면 그 부분만 바뀐 것으로 알린다.
    pub fn show(&self, win: HWND, at: Option<POINT>, alpha: u8, dirty: Option<RECT>) -> bool {
        let size = SIZE { cx: self.w, cy: self.h };
        let zero = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: null_mut(), pptDst: at.as_ref().map_or(null(), |p| p), psize: &size,
            hdcSrc: self.dc, pptSrc: &zero, crKey: 0, pblend: &blend, dwFlags: ULW_ALPHA,
            prcDirty: dirty.as_ref().map_or(null(), |r| r),
        };
        unsafe {
            GdiFlush();
            UpdateLayeredWindowIndirect(win, &info) != 0
        }
    }

    #[cfg(windows)]
    pub fn dc(&self) -> HDC { self.dc }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}

/// 그림을 창에 올린다. `at`이 없으면 자리를 그대로 둔다.
pub fn upload(win: HWND, pix: &Pixmap, at: Option<POINT>) {
    if let Some(s) = Surface::of(pix) { s.show(win, at, 255, None); }
}
