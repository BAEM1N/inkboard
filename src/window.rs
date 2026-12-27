//! 창을 만들고, 겹치는 순서를 지키고, 빌린 키보드를 돌려주는 공통 코드.
use crate::*;

/// 다른 프로그램 위에 떠 있는 레이어 창
pub const LAYER: u32 = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;

pub type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// 창 종류를 등록하고 숨긴 채로 만든다. 레이어 창의 자리와 크기는 그림을 올릴 때 정해진다.
pub unsafe fn create(class: &str, title: &str, f: Proc, cursor: *const u16, ex: u32, owner: HWND) -> HWND {
    let (name, inst) = (wide(class), GetModuleHandleW(null()));
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.lpfnWndProc = Some(f);
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(null_mut(), cursor);
    wc.lpszClassName = name.as_ptr();
    RegisterClassW(&wc); // 이미 등록했으면 앞서 등록한 것을 쓴다
    CreateWindowExW(ex, name.as_ptr(), wide(title).as_ptr(), WS_POPUP, 0, 0, 1, 1, owner, null_mut(), inst, null())
}

/// 그림만 보여 주고 클릭은 아래 창으로 넘기는 창
pub unsafe fn picture(owner: HWND) -> HWND {
    unsafe extern "system" fn plain(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, msg, w, l) }
    create("InkboardPicture", "", plain, IDC_ARROW, LAYER | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, owner)
}

const ORDER_ONLY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;

/// 보이는 창이면 그 창만 맨 위로. 자리와 크기, 활성 창은 그대로 둔다.
pub unsafe fn raise(win: HWND) {
    if win.is_null() || IsWindowVisible(win) == 0 { return; }
    SetWindowPos(win, HWND_TOPMOST, 0, 0, 0, 0, ORDER_ONLY | SWP_NOOWNERZORDER);
}

/// 우리 창을 모두 다른 프로그램보다 위로 올린다. 아래부터 판서, 발표 효과, 녹화 알림, 시계, 나머지(툴바, 패널, 글상자, 대화 상자, 썸네일) 순서다.
pub unsafe fn keep_top(a: &App) {
    let [shade, zoom] = a.fx.windows();
    let low = [shade, zoom, a.lesson.hud, a.time.hwnd];
    #[cfg(windows)]
    {
        // 모두 판서 창에 딸린 창이라 함께 올라오고, 서로의 순서는 그대로 남는다
        SetWindowPos(a.overlay, HWND_TOPMOST, 0, 0, 0, 0, ORDER_ONLY);
        for win in low.into_iter().rev().filter(|w| !w.is_null()) {
            let above = GetWindow(a.overlay, GW_HWNDPREV);
            if above != win { SetWindowPos(win, above, 0, 0, 0, 0, ORDER_ONLY | SWP_NOOWNERZORDER); }
        }
    }
    #[cfg(target_os = "macos")]
    for win in [a.overlay].into_iter().chain(low).chain([a.text_win, a.toolbar, a.flyout, a.toast, a.keys.editor, a.time.note_win]) { raise(win); }
}

/// 마지막으로 앞에 있던 다른 프로그램의 창
#[cfg(windows)]
static mut FRONT: HWND = null_mut();

#[cfg(windows)]
pub unsafe fn ours(win: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(win, &mut pid);
    pid == std::process::id()
}

/// 정말 눈에 보이는 창인지. 다른 가상 데스크톱의 창과 쉬고 있는 스토어 앱은 보이는 창으로 나오지만 실제로는 감춰져 있다
#[cfg(windows)]
pub unsafe fn on_screen(win: HWND) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    let mut cloaked = 0u32;
    IsWindowVisible(win) != 0 && IsIconic(win) == 0
        && (DwmGetWindowAttribute(win, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as _, 4) != 0 || cloaked == 0)
}

/// 바탕 화면, 작업 표시줄, 시작 메뉴인지. 여기에 키보드를 돌려주면 발표 자료를 넘길 수 없다
#[cfg(windows)]
unsafe fn shell(win: HWND) -> bool {
    let mut class = [0u16; 64];
    let n = GetClassNameW(win, class.as_mut_ptr(), 64);
    matches!(
        String::from_utf16_lossy(&class[..n as usize]).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
    )
}

/// 키보드를 쓰는 창을 띄우기 전에 부른다. 지금 앞에 있는 프로그램을 기억한다.
#[cfg(windows)]
pub unsafe fn take_keys() {
    let now = GetForegroundWindow();
    if !now.is_null() && now != FRONT && !ours(now) && !shell(now) { FRONT = now; }
}

/// 그 창을 닫은 뒤에 부른다. 키보드를 쓰던 프로그램에 돌려준다.
/// Windows는 닫힌 창의 주인인 판서 창에 키보드를 넘기므로, 그대로 두면 화면을 클릭하기 전까지 발표 자료를 넘길 수 없다.
#[cfg(windows)]
pub unsafe fn give_back_keys() {
    let now = GetForegroundWindow();
    // 사용자가 다른 프로그램으로 옮겨 갔거나 아직 키보드를 쓰는 우리 창이 있으면 그대로 둔다
    let idle = ours(now) && (IsWindowVisible(now) == 0 || GetWindowLongPtrW(now, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0);
    if idle && on_screen(FRONT) { SetForegroundWindow(FRONT); }
}

pub unsafe fn window_rect(win: HWND) -> RECT {
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(win, &mut r);
    r
}

pub fn warn(owner: HWND, text: &str) { message(owner, text, &["확인"], false); }

/// 되돌릴 수 없는 일을 하기 전에 묻는다. `no`와 `yes`는 버튼 이름이고, Enter나 Esc를 누르면 `no`가 되게 한다.
/// `danger`이면 실행 버튼이 빨갛다.
pub fn ask(owner: HWND, text: &str, [no, yes]: [&str; 2], danger: bool) -> bool { message(owner, text, &[no, yes], danger) == 1 }

fn message(owner: HWND, text: &str, buttons: &[&str], danger: bool) -> usize {
    if cfg!(test) { println!("알림: {text}"); return 1; } // 시험이 창을 띄우고 멈추지 않게
    unsafe {
        take_keys();
        #[cfg(windows)]
        let pressed = alert::show(owner, text, buttons, danger);
        #[cfg(target_os = "macos")]
        let pressed = with_modal(|| alert::show(owner, text, buttons, danger));
        give_back_keys();
        pressed
    }
}
