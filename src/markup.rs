//! 글자 도구에 쓴 마크다운과 LaTeX 수식을 모양으로 바꾼다. 문법이 아닌 글은 쓴 그대로 둔다.
//! 길이는 모두 글자 크기를 1로 본 값이다. 원본 글은 도형에 그대로 남아 다시 고칠 수 있다.
use crate::text::{self, Face, FontFile, Line};
use crate::*;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::{Path, Stroke};

/// 칠하는 방법
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fill {
    Ink,
    /// 외곽선을 덧그려 굵게 만든다
    Bold(f32),
    /// 코드 뒤의 옅은 바탕
    Soft,
    /// 수식에서 직접 고른 색
    Color([u8; 3]),
}

/// 기준선 높이가 같은 외곽선 하나
struct Item { path: Path, y: f32, fill: Fill }

/// 배치를 마친 글
pub struct Page { items: Vec<Item>, pub width: f32, pub height: f32 }

impl Page {
    /// 왼쪽 위를 (`x`, `y`)에 두고 그린다. 가로획이 번지지 않게 기준선은 픽셀에 맞춘다.
    pub fn draw(&self, pm: &mut PixmapMut, (x, y): (f32, f32), px: f32, color: [u8; 3], t: Transform) {
        for i in &self.items {
            let at = Transform::from_row(px, 0.0, 0.0, px, x, (y + i.y * px).round()).post_concat(t);
            let (c, a) = match i.fill { Fill::Color(c) => (c, 255), Fill::Soft => (color, 45), _ => (color, 255) };
            let paint = paint::solid(bgra(c, a));
            pm.fill_path(&i.path, &paint, FillRule::Winding, at, None);
            if let Fill::Bold(width) = i.fill { pm.stroke_path(&i.path, &paint, &Stroke { width, ..Default::default() }, at, None); }
        }
    }
}

/// 같은 글은 다시 배치하지 않는다. 판서를 다시 그릴 때마다 수식을 풀면 느리다.
pub fn page(f: &FontFile, source: &str) -> Arc<Page> {
    type Seen = Vec<((usize, u32), String, Arc<Page>)>;
    static SEEN: Mutex<Seen> = Mutex::new(Vec::new());
    let id = f.id();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = seen.iter().position(|s| s.0 == id && s.1 == source) {
        let hit = seen.remove(i);
        let page = hit.2.clone();
        seen.push(hit);
        return page;
    }
    let page = Arc::new(Layout::new(f, source).run(source));
    if seen.len() >= 64 { seen.remove(0); }
    seen.push((id, source.into(), page.clone()));
    page
}

// ───────────── 한 줄 안의 문법 ─────────────

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Style { bold: bool, italic: bool, strike: bool, under: bool, code: bool }

#[derive(PartialEq, Debug)]
enum Piece { Text(String, Style), Math { source: String, display: bool } }

fn push(out: &mut Vec<Piece>, c: char, style: Style) {
    match out.last_mut() {
        Some(Piece::Text(t, s)) if *s == style => t.push(c),
        _ => out.push(Piece::Text(c.into(), style)),
    }
}

fn starts(s: &[char], at: usize, mark: &str) -> bool { mark.chars().enumerate().all(|(k, m)| s.get(at + k) == Some(&m)) }

fn string(s: &[char]) -> String { s.iter().collect() }

/// `\` 뒤에 오면 글자 그대로 쓰는 문자
fn escaped(s: &[char], i: usize) -> bool { s[i] == '\\' && s.get(i + 1).is_some_and(char::is_ascii_punctuation) }

/// 여는 `$`에 맞는 닫는 자리. "$5, $10"처럼 돈을 적은 글은 수식으로 보지 않는다.
fn math_end(s: &[char], i: usize) -> Option<(usize, usize)> {
    let n = if starts(s, i, "$$") { 2 } else { 1 };
    if n == 1 && s.get(i + 1).is_none_or(|c| c.is_whitespace()) { return None; }
    let mut j = i + n;
    while j < s.len() {
        if s[j] == '\\' { j += 2; continue; }
        if s[j] == '$' {
            let good = if n == 2 { starts(s, j, "$$") } else { !s[j - 1].is_whitespace() && !s.get(j + 1).is_some_and(char::is_ascii_digit) };
            if good && j > i + n { return Some((i + n, j)); }
            if n == 1 { return None; }
        }
        j += 1;
    }
    None
}

fn code_end(s: &[char], i: usize) -> Option<usize> { (i + 2..s.len()).find(|&j| s[j] == '`') }

/// 여는 강조 표시에 맞는 닫는 자리. 뒤에 조사가 붙어도 되게 한글은 가리지 않는다.
fn mark_end(s: &[char], i: usize, mark: &str) -> Option<usize> {
    let (m, n) = (s[i], mark.len());
    if s.get(i + n).is_none_or(|c| c.is_whitespace() || *c == m) { return None; }
    if i > 0 && (s[i - 1] == m || if m == '_' { s[i - 1].is_alphanumeric() } else { m == '*' && s[i - 1].is_ascii_alphanumeric() }) { return None; }
    let mut j = i + n;
    while j < s.len() {
        if escaped(s, j) { j += 2; continue; }
        if s[j] == '`' { if let Some(e) = code_end(s, j) { j = e + 1; continue; } }
        if s[j] == '$' { if let Some((_, e)) = math_end(s, j) { j = e + 1; continue; } }
        if s[j] == m {
            let run = s[j..].iter().take_while(|c| **c == m).count();
            let next = s.get(j + run);
            let word = next.is_some_and(|c| if m == '_' { c.is_alphanumeric() } else { m == '*' && c.is_ascii_alphanumeric() });
            // 안쪽에서 연 표시까지 한꺼번에 닫히면 바깥 것이 뒤쪽이다
            if (run == n || run == 3) && !s[j - 1].is_whitespace() && !word { return Some(j + run - n); }
            j += run;
            continue;
        }
        j += 1;
    }
    None
}

/// `[글](주소)`에서 글의 끝과 주소의 끝
fn link_end(s: &[char], i: usize) -> Option<(usize, usize)> {
    if i > 0 && s[i - 1].is_ascii_alphanumeric() { return None; }
    let close = (i + 1..s.len()).find(|&j| s[j] == ']').filter(|&j| j > i + 1 && s.get(j + 1) == Some(&'('))?;
    let end = (close + 2..s.len()).find(|&j| s[j] == ')')?;
    let url = string(&s[close + 2..end]);
    (url.contains("://") || url.starts_with("mailto:")).then_some((close, end))
}

fn inline(s: &[char], style: Style, out: &mut Vec<Piece>) {
    let mut i = 0;
    while i < s.len() {
        if escaped(s, i) { push(out, s[i + 1], style); i += 2; continue; }
        match s[i] {
            '`' => if let Some(e) = code_end(s, i) {
                out.push(Piece::Text(string(&s[i + 1..e]), Style { code: true, ..style }));
                i = e + 1;
                continue;
            },
            '$' => if let Some((from, to)) = math_end(s, i) {
                out.push(Piece::Math { source: string(&s[from..to]), display: from == i + 2 });
                i = to + from - i;
                continue;
            },
            '[' => if let Some((close, end)) = link_end(s, i) {
                inline(&s[i + 1..close], Style { under: true, ..style }, out);
                i = end + 1;
                continue;
            },
            '*' | '_' | '~' => {
                let marks: &[(&str, Style)] = &match s[i] {
                    '*' => [("***", Style { bold: true, italic: true, ..style }), ("**", Style { bold: true, ..style }), ("*", Style { italic: true, ..style })],
                    '_' => [("___", Style { bold: true, italic: true, ..style }), ("__", Style { bold: true, ..style }), ("_", Style { italic: true, ..style })],
                    _ => [("~~", Style { strike: true, ..style }); 3],
                };
                let found = marks.iter().find_map(|(m, st)| Some((m.len(), *st, mark_end(s, i, m).filter(|_| starts(s, i, m))?)));
                if let Some((n, st, e)) = found {
                    inline(&s[i + n..e], st, out);
                    i = e + n;
                    continue;
                }
                // 짝이 없는 표시는 한꺼번에 글자로 남긴다
                let run = s[i..].iter().take_while(|c| **c == s[i]).count();
                for _ in 0..run { push(out, s[i], style); }
                i += run;
                continue;
            }
            _ => {}
        }
        push(out, s[i], style);
        i += 1;
    }
}

// ───────────── 수식 ─────────────

/// 수식 하나의 외곽선. 원점은 기준선의 왼쪽 끝이다.
struct Math { parts: Vec<(Path, Fill)>, width: f32, up: f32, down: f32 }

/// 본문 글자와 크기가 어울리게 조금 키운다
const MATH_SCALE: f32 = 1.12;
/// 이보다 긴 수식은 풀지 않고 쓴 그대로 보인다
const MATH_LIMIT: usize = 2000;
/// 수식 글꼴에 없는 글자(한글 등)가 들어갈 자리의 색. 이 색의 네모를 찾아 우리 글꼴로 그린다
const HOLE: u32 = 0xF7_A5_00;

fn math_font() -> Option<&'static latex_rust::MathFont> {
    static FONT: OnceLock<Option<latex_rust::MathFont>> = OnceLock::new();
    FONT.get_or_init(|| latex_rust::MathFont::stix_two_math().ok()).as_ref()
}

fn number(d: &latex_rust::Dim) -> f32 { f32::from_bits(d.to_ieee32_bits()) }

/// 수식 글꼴에 없는 글자를 같은 크기의 빈자리로 바꾼다. `\text{…}` 안에서는 잠시 밖으로 나온다.
fn make_holes(source: &str, font: &latex_rust::MathFont, faces: &[Face]) -> Option<(String, Vec<String>)> {
    let missing = |c: char| !c.is_ascii() && !c.is_whitespace() && font.glyph(c).is_err();
    let s: Vec<char> = source.chars().collect();
    // 여는 중괄호마다 글을 쓰는 명령이면 그 이름
    let (mut out, mut holes, mut open): (String, Vec<String>, Vec<Option<String>>) = Default::default();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if missing(c) {
            let text_mode = open.last().and_then(Option::as_ref);
            let mut e = i + 1;
            while e < s.len() && (missing(s[e]) || text_mode.is_some() && s[e] == ' ' && s.get(e + 1).is_some_and(|c| missing(*c))) { e += 1; }
            if holes.len() == 255 { return None; }
            let word = string(&s[i..e]);
            let hole = format!("\\colorbox[HTML]{{{:06X}}}{{\\rule{{0em}}{{0.8em}}\\hspace{{{:.4}em}}}}", HOLE + holes.len() as u32, text::walk(faces, &word, |_, _, _| {}) / MATH_SCALE);
            match text_mode {
                Some(name) => out.push_str(&format!("}}{hole}\\{name}{{")),
                None => out.push_str(&hole),
            }
            holes.push(word);
            i = e;
            continue;
        }
        out.push(c);
        i += 1;
        if c == '\\' {
            let from = i;
            while i < s.len() && s[i].is_ascii_alphabetic() { out.push(s[i]); i += 1; }
            if i == from { if let Some(&c) = s.get(i) { out.push(c); i += 1; } continue; }
            let name = string(&s[from..i]);
            if s.get(i) == Some(&'{') && matches!(name.as_str(), "text" | "mathrm" | "textbf" | "textit" | "textrm" | "mathbf" | "mathit" | "operatorname") {
                // 자리를 만들며 둘로 나뉘어도 한 덩어리로 남게 감싼다
                out.truncate(out.len() - name.len() - 1);
                out.push_str(&format!("{{\\{name}{{"));
                open.push(Some(name));
                i += 1;
            }
        } else if c == '{' {
            open.push(None);
        } else if c == '}' && matches!(open.pop(), Some(Some(_))) {
            out.push('}');
        }
    }
    Some((out, holes))
}

fn math(source: &str, display: bool, faces: &[Face]) -> Option<Math> {
    use latex_rust::{layout_with_max_depth, parse, render_svg_with_metrics, Color, Dim, MathStyle, SvgOptions};
    if source.trim().is_empty() || source.chars().count() > MATH_LIMIT { return None; }
    let font = math_font()?;
    // 한글이 없으면 손대지 않는다
    let (source, holes) = if source.is_ascii() { (source.to_string(), vec![]) } else { make_holes(source, font, faces)? };
    let tree = layout_with_max_depth(&parse(&source).ok()?, font, if display { MathStyle::Display } else { MathStyle::Text }, 64).ok()?;
    const EM: i64 = 100;
    let mut options = SvgOptions::new();
    options.font_size_pt = Dim::from_i64(EM);
    options.color = Color::rgb(1, 2, 3);
    let image = render_svg_with_metrics(&tree, font, &options).ok()?;
    let k = MATH_SCALE / EM as f32;
    let (width, height, up) = (number(&image.width_pt) * k, number(&image.height_pt) * k, number(&image.baseline_pt) * k);
    if ![width, height, up].iter().all(|v| v.is_finite() && *v >= 0.0 && *v < 200.0) || width == 0.0 { return None; }
    let svg = resvg::usvg::Tree::from_str(&image.svg, &Default::default(), &Default::default()).ok()?;
    let k = width / svg.size().width();
    let mut m = Math { parts: vec![], width, up, down: height - up };
    collect(svg.root(), Transform::from_scale(k, k).post_translate(0.0, -up), &holes, faces, &mut m.parts);
    Some(m)
}

fn collect(g: &resvg::usvg::Group, t: Transform, holes: &[String], faces: &[Face], out: &mut Vec<(Path, Fill)>) {
    use resvg::usvg::{Node, Paint};
    for node in g.children() {
        match node {
            Node::Group(g) => collect(g, t, holes, faces, out),
            Node::Path(p) => {
                let at = p.abs_transform().post_concat(t);
                let fill = |paint: &Paint| match paint {
                    Paint::Color(c) if (c.red, c.green, c.blue) != (1, 2, 3) => Fill::Color([c.red, c.green, c.blue]),
                    _ => Fill::Ink,
                };
                if let Some(f) = p.fill() {
                    let kind = fill(f.paint());
                    let hole = match kind { Fill::Color([r, g, b]) => u32::from_be_bytes([0, r, g, b]).checked_sub(HOLE), _ => None };
                    let Some(path) = p.data().clone().transform(at) else { continue };
                    match hole.and_then(|i| holes.get(i as usize)) {
                        Some(word) => {
                            // 첨자 자리면 네모도 작으므로 네모 높이에 맞춰 줄인다. 네모의 아래쪽이 기준선이다
                            let b = path.bounds();
                            let line = Line::new(faces, word);
                            let size = (b.width() / line.width.max(0.1)).min(b.height() / 0.8);
                            let x = b.left() + (b.width() - line.width * size) / 2.0;
                            out.extend(line.path.and_then(|p| p.transform(Transform::from_row(size, 0.0, 0.0, size, x, b.bottom()))).map(|p| (p, Fill::Ink)));
                        }
                        None => out.push((path, kind)),
                    }
                }
                if let Some(s) = p.stroke() {
                    let line = p.data().stroke(&Stroke { width: s.width().get(), ..Default::default() }, 1.0);
                    out.extend(line.and_then(|p| p.transform(at)).map(|p| (p, fill(s.paint()))));
                }
            }
            _ => {}
        }
    }
}

// ───────────── 배치 ─────────────

/// 한 줄을 이루는 조각. 원점은 기준선의 왼쪽 끝이다.
#[derive(Default)]
struct Row { parts: Vec<(Path, Fill)>, width: f32, up: f32, down: f32 }

struct Layout<'a> {
    faces: Vec<Face<'a>>,
    code: Vec<Face<'a>>,
    /// 글꼴의 기준선 위 높이, 줄 간격
    up: f32,
    step: f32,
    items: Vec<Item>,
    y: f32,
    width: f32,
    /// 가로줄은 글의 폭이 정해진 뒤에 긋는다
    rules: Vec<f32>,
}

const THIN: f32 = 0.05;
const PAD: f32 = 0.22;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<Path> { Some(PathBuilder::from_rect(tiny_skia::Rect::from_xywh(x, y, w, h)?)) }

fn stroke(points: &[(f32, f32)], width: f32) -> Option<Path> {
    let mut b = PathBuilder::new();
    for (i, p) in points.iter().enumerate() { if i == 0 { b.move_to(p.0, p.1) } else { b.line_to(p.0, p.1) } }
    b.finish()?.stroke(&Stroke { width, ..Default::default() }, 20.0)
}

impl<'a> Layout<'a> {
    fn new(f: &'a FontFile, source: &str) -> Self {
        let faces = text::faces(f, source);
        let (up, _, step) = text::heights(&faces[0]);
        Self { faces, code: text::faces(&text::MAIN, source), up, step, items: vec![], y: 0.0, width: 0.0, rules: vec![] }
    }

    fn row(&self, source: &str, k: f32, style: Style) -> Row {
        let chars: Vec<char> = source.chars().collect();
        let mut pieces = vec![];
        inline(&chars, style, &mut pieces);
        let mut row = Row { up: self.up * k, down: (self.step - self.up) * k, ..Default::default() };
        for p in pieces {
            match p {
                Piece::Text(t, s) => self.put_text(&mut row, &t, k, s),
                Piece::Math { source, display } => match math(&source, display, &self.faces) {
                    Some(m) => {
                        let at = Transform::from_row(k, 0.0, 0.0, k, row.width, 0.0);
                        row.parts.extend(m.parts.into_iter().filter_map(|(p, f)| Some((p.transform(at)?, f))));
                        row.width += m.width * k;
                        // 분수나 적분이 위아래 줄에 닿지 않게 한다
                        row.up = row.up.max((m.up + 0.15) * k);
                        row.down = row.down.max((m.down + 0.15) * k);
                    }
                    None => {
                        let d = if display { "$$" } else { "$" };
                        self.put_text(&mut row, &format!("{d}{source}{d}"), k, style);
                    }
                },
            }
        }
        row
    }

    fn put_text(&self, row: &mut Row, t: &str, k: f32, s: Style) {
        let line = Line::new(if s.code { &self.code } else { &self.faces }, t);
        let (x, w) = (row.width, line.width * k);
        let pad = if s.code { PAD * k } else { 0.0 };
        if s.code { row.parts.extend(paint::rrect(x, -0.9 * k, w + 2.0 * pad, 1.2 * k, 0.2 * k).map(|p| (p, Fill::Soft))); }
        let lean = if s.italic { -0.2 * k } else { 0.0 };
        let fill = if s.bold { Fill::Bold(0.055) } else { Fill::Ink };
        row.parts.extend(line.path.and_then(|p| p.transform(Transform::from_row(k, 0.0, lean, k, x + pad, 0.0))).map(|p| (p, fill)));
        if s.strike { row.parts.extend(rect(x + pad, -0.32 * k, w, THIN * k).map(|p| (p, Fill::Ink))); }
        if s.under { row.parts.extend(rect(x + pad, 0.12 * k, w, THIN * k).map(|p| (p, Fill::Ink))); }
        row.width += w + 2.0 * pad;
    }

    /// 배치한 줄을 `x`만큼 들여 `y`를 기준선으로 놓는다.
    fn place(&mut self, row: Row, x: f32, y: f32) {
        self.width = self.width.max(x + row.width);
        let at = Transform::from_translate(x, 0.0);
        self.items.extend(row.parts.into_iter().filter_map(|(p, fill)| Some(Item { path: p.transform(at)?, y, fill })));
    }

    /// 한 줄을 아래에 붙이고 기준선의 높이를 돌려준다.
    fn add(&mut self, row: Row, x: f32) -> f32 {
        let (base, down) = (self.y + row.up, row.down);
        self.place(row, x, base);
        self.y = base + down;
        base
    }

    fn mark(&mut self, path: Option<Path>, y: f32, fill: Fill) { self.items.extend(path.map(|path| Item { path, y, fill })); }

    fn run(mut self, source: &str) -> Page {
        let lines: Vec<&str> = source.split('\n').collect();
        let mut i = 0;
        while i < lines.len() {
            i += self.block(&lines[i..]);
        }
        let width = self.width.max(if self.rules.is_empty() { 0.0 } else { 8.0 });
        for y in std::mem::take(&mut self.rules) { self.mark(rect(0.0, 0.0, width, THIN), y, Fill::Ink); }
        Page { items: self.items, width, height: self.y }
    }

    /// 맨 앞의 덩어리 하나를 배치하고 쓴 줄 수를 돌려준다.
    fn block(&mut self, lines: &[&str]) -> usize {
        let line = lines[0];
        let body = line.trim_start();
        if body.starts_with("```") {
            if let Some(end) = (1..lines.len()).find(|&n| lines[n].trim() == "```") {
                self.code_block(&lines[1..end]);
                return end + 1;
            }
        }
        if let Some(first) = body.strip_prefix("$$") {
            // 여러 줄에 걸쳐 쓴 수식. 한 줄짜리는 아래에서 다른 글과 똑같이 다룬다
            if !first.contains("$$") {
                if let Some(end) = (1..lines.len()).find(|&n| lines[n].trim_end().ends_with("$$")) {
                    let all = lines[..=end].join("\n");
                    let inner = all.trim().trim_start_matches("$$").trim_end_matches("$$");
                    if let Some(m) = math(inner, true, &self.faces) {
                        self.add(Row { width: m.width, up: m.up + 0.2, down: m.down + 0.2, parts: m.parts }, 0.0);
                    } else {
                        for l in &lines[..=end] { self.plain(l); }
                    }
                    return end + 1;
                }
            }
        }
        let level = body.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && body[level..].starts_with(' ') && !body[level..].trim().is_empty() {
            let k = [1.8, 1.5, 1.25, 1.1, 1.0, 1.0][level - 1];
            let row = self.row(body[level..].trim(), k, Style { bold: true, ..Default::default() });
            self.add(row, 0.0);
            return 1;
        }
        let packed: String = body.split_whitespace().collect();
        if packed.len() >= 3 && ["-", "*", "_"].iter().any(|m| packed.replace(m, "").is_empty()) {
            self.rules.push(self.y + self.step / 2.0);
            self.y += self.step;
            return 1;
        }
        if lines.len() > 1 {
            if let Some(aligns) = divider(lines[1]).filter(|a| line.contains('|') && cells(line).len() == a.len()) {
                let end = (2..lines.len()).find(|&n| !lines[n].contains('|')).unwrap_or(lines.len());
                let rows: Vec<_> = std::iter::once(line).chain(lines[2..end].iter().copied()).map(cells).collect();
                self.table(&rows, &aligns);
                return end;
            }
        }
        if let Some(rest) = body.strip_prefix("> ") {
            let row = self.row(rest, 1.0, Style::default());
            let (top, x) = (self.y, 0.9);
            self.add(row, x);
            self.mark(rect(0.25, 0.0, 0.14, self.y - top), top, Fill::Soft);
            return 1;
        }
        if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| body.strip_prefix(m)).filter(|r| !r.trim().is_empty()) {
            let indent = line[..line.len() - body.len()].chars().map(|c| if c == '\t' { 2.0 } else { 0.5 }).sum::<f32>();
            let done = [("[ ] ", false), ("[x] ", true), ("[X] ", true)].iter().find_map(|(m, d)| Some((rest.strip_prefix(m)?, *d)));
            let row = self.row(done.map_or(rest, |d| d.0), 1.0, Style::default());
            let base = self.add(row, indent + if done.is_some() { 1.4 } else { 1.1 });
            match done {
                Some((_, done)) => {
                    let side = paint::rrect(indent + 0.2, -0.74, 0.8, 0.8, 0.14).and_then(|p| p.stroke(&Stroke { width: 0.07, ..Default::default() }, 20.0));
                    self.mark(side, base, Fill::Ink);
                    if done { self.mark(stroke(&[(indent + 0.38, -0.34), (indent + 0.54, -0.16), (indent + 0.83, -0.54)], 0.11), base, Fill::Ink); }
                }
                None => self.mark(PathBuilder::from_circle(indent + 0.5, -0.34, 0.13), base, Fill::Ink),
            }
            return 1;
        }
        let row = self.row(line, 1.0, Style::default());
        self.add(row, 0.0);
        1
    }

    fn plain(&mut self, line: &str) {
        let mut row = Row { up: self.up, down: self.step - self.up, ..Default::default() };
        self.put_text(&mut row, line, 1.0, Style::default());
        self.add(row, 0.0);
    }

    fn code_block(&mut self, lines: &[&str]) {
        let top = self.y;
        self.y += 0.3;
        let rows: Vec<Line> = lines.iter().map(|l| Line::new(&self.code, l)).collect();
        let width = rows.iter().map(|l| l.width).fold(0.0, f32::max) + 1.0;
        self.mark(paint::rrect(0.0, 0.0, width, rows.len().max(1) as f32 * self.step + 0.6, 0.3), top, Fill::Soft);
        for l in rows {
            self.add(Row { width: l.width, up: self.up, down: self.step - self.up, parts: l.path.map(|p| (p, Fill::Ink)).into_iter().collect() }, 0.5);
        }
        if lines.is_empty() { self.y += self.step; }
        self.y += 0.3;
        self.width = self.width.max(width);
    }

    fn table(&mut self, rows: &[Vec<String>], aligns: &[f32]) {
        let laid: Vec<Vec<Row>> = rows.iter().enumerate().map(|(n, r)| {
            let style = Style { bold: n == 0, ..Default::default() };
            (0..aligns.len()).map(|c| self.row(r.get(c).map_or("", String::as_str), 1.0, style)).collect()
        }).collect();
        let gap = 0.5;
        let widths: Vec<f32> = (0..aligns.len()).map(|c| laid.iter().map(|r| r[c].width).fold(0.6, f32::max) + 2.0 * gap).collect();
        let (top, total) = (self.y, widths.iter().sum::<f32>());
        for (n, r) in laid.into_iter().enumerate() {
            self.mark(rect(0.0, 0.0, total, if n == 1 { THIN * 2.0 } else { THIN }), self.y, Fill::Ink);
            let (up, down) = r.iter().fold((0.0f32, 0.0f32), |a, r| (a.0.max(r.up), a.1.max(r.down)));
            let base = self.y + 0.15 + up;
            let mut x = 0.0;
            for (c, cell) in r.into_iter().enumerate() {
                let at = x + gap + (widths[c] - 2.0 * gap - cell.width) * aligns[c];
                self.place(cell, at, base);
                x += widths[c];
            }
            self.y = base + down + 0.15;
        }
        self.mark(rect(0.0, 0.0, total, THIN), self.y, Fill::Ink);
        let (mut x, height) = (0.0, self.y - top);
        for w in std::iter::once(0.0).chain(widths) {
            x += w;
            self.mark(rect(x, 0.0, THIN, height + THIN), top, Fill::Ink);
        }
        self.y += THIN;
        self.width = self.width.max(total + THIN);
    }
}

/// 표의 한 줄을 칸으로 나눈다. 수식과 코드 안의 `|`는 나누지 않는다.
fn cells(line: &str) -> Vec<String> {
    let s: Vec<char> = line.trim().chars().collect();
    let (mut out, mut cur, mut i) = (vec![], String::new(), 0);
    while i < s.len() {
        let end = match s[i] {
            _ if escaped(&s, i) => i + 2,
            '`' => code_end(&s, i).map_or(i + 1, |e| e + 1),
            '$' => math_end(&s, i).map_or(i + 1, |(from, to)| to + from - i),
            '|' => { if i > 0 { out.push(cur.trim().to_string()); } cur.clear(); i += 1; continue; }
            _ => i + 1,
        };
        cur.extend(&s[i..end]);
        i = end;
    }
    if !cur.trim().is_empty() || s.last() != Some(&'|') { out.push(cur.trim().to_string()); }
    out
}

/// 표 머리 아래의 `|---|:-:|`. 칸마다 왼쪽 0, 가운데 0.5, 오른쪽 1
fn divider(line: &str) -> Option<Vec<f32>> {
    if !line.contains('|') { return None; }
    cells(line).iter().map(|c| {
        let dashes = c.trim_matches(':');
        if dashes.is_empty() || dashes.chars().any(|c| c != '-') { return None; }
        Some(match (c.starts_with(':'), c.ends_with(':')) { (true, true) => 0.5, (false, true) => 1.0, _ => 0.0 })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(s: &str) -> Vec<Piece> {
        let mut out = vec![];
        inline(&s.chars().collect::<Vec<_>>(), Style::default(), &mut out);
        out
    }

    /// 표시를 뺀 글. 굵게는 [ ], 기울임은 < >, 수식은 { }로 보인다
    fn show(s: &str) -> String {
        pieces(s).iter().map(|p| match p {
            Piece::Math { source, .. } => format!("{{{source}}}"),
            Piece::Text(t, s) => {
                let t = if s.italic { format!("<{t}>") } else { t.clone() };
                let t = if s.bold { format!("[{t}]") } else { t };
                if s.code { format!("`{t}`") } else if s.strike { format!("~{t}~") } else if s.under { format!("_{t}_") } else { t }
            }
        }).collect()
    }

    fn laid(s: &str) -> Arc<Page> { page(&text::MAIN, s) }

    #[test]
    fn marks_inside_a_line() {
        for (source, want) in [
            ("**굵게**는 *기울임*도", "[굵게]는 <기울임>도"),
            ("***둘 다***", "[<둘 다>]"), ("**굵고 *기울임***", "[굵고 ][<기울임>]"),
            ("~~지움~~ `a*b*c`", "~지움~ `a*b*c`"), ("[문서](https://a.b/c)", "_문서_"),
            ("$x^2$과 $$y$$", "{x^2}과 {y}"), ("**$a*b$**", "{a*b}"),
        ] { assert_eq!(show(source), want, "{source}"); }
    }

    /// 앞에 \를 붙인 문자와 문법이 아닌 글은 그대로 보인다.
    #[test]
    fn ordinary_text_stays_as_written() {
        for (source, want) in [(r"\$x\$ \*별\* \# \\", r"$x$ *별* # \"), (r"C:\Users\me", r"C:\Users\me")] { assert_eq!(show(source), want); }
        for s in ["2*3*4", "a * b * c", "snake_case_name", "$5, $10", "가격은 $5", "a[0](x)", "** 별 **", "~10~20", "*", "`", "$", "$$", "\\", "f(x) = [1](2)"] { assert_eq!(show(s), s); }
        for s in ["판서 Ink\n  둘째 줄", "1. 하나\n2. 둘", "#태그", "-5도", "a | b"] {
            let (p, (w, h)) = (laid(s), text::measure(0, s, 1.0));
            assert!((p.width - w).abs() < 1e-3 && (p.height - h).abs() < 1e-3, "{s}");
        }
        assert!((laid(r"\# 제목").width - laid("# 제목").width).abs() > 0.1);
    }

    #[test]
    fn formulas_are_drawn_or_left_alone() {
        let faces = text::faces(&text::MAIN, "가");
        for s in [r"\frac{-b\pm\sqrt{b^2-4ac}}{2a}", r"\int_0^\infty e^{-x^2}dx", r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", r"\sum_{i=1}^{n} x_i", r"\text{정확도}=\frac{\text{맞은 수 n}}{전체}", r"x_{최대}", r"\color{red}x"] {
            let m = math(s, true, &faces).unwrap_or_else(|| panic!("{s}"));
            assert!(!m.parts.is_empty() && m.width > 0.5 && m.up > 0.2, "{s}");
            assert!(m.parts.iter().all(|p| !matches!(p.1, Fill::Color([0xF7, 0xA5, _]))), "빈자리가 남음: {s}");
        }
        for s in ["", r"\frac{1}{", r"\없는명령", r"\nosuch{x}", "}", r"\hspace{99999em}x"] { assert!(math(s, false, &faces).is_none(), "{s}"); }
        // 틀린 수식은 쓴 그대로 보인다
        let s = r"$\frac{1}{$";
        assert!((laid(s).width - text::measure(0, s, 1.0).0).abs() < 1e-3);
        // 첨자의 한글은 본문보다 작다
        let height = |s| math(s, false, &faces).unwrap().parts.last().unwrap().0.bounds().height();
        assert!(height("x_{가}") < height("가") * 0.85);
    }

    #[test]
    fn blocks() {
        let step = laid("가").height;
        assert!(laid("# 가").height > step * 1.7 && laid("### 가").height > step * 1.2);
        assert!(laid("가\n---\n나").items.len() == 3 && laid("```\n가\n```").height > step);
        assert_eq!(laid("```\n가").height, step * 2.0);
        let table = "| 이름 | 값 |\n|:--|--:|\n| 가 | $x$ |\n| `a|b` | 2 |";
        assert_eq!((cells("| 가 | `a|b` | $|x|$ |").len(), divider("|:--|:-:|--:|")), (3, Some(vec![0.0, 0.5, 1.0])));
        assert!(laid(table).height > step * 3.0 && laid(table).height < step * 5.0);
        assert!(laid("$$\nx=1\n$$").height < step * 2.5);
        assert!(laid("- 가\n  - 나").width > laid("- 가").width);
    }

    /// 수식 처리기가 멈추면 앱도 꺼진다(panic = abort). 아무렇게나 섞은 글로 확인한다.
    #[test]
    fn random_text_never_crashes() {
        let parts = [r"\frac", r"\sqrt", "{", "}", "^", "_", "&", r"\\", r"\left(", r"\right)", r"\begin{pmatrix}", r"\end{pmatrix}", r"\begin{cases}", r"\end{cases}", r"\text{", "가", "x", "1", " ", "$", "$$", r"\sum", r"\int", r"\hat", r"\overline", r"\limits", "*", "**", "`", "|", "\n", "- ", "# ", "[", "](", ")", "~~", r"\", r"\color{red}", r"\hspace{1em}", r"\rule", "[", "]", r"\binom", r"\underbrace", "'", "%", "#", "😀", "\u{301}", "\t", r"\mathbb", r"\operatorname{", "~", r"\not", r"\middle|", r"\tag{1}", r"\newcommand", r"\def", "-1em"];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 20) as usize % n };
        let faces = text::faces(&text::MAIN, "가");
        let rounds = if cfg!(debug_assertions) { 1500 } else { 20000 };
        for _ in 0..rounds {
            let n = 1 + next(24);
            let s: String = (0..n).map(|_| parts[next(parts.len())]).collect();
            math(&s, next(2) == 0, &faces);
            let p = Layout::new(&text::MAIN, &s).run(&s);
            assert!(p.width.is_finite() && p.height.is_finite());
        }
        for s in ["{".repeat(1900), r"\sqrt{".repeat(300), "x^{".repeat(600) + &"}".repeat(600), "*".repeat(3000), "*a".repeat(1500), "$a".repeat(1500), r"\left(".repeat(300)] {
            math(&s, true, &faces);
            Layout::new(&text::MAIN, &s).run(&s);
        }
    }
}
