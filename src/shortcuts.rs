//! 단축키 설정과 저장. 키는 "가상 키 + 수정 키 비트"로 적는다. 창은 Windows와 macOS가 같이 쓴다.
use crate::settings::{BLUE, DIM, FG, MUTED, ORANGE};
use crate::*;

const FILE: &str = "shortcuts.txt";
type Bindings = [u16; HOTKEYS.len()];
pub struct Keys {
    values: Bindings,
    pub failed: [bool; HOTKEYS.len()],
    pub editor: HWND,
    form: Form,
}
fn defaults() -> Bindings {
    HOTKEYS.map(|(_, vk, _)| vk | 0x700)
}
fn decode(s: &str) -> Bindings {
    let mut v = defaults();
    for line in s.lines() {
        if let Some((id, k)) = line.split_once('=') {
            if let (Ok(i), Ok(key)) = (id.parse::<usize>(), k.parse::<u16>()) {
                if let Some(idx) = HOTKEYS.iter().position(|h| h.0 as usize == i && valid(key)) {
                    v[idx] = key;
                }
            }
        }
    }
    v
}
fn encode(v: &Bindings) -> String {
    v.iter()
        .enumerate()
        .map(|(i, k)| format!("{}={}\n", HOTKEYS[i].0, k))
        .collect()
}
impl Keys {
    pub fn conflicts(&self) -> usize {
        self.failed.iter().filter(|&&v| v).count()
    }
    pub fn load() -> Self {
        Self {
            values: decode(&config::read(FILE).unwrap_or_default()),
            failed: [false; HOTKEYS.len()],
            editor: null_mut(),
            form: Form::default(),
        }
    }
}
/// 수정 키 비트: 1 Shift, 2 Ctrl, 4 Alt(Option), 8 macOS ⌘ Command (Windows의 8은 확장 키 표시라 무시)
#[cfg(windows)]
const MODS: u16 = 0x700;
#[cfg(target_os = "macos")]
const MODS: u16 = 0xF00;
fn valid(k: u16) -> bool {
    let vk = k & 255;
    k == 0 || (k < 4096 && vk != 0 && (k & MODS != 0 || (0x70..=0x87).contains(&vk)) && vk != 0x7b)
}
fn modifiers(k: u16) -> u32 {
    let flags = (k >> 8) as u32;
    let m = ((flags & 1) * MOD_SHIFT) | ((flags & 2) / 2 * MOD_CONTROL) | ((flags & 4) / 4 * MOD_ALT);
    if cfg!(target_os = "macos") { m | ((flags & 8) / 8 * MOD_WIN) } else { m }
}
pub(crate) fn name(i: usize) -> &'static str {
    HOTKEYS[i].2
}
unsafe fn bind(hwnd: HWND, i: usize, key: u16) -> bool {
    key == 0
        || RegisterHotKey(
            hwnd,
            HOTKEYS[i].0,
            modifiers(key) | MOD_NOREPEAT,
            (key & 255) as u32,
        ) != 0
}
pub unsafe fn register(a: &mut App) {
    let mut failed = Vec::new();
    for (i, &key) in a.keys.values.iter().enumerate() {
        let unavailable = !bind(a.toolbar, i, key);
        if unavailable && !a.keys.failed[i] {
            failed.push(name(i));
        }
        a.keys.failed[i] = unavailable;
    }
    if !failed.is_empty() {
        warn(
            a.toolbar,
            &format!(
                "다른 프로그램과 충돌하거나 등록할 수 없는 단축키입니다. 설정에서 변경하세요.\n{}",
                failed.join(", ")
            ),
        );
    }
}
/// 조합을 이루는 키의 이름
fn caps(k: u16) -> Vec<String> {
    let vk = k & 255;
    let pad = |s: &str| if cfg!(target_os = "macos") { format!("숫자판 {s}") } else { format!("Num {s}") };
    let key = match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => pad(&(vk - 0x60).to_string()),
        0x6A => pad("*"), 0x6B => pad("+"), 0x6D => pad("-"), 0x6E => pad("."), 0x6F => pad("/"),
        0xBA => ";".into(), 0xBB => "=".into(), 0xBC => ",".into(), 0xBD => "-".into(), 0xBE => ".".into(), 0xBF => "/".into(),
        0xC0 => "`".into(), 0xDB => "[".into(), 0xDC => "\\".into(), 0xDD => "]".into(), 0xDE => "'".into(),
        0x25 => "←".into(), 0x26 => "↑".into(), 0x27 => "→".into(), 0x28 => "↓".into(),
        0x20 => "Space".into(), 0x0D => if cfg!(target_os = "macos") { "Return" } else { "Enter" }.into(), 0x09 => "Tab".into(), 0x08 => "Back".into(),
        0x1B => "Esc".into(), 0x2D => "Ins".into(), 0x2E => "Del".into(), 0x24 => "Home".into(), 0x23 => "End".into(), 0x21 => "PgUp".into(), 0x22 => "PgDn".into(),
        0x13 => "Pause".into(), 0x91 => "ScrLk".into(),
        _ => format!("키 {vk}"),
    };
    let mods: [(u16, &str); 4] = if cfg!(target_os = "macos") { [(0x200, "⌃"), (0x400, "⌥"), (0x100, "⇧"), (0x800, "⌘")] } else { [(0x200, "Ctrl"), (0x400, "Alt"), (0x100, "Shift"), (0, "")] };
    mods.iter().filter(|m| k & m.0 != 0).map(|m| m.1.to_string()).chain([key]).collect()
}

// ───────────── 설정 창 ─────────────

const PAD: f32 = 22.0;
const COL: f32 = 316.0; // 한 단의 폭
const ROW: f32 = 30.0;
const LINES: usize = HOTKEYS.len().div_ceil(2);
const LIST: f32 = M + 78.0; // 목록의 위쪽
const FOOT: f32 = LIST + ROW * LINES as f32 + 16.0; // 버튼의 위쪽
const BUTTON: f32 = 34.0;
const WIDTH: f32 = 2.0 * (M + PAD + COL) + 16.0;
const HEIGHT: f32 = FOOT + BUTTON + 18.0 + M;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Row(usize), Clear, Default, Done }
const BUTTONS: [(Hit, &str, f32); 3] = [(Hit::Clear, "해제", 76.0), (Hit::Default, "기본값", 84.0), (Hit::Done, "완료", 84.0)];

/// 창의 상태. 줄을 누르면 고른 것이 되고, 이어서 누른 키가 바로 저장된다
#[derive(Default)]
struct Form { s: f32, picked: Option<usize>, hover: Option<Hit>, press: Option<Hit>, error: Option<String> }

/// 왼쪽, 위, 폭, 높이
type Area = (f32, f32, f32, f32);

fn row_area(i: usize) -> Area { (M + PAD + (i / LINES) as f32 * (COL + 16.0), LIST + (i % LINES) as f32 * ROW, COL, ROW) }

fn button_area(n: usize) -> Area {
    let right: f32 = BUTTONS[n + 1..].iter().map(|b| b.2 + 8.0).sum();
    (WIDTH - M - PAD - right - BUTTONS[n].2, FOOT, BUTTONS[n].2, BUTTON)
}

/// 누른 키로 할 일
#[derive(PartialEq, Debug)]
enum Typed { Set(u16), Move(isize), Cancel, Nothing }

fn typed(vk: u16, mods: u16, picked: bool) -> Typed {
    match (vk, mods) {
        // 수정 키와 한/영, Caps Lock 등은 조합의 끝이 될 수 없다
        (0 | 0x10..=0x12 | 0x14..=0x1A | 0x5B..=0x5D | 0x90 | 0xA0..=0xA5, _) => Typed::Nothing,
        (VK_ESCAPE, 0) => Typed::Cancel,
        (VK_RETURN, 0) if !picked => Typed::Cancel,
        (VK_UP, 0) | (VK_TAB, 0x100) => Typed::Move(-1),
        (VK_DOWN, 0) | (VK_TAB, 0) => Typed::Move(1),
        (VK_LEFT, 0) => Typed::Move(-(LINES as isize)),
        (VK_RIGHT, 0) => Typed::Move(LINES as isize),
        (VK_BACK | 0x2E, 0) => Typed::Set(0),
        _ => Typed::Set(vk | mods),
    }
}

impl Keys {
    fn find(&self, x: f32, y: f32) -> Option<Hit> {
        let (x, y) = (x / self.form.s, y / self.form.s);
        let inside = |a: Area| x >= a.0 && x < a.0 + a.2 && y >= a.1 && y < a.1 + a.3;
        (0..HOTKEYS.len()).find(|&i| inside(row_area(i))).map(Hit::Row)
            .or_else(|| (0..BUTTONS.len()).find(|&n| inside(button_area(n))).map(|n| BUTTONS[n].0))
            .filter(|h| self.form.picked.is_some() || !matches!(h, Hit::Clear | Hit::Default))
    }

    fn pick(&mut self, i: Option<usize>) { (self.form.picked, self.form.error) = (i, None); }

    fn step(&mut self, by: isize) {
        let n = HOTKEYS.len() as isize;
        let next = match self.form.picked { Some(i) => i as isize + by, None => 0 };
        if (0..n).contains(&next) { self.pick(Some(next as usize)); }
    }

    /// 고른 동작에 키를 주고 저장한다. 0이면 해제한다. 안 되면 까닭을 창에 적고 고른 채로 둔다.
    fn set(&mut self, toolbar: HWND, k: u16) {
        let Some(i) = self.form.picked else { return };
        self.form.error = match self.try_set(toolbar, i, k) {
            Ok(()) => { self.form.picked = None; None }
            Err(why) => Some(why),
        };
    }

    fn try_set(&mut self, toolbar: HWND, i: usize, k: u16) -> Result<(), String> {
        if !valid(k) {
            return Err(if cfg!(target_os = "macos") { "⌃ ⌥ ⇧ ⌘ 중 하나 이상과 함께 누르세요. 기능 키는 혼자도 됩니다." }
                else if k & 255 == 0x7b { "F12는 Windows가 쓰는 키입니다." }
                else { "Ctrl, Alt, Shift 중 하나 이상과 함께 누르세요. 기능 키는 혼자도 됩니다." }.into());
        }
        let same = |v: u16| (v ^ k) & (MODS | 255) == 0;
        if let Some(j) = self.values.iter().enumerate().position(|(j, &v)| j != i && k != 0 && same(v)) {
            return Err(format!("‘{}’에서 이미 쓰는 키입니다.", name(j)));
        }
        // 등록되는지만 본다. 단축키는 창을 닫을 때 모두 다시 건다
        if !cfg!(test) && k != 0 {
            if unsafe { !bind(toolbar, i, k) } { return Err("다른 프로그램이 쓰고 있어 지정할 수 없는 키입니다.".into()); }
            unsafe { UnregisterHotKey(toolbar, HOTKEYS[i].0); }
        }
        let mut values = self.values;
        values[i] = k;
        if !config::save(FILE, encode(&values)) { return Err("단축키를 저장하지 못했습니다. 저장 공간을 확인하세요.".into()); }
        (self.values, self.failed[i]) = (values, false);
        Ok(())
    }

    fn draw(&self) -> Option<Pixmap> {
        let (f, s) = (&self.form, self.form.s);
        let mut pix = paint::panel((WIDTH * s).ceil() as u32, (HEIGHT * s).ceil() as u32, s)?;
        let mut pm = pix.as_mut();
        let pm = &mut pm;
        let left = (M + PAD) * s;
        text::draw_ui(pm, "단축키", left, (M + 31.0) * s, 15.5 * s, 0.0, FG);
        text::draw_ui(pm, "바꿀 항목을 누르고 새 키를 누르면 바로 저장됩니다. 이 창이 열려 있는 동안 단축키는 쉽니다.", left, (M + 54.0) * s, 12.5 * s, 0.0, MUTED);
        for i in 0..HOTKEYS.len() {
            let (x, y, w, h) = row_area(i);
            let (x, y, w, h) = (x * s, y * s, w * s, h * s);
            let (cy, mut right, picked) = (y + h / 2.0, x + w - 10.0 * s, f.picked == Some(i));
            if picked || f.hover == Some(Hit::Row(i)) {
                fill(pm, rrect(x, y + s, w, h - 2.0 * s, 7.0 * s), if picked { col(79, 124, 255, 70) } else { col(255, 255, 255, 18) });
            }
            text::draw_ui(pm, name(i), x + 10.0 * s, cy, 13.0 * s, 0.0, FG);
            if picked { text::draw_ui(pm, "키를 누르세요", right, cy, 12.5 * s, 1.0, BLUE); continue; }
            if self.values[i] == 0 { text::draw_ui(pm, "없음", right, cy, 12.5 * s, 1.0, DIM); continue; }
            let color = if self.failed[i] { ORANGE } else { FG };
            for cap in caps(self.values[i]).iter().rev() {
                let w = (text::ui_width(cap, 11.5 * s) + 11.0 * s).max(20.0 * s);
                right -= w;
                fill(pm, rrect(right, cy - 10.0 * s, w, 20.0 * s, 5.0 * s), col(color[0], color[1], color[2], 32));
                text::draw_ui(pm, cap, right + w / 2.0, cy, 11.5 * s, 0.5, color);
                right -= 4.0 * s;
            }
            if self.failed[i] { text::draw_ui(pm, "충돌", right - 4.0 * s, cy, 12.0 * s, 1.0, ORANGE); }
        }
        let (note, color) = match (&f.error, f.picked) {
            (Some(e), _) => (e.as_str(), ORANGE),
            (_, Some(_)) => (if cfg!(target_os = "macos") { "Delete 키를 누르면 해제, Esc를 누르면 취소" } else { "Backspace를 누르면 해제, Esc를 누르면 취소" }, MUTED),
            _ if self.conflicts() > 0 => ("충돌은 다른 프로그램이 이미 쓰는 키입니다.", ORANGE),
            _ => ("", MUTED),
        };
        text::draw_ui(pm, note, left, (FOOT + BUTTON / 2.0) * s, 12.5 * s, 0.0, color);
        for (n, &(hit, label, _)) in BUTTONS.iter().enumerate() {
            let (x, y, w, h) = button_area(n);
            let (x, y, w, h) = (x * s, y * s, w * s, h * s);
            let (main, off) = (hit == Hit::Done, hit != Hit::Done && f.picked.is_none());
            fill(pm, rrect(x, y, w, h, 7.0 * s), if main { col(79, 124, 255, 255) } else { col(255, 255, 255, if off { 14 } else { 32 }) });
            if f.hover == Some(hit) && f.press.is_none() { fill(pm, rrect(x, y, w, h, 7.0 * s), col(255, 255, 255, 26)); }
            text::draw_ui(pm, label, x + w / 2.0, y + h / 2.0, 13.5 * s, 0.5, if off { DIM } else { [255; 3] });
        }
        Some(pix)
    }

    /// 시험에서 그림으로 볼 때
    #[cfg(test)]
    pub fn picture(&mut self, s: f32, picked: Option<usize>, key: Option<u16>) -> Pixmap {
        self.form = Form { s, picked, hover: Some(Hit::Row(3)), ..Default::default() };
        if let Some(k) = key { self.set(null_mut(), k); }
        self.draw().unwrap()
    }
}

/// 지금 누르고 있는 수정 키
fn held() -> u16 {
    let bit = |vk: u16, bit: u16| if key_down(vk) { bit } else { 0 };
    let command = if cfg!(target_os = "macos") { bit(VK_LWIN, 0x800) } else { 0 };
    bit(VK_SHIFT, 0x100) | bit(VK_CONTROL, 0x200) | bit(VK_MENU, 0x400) | command
}

/// 한글 입력 상태에서는 어떤 글자 키든 같은 값으로 오므로 자판의 자리로 찾는다
#[cfg(windows)]
unsafe fn real_key(vk: u16, lp: LPARAM) -> u16 {
    if vk == VK_PROCESSKEY { MapVirtualKeyW((lp >> 16 & 0xff) as u32, MAPVK_VSC_TO_VK) as u16 } else { vk }
}
#[cfg(target_os = "macos")]
unsafe fn real_key(vk: u16, _: LPARAM) -> u16 { vk }

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if !has_app() || app().keys.editor != h { return DefWindowProcW(h, msg, w, l); }
    let a = app();
    let (toolbar, keys) = (a.toolbar, &mut a.keys);
    match msg {
        // 누를 것이 없는 곳을 끌면 창이 움직인다
        WM_NCHITTEST => {
            let mut p = POINT { x: lo(l) as i32, y: hi(l) as i32 };
            ScreenToClient(h, &mut p);
            return if keys.find(p.x as f32, p.y as f32).is_some() { HTCLIENT } else { HTCAPTION } as LRESULT;
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), if (l & 0xffff) as u32 == HTCLIENT { IDC_HAND } else { IDC_ARROW }));
            return 1;
        }
        WM_MOUSEMOVE => {
            let now = keys.find(lo(l), hi(l));
            if now == keys.form.hover { return 0; }
            keys.form.hover = now;
            track_leave(h);
        }
        MOUSE_LEAVE => keys.form.hover = None,
        WM_LBUTTONDOWN => {
            keys.form.press = keys.find(lo(l), hi(l));
            if keys.form.press.is_some() { SetCapture(h); }
        }
        WM_LBUTTONUP => {
            let pressed = keys.form.press.take().filter(|p| keys.find(lo(l), hi(l)) == Some(*p));
            ReleaseCapture();
            match pressed {
                Some(Hit::Row(i)) => keys.pick((keys.form.picked != Some(i)).then_some(i)),
                Some(Hit::Clear) => keys.set(toolbar, 0),
                Some(Hit::Default) => { let i = keys.form.picked.unwrap_or(0); keys.set(toolbar, defaults()[i]) }
                Some(Hit::Done) => { DestroyWindow(h); return 0; }
                None => {}
            }
        }
        // Alt+F4는 창을 닫는다
        WM_SYSKEYDOWN if w == 0x73 && held() == 0x400 => return DefWindowProcW(h, msg, w, l),
        // 창이 뜨기 전부터 누르고 있던 키와 되풀이는 넘긴다
        WM_KEYDOWN | WM_SYSKEYDOWN if l >> 30 & 1 == 0 => match typed(real_key(w as u16, l), held(), keys.form.picked.is_some()) {
            Typed::Set(k) => keys.set(toolbar, k),
            Typed::Move(by) => keys.step(by),
            Typed::Cancel if keys.form.picked.is_some() => keys.pick(None),
            Typed::Cancel => { DestroyWindow(h); return 0; }
            Typed::Nothing => return 0,
        },
        WM_KEYDOWN | WM_SYSKEYDOWN => return 0,
        // Alt를 떼거나 글자 키와 함께 눌러도 창 메뉴로 넘어가지 않게 한다
        #[cfg(windows)]
        WM_SYSKEYUP | WM_SYSCHAR => return 0,
        WM_CLOSE => { DestroyWindow(h); return 0; }
        WM_DESTROY => {
            keys.editor = null_mut();
            give_back_keys();
            register(a);
            return 0;
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    if let Some(pix) = a.keys.draw() { upload(h, &pix, None); }
    0
}

pub unsafe fn open(a: &mut App) {
    if !a.keys.editor.is_null() {
        SetForegroundWindow(a.keys.editor);
        SetFocus(a.keys.editor);
        return;
    }
    let h = window::create("InkboardShortcuts", "Inkboard · 단축키 설정", proc, IDC_ARROW, LAYER, a.toolbar);
    if h.is_null() { return warn(a.toolbar, "단축키 창을 열 수 없습니다."); }
    let m = a.monitors[a.mon_idx];
    let (w, t) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
    // 화면이 작으면 모두 보이게 줄인다
    let s = (GetDpiForWindow(a.toolbar).max(96) as f32 / 96.0).min(w / WIDTH).min(t / HEIGHT);
    // 충돌한 것이 있으면 그것부터 고르게 한다
    a.keys.form = Form { s, picked: a.keys.failed.iter().position(|f| *f), ..Default::default() };
    let Some(pix) = a.keys.draw() else { DestroyWindow(h); return };
    a.keys.editor = h;
    for (id, _, _) in HOTKEYS { UnregisterHotKey(a.toolbar, id); }
    let at = POINT { x: (m.left + m.right - pix.width() as i32) / 2, y: (m.top + m.bottom - pix.height() as i32) / 2 };
    upload(h, &pix, Some(at));
    take_keys();
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(h);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_roundtrip() {
        let legacy = decode("23=0\n24=0\n25=0\n31=0");
        assert_eq!(legacy[22], 0);
        assert_eq!(legacy[28], 0);
        assert_eq!(legacy[24], defaults()[24]);
        let mut v = defaults();
        v[0] = 0;
        v[3] = 0x241;
        assert_eq!(decode(&encode(&v)), v);
        assert_eq!(decode("0=4\n123=4\n3=65\ninvalid"), defaults());
    }
    #[test]
    fn key_rules() {
        assert_eq!(modifiers(0x141), MOD_SHIFT);
        assert_eq!(modifiers(0x441), MOD_ALT);
        assert_eq!(modifiers(0x241), MOD_CONTROL);
        assert!(valid(0x70) && valid(0) && !valid(0x41) && !valid(0x77b));
        for (i, &(id, _, _)) in HOTKEYS.iter().enumerate() {
            assert!(i == 0 || id > HOTKEYS[i - 1].0);
            assert!(valid(defaults()[i]));
        }
    }

    #[test]
    fn typed_keys() {
        assert_eq!(typed(b'A' as u16, 0x300, true), Typed::Set(0x341));
        assert_eq!((typed(VK_BACK, 0, true), typed(VK_ESCAPE, 0, true)), (Typed::Set(0), Typed::Cancel));
        assert_eq!((typed(VK_UP, 0, true), typed(VK_UP, 0x200, true)), (Typed::Move(-1), Typed::Set(0x226)));
        for vk in [0x10, 0x11, 0x12, 0x15, 0x5B, 0xA2] { assert_eq!(typed(vk, 0x700, true), Typed::Nothing); }
        assert_eq!(caps(0x700 | b'C' as u16).len(), 4);
        assert_eq!(caps(0x74), ["F5"]);
    }

    /// 고른 줄에만 저장되고, 안 되는 키는 까닭을 남긴다.
    #[test]
    fn form_saves_at_once() {
        let mut k = Keys::load();
        k.values = defaults();
        k.form.s = 1.0;
        for i in 0..HOTKEYS.len() {
            let (x, y, w, h) = row_area(i);
            assert_eq!(k.find(x + w / 2.0, y + h / 2.0), Some(Hit::Row(i)));
        }
        let (x, y, ..) = button_area(0);
        assert_eq!(k.find(x + 5.0, y + 5.0), None); // 고른 것이 없으면 해제할 것도 없다
        k.pick(Some(2));
        assert_eq!(k.find(x + 5.0, y + 5.0), Some(Hit::Clear));
        k.failed[2] = true;
        for bad in [b'A' as u16, 0x77b, defaults()[0], defaults()[0] | 0x1000] {
            k.set(null_mut(), bad);
            assert!(k.form.error.is_some() && k.form.picked == Some(2) && k.values == defaults(), "{bad:x}");
        }
        k.set(null_mut(), 0x241);
        assert_eq!((k.values[2], k.failed[2], k.form.picked, k.form.error.is_none()), (0x241, false, None, true));
        k.step(1);
        assert_eq!(k.form.picked, Some(0));
        k.step(-1);
        assert_eq!(k.form.picked, Some(0));
        k.set(null_mut(), 0);
        assert_eq!(k.values[0], 0);
        assert!(HOTKEYS.iter().enumerate().all(|(i, _)| {
            let keys: f32 = caps(defaults()[i]).iter().map(|c| (text::ui_width(c, 11.5) + 11.0).max(20.0) + 4.0).sum();
            text::ui_width(name(i), 13.0) + text::ui_width("충돌", 12.0) + keys + 40.0 < COL
        }), "줄에 다 들어가지 않는다");
    }
}
