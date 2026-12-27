//! 동작 시험(tests/smoke)에서만 쓰는 갈고리. `--features smoke`로 만든 실행 파일에서만 켜진다.
//! 시험은 숨은 데스크톱에서 돌아서 커서와 화면을 읽을 수 없고, 사용자의 클립보드와 켜 둔 앱을 건드리면 안 된다.
use crate::*;

pub const ON: bool = cfg!(feature = "smoke");

fn var(name: &str) -> Option<String> { if ON { std::env::var(name).ok() } else { None } }

/// 앱이 하나만 켜지게 하는 이름. 시험은 켜 둔 앱이나 다른 시험과 겹치지 않는 이름을 쓴다
pub fn instance() -> String {
    if ON { format!("Local\\InkboardSmoke{}", var("INK_SMOKE_ID").unwrap_or_default()) } else { "Local\\InkboardSingleInstance".into() }
}

/// 클립보드를 그대로 둘지
#[cfg(windows)]
pub fn keep_clipboard() -> bool { ON && var("INK_SMOKE_CLIPBOARD").is_none() }

/// PDF에서 그리지 못하는 것으로 칠 쪽
#[cfg(windows)]
pub fn bad_page(page: u32) -> bool { var("INK_SMOKE_BAD_PAGE").is_some_and(|v| v == page.to_string()) }

/// 커서 자리. 시험은 판서 창에 붙여 둔 값을 쓴다
pub unsafe fn cursor(_a: &App) -> Option<POINT> {
    #[cfg(windows)]
    if ON {
        let v = GetPropW(_a.overlay, wide("InkSmoke.Cursor").as_ptr()) as isize;
        return (v != 0).then_some(POINT { x: (v >> 32) as i32, y: v as i32 });
    }
    let mut p: POINT = std::mem::zeroed();
    (GetCursorPos(&mut p) != 0).then_some(p)
}

/// 연결된 모니터. 시험은 세 대로 꾸미고, 판서 창에 값을 붙이면 판서 화면 하나만 남긴다
pub fn monitors(real: Vec<RECT>) -> Vec<RECT> {
    if !ON { return real; }
    let list = [(0, 0), (2560, 0), (2560, 1440)].map(|(x, y)| RECT { left: x, top: y, right: x + 2560, bottom: y + 1440 });
    #[cfg(windows)]
    if has_app() && !unsafe { GetPropW(app().overlay, wide("InkSmoke.One").as_ptr()) }.is_null() {
        let now = app().monitors[app().mon_idx];
        return list.into_iter().filter(|r| same_rect(r, &now)).collect();
    }
    list.into()
}
