//! One shortcut per action, stored in the native hotkey control's WORD format.
use crate::*;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, HKM_GETHOTKEY, HKM_SETHOTKEY, HOTKEY_CLASSW, ICC_HOTKEY_CLASS,
    INITCOMMONCONTROLSEX,
};

type Bindings = [u16; HOTKEYS.len()];
pub struct Keys {
    values: Bindings,
    failed: [bool; HOTKEYS.len()],
    editor: HWND,
    font: HFONT,
}
fn defaults() -> Bindings {
    HOTKEYS.map(|(_, vk, _)| vk | 0x700)
}
fn path() -> std::path::PathBuf {
    config_path().with_file_name("shortcuts.txt")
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
            values: decode(&std::fs::read_to_string(path()).unwrap_or_default()),
            failed: [false; HOTKEYS.len()],
            editor: null_mut(),
            font: null_mut(),
        }
    }
}
fn valid(k: u16) -> bool {
    let vk = k & 255;
    k == 0 || (k < 4096 && vk != 0 && (k & 0x700 != 0 || (0x70..=0x87).contains(&vk)) && vk != 0x7b)
}
fn modifiers(k: u16) -> u32 {
    let flags = (k >> 8) as u32;
    (flags & 1) * MOD_SHIFT | (flags & 2) / 2 * MOD_CONTROL | (flags & 4) / 4 * MOD_ALT
}
fn name(i: usize) -> &'static str {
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
unsafe fn warn(h: HWND, msg: &str) {
    MessageBoxW(
        h,
        wide(msg).as_ptr(),
        wide("Inkboard 단축키").as_ptr(),
        MB_ICONWARNING,
    );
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
unsafe fn selected(h: HWND) -> usize {
    SendDlgItemMessageW(h, 1, LB_GETCURSEL, 0, 0).max(0) as usize
}
unsafe fn show_key(h: HWND, k: u16) {
    SendDlgItemMessageW(h, 2, HKM_SETHOTKEY, k as usize, 0);
}
unsafe fn apply(h: HWND) {
    let i = selected(h);
    let k = SendDlgItemMessageW(h, 2, HKM_GETHOTKEY, 0, 0) as u16;
    if !valid(k) {
        warn(h,"Ctrl, Alt, Shift 중 하나 이상을 함께 누르거나 기능 키를 고르세요. F12는 Windows 예약 키입니다.");
        return;
    }
    let mut values = app().keys.values;
    if let Some(j) = values
        .iter()
        .enumerate()
        .position(|(j, &v)| j != i && k != 0 && v & 0x7ff == k & 0x7ff)
    {
        warn(h, &format!("‘{}’에 이미 지정된 단축키입니다.", name(j)));
        return;
    }
    if !bind(app().toolbar, i, k) {
        warn(
            h,
            "다른 프로그램이 사용 중이거나 Windows에서 등록할 수 없는 단축키입니다.",
        );
        return;
    }
    if k != 0 {
        UnregisterHotKey(app().toolbar, HOTKEYS[i].0);
    }
    values[i] = k;
    let p = path();
    if std::fs::create_dir_all(p.parent().unwrap())
        .and_then(|_| std::fs::write(p, encode(&values)))
        .is_err()
    {
        warn(h, "단축키 설정 파일을 저장하지 못했습니다.");
        return;
    }
    app().keys.values = values;
    DestroyWindow(h);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            match (w & 65535, w >> 16) {
                (1, 1) => {
                    show_key(h, app().keys.values[selected(h)]);
                    SetFocus(GetDlgItem(h, 2));
                }
                (3, 0) => show_key(h, defaults()[selected(h)]),
                (4, 0) => show_key(h, 0),
                (5, 0) => apply(h),
                (6, 0) => {
                    DestroyWindow(h);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            let a = app();
            a.keys.editor = null_mut();
            DeleteObject(a.keys.font);
            a.keys.font = null_mut();
            register(a);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

pub unsafe fn open(a: &mut App) {
    if !a.keys.editor.is_null() {
        SetForegroundWindow(a.keys.editor);
        return;
    }
    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_HOTKEY_CLASS,
    });
    let class = wide("InkboardShortcuts");
    let inst = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.hInstance = inst;
    wc.lpfnWndProc = Some(proc);
    wc.lpszClassName = class.as_ptr();
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = GetSysColorBrush(COLOR_BTNFACE);
    RegisterClassW(&wc);
    let m = a.monitors[a.mon_idx];
    let dpi = GetDpiForWindow(a.toolbar) as i32;
    let px = |v: i32| v * dpi / 96;
    let style = WS_CAPTION | WS_SYSMENU;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: px(480),
        bottom: px(378),
    };
    AdjustWindowRectExForDpi(&mut rect, style, 0, WS_EX_TOPMOST, dpi as u32);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let h = CreateWindowExW(
        WS_EX_TOPMOST,
        class.as_ptr(),
        wide("Inkboard · 단축키 설정").as_ptr(),
        style,
        (m.left + m.right - width) / 2,
        (m.top + m.bottom - height) / 2,
        width,
        height,
        a.toolbar,
        null_mut(),
        inst,
        null(),
    );
    if h.is_null() {
        warn(a.toolbar, "설정 창을 열 수 없습니다.");
        return;
    }
    a.keys.editor = h;
    for (id, _, _) in HOTKEYS {
        UnregisterHotKey(a.toolbar, id);
    }
    let font = CreateFontW(
        -px(15),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        0,
        wide("맑은 고딕").as_ptr(),
    );
    a.keys.font = font;
    let control = |class: *const u16, id: usize, label: &str, style: u32, x, y, w, b| {
        let c = CreateWindowExW(
            0,
            class,
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            px(x),
            px(y),
            px(w),
            px(b),
            h,
            id as _,
            inst,
            null(),
        );
        SendMessageW(c, WM_SETFONT, font as usize, 1);
        c
    };
    let list = control(
        wide("LISTBOX").as_ptr(),
        1,
        "",
        WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32,
        16,
        16,
        194,
        344,
    );
    for i in 0..HOTKEYS.len() {
        let suffix = if a.keys.failed[i] {
            " (충돌)"
        } else if a.keys.values[i] == 0 {
            " (해제)"
        } else {
            ""
        };
        let entry = format!("{}{}", name(i), suffix);
        SendMessageW(list, LB_ADDSTRING, 0, wide(&entry).as_ptr() as isize);
    }
    SendMessageW(list, LB_SETCURSEL, 0, 0);
    let label = wide("STATIC");
    control(
        label.as_ptr(),
        0,
        "변경할 키 조합을 누르세요",
        0,
        226,
        20,
        244,
        24,
    );
    let field = control(
        HOTKEY_CLASSW,
        2,
        "",
        WS_TABSTOP | WS_BORDER,
        226,
        54,
        236,
        34,
    );
    if field.is_null() || list.is_null() {
        warn(h, "단축키 입력창을 열 수 없습니다.");
        DestroyWindow(h);
        return;
    }
    show_key(h, a.keys.values[0]);
    control(
        label.as_ptr(),
        0,
        "Ctrl, Alt, Shift 조합 또는 기능 키\r\n설정 중에는 단축키가 정지됩니다.",
        0,
        226,
        98,
        246,
        64,
    );
    let button = wide("BUTTON");
    for (id, title, x, y) in [
        (3, "기본값", 226, 174),
        (4, "해제", 350, 174),
        (5, "저장", 226, 324),
        (6, "취소", 350, 324),
    ] {
        control(button.as_ptr(), id, title, WS_TABSTOP, x, y, 112, 36);
    }
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(field);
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
}
