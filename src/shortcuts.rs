//! One shortcut per action, stored in the native hotkey control's WORD format.
use crate::*;
#[cfg(windows)]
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
    let m = (flags & 1) * MOD_SHIFT | (flags & 2) / 2 * MOD_CONTROL | (flags & 4) / 4 * MOD_ALT;
    if cfg!(target_os = "macos") { m | (flags & 8) / 8 * MOD_WIN } else { m }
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
#[cfg(windows)]
unsafe fn selected(h: HWND) -> usize {
    SendDlgItemMessageW(h, 1, LB_GETCURSEL, 0, 0).max(0) as usize
}
#[cfg(windows)]
unsafe fn show_key(h: HWND, k: u16) {
    SendDlgItemMessageW(h, 2, HKM_SETHOTKEY, k as usize, 0);
}
#[cfg(windows)]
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
#[cfg(windows)]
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

/// 키 조합을 macOS 표기로 (⌃⌥⇧⌘ + 키)
#[cfg(target_os = "macos")]
pub fn key_text(k: u16) -> String {
    if k == 0 { return "없음".into(); }
    let f = k >> 8;
    let vk = k & 255;
    let key = match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("숫자판 {}", vk - 0x60),
        0xBA => ";".into(), 0xBB => "=".into(), 0xBC => ",".into(), 0xBD => "-".into(), 0xBE => ".".into(), 0xBF => "/".into(),
        0xC0 => "`".into(), 0xDB => "[".into(), 0xDC => "\\".into(), 0xDD => "]".into(), 0xDE => "'".into(),
        0x6B => "숫자판 +".into(), 0x6D => "숫자판 -".into(), 0x6A => "숫자판 *".into(), 0x6F => "숫자판 /".into(),
        0x25 => "←".into(), 0x26 => "↑".into(), 0x27 => "→".into(), 0x28 => "↓".into(),
        0x20 => "Space".into(), 0x0D => "Return".into(), 0x09 => "Tab".into(), 0x2E => "⌦".into(),
        0x24 => "Home".into(), 0x23 => "End".into(), 0x21 => "PgUp".into(), 0x22 => "PgDn".into(),
        _ => format!("키 {vk}"),
    };
    let m = |bit: u16, s: &'static str| if f & bit != 0 { s } else { "" };
    format!("{}{}{}{} {key}", m(2, "⌃"), m(4, "⌥"), m(1, "⇧"), m(8, "⌘"))
}

/// macOS 단축키 설정 창: 왼쪽 동작 목록, 오른쪽 키 입력 칸과 버튼 (Windows판과 같은 배치)
#[cfg(target_os = "macos")]
mod editor {
    use super::*;
    use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    struct Ed { win: *mut AnyObject, table: *mut AnyObject, field: *mut AnyObject, text: *mut AnyObject, row: usize, pending: u16 }
    static mut ED: Option<Ed> = None;
    fn ed() -> Option<&'static mut Ed> { unsafe { (*std::ptr::addr_of_mut!(ED)).as_mut() } }
    const W: f64 = 480.0;
    const H: f64 = 378.0;
    const LEVEL: isize = 1003; // 툴바(1002)보다 위
    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect { NSRect::new(NSPoint::new(x, H - y - h), NSSize::new(w, h)) }

    unsafe fn warn(msg: &str) {
        let w = ed().map(|e| e.win);
        if let Some(w) = w { let _: () = msg_send![w, setLevel: 0isize]; }
        alert("Inkboard 단축키", msg, true);
        if let Some(w) = w { let _: () = msg_send![w, setLevel: LEVEL]; }
    }
    unsafe fn row_text(i: usize) -> String {
        let k = &app().keys;
        let suffix = if k.failed[i] { "  (충돌)" } else if k.values[i] == 0 { "  (해제)" } else { "" };
        format!("{}{}", name(i), suffix)
    }
    unsafe fn show(k: u16) {
        let Some(e) = ed() else { return };
        e.pending = k;
        let _: () = msg_send![e.text, setStringValue: ns_str(&key_text(k))];
    }
    unsafe fn apply() {
        let Some(e) = ed() else { return };
        let (i, k) = (e.row, e.pending);
        if !valid(k) {
            warn("⌃ Control, ⌥ Option, ⇧ Shift, ⌘ Command 중 하나 이상을 함께 누르거나 기능 키를 고르세요.");
            return;
        }
        let mut values = app().keys.values;
        if let Some(j) = values.iter().enumerate().position(|(j, &v)| j != i && k != 0 && v & 0xfff == k & 0xfff) {
            warn(&format!("‘{}’에 이미 지정된 단축키입니다.", name(j)));
            return;
        }
        if !bind(app().toolbar, i, k) {
            warn("다른 앱이 사용 중이거나 macOS에서 등록할 수 없는 단축키입니다.");
            return;
        }
        if k != 0 { UnregisterHotKey(app().toolbar, HOTKEYS[i].0); }
        values[i] = k;
        let p = path();
        if std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, encode(&values))).is_err() {
            warn("단축키 설정 파일을 저장하지 못했습니다.");
            return;
        }
        app().keys.values = values;
        let _: () = msg_send![e.win, close];
    }

    // ── 컨트롤러 (목록 데이터·선택·버튼·창 닫힘) ──
    unsafe extern "C-unwind" fn rows(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> isize { HOTKEYS.len() as isize }
    unsafe extern "C-unwind" fn value(_: *mut AnyObject, _: Sel, _: *mut AnyObject, _: *mut AnyObject, row: isize) -> *mut AnyObject {
        ns_str(&row_text(row.max(0) as usize))
    }
    unsafe extern "C-unwind" fn selected(_: *mut AnyObject, _: Sel, _: *mut AnyObject) {
        let Some(e) = ed() else { return };
        let r: isize = msg_send![e.table, selectedRow];
        if r < 0 { return; }
        e.row = r as usize;
        show(app().keys.values[e.row]);
        let _: Bool = msg_send![e.win, makeFirstResponder: e.field];
    }
    unsafe extern "C-unwind" fn on_default(_: *mut AnyObject, _: Sel, _: *mut AnyObject) {
        if let Some(e) = ed() { show(defaults()[e.row]); }
    }
    unsafe extern "C-unwind" fn on_clear(_: *mut AnyObject, _: Sel, _: *mut AnyObject) { show(0); }
    unsafe extern "C-unwind" fn on_save(_: *mut AnyObject, _: Sel, _: *mut AnyObject) { apply(); }
    unsafe extern "C-unwind" fn on_cancel(_: *mut AnyObject, _: Sel, _: *mut AnyObject) {
        if let Some(e) = ed() { let _: () = msg_send![e.win, close]; }
    }
    unsafe extern "C-unwind" fn on_close(_: *mut AnyObject, _: Sel, _: *mut AnyObject) {
        let Some(e) = (*std::ptr::addr_of_mut!(ED)).take() else { return };
        let _: () = msg_send![e.win, setDelegate: std::ptr::null_mut::<AnyObject>()];
        register(app());
        // 키보드를 원래 앱으로 돌려준다
        let _: () = msg_send![ns_app(), deactivate];
    }
    unsafe fn controller() -> *mut AnyObject {
        static mut C: *mut AnyObject = std::ptr::null_mut();
        if !C.is_null() { return C; }
        let mut b = ClassBuilder::new(c"InkboardKeyEditor", class!(NSObject)).expect("InkboardKeyEditor");
        type A = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
        b.add_method(sel!(numberOfRowsInTableView:), rows as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> isize);
        b.add_method(sel!(tableView:objectValueForTableColumn:row:),
            value as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject, isize) -> *mut AnyObject);
        for (s, f) in [
            (sel!(tableViewSelectionDidChange:), selected as A), (sel!(kbDefault:), on_default as A), (sel!(kbClear:), on_clear as A),
            (sel!(kbSave:), on_save as A), (sel!(kbCancel:), on_cancel as A), (sel!(windowWillClose:), on_close as A),
        ] { b.add_method(s, f); }
        let c: &AnyClass = b.register();
        C = msg_send![c, new];
        C
    }

    // ── 키 입력 칸: 누른 조합을 그대로 기록 ──
    unsafe fn record(ev: *mut AnyObject) {
        let code: u16 = msg_send![ev, keyCode];
        let flags: usize = msg_send![ev, modifierFlags];
        let vk = vk_from_mac(code);
        if vk == 0 { return; }
        let mut f = 0u16;
        if flags & (1 << 17) != 0 { f |= 1; }
        if flags & (1 << 18) != 0 { f |= 2; }
        if flags & (1 << 19) != 0 { f |= 4; }
        if flags & (1 << 20) != 0 { f |= 8; }
        // 수정 키 없이 지우기 키 → 해제
        if f == 0 && (vk == VK_BACK || vk == 0x2E) { show(0); return; }
        if f == 0 && vk == VK_ESCAPE { on_cancel(std::ptr::null_mut(), sel!(kbCancel:), std::ptr::null_mut()); return; }
        if f == 0 && vk == VK_RETURN { apply(); return; }
        show(vk | f << 8);
    }
    unsafe extern "C-unwind" fn f_key(_: *mut AnyObject, _: Sel, ev: *mut AnyObject) { record(ev); }
    unsafe extern "C-unwind" fn f_equiv(this: *mut AnyObject, _: Sel, ev: *mut AnyObject) -> Bool {
        let Some(e) = ed() else { return Bool::NO };
        let first: *mut AnyObject = msg_send![e.win, firstResponder];
        if first != this { return Bool::NO; }
        record(ev);
        Bool::YES
    }
    unsafe extern "C-unwind" fn f_yes(_: *mut AnyObject, _: Sel) -> Bool { Bool::YES }
    unsafe extern "C-unwind" fn f_down(this: *mut AnyObject, _: Sel, _: *mut AnyObject) {
        if let Some(e) = ed() { let _: Bool = msg_send![e.win, makeFirstResponder: this]; }
    }
    unsafe fn field_class() -> &'static AnyClass {
        static mut CLS: Option<&'static AnyClass> = None;
        if let Some(c) = CLS { return c; }
        let mut b = ClassBuilder::new(c"InkboardKeyField", class!(NSView)).expect("InkboardKeyField");
        b.add_method(sel!(keyDown:), f_key as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
        b.add_method(sel!(mouseDown:), f_down as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
        b.add_method(sel!(performKeyEquivalent:), f_equiv as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool);
        b.add_method(sel!(acceptsFirstResponder), f_yes as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> Bool);
        let c = b.register();
        CLS = Some(c);
        c
    }

    unsafe fn label(parent: *mut AnyObject, s: &str, r: NSRect, size: f64) -> *mut AnyObject {
        let l: *mut AnyObject = msg_send![class!(NSTextField), wrappingLabelWithString: ns_str(s)];
        let _: () = msg_send![l, setFrame: r];
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: size];
        let _: () = msg_send![l, setFont: font];
        let _: () = msg_send![parent, addSubview: l];
        l
    }

    pub unsafe fn open(a: &mut App) {
        if let Some(e) = ed() {
            let _: () = msg_send![e.win, makeKeyAndOrderFront: std::ptr::null_mut::<AnyObject>()];
            crate::mac::activate_app();
            return;
        }
        let ctl = controller();
        // 판서 모니터 가운데
        let m = a.monitors[a.mon_idx];
        let s = scale();
        let c = ns_rect(m);
        let at = NSRect::new(NSPoint::new(c.origin.x + (c.size.width - W) / 2.0, c.origin.y + (c.size.height - H) / 2.0), NSSize::new(W, H));
        let _ = s;
        let win: *mut AnyObject = msg_send![class!(NSWindow), alloc];
        let win: *mut AnyObject = msg_send![win, initWithContentRect: at, styleMask: 3usize, backing: 2usize, defer: false];
        let _: () = msg_send![win, setTitle: ns_str("Inkboard · 단축키 설정")];
        let _: () = msg_send![win, setReleasedWhenClosed: false];
        let _: () = msg_send![win, setLevel: LEVEL];
        let _: () = msg_send![win, setCollectionBehavior: (1usize | 256)];
        let _: () = msg_send![win, setDelegate: ctl];
        let content: *mut AnyObject = msg_send![win, contentView];

        // 동작 목록
        let scroll: *mut AnyObject = msg_send![class!(NSScrollView), alloc];
        let scroll: *mut AnyObject = msg_send![scroll, initWithFrame: rect(16.0, 16.0, 194.0, 344.0)];
        let _: () = msg_send![scroll, setHasVerticalScroller: true];
        let _: () = msg_send![scroll, setBorderType: 2usize];
        let table: *mut AnyObject = msg_send![class!(NSTableView), alloc];
        let table: *mut AnyObject = msg_send![table, initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(190.0, 344.0))];
        let col: *mut AnyObject = msg_send![class!(NSTableColumn), alloc];
        let col: *mut AnyObject = msg_send![col, initWithIdentifier: ns_str("name")];
        let _: () = msg_send![col, setWidth: 186.0f64];
        let _: () = msg_send![col, setEditable: false];
        let _: () = msg_send![table, addTableColumn: col];
        let _: () = msg_send![table, setHeaderView: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![table, setRowHeight: 22.0f64];
        let _: () = msg_send![table, setDataSource: ctl];
        let _: () = msg_send![table, setDelegate: ctl];
        let _: () = msg_send![scroll, setDocumentView: table];
        let _: () = msg_send![content, addSubview: scroll];

        label(content, "변경할 키 조합을 누르세요", rect(226.0, 18.0, 244.0, 22.0), 13.0);
        // 키 입력 칸
        let field: *mut AnyObject = msg_send![field_class(), alloc];
        let field: *mut AnyObject = msg_send![field, initWithFrame: rect(226.0, 48.0, 236.0, 36.0)];
        let _: () = msg_send![field, setWantsLayer: true];
        let layer: *mut AnyObject = msg_send![field, layer];
        let _: () = msg_send![layer, setCornerRadius: 6.0f64];
        let _: () = msg_send![layer, setBorderWidth: 1.5f64];
        let accent: *mut AnyObject = msg_send![class!(NSColor), controlAccentColor];
        let cg: *mut CGColor = msg_send![accent, CGColor];
        let _: () = msg_send![layer, setBorderColor: cg];
        let text: *mut AnyObject = msg_send![class!(NSTextField), labelWithString: ns_str("")];
        let _: () = msg_send![text, setFrame: NSRect::new(NSPoint::new(8.0, 7.0), NSSize::new(220.0, 22.0))];
        let _: () = msg_send![text, setAlignment: 1isize]; // 가운데
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: 16.0f64];
        let _: () = msg_send![text, setFont: font];
        let _: () = msg_send![field, addSubview: text];
        let _: () = msg_send![content, addSubview: field];
        label(content, "⌃ ⌥ ⇧ ⌘ 중 하나 이상과 함께 누르거나 기능 키\n지우기 키는 해제, Return은 저장입니다.\n설정 중에는 단축키가 정지됩니다.",
            rect(226.0, 94.0, 246.0, 70.0), 12.0);
        for (title, s, x, y) in [
            ("기본값", sel!(kbDefault:), 226.0, 174.0), ("해제", sel!(kbClear:), 350.0, 174.0),
            ("저장", sel!(kbSave:), 226.0, 324.0), ("취소", sel!(kbCancel:), 350.0, 324.0),
        ] {
            let b: *mut AnyObject = msg_send![class!(NSButton), buttonWithTitle: ns_str(title), target: ctl, action: s];
            let _: () = msg_send![b, setFrame: rect(x, y, 112.0, 36.0)];
            if title == "저장" { let _: () = msg_send![b, setKeyEquivalent: ns_str("")]; }
            let _: () = msg_send![content, addSubview: b];
        }

        ED = Some(Ed { win, table, field, text, row: 0, pending: 0 });
        for (id, _, _) in HOTKEYS { UnregisterHotKey(a.toolbar, id); }
        let idx: *mut AnyObject = msg_send![class!(NSIndexSet), indexSetWithIndex: 0usize];
        let _: () = msg_send![table, selectRowIndexes: idx, byExtendingSelection: false];
        show(a.keys.values[0]);
        let _: () = msg_send![win, makeKeyAndOrderFront: std::ptr::null_mut::<AnyObject>()];
        crate::mac::activate_app();
        let _: Bool = msg_send![win, makeFirstResponder: field];
    }
}

#[cfg(target_os = "macos")]
pub unsafe fn open(a: &mut App) { editor::open(a) }

#[cfg(windows)]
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

impl Keys {
}
