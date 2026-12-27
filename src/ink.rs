//! 도형: 색, 그리는 법, 지우개나 선택이 닿았는지 검사.
use crate::*;
use std::{collections::HashMap, rc::Rc};

/// 비트맵은 BGRA 순서라서 R과 B를 바꿔서 칠한다.
pub fn bgra(c: [u8; 3], a: u8) -> Color { Color::from_rgba8(c[2], c[1], c[0], a) }

/// 선택 도구로 키울 수 있는 글자 크기(px)
pub const MAX_WIDTH: f32 = 512.0;
/// 이보다 굵은 도형은 망가진 자료로 본다. PDF 창이나 화면 배율을 따라 커진 것은 여기에 못 미친다
pub const WIDEST: f32 = 32768.0;

/// 굵기 단계에 맞는 선 두께. 형광펜은 세 배로 굵다.
pub fn stroke_width(t: Tool, size: usize) -> f32 {
    if t == Tool::Highlighter { (SIZES[size] * 3.0).max(12.0) } else { SIZES[size] }
}

/// 도형을 모두 고친다. 여러 목록이 나눠 가진 도형은 고친 뒤에도 나눠 가진다.
pub fn remap<'a>(ink: impl Iterator<Item = &'a mut Rc<Shape>>, f: impl Fn(&mut Shape)) {
    let mut done = HashMap::new();
    for s in ink {
        let (_, new) = done.entry(Rc::as_ptr(s)).or_insert_with(|| {
            let mut n = (**s).clone();
            f(&mut n);
            (s.clone(), Rc::new(n)) // 옛것을 놓으면 그 주소를 다른 도형이 받아 헷갈린다
        });
        *s = new.clone();
    }
}

pub fn stroke_style(w: f32) -> Stroke {
    Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
}

pub fn draw_shape(pm: &mut PixmapMut, s: &Shape, t: Transform) {
    if s.tool == Tool::Text { text::draw_text(pm, s, t); return; }
    // 형광펜은 반투명
    let paint = paint::solid(bgra(s.color, if s.tool == Tool::Highlighter { 96 } else { 255 }));
    let st = stroke_style(s.width);
    let p = &s.pts;
    if p.is_empty() { return; }
    let path = match s.tool {
        Tool::Pen | Tool::Highlighter => {
            if p.len() == 1 {
                if let Some(c) = PathBuilder::from_circle(p[0].0, p[0].1, s.width / 2.0) {
                    pm.fill_path(&c, &paint, FillRule::Winding, t, None);
                }
                return;
            }
            // 중간점 기반 2차 베지어 → 부드러운 곡선
            let mut pb = PathBuilder::new();
            pb.move_to(p[0].0, p[0].1);
            if p.len() == 2 {
                pb.line_to(p[1].0, p[1].1);
            } else {
                for i in 1..p.len() - 1 {
                    let m = ((p[i].0 + p[i + 1].0) / 2.0, (p[i].1 + p[i + 1].1) / 2.0);
                    pb.quad_to(p[i].0, p[i].1, m.0, m.1);
                }
                let l = p[p.len() - 1];
                pb.line_to(l.0, l.1);
            }
            pb.finish()
        }
        Tool::Line | Tool::Dashed => {
            let mut pb = PathBuilder::new();
            pb.move_to(p[0].0, p[0].1);
            let e = p[p.len() - 1];
            pb.line_to(e.0 + 0.01, e.1);
            pb.finish()
        }
        Tool::Arrow => {
            let (a, b) = (p[0], p[p.len() - 1]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0 + 0.01, b.1);
            let ang = (b.1 - a.1).atan2(b.0 - a.0);
            let len = arrow_head(s);
            for d in [0.5f32, -0.5] {
                pb.move_to(b.0, b.1);
                pb.line_to(b.0 - len * (ang + d).cos(), b.1 - len * (ang + d).sin());
            }
            pb.finish()
        }
        Tool::Rect => {
            let (a, b) = (p[0], p[p.len() - 1]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, a.1);
            pb.line_to(b.0, b.1);
            pb.line_to(a.0, b.1);
            pb.close();
            pb.finish()
        }
        Tool::Ellipse => {
            let (a, b) = (p[0], p[p.len() - 1]);
            Rect::from_ltrb(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0) + 0.5, a.1.max(b.1) + 0.5)
                .and_then(PathBuilder::from_oval)
        }
        _ => None,
    };
    if let Some(path) = path {
        let mut st = st;
        if s.tool == Tool::Dashed {
            st.line_cap = LineCap::Butt;
            st.dash = StrokeDash::new(vec![(s.width * 3.0).max(8.0), (s.width * 2.0).max(6.0)], 0.0);
        }
        pm.stroke_path(&path, &paint, &st, t, None);
    }
}

pub fn bg_color(b: Board) -> Color {
    match b {
        // 알파 1: 눈에 안 보이지만 마우스 입력은 받는다
        Board::Transparent => Color::from_rgba8(0, 0, 0, 1),
        Board::White => Color::from_rgba8(255, 255, 255, 255),
        Board::Dark => bgra([0x1e, 0x29, 0x2f], 255),
    }
}

/// 점들이 차지하는 범위 (선 두께 제외)
pub fn point_area(p: &[(f32, f32)]) -> Area {
    p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |r, p| (r.0.min(p.0), r.1.min(p.1), r.2.max(p.0), r.3.max(p.1)))
}

pub fn grow(a: Area, by: f32) -> Area { (a.0 - by, a.1 - by, a.2 + by, a.3 + by) }

/// 화살촉이 끝점에서 벗어나는 길이
pub fn arrow_head(s: &Shape) -> f32 { if s.tool == Tool::Arrow { (s.width * 4.0).max(16.0) } else { 0.0 } }

/// 그렸을 때 칠해질 수 있는 범위
pub fn ink_area(s: &Shape) -> Area {
    // 글자는 재어 둔 상자 밖으로 조금 삐져나올 수 있다
    let pad = if s.tool == Tool::Text { s.width } else { s.width / 2.0 + arrow_head(s) + 3.0 };
    grow(point_area(&s.pts), pad)
}

pub fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
    let (x, y) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()
}

pub fn shape_segments(s: &Shape) -> Vec<((f32, f32), (f32, f32))> {
    let p = &s.pts;
    if p.is_empty() { return vec![]; }
    let (a, b) = (p[0], p[p.len() - 1]);
    match s.tool {
        Tool::Pen | Tool::Highlighter => {
            if p.len() == 1 { vec![(a, a)] } else { p.windows(2).map(|w| (w[0], w[1])).collect() }
        }
        Tool::Rect => vec![(a, (b.0, a.1)), ((b.0, a.1), b), (b, (a.0, b.1)), ((a.0, b.1), a)],
        Tool::Ellipse => {
            let (cx, cy, rx, ry) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0);
            let n = 64;
            let pt = |i: usize| {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                (cx + rx * t.cos(), cy + ry * t.sin())
            };
            (0..n).map(|i| (pt(i), pt(i + 1))).collect()
        }
        _ => vec![(a, b)],
    }
}

pub fn shape_hit(s: &Shape, p: (f32, f32), r: f32) -> bool {
    if s.tool == Tool::Text {
        let (a, b) = (s.pts[0], s.pts[s.pts.len() - 1]);
        return p.0 >= a.0 - r && p.0 <= b.0 + r && p.1 >= a.1 - r && p.1 <= b.1 + r;
    }
    let lim = r + s.width / 2.0;
    shape_segments(s).iter().any(|&(a, b)| seg_dist(p, a, b) <= lim)
}
