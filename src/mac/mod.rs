//! macOS 플랫폼 층: 공용 코드가 쓰는 Win32 함수를 AppKit으로 구현한다.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]
#![allow(clippy::missing_safety_doc, clippy::upper_case_acronyms, clippy::too_many_arguments)] // Win32와 같은 이름과 인수를 쓴다
mod os;
mod types;
mod win;
mod zoom;
pub use os::*;
pub use types::*;
pub use win::*;
pub use zoom::*;
