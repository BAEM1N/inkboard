//! PDF 쪽마다 따로 남는 판서. 뷰어는 다른 프로세스라서 문서 번호, 쪽, 그 쪽이 놓인 자리만 알려 준다.
//! 다른 프로세스가 주는 파일 경로는 쓰지 않는다.
use crate::*;
use std::{fs, io, path::{Path, PathBuf}, rc::Rc, time::Instant};

type Ink = Vec<Rc<Shape>>;

/// 화면에 보이는 PDF 쪽과 그 자리 (판서 화면의 왼쪽 위 기준 픽셀)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View { pub id: usize, pub page: usize, pub x: i32, pub y: i32, pub w: i32 }

/// 문서 하나의 판서를 쪽마다 한 파일씩 두는 폴더
pub fn folder(id: usize) -> PathBuf { config::dir().join("notes").join(format!("{id:016x}")) }

/// 그 문서에 쓴 판서가 있는지. 다 지운 쪽만 남은 문서는 없는 것으로 친다. 읽지 못한 파일은 있는 것으로 본다
pub fn has_ink(id: usize) -> bool {
    fs::read_dir(folder(id)).is_ok_and(|files| files.flatten().any(|f| f.path().extension().is_some_and(|e| e == "json") && written(&f.path())))
}

/// 판서가 들어 있는 파일인지
pub fn written(path: &Path) -> bool {
    match fs::read_to_string(path) { Ok(s) => !s.contains(r#""shapes":[]"#), Err(e) => e.kind() != io::ErrorKind::NotFound }
}

impl View {
    fn path(self) -> PathBuf { folder(self.id).join(format!("{}.json", self.page)) }

    fn same_page(self, v: View) -> bool { (self.id, self.page) == (v.id, v.page) }

    /// 화면 좌표와 쪽 좌표(쪽의 폭을 1로 본 값) 사이를 바꾼다.
    fn map(self, s: &mut Shape, to_page: bool) {
        let (x, y, w) = (self.x as f32, self.y as f32, self.w as f32);
        for p in &mut s.pts { *p = if to_page { ((p.0 - x) / w, (p.1 - y) / w) } else { (p.0 * w + x, p.1 * w + y) }; }
        s.width = if to_page { s.width / w } else { (s.width * w).clamp(0.01, WIDEST) };
    }
}

// ───────────── 뷰어가 알리는 쪽 ─────────────

/// 뷰어 창에 붙이는 값의 이름
#[cfg(windows)]
const DOC: &str = "Inkboard.Doc.v1";
#[cfg(windows)]
const PAGE: &str = "Inkboard.Page.v2";
/// 보이는 쪽이 바뀌었다고 뷰어가 툴바 창에 보내는 메시지
pub const WM_PAGE: u32 = WM_APP + 7;

/// 뷰어가 지금 보여 주는 쪽과 그려진 크기를 알린다. 읽는 쪽이 반쯤 바뀐 값을 보지 않게 한 수에 담는다.
#[cfg(windows)]
pub unsafe fn publish(viewer: HWND, id: usize, page: u32, w: i32, h: i32) {
    let (doc, key) = (wide(DOC), wide(PAGE));
    let now = (page as usize + 1) << 32 | (w as usize & 0xffff) << 16 | h as usize & 0xffff;
    if GetPropW(viewer, doc.as_ptr()) as usize == id && GetPropW(viewer, key.as_ptr()) as usize == now { return; }
    SetPropW(viewer, doc.as_ptr(), id as _);
    SetPropW(viewer, key.as_ptr(), now as _);
    let board = FindWindowW(wide("InkboardToolbar").as_ptr(), null());
    if !board.is_null() { PostMessageW(board, WM_PAGE, 0, 0); }
}

/// 보여 줄 쪽이 없어졌을 때
#[cfg(windows)]
pub unsafe fn unpublish(viewer: HWND) { RemovePropW(viewer, wide(PAGE).as_ptr()); }

/// 판서 화면 가운데를 덮는 맨 앞 창이 PDF 뷰어면 그 쪽
#[cfg(windows)]
unsafe fn current(a: &App) -> Option<View> {
    if a.pages.disabled || FindWindowW(wide("InkboardPdf").as_ptr(), null()).is_null() { return None; }
    let m = a.monitors[a.mon_idx];
    let hwnd = front_window((m.left + m.right) / 2, (m.top + m.bottom) / 2)?;
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), 64);
    if String::from_utf16_lossy(&class[..n as usize]) != "InkboardPdf" { return None; }
    let (id, v) = (GetPropW(hwnd, wide(DOC).as_ptr()) as usize, GetPropW(hwnd, wide(PAGE).as_ptr()) as usize);
    let (page, w, h) = (v >> 32, (v >> 16 & 0xffff) as i32, (v & 0xffff) as i32);
    let mut r: RECT = std::mem::zeroed();
    if id == 0 || page == 0 || w == 0 || h == 0 || GetClientRect(hwnd, &mut r) == 0 { return None; }
    // 뷰어 창이 줄었는데 아직 다시 그리지 않았다. 곧 새 크기를 알려 오므로 그때까지 그대로 둔다
    if w > r.right || h > r.bottom { return a.pages.view.filter(|v| (v.id, v.page) == (id, page)); }
    let mut p = POINT { x: (r.right - w) / 2, y: (r.bottom - h) / 2 };
    if ClientToScreen(hwnd, &mut p) == 0 || p.x >= m.right || p.y >= m.bottom || p.x + w <= m.left || p.y + h <= m.top { return None; }
    Some(View { id, page, x: p.x - m.left, y: p.y - m.top, w })
}

/// 그 자리를 덮는 다른 프로그램의 맨 앞 창. 키보드가 다른 모니터에 가 있을 수 있어서 활성 창을 쓰지 않는다.
#[cfg(windows)]
unsafe fn front_window(x: i32, y: i32) -> Option<HWND> {
    let mut hwnd = GetTopWindow(null_mut());
    for _ in 0..1024 {
        if hwnd.is_null() { return None; }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if !ours(hwnd) && ex & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT) == 0 && PtInRect(&window_rect(hwnd), POINT { x, y }) != 0 && on_screen(hwnd) {
            return Some(hwnd);
        }
        hwnd = GetWindow(hwnd, GW_HWNDNEXT);
    }
    None
}

/// 판서 화면 가운데를 덮는 맨 앞 창이 PDF 뷰어면 그 쪽 (macOS: 뷰어가 파일로 알린 상태와 창 목록을 맞춰 본다)
#[cfg(target_os = "macos")]
unsafe fn current(a: &App) -> Option<View> {
    if a.pages.disabled { return None; }
    let list = pdf::published();
    if list.is_empty() { return None; }
    let m = a.monitors[a.mon_idx];
    let (pid, wid, b) = front_window_at(POINT { x: (m.left + m.right) / 2, y: (m.top + m.bottom) / 2 })?;
    let v = list.iter().find(|v| v.pid == pid && v.wid == wid)?;
    let s = scale();
    let (x, y) = (b.left + (v.x * s).round() as i32, b.top + (v.y * s).round() as i32);
    let (w, h) = ((v.w * s).round() as i32, (v.h * s).round() as i32);
    if w <= 0 || x >= m.right || y >= m.bottom || x + w <= m.left || y + h <= m.top { return None; }
    Some(View { id: v.id, page: v.page, x: x - m.left, y: y - m.top, w })
}

// ───────────── 뷰어가 파일마다 마지막으로 본 쪽 ─────────────

const SEEN: &str = "pdf_pages.txt";

pub fn last_page(path: &str) -> u32 {
    let list = config::read(SEEN).unwrap_or_default();
    let page = list.lines().filter_map(|l| l.rsplit_once('\t')).find(|(p, _)| p.eq_ignore_ascii_case(path));
    page.and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

/// 마지막으로 본 쪽을 적어 둔 파일들
pub fn seen_files() -> Vec<String> {
    config::read(SEEN).unwrap_or_default().lines().filter_map(|l| Some(l.rsplit_once('\t')?.0.into())).collect()
}

/// 최근 200개 파일만 남긴다.
pub fn save_last_page(path: &str, page: u32) -> bool {
    let _lock = config::lock(SEEN);
    let list = match fs::read_to_string(config::dir().join(SEEN)) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(_) => return false,
    };
    let mut lines: Vec<&str> = list.lines().filter(|l| l.rsplit_once('\t').is_some_and(|(p, _)| !p.eq_ignore_ascii_case(path))).collect();
    let new = format!("{path}\t{page}");
    lines.push(&new);
    config::save(SEEN, lines[lines.len().saturating_sub(200)..].join("\n"))
}

// ───────────── 쪽마다 판서 바꾸기 ─────────────

#[derive(Default)]
pub struct Pages {
    pub disabled: bool,
    pub view: Option<View>,
    /// PDF를 보는 동안 치워 둔 바탕 화면 판서와 되돌리기 기록, 보드
    desktop: Option<(Ink, Vec<Ink>, Vec<Ink>, Board)>,
    /// 보이는 쪽을 마지막으로 고친 시각. 잠시 뒤 저장한다
    pub dirty: Option<Instant>,
    /// 저장하지 못한 쪽. 다른 쪽으로 넘겨도 저장될 때까지 가지고 있는다
    unsaved: Vec<(View, Ink)>,
    /// 지금은 읽을 수 없는 쪽(문서, 쪽). 파일을 덮어쓰지 않게 다른 쪽으로 넘길 때까지 연동하지 않는다
    blocked: Option<(usize, usize)>,
    /// 마지막으로 저장해 본 시각
    tried: Option<Instant>,
    /// 저장하지 못했다고 알렸는지, 그 때문에 끝내기를 한 번 멈췄는지
    told: bool,
    stayed: bool,
    /// 사용자에게 알릴 말. 알림 창이 떠 있는 동안에도 쪽이 넘어가므로, 판서를 고치는 중에는 적어만 둔다
    notices: Vec<&'static str>,
    /// 시험에서 뷰어가 보여 주는 쪽
    #[cfg(test)]
    seen: Option<View>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    version: u32,
    shapes: Vec<Shape>,
    faces: Vec<String>,
    /// 일반 화면의 판서일 때만: 투명, 화이트보드, 다크보드
    #[serde(default, skip_serializing_if = "Option::is_none")]
    board: Option<u8>,
}
#[derive(serde::Deserialize)]
struct Version { version: u32 }

pub fn load(view: View) -> io::Result<Ink> {
    match read(&view.path(), view) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        other => Ok(other?.0),
    }
}

/// 판서 파일을 읽어 `view` 자리에 맞춘다. 보드의 종류도 함께 준다
pub fn read(path: &Path, view: View) -> io::Result<(Ink, Option<u8>)> {
    let bytes = config::patiently(|| fs::read(path))?;
    // 더 새로운 Inkboard가 쓴 파일은 내용의 모양이 달라 읽지 못할 수 있다. 손상된 것이 아니므로 버전부터 보고 그대로 둔다
    if serde_json::from_slice::<Version>(&bytes)?.version != 1 { return Err(io::ErrorKind::Unsupported.into()); }
    let mut saved: Saved = serde_json::from_slice(&bytes)?;
    // 글자의 둘째 점은 글자가 차지하는 크기라서 길게 쓰면 얼마든지 커진다. 읽은 뒤에 다시 잰다
    let far = |s: &Shape| s.pts.iter().take(if s.tool == Tool::Text { 1 } else { usize::MAX }).any(|(x, y)| x.abs() > 100. || y.abs() > 100.);
    if saved.shapes.iter().any(|s| s.pts.is_empty() || !s.width.is_finite() || s.width <= 0. || far(s)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for s in &mut saved.shapes { view.map(s, false); }
    text::restore(saved.shapes.iter_mut(), &saved.faces);
    Ok((saved.shapes.into_iter().map(Rc::new).collect(), saved.board))
}

/// 손상된 파일을 다른 이름으로 치워 두고 빈 쪽으로 시작한다. 지금 읽을 수 없을 뿐이거나 치우지 못하면 파일을 건드리지 않고 오류를 준다.
fn load_or_set_aside(view: View) -> io::Result<(Ink, bool)> {
    match load(view) {
        Err(e) if matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) => {
            let path = view.path();
            let aside = (1..).map(|n| path.with_extension(format!("damaged{n}.json"))).find(|p| !p.exists()).unwrap();
            config::patiently(|| fs::rename(&path, &aside))?;
            Ok((vec![], true))
        }
        other => Ok((other?, false)),
    }
}

pub fn store(path: &Path, view: View, ink: &Ink, board: Option<u8>) -> io::Result<()> {
    let shapes: Vec<Shape> = ink.iter().map(|s| { let mut s = (**s).clone(); view.map(&mut s, true); s }).collect();
    let faces = text::faces_in(shapes.iter());
    config::write(path, serde_json::to_vec(&Saved { version: 1, shapes, faces, board })?)
}

/// 고친 쪽 판서를 저장한다. 저장하지 못한 쪽이 남아 있으면 false
pub fn flush(a: &mut App) -> bool {
    let p = &mut a.pages;
    if let (Some(view), Some(_)) = (p.view, p.dirty.take()) {
        p.unsaved.retain(|(v, _)| !v.same_page(view));
        p.unsaved.push((view, a.shapes.clone()));
        p.stayed = false; // 끝내기를 멈춘 뒤에 더 썼으면 다시 묻는다
    }
    p.unsaved.retain(|(v, ink)| store(&v.path(), *v, ink, None).is_err());
    p.tried = Some(Instant::now());
    let ok = p.unsaved.is_empty();
    if ok { (p.told, p.stayed) = (false, false); }
    ok
}

/// 끝내도 되는지. 저장하지 못한 판서가 있으면 처음 한 번은 멈추고 알린다.
pub fn may_quit(a: &mut App) -> bool {
    if flush(a) || a.pages.stayed { return true; }
    (a.pages.told, a.pages.stayed) = (true, true);
    a.pages.notices.clear();
    warn(a.toolbar, "PDF 판서를 저장하지 못해 끝내지 않았습니다. 저장 공간을 확인하세요.\n저장하지 않고 끝내려면 종료를 한 번 더 누르세요.");
    false
}

/// 적어 둔 알림을 띄운다. 타이머에서만 부른다.
pub fn tell(a: &mut App) {
    for text in std::mem::take(&mut a.pages.notices) { warn(a.toolbar, text); }
}

/// `view` 자리에 놓을 그 쪽의 판서. 아직 저장하지 못한 것이 있으면 파일보다 새것이다
fn ink_of(a: &mut App, view: View) -> io::Result<Ink> {
    let Some((from, ink)) = a.pages.unsaved.iter().find(|(v, _)| v.same_page(view)) else {
        let (ink, damaged) = load_or_set_aside(view)?;
        if damaged { a.pages.notices.push("이 쪽에 저장된 판서가 손상되어 빈 쪽으로 시작합니다.\n손상된 파일은 지우지 않고 남겨 두었습니다."); }
        return Ok(ink);
    };
    let mut ink = ink.clone();
    remap(ink.iter_mut(), |s| { from.map(s, true); view.map(s, false); });
    Ok(ink)
}

// ───────────── 문서 전체 지우기 ─────────────

/// 지금 보는 PDF의 모든 쪽에 쓴 판서를 지운다. 되돌릴 수 없어서 한 번 묻는다.
pub unsafe fn clear_document(a: &mut App) {
    a.ready();
    let Some(View { id, .. }) = a.pages.view else { return };
    flush(a);
    let written = fs::read_dir(folder(id)).is_ok_and(|mut files| files.next().is_some()) || a.pages.unsaved.iter().any(|(v, _)| v.id == id);
    if !written || !ask(a.toolbar, "이 PDF의 모든 쪽 판서를 지울까요?\n최근 판서 재생 기록도 함께 지웁니다. 지우면 되돌릴 수 없습니다.", ["취소", "모두 지우기"], true) { return; }
    if wipe(a, id).is_err() { warn(a.toolbar, "판서 파일을 모두 지우지는 못했습니다. 잠시 뒤 다시 시도하세요."); }
}

/// 그 문서의 판서를 화면과 메모리, 파일에서 모두 지운다.
fn wipe(a: &mut App, id: usize) -> io::Result<()> {
    let shown = |a: &App| a.pages.view.is_some_and(|v| v.id == id);
    // 묻는 동안 더 썼거나 쪽을 넘겼을 수 있다. 다른 문서로 넘어갔으면 거기서 쓰던 것을 건드리지 않는다
    if shown(a) { a.ready(); }
    if shown(a) {
        a.picked.clear();
        a.tape.cancel_playback();
        (a.shapes, a.undo, a.redo, a.pages.dirty) = (vec![], vec![], vec![], None);
        if a.lesson.gif { a.tape.start(&a.shapes); }
        a.redraw_all();
        a.refresh_toolbar();
    }
    a.pages.unsaved.retain(|(v, _)| v.id != id);
    tape::forget(); // 최근 재생 기록에 이 PDF의 판서가 들어 있을 수 있다
    flush(a);
    match config::patiently(|| fs::remove_dir_all(folder(id))) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// 화면 좌표가 모두 `k`배가 됐을 때 판서도 그만큼 키운다. macOS는 가장 촘촘한 화면의 배율로 좌표를 재므로, 그 화면이 빠지면 달라진다
#[cfg(any(target_os = "macos", test))]
pub fn rescale(a: &mut App, k: f32) {
    let grow = |s: &mut Shape| {
        for p in &mut s.pts { *p = (p.0 * k, p.1 * k); }
        s.width *= k;
    };
    a.remap(grow);
    if let Some((ink, undo, redo, _)) = &mut a.pages.desktop {
        remap(ink.iter_mut().chain(undo.iter_mut().chain(redo).flatten()), grow);
    }
    if let Some(v) = &mut a.pages.view {
        for n in [&mut v.x, &mut v.y, &mut v.w] { *n = (*n as f32 * k).round() as i32; }
    }
}

#[cfg(test)]
unsafe fn seen(a: &App) -> Option<View> { if a.pages.disabled { current(a) } else { a.pages.seen } }
#[cfg(not(test))]
unsafe fn seen(a: &App) -> Option<View> { current(a) }

/// 쓴 지 잠시 지난 판서를 저장한다. 쪽은 바꾸지 않으므로 시계나 영역 선택이 화면을 덮고 있어도 부른다.
pub fn autosave(a: &mut App) {
    let old = |t: Option<Instant>, ms| t.is_some_and(|t| t.elapsed().as_millis() > ms);
    if !a.drawing && (old(a.pages.dirty, 350) || !a.pages.unsaved.is_empty() && old(a.pages.tried, 3000)) { flush(a); }
}

/// 화면에 보이는 쪽이 바뀌었으면 그 쪽의 판서로 바꾼다. 쪽을 벗어나면 바탕 화면 판서로 돌아온다.
pub unsafe fn sync(a: &mut App) {
    if a.drawing { return; }
    let (now, mut next) = (a.pages.view, seen(a));
    if a.pages.blocked != next.map(|v| (v.id, v.page)) { a.pages.blocked = None; }
    if a.pages.blocked.is_some() { next = None; }
    if now != next { text::commit_text(a); }
    match (now, next) {
        _ if now == next => autosave(a),
        (Some(from), Some(to)) if from.same_page(to) => {
            // 뷰어의 자리나 크기만 바뀌었다. 되돌리기 기록과 녹화를 이어 간다
            a.tape.cancel_playback();
            a.remap(|s| { from.map(s, true); to.map(s, false); });
            a.pages.view = next;
            a.redraw_all();
        }
        _ => {
            flush(a);
            match next.map_or(Ok(vec![]), |v| ink_of(a, v)) {
                Ok(ink) => switch(a, next, ink),
                Err(_) => {
                    a.pages.blocked = next.map(|v| (v.id, v.page));
                    if now.is_some() { switch(a, None, vec![]); }
                    a.pages.notices.push("이 쪽의 판서 파일을 읽지 못했습니다. 파일을 보호하려고 이 쪽에서는 PDF 판서를 저장하지 않습니다.\n다른 쪽으로 넘겼다가 돌아오면 다시 읽습니다.");
                }
            }
        }
    }
    if !a.pages.unsaved.is_empty() && !std::mem::replace(&mut a.pages.told, true) {
        a.pages.notices.push("PDF 판서를 저장할 수 없습니다. 저장 공간을 확인하세요.\n판서는 그대로 가지고 있다가 저장할 수 있게 되면 저장합니다.");
    }
}

fn switch(a: &mut App, next: Option<View>, ink: Ink) {
    a.picked.clear();
    a.tape.cancel_playback();
    if a.pages.view.is_none() {
        desk::save(a);
        a.pages.desktop = Some((std::mem::take(&mut a.shapes), std::mem::take(&mut a.undo), std::mem::take(&mut a.redo), a.board));
    }
    (a.shapes, a.undo, a.redo, a.board) = match next {
        Some(_) => (ink, vec![], vec![], Board::Transparent),
        None => a.pages.desktop.take().unwrap_or((vec![], vec![], vec![], a.board)),
    };
    a.pages.view = next;
    if a.lesson.gif { a.tape.start(&a.shapes); }
    a.redraw_all();
    a.refresh_toolbar();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(x: f32, y: f32) -> Shape {
        Shape { tool: Tool::Pen, width: 4., pts: vec![(x, y), (x + 30., y + 10.)], text: String::new(), font: 0, rich: false, color: [0, 90, 200] }
    }

    #[test]
    fn fit_page() {
        let v = View { id: 1, page: 3, x: 100, y: 20, w: 500 };
        let mut s = Shape { pts: vec![(350., 145.)], ..pen(0., 0.) };
        v.map(&mut s, true);
        View { x: -50, y: 0, w: 1000, ..v }.map(&mut s, false);
        assert_eq!(s.pts, vec![(450., 250.)]);
        assert_eq!(s.width, 8.);
        assert_ne!(v.path(), View { page: 4, ..v }.path());
    }

    #[test]
    fn last_page_of_each_file() {
        config::remove(SEEN);
        for i in 0..205 { assert!(save_last_page(&format!("C:\\강의\\{i}.pdf"), i)); }
        assert!(save_last_page("c:\\강의\\204.PDF", 7));
        assert_eq!((last_page("C:\\강의\\204.pdf"), last_page("C:\\강의\\100.pdf"), last_page("C:\\강의\\1.pdf")), (7, 100, 0));
        let start = std::sync::Barrier::new(16);
        std::thread::scope(|s| {
            for i in 1..=16 {
                let start = &start;
                s.spawn(move || {
                    start.wait();
                    assert!(save_last_page(&format!("동시{i}.pdf"), i));
                });
            }
        });
        for i in 1..=16 { assert_eq!(last_page(&format!("동시{i}.pdf")), i); }
        assert_eq!(last_page("C:\\강의\\204.pdf"), 7);
        let tmp = config::dir().join(format!("{SEEN}.tmp"));
        fs::create_dir(&tmp).unwrap();
        assert!(!save_last_page("동시1.pdf", 99));
        fs::remove_dir(tmp).unwrap();
        assert_eq!(last_page("동시1.pdf"), 1);
        config::remove(SEEN);
    }

    /// 쪽마다 다른 파일을 쓰는 문서. 끝나면 지운다
    struct Doc(usize);
    impl Doc {
        fn page(&self, page: usize) -> View { View { id: self.0, page, x: 20, y: 10, w: 200 } }
        fn dir(&self) -> PathBuf { self.page(1).path().parent().unwrap().into() }
        fn board(&self) -> Box<App> {
            let _ = fs::remove_dir_all(self.dir());
            let mut a = App::for_test(400, 300);
            a.pages.disabled = false;
            a
        }
    }
    impl Drop for Doc { fn drop(&mut self) { let _ = fs::remove_dir_all(self.dir()); } }

    fn show(a: &mut App, view: Option<View>) {
        a.pages.seen = view;
        unsafe { sync(a); }
        assert!(a.pages.view == view || a.drawing);
        a.assert_screen();
    }
    fn at(a: &App) -> Vec<(f32, f32)> { a.shapes.iter().map(|s| s.pts[0]).collect() }

    #[test]
    fn each_page_keeps_its_own_ink() {
        let doc = Doc(0xabc1);
        let mut a = doc.board();
        a.add_shape(pen(10., 10.));
        a.set_board(Board::White);
        show(&mut a, Some(doc.page(1)));
        assert!(a.shapes.is_empty() && a.undo.is_empty() && a.board == Board::Transparent);
        a.add_shape(pen(60., 60.));
        let mut text = Shape { tool: Tool::Text, width: 20., pts: vec![(80., 90.)], text: "메모".into(), ..pen(0., 0.) };
        text::fit(&mut text);
        a.add_shape(text);
        show(&mut a, Some(doc.page(2)));
        assert!(a.shapes.is_empty());
        // 창 크기가 바뀌어도 같은 자리에 같은 비율로
        show(&mut a, Some(View { x: 0, y: 0, w: 400, ..doc.page(1) }));
        assert_eq!((a.shapes.len(), a.shapes[0].width), (2, 8.));
        assert!((a.shapes[0].pts[0].0 - 80.).abs() < 0.01 && (a.shapes[0].pts[0].1 - 100.).abs() < 0.01);
        show(&mut a, None);
        assert!(a.shapes.len() == 1 && a.undo.len() == 1 && a.board == Board::White);
        fs::write(doc.page(1).path(), "{").unwrap();
        assert!(load(doc.page(1)).is_err() && load(doc.page(2)).is_ok());
    }

    /// 손상된 쪽 하나 때문에 다른 쪽의 저장이 멈추지 않는다
    #[test]
    fn a_damaged_page_does_not_stop_the_others() {
        let doc = Doc(0xabc8);
        let mut a = doc.board();
        let name = |s: &str| doc.dir().join(s);
        fs::create_dir_all(doc.dir()).unwrap();
        for (page, text) in [(1, "{"), (2, ""), (3, r#"{"version":1,"shapes":7,"faces":[]}"#)] {
            fs::write(name(&format!("{page}.json")), text).unwrap();
            show(&mut a, Some(doc.page(page)));
            assert!(a.shapes.is_empty() && !a.pages.disabled && std::mem::take(&mut a.pages.notices).len() == 1);
            a.add_shape(pen(60., 60.));
            assert!(flush(&mut a) && load(doc.page(page)).unwrap().len() == 1);
            assert_eq!(fs::read_to_string(name(&format!("{page}.damaged1.json"))).unwrap(), text);
        }
        // 같은 쪽이 또 손상돼도 앞서 치워 둔 파일을 덮지 않는다
        fs::write(name("1.json"), "[").unwrap();
        show(&mut a, Some(doc.page(1)));
        assert_eq!(["1.damaged1.json", "1.damaged2.json"].map(|n| fs::read_to_string(name(n)).unwrap()), ["{", "["]);
    }

    /// 새 버전의 파일이나 지금 읽을 수 없는 파일은 건드리지 않고, 그 쪽에서만 연동하지 않는다
    #[test]
    fn an_unreadable_page_is_left_alone() {
        let doc = Doc(0xabc9);
        let mut a = doc.board();
        a.add_shape(pen(10., 10.));
        fs::create_dir_all(doc.dir()).unwrap();
        let newer = r#"{"version":2,"shapes":[{"tool":"Star"}]}"#;
        fs::write(doc.page(1).path(), newer).unwrap();
        a.pages.seen = Some(doc.page(1));
        for _ in 0..3 { unsafe { sync(&mut a); } }
        assert!(a.pages.view.is_none() && !a.pages.disabled && a.pages.notices.len() == 1, "한 번만 알린다");
        a.add_shape(pen(20., 20.));
        show(&mut a, Some(doc.page(2)));
        assert!(a.shapes.is_empty());
        a.add_shape(pen(60., 60.));
        assert!(flush(&mut a) && load(doc.page(2)).unwrap().len() == 1);
        assert_eq!(fs::read_to_string(doc.page(1).path()).unwrap(), newer);
        // 읽을 수 있게 되면 돌아왔을 때 다시 이어진다
        fs::remove_file(doc.page(1).path()).unwrap();
        show(&mut a, Some(doc.page(1)));
        show(&mut a, None);
        assert_eq!(at(&a), [(10., 10.), (20., 20.)]);
    }

    /// 쪽 폭의 100배가 넘는 긴 글도 다시 열 수 있다
    #[test]
    fn very_long_text_can_be_read_again() {
        let doc = Doc(0xabca);
        let mut a = doc.board();
        show(&mut a, Some(doc.page(1)));
        let mut s = Shape { tool: Tool::Text, width: 40., pts: vec![(30., 30.)], text: "가".repeat(1500), ..pen(0., 0.) };
        text::fit(&mut s);
        assert!(s.pts[1].0 > 100. * 200.);
        a.shapes.push(Rc::new(s));
        a.pages.dirty = Some(Instant::now());
        assert!(flush(&mut a) && load(doc.page(1)).unwrap()[0].text.chars().count() == 1500);
    }

    /// 펜을 누른 채 쪽을 넘기고 전체 삭제나 되돌리기를 해도 앞 쪽의 판서는 남는다
    #[test]
    fn commands_after_a_page_turn_use_the_new_page() {
        let doc = Doc(0xabc2);
        let mut a = doc.board();
        for command in [App::clear_all, App::do_undo] {
            show(&mut a, Some(doc.page(1)));
            let ink = a.shapes.len();
            a.add_shape(pen(60., 60.));
            unsafe { overlay::begin(&mut a, (30., 200.), true); }
            for x in 30..90 { unsafe { overlay::track(&mut a, (x as f32, 200.)); } }
            a.present_partial();
            show(&mut a, Some(doc.page(2)));
            assert!(a.drawing);
            command(&mut a);
            assert!(!a.drawing && a.shapes.is_empty() && a.pages.view == a.pages.seen);
            show(&mut a, Some(doc.page(1)));
            assert_eq!(a.shapes.len(), ink + 2);
        }
    }

    /// 뷰어 창의 자리나 크기만 바뀌면 되돌리기 기록과 녹화가 이어진다
    #[test]
    fn resizing_the_viewer_keeps_the_history() {
        let doc = Doc(0xabc3);
        let mut a = doc.board();
        a.lesson.gif = true;
        a.tape.start(&[]);
        show(&mut a, Some(doc.page(1)));
        for y in [30., 60., 90.] { a.add_shape(pen(40., y)); a.present_partial(); }
        a.do_undo();
        let times = |a: &mut App| a.tape.checkpoint(&a.shapes.clone()).0.iter().map(|e| (e.ms, e.insert.len())).collect::<Vec<_>>();
        let before = times(&mut a);
        show(&mut a, Some(View { x: 0, y: 0, w: 400, ..doc.page(1) }));
        assert_eq!((at(&a), a.shapes[0].width, a.undo.len(), a.redo.len()), (vec![(40., 40.), (40., 100.)], 8., 2, 1));
        assert_eq!(times(&mut a), before);
        // 되돌리기 기록과 지금 판서가 같은 도형을 나눠 가져야 바뀐 부분만 다시 그린다
        assert!(Rc::ptr_eq(&a.shapes[0], &a.undo[1][0]));
        a.do_redo();
        assert_eq!(at(&a), [(40., 40.), (40., 100.), (40., 160.)]);
        a.assert_screen();
        for _ in 0..3 { a.do_undo(); a.assert_screen(); }
        assert!(a.shapes.is_empty());
        for _ in 0..3 { a.do_redo(); }
        show(&mut a, Some(doc.page(1)));
        assert_eq!(at(&a), [(40., 30.), (40., 60.), (40., 90.)]);
        // 아주 크게 늘렸다가 돌아와도 굵기와 글자 크기가 그대로다
        a.add_shape(Shape { width: 96., ..pen(40., 20.) });
        show(&mut a, Some(View { x: 0, y: 0, w: 1600, ..doc.page(1) }));
        assert_eq!(a.shapes[3].width, 768.);
        show(&mut a, Some(doc.page(1)));
        assert_eq!(a.shapes[3].width, 96.);
    }

    #[test]
    fn clearing_a_document_leaves_the_others() {
        let (doc, other) = (Doc(0xabc6), Doc(0xabc7));
        let mut a = doc.board();
        a.add_shape(pen(10., 10.));
        for d in [&doc, &other] {
            for page in 1..=3 {
                show(&mut a, Some(d.page(page)));
                a.add_shape(pen(60., 60.));
            }
        }
        // 저장하지 못한 쪽도 함께 지운다
        fs::create_dir_all(doc.page(2).path().with_extension("json.tmp")).unwrap();
        show(&mut a, Some(doc.page(2)));
        a.add_shape(pen(80., 80.));
        a.do_undo();
        a.add_shape(pen(90., 90.));
        assert!(!flush(&mut a) && a.pages.unsaved.len() == 1);
        a.lesson.gif = true;
        a.tape.start(&a.shapes);
        unsafe { clear_document(&mut a); }
        assert!(a.shapes.is_empty() && a.undo.is_empty() && a.redo.is_empty() && a.pages.unsaved.is_empty() && !doc.dir().exists());
        assert!(a.tape.checkpoint(&[]).0.iter().all(|e| e.insert.is_empty()));
        a.assert_screen();
        for page in 1..=3 { assert_eq!(load(other.page(page)).unwrap().len(), 1); }
        // 지운 뒤에 쓴 것은 새로 저장되고, 앞서 쓴 것이 되살아나지 않는다
        a.add_shape(pen(70., 70.));
        for page in [1, 3] { show(&mut a, Some(doc.page(page))); assert!(a.shapes.is_empty()); }
        show(&mut a, Some(doc.page(2)));
        assert_eq!(at(&a), [(70., 70.)]);
        // 보이는 쪽을 먼저 지웠어도 되돌리기 기록까지 지운다
        a.clear_all();
        unsafe { clear_document(&mut a); }
        assert!(a.undo.is_empty() && !doc.dir().exists());
        a.add_shape(pen(70., 70.));

        // 묻는 동안 다른 문서로 넘어갔으면 거기서 긋던 획과 판서는 그대로 두고 물어본 문서만 지운다
        show(&mut a, Some(other.page(1)));
        a.add_shape(pen(50., 50.));
        a.drawing = true;
        assert!(wipe(&mut a, doc.0).is_ok() && !doc.dir().exists() && std::mem::take(&mut a.drawing));
        assert_eq!((at(&a), a.undo.len()), (vec![(60., 60.), (50., 50.)], 1));
        show(&mut a, None);
        assert_eq!((at(&a), load(other.page(1)).unwrap().len()), (vec![(10., 10.)], 2));
    }

    #[test]
    fn rescaling_moves_all_ink() {
        let doc = Doc(0xabc5);
        let mut a = doc.board();
        a.add_shape(pen(40., 60.));
        a.do_undo();
        a.do_redo();
        show(&mut a, Some(doc.page(1)));
        a.add_shape(pen(80., 20.));
        rescale(&mut a, 0.5);
        assert_eq!((at(&a), a.pages.view), (vec![(40., 10.)], Some(View { x: 10, y: 5, w: 100, ..doc.page(1) })));
        a.redraw_all();
        show(&mut a, None);
        assert_eq!((at(&a), a.shapes[0].width), (vec![(20., 30.)], 2.));
        a.do_undo();
        a.do_redo();
        assert_eq!(at(&a), [(20., 30.)]);
        assert_eq!(load(doc.page(1)).unwrap()[0].pts[0], (80., 20.));
    }

    /// 저장할 수 없는 동안에도 쪽마다 따로 가지고 있다가, 저장할 수 있게 되면 제자리에 저장한다
    #[test]
    fn unsaved_pages_do_not_mix() {
        let doc = Doc(0xabc4);
        let mut a = doc.board();
        let blocks = [1, 2].map(|n| doc.page(n).path().with_extension("json.tmp"));
        for b in &blocks { fs::create_dir_all(b).unwrap(); } // 임시 파일을 만들 수 없게 막는다
        show(&mut a, Some(doc.page(1)));
        a.add_shape(pen(60., 60.));
        show(&mut a, Some(doc.page(2)));
        assert!(a.shapes.is_empty() && a.pages.notices.len() == 1);
        a.add_shape(pen(80., 80.));
        show(&mut a, Some(View { x: 0, y: 0, w: 400, ..doc.page(1) }));
        assert_eq!(at(&a), [(80., 100.)]);
        a.add_shape(pen(0., 0.));
        show(&mut a, None);
        assert!(!may_quit(&mut a) && may_quit(&mut a), "처음에는 멈추고, 다시 누르면 끝낸다");
        show(&mut a, Some(doc.page(2)));
        a.add_shape(pen(90., 90.));
        assert!(!may_quit(&mut a) && may_quit(&mut a) && a.pages.notices.is_empty(), "그 뒤에 더 썼으면 다시 멈춘다");
        for b in &blocks { fs::remove_dir(b).unwrap(); }
        assert!(flush(&mut a) && a.pages.unsaved.is_empty() && !a.pages.stayed);
        let saved = |page| load(doc.page(page)).unwrap().iter().map(|s| s.pts[0]).collect::<Vec<_>>();
        assert_eq!((saved(1), saved(2)), (vec![(60., 60.), (20., 10.)], vec![(80., 80.), (90., 90.)]));
    }
}
