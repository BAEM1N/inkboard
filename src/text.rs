//! 글자 도구: 입력 상자(EDIT)에 쓴 글을 글꼴 파일의 외곽선으로 그린다. 기본 글꼴은 Monoplex KR (OFL).
use crate::*;
use std::{
    borrow::Cow,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
};
use skrifa::{
    instance::{Location, Size},
    outline::{DrawSettings, OutlinePen},
    FontRef, GlyphId, MetadataProvider,
};

static MONOPLEX: &[u8] = include_bytes!("../assets/fonts/MonoplexKR-Regular.ttf");
pub const DEFAULT_FACE: &str = "Monoplex KR";
/// 굵기 단계별 글자 크기(px, 100% 배율 기준)
pub const TEXT_SIZES: [f32; 5] = [16.0, 20.0, 28.0, 36.0, 48.0];
/// 고른 글꼴: 이름|파일|파일 안의 순서
const FILE: &str = "font.txt";
pub const WM_COMMIT: u32 = WM_APP + 1;

// ───────────── 글꼴 ─────────────

/// 글꼴 파일. 글자 모양은 그릴 때 필요한 것만 꺼낸다. 한글 글꼴을 통째로 풀어 두면 느리고 메모리도 많이 든다
pub struct FontFile { bytes: Cow<'static, [u8]>, index: u32 }
pub type Font = Arc<FontFile>;

impl FontFile {
    /// 같은 글꼴인지 가리는 값. 읽은 글꼴은 끝날 때까지 버리지 않는다
    pub fn id(&self) -> (usize, u32) { (self.bytes.as_ptr() as usize, self.index) }

    fn new(bytes: impl Into<Cow<'static, [u8]>>, index: u32) -> Option<Self> {
        let f = Self { bytes: bytes.into(), index };
        FontRef::from_index(&f.bytes, index).is_ok().then_some(f)
    }

    fn read(path: &Path, index: u32) -> Option<Self> { Self::new(std::fs::read(path).ok()?, index) }

    fn korean_name(&self) -> Option<String> {
        let font = FontRef::from_index(&self.bytes, self.index).ok()?;
        let names = font.localized_strings(skrifa::string::StringId::FAMILY_NAME);
        names.into_iter().find(|n| n.language().is_some_and(|l| l.starts_with("ko"))).map(|n| n.to_string())
    }

    fn face(&self) -> Face<'_> {
        let font = FontRef::from_index(&self.bytes, self.index).expect("읽을 때 확인한 글꼴");
        // 굵기를 바꿀 수 있는 글꼴은 가장 가는 모양이 처음 값인 경우가 많다
        let at = font.axes().location([("wght", 400.0)]);
        Face { font, at }
    }
}

/// 읽은 글꼴 하나와 굵기
pub struct Face<'a> { font: FontRef<'a>, at: Location }

impl Face<'_> {
    fn glyph(&self, c: char) -> Option<GlyphId> { self.font.charmap().map(c).filter(|id| id.to_u32() != 0) }

    /// 글꼴 좌표에서 글자 크기 1에 해당하는 길이
    fn em(&self) -> f32 { self.font.metrics(Size::unscaled(), &self.at).units_per_em.max(1) as f32 }

    fn advance(&self, id: GlyphId) -> f32 { self.font.glyph_metrics(Size::unscaled(), &self.at).advance_width(id).unwrap_or(0.0) }

    fn outline(&self, id: GlyphId, pen: &mut Pen) {
        // 망가진 글자는 비워 둔다
        if let Some(g) = self.font.outline_glyphs().get(id) { let _ = g.draw(DrawSettings::unhinted(Size::unscaled(), &self.at), pen); }
    }
}

pub static MAIN: FontFile = FontFile { bytes: Cow::Borrowed(MONOPLEX), index: 0 };
/// 설정 패널의 글꼴. 패널의 문구에 나오는 글자만 들어 있다 (assets/fonts/ui-font.py)
static UI: FontFile = FontFile { bytes: Cow::Borrowed(include_bytes!("../assets/fonts/InkboardUI-Medium.ttf")), index: 0 };

/// 읽은 글꼴. 도형에는 이 목록의 번호를 적는다. 0번은 기본 글꼴이다
pub struct Fonts { pub list: Vec<(String, Font)>, pub cur: usize }

static FONTS: Mutex<Fonts> = Mutex::new(Fonts { list: Vec::new(), cur: 0 });

/// 골라 둔 글꼴은 글자를 처음 쓸 때 읽는다.
pub fn fonts() -> MutexGuard<'static, Fonts> {
    let mut f = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    if f.list.is_empty() {
        f.list.push((DEFAULT_FACE.into(), Arc::new(FontFile { bytes: Cow::Borrowed(MONOPLEX), index: 0 })));
        let saved = config::read(FILE).unwrap_or_default();
        if let [face, path, index] = saved.trim().splitn(3, '|').collect::<Vec<_>>()[..] {
            f.cur = f.read(face, Path::new(path), index.parse().unwrap_or(0)).unwrap_or(0);
        }
    }
    f
}

impl Fonts {
    /// 이미 읽었으면 그 번호, 아니면 파일에서 읽는다.
    fn read(&mut self, face: &str, path: &Path, index: u32) -> Option<usize> {
        self.list.iter().position(|f| f.0 == face).or_else(|| {
            self.list.push((face.into(), Arc::new(FontFile::read(path, index)?)));
            Some(self.list.len() - 1)
        })
    }
}

/// 번호가 가리키는 글꼴. 없으면 기본 글꼴
pub fn font(i: usize) -> Font {
    let f = fonts();
    f.list.get(i).unwrap_or(&f.list[0]).1.clone()
}

pub fn init_fonts() {
    // 입력 상자에서도 쓸 수 있게 이 프로그램에만 등록한다
    let mut n = 0u32;
    unsafe { AddFontMemResourceEx(MONOPLEX.as_ptr() as _, MONOPLEX.len() as u32, null(), &raw mut n); }
}

/// 글자 도형에 쓰인 글꼴 이름. 번호는 실행할 때마다 달라지므로 파일에는 이름을 함께 적는다.
pub fn faces_in<'a>(shapes: impl Iterator<Item = &'a Shape>) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for s in shapes.filter(|s| s.tool == Tool::Text) {
        if names.len() <= s.font { names.resize(s.font + 1, String::new()); }
        if names[s.font].is_empty() { names[s.font] = fonts().list.get(s.font).map_or(DEFAULT_FACE.into(), |f| f.0.clone()); }
    }
    names
}

/// 파일에서 읽은 글자 도형의 글꼴 번호를 지금 번호로 바꾼다. 없는 글꼴은 기본 글꼴로 보인다.
pub fn restore<'a>(shapes: impl Iterator<Item = &'a mut Shape>, faces: &[String]) {
    let mut known: HashMap<usize, usize> = HashMap::new();
    for s in shapes.filter(|s| s.tool == Tool::Text && !s.pts.is_empty()) {
        s.font = *known.entry(s.font).or_insert_with(|| faces.get(s.font).filter(|f| !f.is_empty()).and_then(|f| find_face(f)).unwrap_or(0));
        fit(s);
    }
}

fn find_face(face: &str) -> Option<usize> {
    let loaded = fonts().list.iter().position(|f| f.0 == face);
    loaded.or_else(|| { let (path, index) = finder()(face)?; fonts().read(face, &path, index) })
}

/// 글꼴 이름으로 파일과 그 안의 순서를 찾는 함수
#[cfg(target_os = "macos")]
fn finder() -> impl Fn(&str) -> Option<(PathBuf, u32)> { font_file }

#[cfg(windows)]
fn finder() -> impl Fn(&str) -> Option<(PathBuf, u32)> {
    let list = installed();
    let dir = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
    move |face| best_match(&list, face).map(|(file, i)| (dir.join(file), i))
}

/// 레지스트리에 적힌 글꼴 이름과 파일
#[cfg(windows)]
fn installed() -> Vec<(String, String)> {
    use windows_sys::Win32::System::Registry::*;
    let sub = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts");
    let mut list = vec![];
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut key: HKEY = null_mut();
            if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 { continue; }
            for i in 0.. {
                let (mut name, mut data) = ([0u16; 512], [0u16; 1024]);
                let (mut nlen, mut dlen, mut ty) = (name.len() as u32, (data.len() * 2) as u32, 0u32);
                if RegEnumValueW(key, i, name.as_mut_ptr(), &mut nlen, null(), &mut ty, data.as_mut_ptr() as *mut u8, &mut dlen) != 0 { break; }
                let file = String::from_utf16_lossy(&data[..dlen as usize / 2]);
                list.push((String::from_utf16_lossy(&name[..nlen as usize]), file.trim_end_matches('\0').to_string()));
            }
            RegCloseKey(key);
        }
    }
    list
}

/// 이름이 가장 가까운 글꼴. 한 파일에 여럿이 들어 있으면 "굴림 & 돋움 (TrueType)"처럼 적혀 있다.
#[cfg(windows)]
fn best_match<'a>(list: &'a [(String, String)], face: &str) -> Option<(&'a str, u32)> {
    let face = face.to_lowercase();
    if face.is_empty() { return None; }
    let regular = format!("{face} regular");
    let mut best = (0, None);
    for (name, file) in list {
        let name = name.split(" (").next().unwrap_or("").to_lowercase();
        for (i, part) in name.split(" & ").map(str::trim).enumerate() {
            let score = if part == face { 3 } else if part == regular { 2 } else if part.starts_with(&face) { 1 } else { 0 };
            if score > best.0 { best = (score, Some((file.as_str(), i as u32))); }
        }
    }
    best.1
}

fn remember(face: &str, path: &Path, index: u32) { config::save(FILE, format!("{face}|{}|{index}", path.display())); }

// ───────────── 모든 글꼴 목록 ─────────────

/// 깔려 있는 글꼴의 이름. 처음 볼 때 한 번 찾는다.
fn any() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        #[cfg(windows)]
        let mut list = families(&installed());
        #[cfg(target_os = "macos")]
        let mut list = font_families();
        list.sort_by_key(|f| f.to_lowercase());
        list.dedup();
        list
    })
}

/// 굵게와 기울임을 뺀 글꼴 이름. 윤곽선 글꼴만 남긴다.
#[cfg(windows)]
fn families(list: &[(String, String)]) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for (name, file) in list {
        let ext = file.rsplit('.').next().unwrap_or("").to_lowercase();
        if !["ttf", "ttc", "otf", "otc"].contains(&ext.as_str()) { continue; }
        for part in name.split(" (").next().unwrap_or("").split(" & ") {
            let mut face = part.trim();
            while let Some(f) = ["Regular", "Bold", "Italic", "Oblique"].iter().find_map(|s| face.strip_suffix(s)?.strip_suffix(' ')) { face = f.trim_end(); }
            if !face.is_empty() { names.push(face.into()); }
        }
    }
    names
}

pub fn any_count() -> usize { any().len() }

/// 지금 쓰는 글꼴이 목록의 몇 번째인지
pub fn current_any() -> Option<usize> {
    let face = { let f = fonts(); f.list[f.cur].0.clone() };
    any().iter().position(|f| *f == face)
}

pub unsafe fn choose_any(a: &App, i: usize) {
    let Some(face) = any().get(i) else { return };
    let found = finder()(face).and_then(|(path, index)| {
        let n = fonts().read(face, &path, index)?;
        remember(face, &path, index);
        Some(n)
    });
    match found { Some(n) => fonts().cur = n, None => warn(a.toolbar, &format!("'{face}' 글꼴을 읽지 못했습니다.")) }
}

/// 목록 한 줄: 글꼴 이름을 그 글꼴로 보여 준다. 우리말 이름이 있으면 그것을 쓰고, 읽지 못하는 글꼴은 기본 글꼴로 적는다.
pub fn draw_any(pm: &mut PixmapMut, i: usize, x: f32, cy: f32, px: f32, max: f32, color: [u8; 3]) {
    thread_local!(static ROWS: std::cell::RefCell<HashMap<usize, Rc<(Line, f32)>>> = Default::default());
    let Some(face) = any().get(i) else { return };
    let done = ROWS.with_borrow(|r| r.get(&i).cloned());
    let row = done.unwrap_or_else(|| {
        let file = finder()(face).and_then(|(path, index)| FontFile::read(&path, index));
        let label = file.as_ref().and_then(FontFile::korean_name).unwrap_or_else(|| face.clone());
        let faces = faces(file.as_ref().unwrap_or(&MAIN), &label);
        let row = Rc::new((Line::new(&faces, &label), drop_of(&faces[0])));
        ROWS.with_borrow_mut(|r| r.insert(i, row.clone()));
        row
    });
    let px = px.min(max / row.0.width.max(0.1));
    row.0.draw(pm, x, cy + row.1 * px, px, color, Transform::identity());
}

// ───────────── 그리기 ─────────────

// 아래 길이는 글자 크기를 1로 본 값이다.

#[cfg(windows)]
const SPARE_FACES: [&str; 2] = ["Malgun Gothic", "Segoe UI Symbol"];
#[cfg(target_os = "macos")]
const SPARE_FACES: [&str; 2] = ["Apple SD Gothic Neo", "Apple Symbols"];
/// 고른 글꼴과 기본 글꼴에 모두 없는 글자를 그릴 운영체제 글꼴. 쓸 일이 생기면 읽는다
static SPARES: [OnceLock<Option<FontFile>>; 2] = [const { OnceLock::new() }; 2];

/// 글을 그릴 글꼴. 앞 글꼴에 없는 글자는 뒤 글꼴로 그린다.
pub fn faces<'a>(f: &'a FontFile, text: &str) -> Vec<Face<'a>> {
    let mut list = vec![f.face(), MAIN.face()];
    for (name, spare) in SPARE_FACES.iter().zip(&SPARES) {
        if text.chars().all(|c| hidden(c) || list.iter().any(|f| f.glyph(c).is_some())) { break; }
        let file = spare.get_or_init(|| finder()(name).and_then(|(path, i)| FontFile::read(&path, i)));
        list.extend(file.as_ref().map(FontFile::face));
    }
    list
}

/// 모양이 없는 글자
fn hidden(c: char) -> bool { c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}') }

/// 한 줄의 글자를 차례로 넘기고 줄의 폭을 돌려준다.
pub fn walk(faces: &[Face], line: &str, mut each: impl FnMut(&Face, GlyphId, f32)) -> f32 {
    let mut x = 0.0;
    for c in line.chars() {
        let (c, times) = if c == '\t' { (' ', 4.0) } else { (c, 1.0) };
        if hidden(c) { continue; }
        let (face, id) = faces.iter().find_map(|f| Some((f, f.glyph(c)?))).unwrap_or((&faces[0], GlyphId::NOTDEF));
        each(face, id, x);
        x += face.advance(id) / face.em() * times;
    }
    x
}

/// 글꼴 좌표(위로 갈수록 큼)의 외곽선을 화면 방향으로 모은다
struct Pen { path: PathBuilder, x: f32, k: f32 }

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.path.move_to(self.x + x * self.k, -y * self.k); }
    fn line_to(&mut self, x: f32, y: f32) { self.path.line_to(self.x + x * self.k, -y * self.k); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.path.quad_to(self.x + a * self.k, -b * self.k, self.x + x * self.k, -y * self.k);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.path.cubic_to(self.x + a * self.k, -b * self.k, self.x + c * self.k, -d * self.k, self.x + x * self.k, -y * self.k);
    }
    fn close(&mut self) { self.path.close(); }
}

/// 한 줄의 외곽선. 원점은 기준선의 왼쪽 끝이다.
pub struct Line { pub path: Option<tiny_skia::Path>, pub width: f32 }

impl Line {
    pub fn new(faces: &[Face], text: &str) -> Self {
        let mut pen = Pen { path: PathBuilder::new(), x: 0.0, k: 0.0 };
        let width = walk(faces, text, |f, id, x| {
            (pen.x, pen.k) = (x, 1.0 / f.em());
            f.outline(id, &mut pen);
        });
        Self { path: pen.path.finish(), width }
    }

    /// 기준선의 왼쪽 끝을 (`x`, `y`)에 두고 그린다. 가로획이 번지지 않게 높이는 픽셀에 맞춘다.
    fn draw(&self, pm: &mut PixmapMut, x: f32, y: f32, px: f32, color: [u8; 3], t: Transform) {
        let Some(path) = &self.path else { return };
        pm.fill_path(path, &paint::solid(bgra(color, 255)), FillRule::Winding, Transform::from_row(px, 0.0, 0.0, px, x, y.round()).post_concat(t), None);
    }
}

/// 기준선 위 높이, 아래 높이, 줄 간격
pub fn heights(f: &Face) -> (f32, f32, f32) {
    let m = f.font.metrics(Size::unscaled(), &f.at);
    let (up, down, gap, em) = (m.ascent, -m.descent, m.leading, f.em());
    (up / em, down / em, ((up + down + gap) / em).max(1.0))
}

/// `px` 크기로 쓴 그대로의 글자가 차지하는 폭과 높이
pub fn measure(i: usize, text: &str, px: f32) -> (f32, f32) {
    let f = font(i);
    let faces = faces(&f, text);
    let lines = text.split('\n');
    let width = lines.clone().map(|l| walk(&faces, l, |_, _, _| {})).fold(0.0, f32::max);
    (width * px, lines.count() as f32 * heights(&faces[0]).2 * px)
}

/// 글자 도형의 상자를 글자 크기에 맞춘다.
pub fn fit(s: &mut Shape) {
    let o = s.pts[0];
    let (w, h) = if s.rich {
        let p = markup::page(&font(s.font), &s.text);
        (p.width * s.width, p.height * s.width)
    } else {
        measure(s.font, &s.text, s.width)
    };
    s.pts = vec![o, (o.0 + w, o.1 + h)];
}

pub fn draw_text(pm: &mut PixmapMut, s: &Shape, t: Transform) { draw_with_font(pm, s, t, &font(s.font)); }

pub fn draw_with_font(pm: &mut PixmapMut, s: &Shape, t: Transform, f: &FontFile) {
    let Some(&(x, y)) = s.pts.first() else { return };
    if s.rich { return markup::page(f, &s.text).draw(pm, (x, y), s.width, s.color, t); }
    let faces = faces(f, &s.text);
    let (up, _, step) = heights(&faces[0]);
    for (n, line) in s.text.split('\n').enumerate() {
        Line::new(&faces, line).draw(pm, x, y + (up + n as f32 * step) * s.width, s.width, s.color, t);
    }
}

/// 줄의 높이 가운데에서 기준선까지
fn drop_of(f: &Face) -> f32 { let (up, down, _) = heights(f); (up - down) / 2.0 }

/// 기본 글꼴로 짧은 글을 가운데 정렬해 그린다.
pub fn draw_str_center(pm: &mut PixmapMut, label: &str, cx: f32, cy: f32, px: f32, color: [u8; 3]) {
    let faces = faces(&MAIN, label);
    let line = Line::new(&faces, label);
    line.draw(pm, cx - line.width * px / 2.0, cy + drop_of(&faces[0]) * px, px, color, Transform::identity());
}

pub fn current_face() -> String { let f = fonts(); f.list[f.cur].0.clone() }

/// 고른 글꼴로 여러 줄을 (`x`, `y`)에 가운데 맞춰 그린다. `max`(폭, 높이)의 폭을 넘으면 띄어쓴 곳에서 줄을 바꾸고, 그래도 넘치면 줄인다.
pub fn draw_lines(pm: &mut PixmapMut, label: &str, (x, y): (f32, f32), px: f32, max: (f32, f32), color: [u8; 3]) {
    let cur = fonts().cur;
    let file = font(cur);
    let faces = faces(&file, label);
    let mut rows: Vec<String> = Vec::new();
    for line in label.split('\n') {
        let mut row = String::new();
        for word in line.split_whitespace() {
            let next = if row.is_empty() { word.into() } else { format!("{row} {word}") };
            if !row.is_empty() && Line::new(&faces, &next).width * px > max.0 { rows.push(std::mem::replace(&mut row, word.into())); } else { row = next; }
        }
        rows.push(row);
    }
    let lines: Vec<Line> = rows.iter().map(|l| Line::new(&faces, l)).collect();
    let (step, n) = (heights(&faces[0]).2, lines.len() as f32);
    let px = px.min(max.0 / lines.iter().map(|l| l.width).fold(0.1, f32::max)).min(max.1 / (n * step));
    for (i, l) in lines.iter().enumerate() {
        let cy = y + (i as f32 - (n - 1.0) / 2.0) * step * px;
        l.draw(pm, x - l.width * px / 2.0, cy + drop_of(&faces[0]) * px, px, color, Transform::identity());
    }
}

/// 설정 패널의 글꼴로 짧은 글을 그린다. `align`은 `x`가 글의 왼쪽이면 0, 가운데면 0.5, 오른쪽이면 1이다.
pub fn draw_ui(pm: &mut PixmapMut, label: &str, x: f32, cy: f32, px: f32, align: f32, color: [u8; 3]) {
    let faces = faces(&UI, label);
    let line = Line::new(&faces, label);
    line.draw(pm, x - line.width * px * align, cy + drop_of(&faces[0]) * px, px, color, Transform::identity());
}

/// `draw_ui`로 그릴 글의 폭
pub fn ui_width(label: &str, px: f32) -> f32 { walk(&faces(&UI, label), label, |_, _, _| {}) * px }

/// 지금 고른 글꼴의 이름을 그 글꼴로, `right`에 오른쪽을 맞춰 그린다. `max`보다 길면 줄인다.
pub fn draw_current(pm: &mut PixmapMut, right: f32, cy: f32, px: f32, max: f32, color: [u8; 3]) {
    let (face, file) = { let f = fonts(); f.list[f.cur].clone() };
    let mut label = CANDIDATES.iter().find(|c| c.1 == face).map_or(face, |c| c.0.to_string());
    let faces = faces(&file, &format!("{label}…"));
    let mut line = Line::new(&faces, &label);
    while line.width * px > max && label.pop().is_some() { line = Line::new(&faces, &format!("{label}…")); }
    line.draw(pm, right - line.width * px, cy + drop_of(&faces[0]) * px, px, color, Transform::identity());
}

// ───────────── 입력 상자 ─────────────

fn box_colors(a: &App, c: [u8; 3]) -> (u32, u32) {
    let fg = rgb(c[0], c[1], c[2]);
    let light = (c[0] as u32 + c[1] as u32 + c[2] as u32) > 600;
    let bg = if a.board == Board::Dark { rgb(0x1e, 0x29, 0x2f) } else if light { rgb(0x30, 0x33, 0x38) } else { rgb(255, 255, 255) };
    (fg, bg)
}

static mut OLD_EDIT_PROC: isize = 0;

/// 누른 자리에 입력 상자를 연다. 이미 쓴 글을 누르면 그 글을 고친다.
pub unsafe fn begin_text(a: &mut App, p: (f32, f32)) {
    // 이어서 다음 상자를 열 때는 키보드를 돌려줬다가 다시 가져오지 않는다
    close_box(a);
    a.text_old = a.shapes.iter().rev().find(|s| s.tool == Tool::Text && shape_hit(s, p, 0.0)).cloned();
    match &a.text_old {
        Some(s) => (a.text_origin, a.text_px, a.text_color) = (s.pts[0], s.width, s.color),
        None => {
            a.text_origin = p;
            a.text_px = TEXT_SIZES[a.size] * GetDpiForWindow(a.overlay).max(96) as f32 / 96.0;
            a.text_color = a.palette[a.color];
        }
    }
    let p = a.text_origin;
    let win = window::create("InkboardTextBox", "", textbox_proc, IDC_IBEAM, WS_EX_TOPMOST | WS_EX_TOOLWINDOW, a.overlay);
    if win.is_null() { a.text_old = None; return give_back_keys(); }
    let m = a.monitors[a.mon_idx];
    SetWindowPos(win, null_mut(), m.left + p.0 as i32 - 4, m.top + p.1 as i32 - 3, 100, 40, SWP_NOACTIVATE | SWP_NOZORDER);
    let edit = CreateWindowExW(
        0, wide("EDIT").as_ptr(), null(),
        WS_CHILD | WS_VISIBLE | (ES_MULTILINE | ES_AUTOHSCROLL | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
        2, 2, 96, 36, win, null_mut(), GetModuleHandleW(null()), null(),
    );
    let i = box_font(a);
    let face = { let f = fonts(); wide(&f.list.get(i).unwrap_or(&f.list[0]).0) };
    a.text_font = CreateFontW(-(a.text_px.round() as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
    a.text_brush = CreateSolidBrush(box_colors(a, a.text_color).1);
    (a.text_win, a.text_edit) = (win, edit);
    SendMessageW(edit, WM_SETFONT, a.text_font as WPARAM, 1);
    SendMessageW(edit, 0x00D3 /* EM_SETMARGINS */, 3, 0);
    if let Some(s) = &a.text_old {
        SetWindowTextW(edit, wide(&s.text.replace('\n', "\r\n")).as_ptr());
        SendMessageW(edit, 0x00B1 /* EM_SETSEL */, i32::MAX as WPARAM, i32::MAX as LPARAM);
    }
    hook(edit);
    resize_box(a);
    take_keys();
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
}

/// 입력 상자의 글꼴. 고치는 글은 쓸 때의 글꼴을 지킨다
fn box_font(a: &App) -> usize { a.text_old.as_ref().map_or_else(|| fonts().cur, |s| s.font) }

pub unsafe fn get_text(edit: HWND) -> String {
    let n = GetWindowTextLengthW(edit);
    let mut buf = vec![0u16; n as usize + 1];
    let got = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..got as usize]).replace("\r\n", "\n")
}

unsafe fn resize_box(a: &mut App) {
    if a.text_win.is_null() { return; }
    let t = get_text(a.text_edit);
    let (w, h) = measure(box_font(a), if t.is_empty() { " " } else { &t }, a.text_px);
    let bw = (w + a.text_px * 1.5).max(a.text_px * 5.0) as i32 + 10;
    let bh = h.max(a.text_px * 1.3) as i32 + 8;
    // 고치는 동안 아래의 글이 비쳐 보이지 않게 덮는다
    let (bw, bh) = match &a.text_old {
        Some(s) => (bw.max((s.pts[1].0 - s.pts[0].0) as i32 + 12), bh.max((s.pts[1].1 - s.pts[0].1) as i32 + 10)),
        None => (bw, bh),
    };
    SetWindowPos(a.text_win, null_mut(), 0, 0, bw, bh, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    MoveWindow(a.text_edit, 2, 2, bw - 4, bh - 4, 1);
}

/// 입력하던 글을 판서로 확정하고 키보드를 돌려준다.
pub unsafe fn commit_text(a: &mut App) {
    if a.text_win.is_null() { return; }
    close_box(a);
    give_back_keys();
}

/// 입력 상자를 닫고 쓴 글을 판서로 남긴다.
unsafe fn close_box(a: &mut App) {
    if a.text_win.is_null() { return; }
    let text = get_text(a.text_edit).trim_end().to_string();
    let win = std::mem::replace(&mut a.text_win, null_mut());
    a.text_edit = null_mut();
    DestroyWindow(win);
    DeleteObject(std::mem::replace(&mut a.text_font, null_mut()));
    DeleteObject(std::mem::replace(&mut a.text_brush, null_mut()));
    let font = box_font(a);
    let old = a.text_old.take();
    // 고치는 사이에 되돌리기 등으로 사라졌으면 새로 쓴 글로 남긴다
    let at = old.as_ref().and_then(|old| a.shapes.iter().position(|s| Rc::ptr_eq(s, old)));
    if text.is_empty() && at.is_none() || old.is_some_and(|s| at.is_some() && s.text == text) { return; }
    let mut s = Shape { tool: Tool::Text, color: a.text_color, width: a.text_px, pts: vec![a.text_origin], text, font, rich: true };
    fit(&mut s);
    write(a, at, s);
    a.refresh_history();
}

/// 쓴 글을 판서로 남긴다. `at`이 있으면 그 자리의 글을 바꾸고, 다 지웠으면 없앤다.
fn write(a: &mut App, at: Option<usize>, s: Shape) {
    let Some(i) = at else { a.add_shape(s); return a.present_partial() };
    let old = a.shapes.clone();
    a.snapshot();
    if s.text.is_empty() { a.shapes.remove(i); } else { a.shapes[i] = Rc::new(s); }
    a.rebuild_changes(&old);
    a.present_partial();
}

/// Esc와 Ctrl+Enter를 누르면 부모 창에 `WM_COMMIT`을 보내게 한다.
pub unsafe fn hook(edit: HWND) { OLD_EDIT_PROC = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as usize as isize); }

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN if wp as u16 == VK_ESCAPE || (wp as u16 == VK_RETURN && key_down(VK_CONTROL)) => {
            PostMessageW(GetParent(hwnd), WM_COMMIT, 0, 0);
            return 0;
        }
        WM_CHAR if wp == 0x1B || (wp == 0x0A && key_down(VK_CONTROL)) => return 0,
        _ => {}
    }
    let old: WNDPROC = std::mem::transmute(OLD_EDIT_PROC);
    CallWindowProcW(old, hwnd, msg, wp, lp)
}

unsafe extern "system" fn textbox_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let a = app();
    match msg {
        WM_CTLCOLOREDIT => {
            let (fg, bg) = box_colors(a, a.text_color);
            SetTextColor(wp as HDC, fg);
            SetBkColor(wp as HDC, bg);
            a.text_brush as LRESULT
        }
        WM_ERASEBKGND => {
            // 파란 테두리
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let b = CreateSolidBrush(rgb(0x4f, 0x7c, 0xff));
            FillRect(wp as HDC, &r, b);
            DeleteObject(b);
            1
        }
        WM_COMMAND => {
            let code = ((wp >> 16) & 0xffff) as u32;
            if code == 0x0300 { resize_box(a); }            // EN_CHANGE
            if code == 0x0200 { PostMessageW(hwnd, WM_COMMIT, 0, 0); } // EN_KILLFOCUS
            0
        }
        WM_COMMIT => { if a.text_win == hwnd { commit_text(a); } 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ───────────── 글꼴 선택 패널 ─────────────

/// (표시 이름, 글꼴 이름). 설치된 것만 패널에 나온다
const CANDIDATES: &[(&str, &str)] = &[
    ("Monoplex KR", DEFAULT_FACE),
    ("맑은 고딕", "Malgun Gothic"),
    ("Pretendard", "Pretendard"),
    ("본고딕 (Noto Sans KR)", "Noto Sans KR"),
    ("나눔고딕", "NanumGothic"),
    ("나눔스퀘어", "NanumSquare"),
    ("나눔명조", "NanumMyeongjo"),
    ("나눔손글씨 펜", "Nanum Pen"),
    ("IBM Plex Sans KR", "IBM Plex Sans KR"),
    ("SUIT", "SUIT"),
    ("D2Coding", "D2Coding"),
    ("굴림", "Gulim"),
    ("바탕", "Batang"),
    ("Segoe UI", "Segoe UI"),
    ("Consolas", "Consolas"),
    ("Apple SD 산돌고딕 Neo", "Apple SD Gothic Neo"),
    ("애플명조", "AppleMyungjo"),
    ("Helvetica Neue", "Helvetica Neue"),
    ("Menlo", "Menlo"),
];

/// 패널의 한 줄. 글꼴을 읽어 두는 대신 그 글꼴로 쓴 이름의 외곽선만 남긴다
struct Choice { face: &'static str, path: PathBuf, index: u32, line: Line, drop: f32 }

/// 패널에 보일 글꼴. 처음 열 때 한 번 찾는다.
fn choices() -> &'static [Choice] {
    static LIST: OnceLock<Vec<Choice>> = OnceLock::new();
    LIST.get_or_init(|| {
        let find = finder();
        CANDIDATES.iter().filter_map(|&(label, face)| {
            let main = face == DEFAULT_FACE;
            let (path, index) = if main { Default::default() } else { find(face)? };
            let file = if main { None } else { Some(FontFile::read(&path, index)?) };
            let faces = faces(file.as_ref().unwrap_or(&MAIN), label);
            Some(Choice { face, path, index, line: Line::new(&faces, label), drop: drop_of(&faces[0]) })
        }).collect()
    })
}

pub fn avail_count() -> usize { choices().len() }

pub fn is_current(i: usize) -> bool {
    let f = fonts();
    choices().get(i).is_some_and(|c| c.face == f.list[f.cur].0)
}

/// 패널에서 글꼴을 골랐을 때
pub fn choose(i: usize) {
    let Some(c) = choices().get(i) else { return };
    let mut f = fonts();
    if c.face == DEFAULT_FACE {
        f.cur = 0;
        config::remove(FILE);
    } else if let Some(n) = f.read(c.face, &c.path, c.index) {
        f.cur = n;
        remember(c.face, &c.path, c.index);
    }
}

/// 패널 한 줄: 글꼴 이름을 그 글꼴로 미리 보여 준다.
pub fn draw_choice(pm: &mut PixmapMut, i: usize, x: f32, cy: f32, px: f32, color: [u8; 3]) {
    if let Some(c) = choices().get(i) { c.line.draw(pm, x, cy + c.drop * px, px, color, Transform::identity()); }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 빠진 글자가 있으면 assets/fonts/ui-font.py로 글꼴을 다시 만든다.
    #[test]
    fn panel_font_has_every_letter() {
        let face = UI.face();
        let words = include_str!("settings.rs").split('"').skip(1).step_by(2).collect::<String>() + "0123456789×";
        for c in words.chars() { assert!(face.glyph(c).is_some(), "{c}"); }
    }

    #[cfg(windows)]
    #[test]
    fn installed_families() {
        let list = [("Arial (TrueType)", "arial.ttf"), ("Arial Bold Italic (TrueType)", "arialbi.ttf"), ("Arial Black (TrueType)", "ariblk.ttf"),
            ("Gulim & GulimChe (TrueType)", "gulim.ttc"), ("Courier 10,12,15", "COURE.FON"), ("Noto Sans KR Regular (OpenType)", "n.otf")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(families(&list), ["Arial", "Arial", "Arial Black", "Gulim", "GulimChe", "Noto Sans KR"]);
        // 이 PC의 목록을 그려 본다. 읽지 못하는 글꼴이 있어도 멈추지 않는다
        let mut pix = Pixmap::new(320, 30).unwrap();
        for i in 0..any_count().min(30) { draw_any(&mut pix.as_mut(), i, 0.0, 15.0, 15.0, 300.0, [255; 3]); }
    }

    #[cfg(windows)]
    #[test]
    fn closest_installed_font() {
        let list = [("Gulim & GulimChe & Dotum (TrueType)", "gulim.ttc"), ("Noto Sans KR Bold (TrueType)", "b.ttf"),
            ("Noto Sans KR Regular (TrueType)", "C:\\f\\r.ttf"), ("Malgun Gothic Bold (TrueType)", "malgunbd.ttf"), ("Malgun Gothic (TrueType)", "malgun.ttf")]
            .map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(best_match(&list, "Dotum"), Some(("gulim.ttc", 2)));
        assert_eq!(best_match(&list, "Noto Sans KR"), Some(("C:\\f\\r.ttf", 0)));
        assert_eq!(best_match(&list, "Malgun Gothic"), Some(("malgun.ttf", 0)));
        assert_eq!(best_match(&list, "Batang"), None);
        assert_eq!(best_match(&list, ""), None);
    }

    #[test]
    fn font_numbers_are_saved_by_name() {
        let text = |font| Shape { tool: Tool::Text, color: [0; 3], width: 20.0, pts: vec![(3.0, 4.0)], text: "가나\n다".into(), font, rich: false };
        let line = Shape { tool: Tool::Line, ..text(0) };
        assert!(faces_in([&line].into_iter()).is_empty());
        assert_eq!(faces_in([&line, &text(0)].into_iter()), [DEFAULT_FACE]);
        // 지금은 없는 글꼴이면 기본 글꼴로, 상자도 다시 잰다
        let mut s = text(2);
        restore([&mut s].into_iter(), &["".into(), "".into(), "없는 글꼴 이름".into()]);
        let (w, h) = measure(0, &s.text, 20.0);
        assert_eq!((s.font, s.pts[1]), (0, (3.0 + w, 4.0 + h)));
        assert!(w > 30.0 && h > 40.0);
    }

    #[test]
    fn missing_letters_come_from_other_fonts() {
        let shown = |f: &FontFile, text: &str| {
            let faces = faces(f, text);
            text.chars().all(|c| faces.iter().any(|f| f.glyph(c).is_some()))
        };
        assert!(shown(&MAIN, "판서 Ink ①→"));
        assert!(!["★", "※☎"].iter().all(|s| s.chars().all(|c| MAIN.face().glyph(c).is_some())));
        assert!(shown(&MAIN, "★※☎"));
        // 안 보이는 글자는 자리를 차지하지 않고, 탭은 빈칸 네 개로 센다
        assert_eq!(measure(0, "a\u{200b}b\u{fe0f}", 20.0), measure(0, "ab", 20.0));
        assert_eq!(measure(0, "a\tb", 20.0), measure(0, "a    b", 20.0));
        assert_eq!(measure(0, "a\nbb\nc", 20.0), (measure(0, "bb", 20.0).0, measure(0, "a", 20.0).1 * 3.0));
    }

    #[test]
    fn text_updates_match_a_full_redraw() {
        let mut a = App::for_test(400, 300);
        for (i, y) in [20.3, 77.7, 140.5].into_iter().enumerate() {
            let mut s = Shape { tool: Tool::Text, color: [200, 90, 30], width: 19.5 + 8.0 * i as f32, pts: vec![(30.6, y)], text: "판서 gjy\nInk".into(), font: 0, rich: false };
            fit(&mut s);
            a.add_shape(s);
            a.present_partial();
            a.assert_screen();
        }
        a.tool = Tool::Eraser;
        unsafe {
            overlay::begin(&mut a, (40.0, 90.0), true);
            overlay::finish(&mut a);
        }
        assert_eq!(a.shapes.len(), 2);
        a.assert_screen();
        a.do_undo();
        a.assert_screen();
    }

    /// 쓴 글을 고치면 그 자리에서 바뀌고, 한 번에 되돌아간다.
    #[test]
    fn rewriting_text_replaces_it() {
        let mut a = App::for_test(500, 300);
        let mut s = Shape { tool: Tool::Text, color: [20, 90, 200], width: 24.0, pts: vec![(30.0, 40.0)], text: "**가** $x^2$".into(), font: 0, rich: true };
        fit(&mut s);
        write(&mut a, None, s.clone());
        a.assert_screen();
        s.text = "$$\\frac{1}{2}$$\n- 나".into();
        fit(&mut s);
        write(&mut a, Some(0), s.clone());
        assert_eq!((a.shapes.len(), a.shapes[0].text.as_str()), (1, s.text.as_str()));
        a.assert_screen();
        s.text.clear();
        write(&mut a, Some(0), s);
        assert!(a.shapes.is_empty());
        a.assert_screen();
        a.do_undo();
        a.do_undo();
        assert_eq!(a.shapes[0].text, "**가** $x^2$");
        a.assert_screen();
        // 1.2까지 저장한 글자는 쓴 그대로 읽는다
        let mut old = serde_json::to_value(&*a.shapes[0]).unwrap();
        old.as_object_mut().unwrap().remove("rich");
        let old: Shape = serde_json::from_value(old).unwrap();
        assert!(!old.rich && a.shapes[0].rich);
    }
}
