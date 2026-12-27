//! 플랫폼 층. Windows는 Win32를 그대로, macOS는 같은 이름의 AppKit 구현(`mac`)을 쓴다.
#[cfg(windows)]
pub use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Com::CoInitializeEx,
    System::DataExchange::*,
    System::LibraryLoader::GetModuleHandleW,
    System::Memory::*,
    System::SystemInformation::GetLocalTime,
    System::Threading::{CreateMutexW, Sleep},
    UI::HiDpi::*,
    UI::Input::KeyboardAndMouse::*,
    UI::WindowsAndMessaging::*,
};
#[cfg(target_os = "macos")]
pub use crate::mac::*;

#[cfg(windows)]
pub use windows_sys::core::BOOL;

/// 탐색기(Windows) 또는 Finder(macOS)로 열기
#[cfg(windows)]
pub fn open_path(p: &std::path::Path) { let _ = std::process::Command::new("explorer").arg(p).spawn(); }

/// 펜·트랙패드의 소수점 좌표. Windows는 포인터 메시지에서 따로 얻는다
#[cfg(windows)]
pub fn precise() -> Option<(f32, f32)> { None }

#[cfg(windows)]
pub fn init_env() {}
