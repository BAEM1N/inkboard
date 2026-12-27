//! 설정 파일 읽고 쓰기.
use crate::*;
use std::{io::Write, path::PathBuf};

/// 설정, 기록, PDF 판서를 두는 폴더. 시험할 때는 실제 설정을 건드리지 않게 임시 폴더를 쓴다.
pub fn dir() -> PathBuf {
    if cfg!(test) { return std::env::temp_dir().join(format!("inkboard-test-{}", std::process::id())); }
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("Inkboard")
}

pub fn read(name: &str) -> Option<String> { std::fs::read_to_string(dir().join(name)).ok() }

/// 저장할 때 원본을 바꿔치기하므로 별도 파일을 잠근다
pub fn lock(name: &str) -> Option<std::fs::File> {
    let d = dir();
    std::fs::create_dir_all(&d).ok()?;
    let f = std::fs::File::options().write(true).create(true).truncate(false).open(d.join(format!("{name}.lock"))).ok()?;
    f.lock().ok()?;
    Some(f)
}

/// 백신이나 백업 프로그램이 파일을 잠깐 붙잡고 있으면 조금 기다렸다 다시 해 본다. 화면이 멈추지 않게 0.05초 안에서만 한다.
pub fn patiently<T>(mut work: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..3 {
        match work() {
            // 접근 거부, 공유 위반, 잠금, 지우는 중인 파일이 남은 폴더
            Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 145)) => std::thread::sleep(std::time::Duration::from_millis(15)),
            done => return done,
        }
    }
    work()
}

/// 임시 파일을 디스크까지 다 쓴 뒤 바꿔치기한다. 도중에 전원이 나가도 앞서 저장한 내용이 남는다.
pub fn write(path: &std::path::Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(data.as_ref())?;
    f.sync_all()?;
    drop(f);
    patiently(|| std::fs::rename(&tmp, path))
}

pub fn save(name: &str, text: impl AsRef<[u8]>) -> bool { write(&dir().join(name), text).is_ok() }

pub fn remove(name: &str) { let _ = std::fs::remove_file(dir().join(name)); }

/// 예전 이름(Inkpen)의 설정 폴더를 새 이름으로 옮긴다
pub fn migrate() {
    let new = dir();
    let old = new.with_file_name("Inkpen");
    if old.exists() && !new.exists() { let _ = std::fs::rename(old, new); }
}

pub fn load_ui_scale() {
    if let Some(i) = read("toolbar_scale.txt").and_then(|s| s.trim().parse().ok()).filter(|&i: &usize| i < UI_SCALES.len()) {
        UI_SCALE.store(i, Relaxed);
    }
}

pub fn capture_dir() -> PathBuf {
    if let Some(p) = read("capture_dir.txt").map(|s| PathBuf::from(s.trim())).filter(|p| p.is_dir()) { return p; }
    if cfg!(test) { return dir().join("captures"); } // 시험이 사용자의 사진 폴더에 쓰지 않게
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into())).join("Pictures").join("Inkboard")
}

pub fn save_palette(p: &[[u8; 3]; 8]) {
    let s: Vec<String> = p.iter().map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect();
    save("palette.txt", s.join(","));
}

pub fn load_palette() -> [[u8; 3]; 8] {
    let mut p = PALETTE;
    for (i, h) in read("palette.txt").unwrap_or_default().trim().split(',').take(8).enumerate() {
        if let Ok(v) = u32::from_str_radix(h, 16) { p[i] = [(v >> 16) as u8, (v >> 8) as u8, v as u8]; }
    }
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn save_replaces_whole_file() {
        super::save("sample.txt", "first, longer text");
        super::save("sample.txt", "second");
        assert_eq!(super::read("sample.txt").as_deref(), Some("second"));
        assert!(!super::dir().join("sample.txt.tmp").exists());
        super::remove("sample.txt");
        assert_eq!(super::read("sample.txt"), None);
    }

    /// 다른 프로그램이 파일을 잠깐 붙잡고 있어도 저장한다
    #[test]
    #[cfg(windows)]
    fn a_file_held_for_a_moment_is_still_saved() {
        use std::os::windows::fs::OpenOptionsExt;
        super::save("held.txt", "first");
        let held = std::fs::File::options().read(true).share_mode(1).open(super::dir().join("held.txt")).unwrap();
        let other = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(10)); drop(held); });
        assert!(super::save("held.txt", "second"));
        other.join().unwrap();
        assert_eq!(super::read("held.txt").as_deref(), Some("second"));
        super::remove("held.txt");
    }
}
