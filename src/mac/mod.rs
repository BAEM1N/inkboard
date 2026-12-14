//! macOS 플랫폼 층: 공용 코드가 쓰는 Win32 함수를 AppKit으로 구현한다.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, clippy::missing_safety_doc)]
mod os;
mod types;
mod win;
mod zoom;
pub use os::*;
pub use types::*;
pub use win::*;
pub use zoom::*;
