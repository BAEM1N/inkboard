//! The viewer publishes only the document ID and rendered page geometry.
//! Never accept a filesystem path from another process.
use crate::*;
use std::{fs, io, path::PathBuf, rc::Rc, time::Instant};
type Ink = Vec<Rc<Shape>>;
const DOC: &str = "Inkboard.Doc.v1";
const PAGE: &str = "Inkboard.Page";
const WIDTH: &str = "Inkboard.Width";
const HEIGHT: &str = "Inkboard.Height";

pub fn document(path: &str) -> usize {
    // Stable FNV-1a across app upgrades. A moved file gets its own notes.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    path.to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf29ce484222325u64, |n, b| {
            (n ^ b as u64).wrapping_mul(1099511628211)
        }) as usize
        | 1
}
pub unsafe fn publish(hwnd: HWND, id: usize, page: u32, w: i32, h: i32) {
    RemovePropW(hwnd, wide(PAGE).as_ptr());
    if w > 0 && h > 0 {
        for (key, val) in [
            (DOC, id),
            (WIDTH, w as usize),
            (HEIGHT, h as usize),
            (PAGE, page as usize + 1),
        ] {
            SetPropW(hwnd, wide(key).as_ptr(), val as _);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    id: usize,
    page: usize,
    x: i32,
    y: i32,
    w: i32,
}
impl View {
    fn path(self) -> PathBuf {
        config_path()
            .with_file_name("notes")
            .join(format!("{:016x}", self.id))
            .join(format!("{}.json", self.page))
    }
    fn map(self, s: &mut Shape, to_page: bool) {
        let (x, y, w) = (self.x as f32, self.y as f32, self.w as f32);
        for p in &mut s.pts {
            *p = if to_page {
                ((p.0 - x) / w, (p.1 - y) / w)
            } else {
                (p.0 * w + x, p.1 * w + y)
            };
        }
        if to_page {
            s.width /= w;
        } else {
            s.width = (s.width * w).clamp(0.25, 512.);
        }
    }
}
/// 판서 모니터 가운데를 덮는 맨 앞 창이 PDF 뷰어면 그 쪽 위치 (macOS: 뷰어가 알린 상태 + 창 목록)
#[cfg(target_os = "macos")]
unsafe fn current(a: &App) -> Option<View> {
    if a.pages.disabled { return None; }
    let list = pdf::published();
    if list.is_empty() { return None; }
    let m = a.monitors[a.mon_idx];
    let centre = POINT { x: m.left + (m.right - m.left) / 2, y: m.top + (m.bottom - m.top) / 2 };
    let (pid, wid, b) = front_window_at(centre)?;
    let v = list.iter().find(|v| v.pid == pid && v.wid == wid)?;
    let s = scale();
    let (x, y) = (b.left + (v.x * s).round() as i32, b.top + (v.y * s).round() as i32);
    let (w, h) = ((v.w * s).round() as i32, (v.h * s).round() as i32);
    if w <= 0 || x >= m.right || y >= m.bottom || x + w <= m.left || y + h <= m.top { return None; }
    Some(View { id: v.id, page: v.page, x: x - m.left, y: y - m.top, w })
}

// ── PDF 뷰어가 파일마다 마지막으로 본 쪽 (두 플랫폼 공통) ──
fn pos_file() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Inkboard").join("pdf_pages.txt")
}
#[allow(dead_code)]
pub fn pdf_pos_load(path: &str) -> u32 {
    fs::read_to_string(pos_file()).ok()
        .and_then(|s| s.lines().find_map(|l| {
            let (p, n) = l.rsplit_once('\t')?;
            if p.eq_ignore_ascii_case(path) { n.parse().ok() } else { None }
        }))
        .unwrap_or(0)
}
#[allow(dead_code)]
pub fn pdf_pos_save(path: &str, page: u32) {
    if path.is_empty() { return; }
    let f = pos_file();
    let mut lines: Vec<String> = fs::read_to_string(&f).unwrap_or_default().lines()
        .filter(|l| l.rsplit_once('\t').map_or(false, |(p, _)| !p.eq_ignore_ascii_case(path)))
        .map(String::from).collect();
    lines.push(format!("{path}\t{page}"));
    let start = lines.len().saturating_sub(200); // 최근 200개 파일만
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    let _ = fs::write(f, lines[start..].join("\n"));
}
#[cfg(windows)]
unsafe fn current(a: &App) -> Option<View> {
    if a.pages.disabled || FindWindowW(windows_sys::core::w!("InkboardPdf"), null()).is_null() {
        return None;
    }
    // Keyboard focus may be on another monitor. Resolve the frontmost
    // application covering this monitor's centre, skipping Inkboard layers.
    let m = a.monitors[a.mon_idx];
    let centre = POINT {
        x: m.left + (m.right - m.left) / 2,
        y: m.top + (m.bottom - m.top) / 2,
    };
    let mut hwnd = GetTopWindow(null_mut());
    for _ in 0..1024 {
        if hwnd.is_null() {
            return None;
        }
        if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let mut rect: RECT = std::mem::zeroed();
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if pid != std::process::id()
                && ex & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT) == 0
                && GetWindowRect(hwnd, &mut rect) != 0
                && PtInRect(&rect, centre) != 0
            {
                break;
            }
        }
        hwnd = GetWindow(hwnd, GW_HWNDNEXT);
    }
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), 64);
    if String::from_utf16_lossy(&class[..n as usize]) != "InkboardPdf" || IsIconic(hwnd) != 0 {
        return None;
    }
    let prop = |key: &str| GetPropW(hwnd, wide(key).as_ptr()) as usize;
    let (id, page, w, h) = (
        prop(DOC),
        prop(PAGE),
        prop(WIDTH) as i32,
        prop(HEIGHT) as i32,
    );
    if id == 0 || page == 0 || w <= 0 || h <= 0 || page != prop(PAGE) {
        return None;
    }
    let mut r: RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut r) == 0 || w > r.right || h > r.bottom {
        return None;
    }
    let mut p = POINT {
        x: (r.right - w) / 2,
        y: (r.bottom - h) / 2,
    };
    if ClientToScreen(hwnd, &mut p) == 0 {
        return None;
    }
    if p.x >= m.right || p.y >= m.bottom || p.x + w <= m.left || p.y + h <= m.top {
        return None;
    }
    Some(View {
        id,
        page,
        x: p.x - m.left,
        y: p.y - m.top,
        w,
    })
}

#[derive(Default)]
pub struct Pages {
    pub disabled: bool,
    pub view: Option<View>,
    desktop: Option<(Ink, Vec<Ink>, Vec<Ink>, Board)>,
    pub dirty: Option<Instant>,
    failed: bool,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    version: u32,
    shapes: Vec<Shape>,
    faces: Vec<String>,
}
pub fn write(path: &std::path::Path, data: &impl serde::Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec(data)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}
fn load(view: View) -> io::Result<Ink> {
    let bytes = match fs::read(view.path()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        other => other?,
    };
    let saved: Saved = serde_json::from_slice(&bytes)?;
    if saved.version != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut ink = vec![];
    for mut s in saved.shapes {
        if s.pts.is_empty()
            || !s.width.is_finite()
            || s.width <= 0.
            || s.pts.iter().any(|(x, y)| x.abs() > 100. || y.abs() > 100.)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        view.map(&mut s, false);
        if s.tool == Tool::Text {
            s.font = text::restore_face(saved.faces.get(s.font).map(String::as_str).unwrap_or(""));
        }
        ink.push(Rc::new(s));
    }
    Ok(ink)
}
pub fn flush(a: &mut App) -> bool {
    let Some(view) = a.pages.view else {
        return true;
    };
    if a.pages.dirty.is_none() {
        return true;
    }
    let shapes = a
        .shapes
        .iter()
        .map(|s| {
            let mut shape = (**s).clone();
            view.map(&mut shape, true);
            shape
        })
        .collect();
    let saved = Saved {
        version: 1,
        shapes,
        faces: text::faces(),
    };
    if write(&view.path(), &saved).is_err() {
        if !a.pages.failed {
            a.pages.failed = true;
            unsafe {
                MessageBoxW(a.toolbar,wide("PDF 판서를 저장할 수 없습니다. 저장 공간을 확인하세요. 기존 판서를 유지합니다.").as_ptr(),wide("Inkboard").as_ptr(),MB_ICONWARNING);
            }
        }
        a.pages.dirty = Some(Instant::now());
        return false;
    }
    a.pages.dirty = None;
    a.pages.failed = false;
    true
}
pub unsafe fn sync(a: &mut App) {
    if a.drawing {
        return;
    }
    let next = current(a);
    if a.pages.view == next {
        if a.pages.dirty.is_some_and(|t| t.elapsed().as_millis() > 350) {
            flush(a);
        }
        return;
    }
    text::commit_text(a);
    if !flush(a) {
        return;
    }
    let mut incoming = vec![];
    if let Some(view) = next {
        match load(view) {
            Ok(s) => incoming = s,
            Err(_) => {
                a.pages.disabled = true;
                MessageBoxW(
                    a.toolbar,
                    wide("저장된 판서를 읽지 못했습니다. 파일 보호를 위해 PDF 연동을 껐습니다.")
                        .as_ptr(),
                    wide("Inkboard").as_ptr(),
                    MB_ICONWARNING,
                );
                return;
            }
        }
    }
    select::clear();
    a.tape.cancel_playback();
    if a.pages.view.is_none() {
        a.pages.desktop = Some((
            std::mem::take(&mut a.shapes),
            std::mem::take(&mut a.undo),
            std::mem::take(&mut a.redo),
            a.board,
        ));
    }
    if next.is_some() {
        a.shapes = incoming;
        a.undo.clear();
        a.redo.clear();
        a.board = Board::Transparent;
    } else if let Some((s, u, r, b)) = a.pages.desktop.take() {
        a.shapes = s;
        a.undo = u;
        a.redo = r;
        a.board = b;
    }
    a.pages.view = next;
    if a.lesson.gif { a.tape.start(&a.shapes); }
    a.redraw_all();
    a.refresh_toolbar();
    if a.fly == Some(Fly::More) {
        render_flyout();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_page() {
        let v = View {
            id: 1,
            page: 3,
            x: 100,
            y: 20,
            w: 500,
        };
        let mut s = Shape {
            tool: Tool::Pen,
            width: 4.,
            pts: vec![(350., 145.)],
            text: String::new(),
            font: 0,
            color: [0; 3],
        };
        v.map(&mut s, true);
        View {
            x: -50,
            y: 0,
            w: 1000,
            ..v
        }
        .map(&mut s, false);
        assert_eq!(s.pts, vec![(450., 250.)]);
        assert_eq!(s.width, 8.);
        assert_ne!(v.path(), View { page: 4, ..v }.path());
    }
}
