//! 진단 기록. `%APPDATA%\Inkboard\debug` 파일이 있을 때만 `logs` 폴더에 입력을 남긴다.
//! 그 파일에 mouse라고 적혀 있으면 다른 프로그램 위의 마우스 움직임까지 남긴다.
//! 앱이 비정상으로 끝난 까닭은 언제나 `logs\crash.log`에 적는다.
use crate::*;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

/// 실행할 때마다 새로 만드는 기록 파일
struct Log { file: File, start: Instant, room: usize }

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();
/// 남겨 두는 파일 수와 파일 하나의 최대 크기
const KEEP: usize = 30;
const ROOM: usize = 40 << 20;

pub fn enabled() -> bool { LOG.get().is_some() }

pub fn log(s: &str) {
    let Some(Ok(mut l)) = LOG.get().map(|l| l.lock()) else { return };
    let line = format!("{:9.3} {s}\n", l.start.elapsed().as_secs_f64());
    if l.room < line.len() { return; }
    l.room -= line.len();
    let _ = l.file.write_all(line.as_bytes());
}

/// 이번 실행의 기록 파일 이름을 정하고, 오래된 기록을 지운다.
fn new_log(dir: &Path, stamp: &str) -> PathBuf {
    let _ = fs::create_dir_all(dir);
    let ours = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("input-") && n.ends_with(".log"));
    let mut old: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(ours).collect();
    old.sort();
    for p in old.iter().take((old.len() + 1).saturating_sub(KEEP)) { let _ = fs::remove_file(p); }
    dir.join(format!("input-{stamp}.log"))
}

fn stamp() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t); }
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// 오류로 앱이 사라지기 직전에 까닭을 남긴다.
pub fn catch_crash() {
    std::panic::set_hook(Box::new(|why| {
        let line = format!("{} v{} {why}\n", stamp(), env!("CARGO_PKG_VERSION"));
        let dir = config::dir().join("logs");
        let _ = fs::create_dir_all(&dir);
        if let Ok(mut f) = File::options().create(true).append(true).open(dir.join("crash.log")) { let _ = f.write_all(line.as_bytes()); }
    }));
}

pub fn init(a: &App) {
    // 명령 창에서 만든 파일은 UTF-8이 아닐 수 있다
    let Ok(option) = fs::read(config::dir().join("debug")) else { return };
    let option = String::from_utf8_lossy(&option).replace('\0', "");
    let stamp = stamp();
    let Ok(file) = File::create(new_log(&config::dir().join("logs"), &stamp)) else { return };
    let _ = LOG.set(Mutex::new(Log { file, start: Instant::now(), room: ROOM }));
    log(&format!("=== {stamp} v{} ===", env!("CARGO_PKG_VERSION")));
    for (i, m) in a.monitors.iter().enumerate() {
        let here = if i == a.mon_idx { "  <- overlay" } else { "" };
        log(&format!("monitor {} = {},{},{},{}{here}", i + 1, m.left, m.top, m.right, m.bottom));
    }
    #[cfg(windows)]
    {
        log(&format!("min pressure = {}", touch::min()));
        // 전역 마우스 훅은 모든 마우스 움직임이 이 앱을 거치게 하므로 따로 켤 때만 쓴다
        if option.contains("mouse") { unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse), GetModuleHandleW(null()), 0); } }
    }
    #[cfg(target_os = "macos")]
    let _ = option;
}

#[cfg(windows)]
unsafe extern "system" fn ll_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static mut LAST: u32 = 0;
    if code >= 0 {
        let m = &*(lp as *const MSLLHOOKSTRUCT);
        let msg = wp as u32;
        // 이동은 너무 많으니 0.1초에 한 번만
        if msg != WM_MOUSEMOVE || m.time.wrapping_sub(LAST) > 100 {
            LAST = m.time;
            let from = m.dwExtraInfo as u32;
            let src = if from & 0xFFFFFF00 != 0xFF515700 { "mouse" } else if from & 0x80 != 0 { "touch" } else { "pen" };
            let name = match msg { WM_MOUSEMOVE => "move", WM_LBUTTONDOWN => "LDOWN", WM_LBUTTONUP => "LUP", WM_RBUTTONDOWN => "RDOWN", _ => "other" };
            log(&format!("LL {name} {src} at {},{}{}", m.pt.x, m.pt.y, if m.flags & 1 != 0 { " injected" } else { "" }));
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

/// 판서 창에 들어온 입력. 떠 있는 펜과 누르지 않은 마우스의 이동은 25번에 한 번만 적는다.
pub fn overlay_msg(a: &App, msg: u32, wp: WPARAM, lp: LPARAM) {
    if !enabled() { return; }
    let name = match msg {
        0x0245 => "PUPDATE", 0x0246 => "PDOWN", 0x0247 => "PUP", 0x0249 => "PENTER",
        0x024A => "PLEAVE", 0x024C => "PCAPCHG",
        WM_LBUTTONDOWN => "LBUTTONDOWN", WM_LBUTTONUP => "LBUTTONUP", WM_MOUSEMOVE => "MOUSEMOVE",
        _ => return,
    };
    static mut SKIPPED: u32 = 0;
    let rare = || unsafe { SKIPPED += 1; SKIPPED % 25 == 1 };
    let extra = if (0x0245..=0x024C).contains(&msg) {
        match pointer((wp & 0xffff) as u32) {
            (_, false) if msg == 0x0245 && !rare() => return,
            (s, _) => s,
        }
    } else {
        if msg == WM_MOUSEMOVE && !a.drawing && !rare() { return; }
        format!(" extra=0x{:x}", unsafe { GetMessageExtraInfo() } as u32)
    };
    log(&format!("OV {name} x={} y={}{extra} tool={:?} drawing={}", lo(lp), hi(lp), a.tool, a.drawing));
}

/// 펜 신호의 내용과 닿아 있는지
#[cfg(windows)]
fn pointer(id: u32) -> (String, bool) {
    use windows_sys::Win32::UI::Input::Pointer::*;
    unsafe {
        let (mut ty, mut pen): (i32, POINTER_PEN_INFO) = (0, std::mem::zeroed());
        GetPointerType(id, &mut ty);
        let is_pen = GetPointerPenInfo(id, &mut pen) != 0;
        if !is_pen { GetPointerInfo(id, &mut pen.pointerInfo); }
        let i = pen.pointerInfo;
        let contact = i.pointerFlags & POINTER_FLAG_INCONTACT != 0;
        let kind = match ty { PT_TOUCH => "touch", PT_PEN => "pen", PT_MOUSE => "mouse", _ => "?" };
        let mut s = format!(" type={kind} contact={} hist={} him={},{}", contact as u8, i.historyCount, i.ptHimetricLocation.x, i.ptHimetricLocation.y);
        if is_pen { s += &format!(" pressure={} flags=0x{:x}", pen.pressure, pen.penFlags); }
        (s, contact)
    }
}
#[cfg(target_os = "macos")]
fn pointer(_id: u32) -> (String, bool) { (String::new(), true) }

/// 처리가 길어 입력이 밀렸을 만한 메시지
pub fn slow(msg: u32, took: Duration) {
    if enabled() && took.as_millis() >= 4 { log(&format!("   slow: msg 0x{msg:04x} took {:.1} ms", took.as_secs_f64() * 1e3)); }
}

/// 획 하나가 끝났을 때 요약
pub fn stroke_end(pts: usize) {
    if enabled() { log(&format!("   stroke committed: {pts} points")); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn logs_accumulate_and_rotate() {
        let dir = super::config::dir().join("logs-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("note.txt"), "x").unwrap();
        for i in 0..40 {
            let p = super::new_log(&dir, &format!("20261224-0900{i:02}"));
            std::fs::write(p, "x").unwrap();
        }
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left.len(), 31);
        assert!(left.contains(&"note.txt".into()) && left.contains(&"input-20261224-090039.log".into()));
        assert!(!left.contains(&"input-20261224-090009.log".into()));
    }
}
