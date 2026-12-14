//! 입력 진단 로그. %APPDATA%\Inkboard\debug 파일이 있을 때만 동작.
//! 로그 위치: %TEMP%\inkboard_input.log

use crate::*;
use std::io::Write;

static mut ON: bool = false;
static mut T0: Option<std::time::Instant> = None;
static mut LAST_LL: u32 = 0;

pub fn enabled() -> bool { unsafe { ON } }

fn log_path() -> std::path::PathBuf { std::env::temp_dir().join("inkboard_input.log") }

pub fn log(s: &str) {
    unsafe {
        if !ON { return; }
        let t = (*std::ptr::addr_of_mut!(T0)).get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f64();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = writeln!(f, "{:9.3} {}", t, s);
        }
    }
}

pub unsafe fn init() {
    let flag = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Inkboard").join("debug");
    if !flag.exists() { return; }
    ON = true;
    let _ = std::fs::remove_file(log_path());
    log("=== diag start ===");
    #[cfg(windows)]
    hook();
}

#[cfg(windows)]
unsafe fn hook() {

    for (i, m) in app().monitors.iter().enumerate() {
        log(&format!("monitor {} = {},{},{},{}{}", i + 1, m.left, m.top, m.right, m.bottom, if i == app().mon_idx { "  <- overlay" } else { "" }));
    }
    // 전역 마우스 훅: 펜이 커서를 어디로 움직이는지
    SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse), GetModuleHandleW(null()), 0);
}

#[cfg(windows)]
unsafe extern "system" fn ll_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && ON {
        let m = &*(lp as *const MSLLHOOKSTRUCT);
        let msg = wp as u32;
        let src = if m.dwExtraInfo as u32 & 0xFFFFFF00 == 0xFF515700 { if m.dwExtraInfo as u32 & 0x80 != 0 { "touch" } else { "pen" } } else { "mouse" };
        let injected = if m.flags & 1 != 0 { " injected" } else { "" };
        // 이동은 너무 많으니 0.1초에 한 번만
        let now = m.time;
        if msg != WM_MOUSEMOVE || now.wrapping_sub(LAST_LL) > 100 {
            LAST_LL = now;
            let name = match msg { WM_MOUSEMOVE => "move", WM_LBUTTONDOWN => "LDOWN", WM_LBUTTONUP => "LUP", WM_RBUTTONDOWN => "RDOWN", _ => "other" };
            log(&format!("LL {} {} at {},{}{}", name, src, m.pt.x, m.pt.y, injected));
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

/// 오버레이 창에 들어온 메시지 (펜 입력은 전부 기록)
pub fn overlay_msg(msg: u32, #[allow(unused_variables)] wp: WPARAM, lp: LPARAM) {
    if !enabled() { return; }
    let name = match msg {
        0x0245 => "PUPDATE", 0x0246 => "PDOWN", 0x0247 => "PUP", 0x0249 => "PENTER",
        0x024A => "PLEAVE", 0x024C => "PCAPCHG",
        WM_LBUTTONDOWN => "LBUTTONDOWN", WM_LBUTTONUP => "LBUTTONUP", WM_MOUSEMOVE => "MOUSEMOVE",
        _ => return,
    };
    let mut extra = String::new();
    unsafe {
        if (0x0245..=0x024C).contains(&msg) {
            #[cfg(windows)]
            {
            use windows_sys::Win32::UI::Input::Pointer::*;
            let id = (wp & 0xffff) as u32;
            let mut ty: i32 = 0;
            GetPointerType(id, &mut ty as *mut i32 as *mut _);
            let mut pi: POINTER_INFO = std::mem::zeroed();
            GetPointerInfo(id, &mut pi);
            let incontact = pi.pointerFlags & 0x4 != 0;
            extra = format!(" type={} contact={} hist={} him={},{}",
                match ty { 2 => "touch", 3 => "pen", 4 => "mouse", _ => "?" }, incontact as u8, pi.historyCount,
                pi.ptHimetricLocation.x, pi.ptHimetricLocation.y);
            if ty == 3 {
                let mut pp: POINTER_PEN_INFO = std::mem::zeroed();
                if GetPointerPenInfo(id, &mut pp) != 0 {
                    extra += &format!(" pressure={} flags=0x{:x}", pp.pressure, pp.penFlags);
                }
            }
            // 펜이 떠 있는 상태(hover) 이동은 줄여서 기록
            if msg == 0x0245 && !incontact {
                static mut N: u32 = 0;
                N += 1;
                if N % 25 != 1 { return; }
            }
            }
        } else if msg == WM_MOUSEMOVE {
            let e = GetMessageExtraInfo() as u32;
            extra = format!(" extra=0x{:x}", e);
            static mut M: u32 = 0;
            M += 1;
            if !app().drawing && M % 25 != 1 { return; }
        } else {
            extra = format!(" extra=0x{:x}", GetMessageExtraInfo() as u32);
        }
    }
    log(&format!("OV {} x={} y={}{} tool={:?} drawing={}", name, lo(lp), hi(lp), extra, app().tool, app().drawing));
}

/// 처리 시간이 긴 메시지 기록
pub fn slow(msg: u32, us: u128) {
    if enabled() && us > 3000 { log(&format!("   slow handler msg=0x{:04x} {} us", msg, us)); }
}

/// 획 하나가 끝났을 때 요약
pub fn stroke_end(pts: usize) {
    if enabled() { log(&format!("   stroke committed: {} points", pts)); }
}