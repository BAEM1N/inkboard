//! 앱 모양의 알림 창과 확인 창. 답할 때까지 기다린다.
use crate::*;

const W: f32 = 420.0; // 가장 넓을 때의 폭
const MIN: f32 = 300.0;
const PAD: f32 = 22.0;
const TITLE: (f32, f32) = (15.5, 23.0); // 글자 크기와 줄 높이
const BODY: (f32, f32) = (13.5, 21.0);
const BUTTON: f32 = 34.0;

/// 버튼은 왼쪽부터. 처음에는 첫 버튼이 골라져 있고, Esc와 닫기는 첫 버튼을 누른 것과 같다.
pub struct Alert {
    lines: Vec<(String, bool)>, // 글과 제목인지
    buttons: Vec<(f32, f32, String)>, // 왼쪽, 폭, 이름
    top: f32, // 버튼의 위쪽
    size: (f32, f32),
    danger: bool,
    s: f32,
    focus: usize,
    /// Tab이나 방향키를 썼으면 고른 버튼에 테두리를 보인다. 고를 것이 둘이면 처음부터 보인다
    ring: bool,
    hover: Option<usize>,
    press: Option<usize>,
    answer: Option<usize>,
}

/// `max` 폭에 맞춰 줄을 나눈다. 낱말 사이에서 나누고, 파일 경로처럼 긴 낱말만 중간에서 자른다.
pub fn wrap(text: &str, max: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            if !line.is_empty() && width(&format!("{line}{}", word.trim_end())) > max { out.push(std::mem::take(&mut line).trim_end().into()); }
            for c in word.chars() {
                if c != ' ' && !line.is_empty() && width(&format!("{line}{c}")) > max { out.push(std::mem::take(&mut line)); }
                line.push(c);
            }
        }
        out.push(line.trim_end().into());
    }
    out
}

impl Alert {
    /// 첫 줄은 제목, 나머지는 설명으로 보인다. 묻는 말이 아니면 첫 줄에서도 첫 문장만 제목이다.
    pub fn new(text: &str, buttons: &[&str], danger: bool, s: f32) -> Self {
        let (title, body) = text.split_once('\n').unwrap_or((text, ""));
        let (title, more) = title.split_once(". ").filter(|_| !title.ends_with('?')).map_or((title.to_string(), ""), |(t, more)| (format!("{t}."), more));
        let (title, body) = (title.as_str(), format!("{more}\n{body}"));
        let mut lines = vec![];
        for (part, px, is_title) in [(title, TITLE.0, true), (body.trim(), BODY.0, false)] {
            if !part.is_empty() { lines.extend(wrap(part, W - 2.0 * PAD, |t| text::ui_width(t, px)).into_iter().map(|l| (l, is_title))); }
        }
        let widths: Vec<f32> = buttons.iter().map(|b| (text::ui_width(b, 13.5) + 32.0).max(80.0)).collect();
        let row = widths.iter().sum::<f32>() + 8.0 * (widths.len() - 1) as f32;
        let text_w = lines.iter().map(|(l, t)| text::ui_width(l, if *t { TITLE.0 } else { BODY.0 })).fold(0.0, f32::max);
        let w = (text_w.max(row) + 2.0 * PAD).ceil().clamp(MIN, W.max(row + 2.0 * PAD)) + 2.0 * M;
        let mut x = w - M - PAD - row;
        let buttons = buttons.iter().zip(widths).map(|(b, bw)| { let at = x; x += bw + 8.0; (at, bw, b.to_string()) }).collect::<Vec<_>>();
        let gap = if body.trim().is_empty() { 0.0 } else { 8.0 };
        let top = M + PAD - 2.0 + lines.iter().map(|l| if l.1 { TITLE.1 } else { BODY.1 }).sum::<f32>() + gap + 20.0;
        Self { ring: buttons.len() > 1, size: (w, top + BUTTON + 18.0 + M), lines, buttons, top, danger, s, focus: 0, hover: None, press: None, answer: None }
    }

    pub fn draw(&self) -> Option<Pixmap> {
        let s = self.s;
        let mut pix = paint::panel((self.size.0 * s).ceil() as u32, (self.size.1 * s).ceil() as u32, s)?;
        let mut pm = pix.as_mut();
        let mut y = M + PAD - 2.0;
        let mut was_title = true;
        for (line, title) in &self.lines {
            if was_title && !title { y += 8.0; }
            was_title = *title;
            let ((px, h), color) = if *title { (TITLE, [232, 234, 237]) } else { (BODY, [165, 173, 187]) };
            text::draw_ui(&mut pm, line, (M + PAD) * s, (y + h / 2.0) * s, px * s, 0.0, color);
            y += h;
        }
        for (i, (x, w, name)) in self.buttons.iter().enumerate() {
            let main = i + 1 == self.buttons.len(); // 맨 오른쪽이 실행 버튼
            let (x, y, w, h) = (x * s, self.top * s, w * s, BUTTON * s);
            let bg = match (main, self.danger) { (true, true) => col(201, 63, 56, 255), (true, false) => col(79, 124, 255, 255), _ => col(255, 255, 255, 32) };
            fill(&mut pm, rrect(x, y, w, h, 7.0 * s), bg);
            let over = if self.press == Some(i) { 0 } else if self.hover == Some(i) { 26 } else { 0 };
            if over > 0 { fill(&mut pm, rrect(x, y, w, h, 7.0 * s), col(255, 255, 255, over)); }
            if self.ring && self.focus == i { outline(&mut pm, rrect(x - 3.0 * s, y - 3.0 * s, w + 6.0 * s, h + 6.0 * s, 10.0 * s), col(157, 184, 255, 255), 2.0 * s); }
            text::draw_ui(&mut pm, name, x + w / 2.0, y + h / 2.0, 13.5 * s, 0.5, [255; 3]);
        }
        Some(pix)
    }

    fn find(&self, x: f32, y: f32) -> Option<usize> {
        let (x, y) = (x / self.s, y / self.s);
        if y < self.top || y >= self.top + BUTTON { return None; }
        self.buttons.iter().position(|b| x >= b.0 && x < b.0 + b.1)
    }

    /// 다시 그려야 하면 true
    fn key(&mut self, vk: u16, shift: bool) -> bool {
        let n = self.buttons.len();
        match vk {
            VK_ESCAPE => self.answer = Some(0),
            VK_RETURN | VK_SPACE => self.answer = Some(self.focus),
            VK_TAB if !shift => self.focus = (self.focus + 1) % n,
            VK_TAB => self.focus = (self.focus + n - 1) % n,
            VK_LEFT | VK_UP => self.focus = self.focus.saturating_sub(1),
            VK_RIGHT | VK_DOWN => self.focus = (self.focus + 1).min(n - 1),
            _ => return false,
        }
        self.ring = true;
        self.answer.is_none()
    }
}

pub use win::show;

mod win {
    use super::*;

    /// 창을 띄우고 누른 버튼의 번호를 돌려준다. 그동안 주인 창은 누를 수 없지만 타이머와 단축키는 그대로 돈다.
    pub unsafe fn show(owner: HWND, text: &str, buttons: &[&str], danger: bool) -> usize {
        // 화면 읽기 프로그램이 읽을 수 있게 창 제목에 글을 적는다
        let hwnd = window::create("InkboardAlert", &text.replace('\n', " "), proc, IDC_ARROW, LAYER, owner);
        if hwnd.is_null() { return 0; }
        let near = if owner.is_null() { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(near, &mut mi);
        let (cx, cy) = ((mi.rcWork.left + mi.rcWork.right) / 2, (mi.rcWork.top + mi.rcWork.bottom) / 2);
        // 그 모니터로 먼저 옮겨야 그 모니터의 배율을 얻는다
        SetWindowPos(hwnd, null_mut(), cx, cy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
        let state = Box::into_raw(Box::new(Alert::new(text, buttons, danger, GetDpiForWindow(hwnd).max(96) as f32 / 96.0)));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        let shown = (*state).draw().and_then(|p| Surface::of(&p)).is_some_and(|p| p.show(hwnd, Some(POINT { x: cx - p.w / 2, y: cy - p.h / 2 }), 255, None));
        #[cfg(windows)]
        let locked = shown && !owner.is_null() && EnableWindow(owner, 0) == 0;
        if shown {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            #[cfg(windows)]
            windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING);
        }
        #[cfg(target_os = "macos")]
        if shown { run_modal(hwnd); }
        #[cfg(windows)]
        let mut msg: MSG = std::mem::zeroed();
        #[cfg(windows)]
        while shown && (*state).answer.is_none() {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                // 앱이 끝나는 중이다. 바깥의 메시지 고리도 끝나게 다시 알린다
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // 닫기 전에 풀어야 주인 창이 다시 활성 창이 된다
        #[cfg(windows)]
        if locked { EnableWindow(owner, 1); }
        if IsWindow(hwnd) != 0 {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DestroyWindow(hwnd);
        }
        Box::from_raw(state).answer.unwrap_or(0)
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Alert;
        if state.is_null() { return DefWindowProcW(hwnd, msg, wp, lp); }
        let at = &mut *state;
        let was = (at.focus, at.ring, at.hover, at.press);
        match msg {
            // 버튼이 아닌 곳을 끌면 창이 움직인다
            WM_NCHITTEST => {
                let mut p = POINT { x: lo(lp) as i32, y: hi(lp) as i32 };
                ScreenToClient(hwnd, &mut p);
                return if at.find(p.x as f32, p.y as f32).is_some() { HTCLIENT } else { HTCAPTION } as LRESULT;
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(null_mut(), if (lp & 0xffff) as u32 == HTCLIENT { IDC_HAND } else { IDC_ARROW }));
                return 1;
            }
            WM_MOUSEMOVE => {
                let now = at.find(lo(lp), hi(lp));
                if now != at.hover { at.hover = now; track_leave(hwnd); }
            }
            MOUSE_LEAVE => at.hover = None,
            WM_LBUTTONDOWN => {
                at.press = at.find(lo(lp), hi(lp));
                if at.press.is_some() { SetCapture(hwnd); }
            }
            WM_LBUTTONUP => {
                let pressed = at.press.take();
                if pressed.is_some() && pressed == at.find(lo(lp), hi(lp)) { at.answer = pressed; }
                ReleaseCapture();
            }
            WM_CAPTURECHANGED => at.press = None,
            // 창이 뜨기 전부터 누르고 있던 키는 넘긴다
            WM_KEYDOWN if lp >> 30 & 1 == 0 => { at.key(wp as u16, key_down(VK_SHIFT)); }
            WM_KEYDOWN => {}
            WM_CLOSE => at.answer = Some(0),
            // 주인 창과 함께 닫혔다
            WM_NCDESTROY => {
                at.answer = Some(0);
                #[cfg(target_os = "macos")]
                stop_modal();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        #[cfg(target_os = "macos")]
        if at.answer.is_some() { stop_modal(); }
        if at.answer.is_none() && was != (at.focus, at.ring, at.hover, at.press) {
            if let Some(pix) = at.draw() { upload(hwnd, &pix, None); }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_wraps() {
        let width = |t: &str| t.chars().count() as f32;
        assert_eq!(wrap("가나 다라 마바사\n\n끝", 6.0, width), ["가나 다라", "마바사", "", "끝"]);
        assert_eq!(wrap("폴더 abcdefghij 끝", 4.0, width), ["폴더", "abcd", "efgh", "ij 끝"]);
        assert_eq!(wrap("", 4.0, width), [""]);
    }

    #[test]
    fn everything_fits() {
        let path = "C:\\Users\\선생님\\아주아주긴폴더이름".repeat(6);
        for (text, buttons) in [("짧다", vec!["확인"]), (path.as_str(), vec!["저장 안 함", "다시 저장"]), ("제목\n설명이 길게 이어지는 문장입니다. 두 줄이 넘어가야 하는 문장입니다. 끝.", vec!["취소", "지우기"])] {
            let a = Alert::new(text, &buttons, false, 1.5);
            assert!(a.lines.iter().all(|(l, t)| text::ui_width(l, if *t { TITLE.0 } else { BODY.0 }) <= a.size.0 - 2.0 * (M + PAD) + 1.0), "{:?}", a.lines);
            let last = a.buttons.last().unwrap();
            assert!(a.buttons[0].0 >= M + PAD - 0.1 && (last.0 + last.1 - (a.size.0 - M - PAD)).abs() < 0.1);
            for (i, b) in a.buttons.iter().enumerate() { assert_eq!(a.find((b.0 + b.1 / 2.0) * 1.5, (a.top + 10.0) * 1.5), Some(i)); }
            assert!(a.find(5.0, 5.0).is_none() && a.draw().is_some());
        }
    }

    #[test]
    fn enter_and_escape_are_safe() {
        let ask = || Alert::new("지울까요?", &["취소", "지우기"], true, 1.0);
        for vk in [VK_RETURN, VK_SPACE, VK_ESCAPE] { let mut a = ask(); a.key(vk, false); assert_eq!(a.answer, Some(0)); }
        let mut a = ask();
        assert!(a.key(VK_TAB, false) && !a.key(VK_RETURN, false) && a.answer == Some(1));
        let mut a = ask();
        for vk in [VK_RIGHT, VK_RIGHT, VK_LEFT] { a.key(vk, false); }
        assert_eq!(a.focus, 0);
        a.key(VK_TAB, true);
        assert_eq!(a.focus, 1);
        a.key(VK_ESCAPE, false);
        assert_eq!(a.answer, Some(0), "무엇을 골랐든 Esc는 취소");
    }
}
