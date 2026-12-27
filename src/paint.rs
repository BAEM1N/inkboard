//! 툴바와 패널을 그리는 도구.
use crate::*;

/// BGRA 버퍼용 색 (R/B 교환)
pub fn col(r: u8, g: u8, b: u8, a: u8) -> Color { Color::from_rgba8(b, g, r, a) }

/// SVG에 넣을 색 문자열 (역시 R/B 교환)
pub fn hex(r: u8, g: u8, b: u8) -> String { format!("#{:02x}{:02x}{:02x}", b, g, r) }

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.4477 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + k, x + k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// 가장자리를 부드럽게 칠하는 한 가지 색
pub fn solid(c: Color) -> Paint<'static> { shaded(tiny_skia::Shader::SolidColor(c)) }
pub fn shaded(shader: tiny_skia::Shader) -> Paint { Paint { anti_alias: true, shader, ..Default::default() } }

pub fn fill(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, c: Color) {
    if let Some(p) = path {
        pm.fill_path(&p, &solid(c), FillRule::Winding, Transform::identity(), None);
    }
}

pub fn outline(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, c: Color, w: f32) {
    if let Some(p) = path {
        pm.stroke_path(&p, &solid(c), &stroke_style(w), Transform::identity(), None);
    }
}

pub const CUSTOM_SLOT: usize = 7;

/// 자유색상 패널의 자주 쓰는 색 16개
pub const PRESETS: [[u8; 3]; 16] = [
    // 무채색 / 따뜻한 색 / 차가운 색 / 보조색 (모두 부드러운 톤)
    [0xff, 0xff, 0xff], [0xbf, 0xc4, 0xcc], [0x6b, 0x72, 0x80], [0x11, 0x14, 0x18],
    [0xf2, 0x8b, 0x82], [0xe5, 0x53, 0x4b], [0xf6, 0xad, 0x55], [0xf2, 0xd4, 0x5c],
    [0x81, 0xc9, 0x95], [0x2e, 0x9e, 0x6e], [0x8a, 0xb4, 0xf8], [0x3b, 0x6f, 0xd8],
    [0xc5, 0x8a, 0xf9], [0x8e, 0x6b, 0xd8], [0xf4, 0x8f, 0xb1], [0xa1, 0x88, 0x7f],
];

pub fn hsv2rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (x * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

pub fn rgb2hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 { 0.0 }
        else if mx == r { ((g - b) / d).rem_euclid(6.0) / 6.0 }
        else if mx == g { ((b - r) / d + 2.0) / 6.0 }
        else { ((r - g) / d + 4.0) / 6.0 };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

pub fn fill_rainbow(pm: &mut PixmapMut, path: Option<tiny_skia::Path>, x0: f32, x1: f32) {
    let Some(p) = path else { return };
    let stops: Vec<tiny_skia::GradientStop> = (0..=12)
        .map(|k| { let c = hsv2rgb((k as f32 / 12.0) % 1.0, 1.0, 1.0); tiny_skia::GradientStop::new(k as f32 / 12.0, col(c[0], c[1], c[2], 255)) })
        .collect();
    if let Some(sh) = tiny_skia::LinearGradient::new(
        tiny_skia::Point::from_xy(x0, 0.0), tiny_skia::Point::from_xy(x1, 0.0),
        stops, tiny_skia::SpreadMode::Pad, Transform::identity(),
    ) {
        pm.fill_path(&p, &shaded(sh), FillRule::Winding, Transform::identity(), None);
    }
}

/// 채도/명도 사각형
pub fn draw_sv(pm: &mut PixmapMut, x: f32, y: f32, w: f32, h: f32, hue: f32, s: f32) {
    let (iw, ih) = (w.ceil().max(1.0) as u32, h.ceil().max(1.0) as u32);
    let Some(mut tmp) = Pixmap::new(iw, ih) else { return };
    let d = tmp.data_mut();
    for yy in 0..ih {
        let v = 1.0 - yy as f32 / (ih - 1).max(1) as f32;
        for xx in 0..iw {
            let c = hsv2rgb(hue, xx as f32 / (iw - 1).max(1) as f32, v);
            let i = ((yy * iw + xx) * 4) as usize;
            d[i] = c[2]; d[i + 1] = c[1]; d[i + 2] = c[0]; d[i + 3] = 255;
        }
    }
    if let Some(path) = rrect(x, y, w, h, 6.0 * s) {
        let paint = shaded(tiny_skia::Pattern::new(tmp.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Nearest, 1.0, Transform::from_translate(x, y)));
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// 그림자까지 그린 빈 패널. 그리는 데 드는 시간이 길어서 같은 크기는 앞서 그린 것을 복사한다.
pub fn panel(w: u32, h: u32, s: f32) -> Option<Pixmap> {
    thread_local!(static DONE: std::cell::RefCell<Vec<(f32, Pixmap)>> = const { std::cell::RefCell::new(Vec::new()) });
    DONE.with_borrow_mut(|done| {
        if let Some((_, p)) = done.iter().find(|(k, p)| *k == s && (p.width(), p.height()) == (w, h)) { return Some(p.clone()); }
        let mut pix = Pixmap::new(w, h)?;
        draw_panel(&mut pix.as_mut(), w as f32, h as f32, s);
        if done.len() == 12 { done.remove(0); }
        done.push((s, pix.clone()));
        Some(pix)
    })
}

fn draw_panel(pm: &mut PixmapMut, w: f32, h: f32, s: f32) {
    let (m, pw, ph) = (M * s, w - 2.0 * M * s, h - 2.0 * M * s);
    for i in 1..=8 {
        let d = i as f32 * s;
        fill(pm, rrect(m - d, m - d + 2.0 * s, pw + 2.0 * d, ph + 2.0 * d, 12.0 * s + d), col(0, 0, 0, (14 - i) as u8));
    }
    fill(pm, rrect(m, m, pw, ph, 9.0 * s), col(28, 30, 35, 245));
    outline(pm, rrect(m + 0.5, m + 0.5, pw - 1.0, ph - 1.0, 9.0 * s), col(255, 255, 255, 22), 1.0);
}

/// 툴바와 플라이아웃이 공통으로 쓰는 항목 그리기
pub fn draw_item(pm: &mut PixmapMut, a: &App, (x, y, bw, bh, it): Item, s: f32, hovered: bool) {
    let (cx, cy) = (x + bw / 2.0, y + bh / 2.0);
    let fg = hex(0xe8, 0xea, 0xed);
    let dim = hex(0x6b, 0x70, 0x78);
    let white = hex(255, 255, 255);
    let accent = col(0x4f, 0x7c, 0xff, 255);
    let hover_bg = col(255, 255, 255, 24);
    let isz = (bw.min(bh) * 0.66).min(24.0 * s);
    let custom = a.palette[a.pick_slot];
    if matches!(a.fly, Some(Fly::More | Fly::Font | Fly::Fonts | Fly::Share)) && settings::draw(pm, a, (x, y, bw, bh, it), s, hovered) { return; }
    let act = match it {
        It::Caption(..) | It::Track | It::Note(_) | It::Qr => return,
        It::Sep => { fill(pm, Rect::from_xywh(x, y, bw.max(1.0), bh.max(1.0)).map(PathBuilder::from_rect), col(255, 255, 255, 26)); return; }
        It::Preview => {
            fill(pm, rrect(x, y, bw, bh, 5.0 * s), col(custom[0], custom[1], custom[2], 255));
            outline(pm, rrect(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0, 5.0 * s), col(255, 255, 255, 60), 1.0);
            let [r, g, b] = custom.map(|c| c as u32);
            let ink = if r * 3 + g * 6 + b > 1400 { [28, 30, 35] } else { [255; 3] };
            text::draw_ui(pm, &format!("#{r:02X}{g:02X}{b:02X}"), cx, cy, 12.0 * s, 0.5, ink);
            return;
        }
        It::Btn(act) => act,
    };

    // 색상 칸
    let swatch = match act {
        Act::Color(i) => Some((a.palette[i], a.color == i, i == CUSTOM_SLOT)),
        Act::Preset(i) => Some((PRESETS[i], a.color == a.pick_slot && custom == PRESETS[i], false)),
        _ => None,
    };
    if let Some((c, sel, is_custom)) = swatch {
        let rr = 3.0 * s;
        fill(pm, rrect(x, y, bw, bh, rr), col(c[0], c[1], c[2], 255));
        if is_custom {
            fill_rainbow(pm, rrect(x, y + bh - 3.5 * s, bw, 3.5 * s, 1.5 * s), x, x + bw);
        }
        outline(pm, rrect(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0, rr), col(255, 255, 255, 45), 1.0);
        if hovered && !sel { fill(pm, rrect(x, y, bw, bh, rr), col(255, 255, 255, 50)); }
        if sel {
            outline(pm, rrect(x + 1.0 * s, y + 1.0 * s, bw - 2.0 * s, bh - 2.0 * s, 2.5 * s), col(255, 255, 255, 255), 2.0 * s);
            outline(pm, rrect(x + 2.5 * s, y + 2.5 * s, bw - 5.0 * s, bh - 5.0 * s, 1.5 * s), col(0, 0, 0, 110), 1.0);
        }
        return;
    }
    match act {
        Act::Sv => {
            let (h, sat, v) = a.pick_hsv;
            draw_sv(pm, x, y, bw, bh, h, s);
            let (mx, my) = (x + sat * bw, y + (1.0 - v) * bh);
            outline(pm, PathBuilder::from_circle(mx, my, 6.0 * s), col(0, 0, 0, 90), 3.0 * s);
            outline(pm, PathBuilder::from_circle(mx, my, 6.0 * s), col(255, 255, 255, 255), 1.8 * s);
            return;
        }
        Act::Hue => {
            fill_rainbow(pm, rrect(x, y, bw, bh, bh / 2.0), x, x + bw);
            let mx = x + a.pick_hsv.0 * bw;
            let c = hsv2rgb(a.pick_hsv.0, 1.0, 1.0);
            fill(pm, PathBuilder::from_circle(mx, y + bh / 2.0, bh / 2.0 + 2.0 * s), col(c[0], c[1], c[2], 255));
            outline(pm, PathBuilder::from_circle(mx, y + bh / 2.0, bh / 2.0 + 2.0 * s), col(255, 255, 255, 255), 2.0 * s);
            return;
        }
        _ => {}
    }

    let active = match act {
        Act::Tool(t) => a.tool == t,
        Act::PointerMenu => (17..=19).any(|i| a.fx.active(i)),
        Act::Clock => a.time.open(),
        Act::FullShot => !a.lesson.area,
        Act::AreaShot => a.lesson.area,
        Act::PenGroup => is_pen(a.tool),
        Act::LineGroup => is_line(a.tool),
        Act::ShapeGroup => is_shape(a.tool),
        Act::Size(i) => a.size == i,
        Act::Board(b) => a.board == b,
        Act::Effect(id) => a.fx.active(id),
        _ => false,
    };
    let captured = act == Act::Capture && a.saved;
    let flyopen = group_of(act).is_some() && a.fly == group_of(act);
    let bg = if active { Some(accent) }
        else if captured { Some(col(0x2f, 0xa8, 0x4f, 255)) }
        else if hovered || flyopen { Some(hover_bg) }
        else { None };
    if let Some(bg) = bg { fill(pm, rrect(x + 1.0 * s, y + 1.0 * s, bw - 2.0 * s, bh - 2.0 * s, 6.0 * s), bg); }
    let color = if active || captured { &white } else { &fg };

    // 패널이 있는 버튼은 오른쪽 아래 작은 삼각형
    let corner = |pm: &mut PixmapMut| {
        let (rx, ry, k) = (x + bw - 3.0 * s, y + bh - 3.0 * s, 4.0 * s);
        let mut pb = PathBuilder::new();
        pb.move_to(rx, ry);
        pb.line_to(rx - k, ry);
        pb.line_to(rx, ry - k);
        pb.close();
        fill(pm, pb.finish(), if active { col(255, 255, 255, 200) } else { col(255, 255, 255, 110) });
    };
    let board_icon = |pm: &mut PixmapMut, b: Board, color: &str| match b {
        Board::Transparent => icon(pm, lucide("square-dashed"), color, cx, cy, isz),
        Board::White => icon(pm, &format!(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="{}"/>"#, hex(255, 255, 255)), color, cx, cy, isz),
        Board::Dark => icon(pm, &format!(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="{}"/>"#, hex(0x1e, 0x29, 0x2f)), color, cx, cy, isz),
    };

    let dot = |pm: &mut PixmapMut, size: usize| {
        let d = (SIZES[size] * 1.1).clamp(3.0, 13.0) * s;
        fill(pm, PathBuilder::from_circle(cx, cy, d / 2.0), col(0xe8, 0xea, 0xed, 255));
    };
    let put = |pm: &mut PixmapMut, name: &str| icon(pm, lucide(name), color, cx, cy, isz);

    match act {
        Act::Tool(t) => put(pm, tool_icon(t)),
        Act::PenGroup => { put(pm, tool_icon(a.pen_kind)); corner(pm); }
        Act::LineGroup => { put(pm, tool_icon(a.line_kind)); corner(pm); }
        Act::ShapeGroup => { put(pm, tool_icon(a.shape_kind)); corner(pm); }
        Act::SizeBtn => { dot(pm, a.size); corner(pm); }
        Act::Size(i) => dot(pm, i),
        Act::BoardGroup => { board_icon(pm, a.board, color); corner(pm); }
        Act::Board(b) => board_icon(pm, b, color),
        Act::Visible if a.visible => put(pm, "eye"),
        Act::Visible => icon(pm, lucide("eye-off"), &hex(0xff, 0x8a, 0x65), cx, cy, isz),
        Act::Undo => icon(pm, lucide("undo"), if a.undo.is_empty() { &dim } else { color }, cx, cy, isz),
        Act::Redo => icon(pm, lucide("redo"), if a.redo.is_empty() { &dim } else { color }, cx, cy, isz),
        Act::Clear => put(pm, "trash"),
        Act::PointerMenu => {
            put(pm, if a.fx.active(19) { "maximize" } else if a.fx.active(18) { "zoom-in" } else { "scan" });
            corner(pm);
        }
        Act::Clock => put(pm, if a.time.timer() { "timer" } else { "clock" }),
        Act::Capture => {
            put(pm, if captured { "check" } else if a.lesson.area { "crop" } else { "camera" });
            corner(pm);
            // GIF로 남기는 중
            if a.tape.recording.is_some() {
                fill(pm, PathBuilder::from_circle(cx + 10.0 * s, cy - 9.0 * s, 3.5 * s), col(255, 85, 75, 255));
            }
        }
        Act::FullShot => put(pm, "camera"),
        Act::AreaShot => put(pm, "crop"),
        Act::Effect(17) => put(pm, "scan"),
        Act::Effect(18) => put(pm, "zoom-in"),
        Act::Effect(19) => put(pm, "maximize"),
        Act::Effect(22) => put(pm, "ban"),
        Act::More => {
            put(pm, "ellipsis");
            // 화면을 공유하는 중
            if a.share.on() { fill(pm, PathBuilder::from_circle(cx + 12.0 * s, cy - 8.0 * s, 3.5 * s), col(79, 178, 134, 255)); }
        }
        _ => {}
    }
}
