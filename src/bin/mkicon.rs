//! 앱 아이콘 생성기 (개발용). 실행: cargo run --release --bin mkicon
//! assets 아래에 inkboard.ico, inkboard_pdf.ico, macos/Inkboard.icns를 만든다.

use resvg::{tiny_skia, usvg};

const PEN: &str = r#"<path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/>"#;
const DOC: &str = r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#;

/// `gap`은 둘레에 비워 둘 폭이다.
fn svg(c1: &str, c2: &str, glyph: &str, small: bool, gap: f32) -> String {
    // 작은 크기에서는 선을 굵게 해서 뭉개지지 않게
    let sw = if small { 2.6 } else { 2.1 };
    let view = format!("{} {} {} {}", -gap, -gap, 24.0 + 2.0 * gap, 24.0 + 2.0 * gap);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}">
<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient></defs>
<rect x="0.6" y="0.6" width="22.8" height="22.8" rx="5.4" fill="url(#g)"/>
<rect x="0.6" y="0.6" width="22.8" height="11.4" rx="5.4" fill="#ffffff" fill-opacity="0.07"/>
<g transform="translate(4.6 4.6) scale(0.616)" fill="none" stroke="#ffffff" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round">{glyph}</g>
</svg>"##
    )
}

fn png(svg: &str, n: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, &Default::default(), &Default::default()).expect("svg");
    let mut pix = tiny_skia::Pixmap::new(n, n).unwrap();
    let k = n as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    // premultiplied → straight RGBA
    let mut rgba = pix.data().to_vec();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 { for c in &mut p[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; } }
    }
    let mut out = vec![];
    {
        let mut e = png::Encoder::new(&mut out, n, n);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&rgba).unwrap();
    }
    out
}

fn ico(c1: &str, c2: &str, glyph: &str, path: &str) {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let imgs: Vec<Vec<u8>> = sizes.iter().map(|&n| png(&svg(c1, c2, glyph, n <= 32, 0.0), n)).collect();
    let mut f = vec![];
    f.extend_from_slice(&[0, 0, 1, 0]);
    f.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * sizes.len() as u32;
    for (n, img) in sizes.iter().zip(&imgs) {
        let b = if *n >= 256 { 0 } else { *n as u8 };
        f.extend_from_slice(&[b, b, 0, 0]);
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&(img.len() as u32).to_le_bytes());
        f.extend_from_slice(&off.to_le_bytes());
        off += img.len() as u32;
    }
    for img in &imgs { f.extend_from_slice(img); }
    std::fs::write(path, f).unwrap();
    // 미리보기용 256px PNG
    std::fs::write(path.replace(".ico", "_256.png"), &imgs[imgs.len() - 1]).unwrap();
    println!("{path}");
}

/// macOS 아이콘. 다른 앱과 크기가 맞도록 둘레를 비운다.
fn icns(c1: &str, c2: &str, glyph: &str, path: &str) {
    let mut body = vec![];
    for (kind, n) in [(b"icp4", 16), (b"ic11", 32), (b"icp5", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)] {
        let img = png(&svg(c1, c2, glyph, n <= 32, 2.6), n);
        body.extend_from_slice(kind);
        body.extend_from_slice(&(img.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&img);
    }
    let mut f = b"icns".to_vec();
    f.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    f.extend_from_slice(&body);
    std::fs::write(path, f).unwrap();
    println!("{path}");
}

fn main() {
    std::fs::create_dir_all("assets/macos").unwrap();
    ico("#5aaaf0", "#3466d4", PEN, "assets/inkboard.ico");
    icns("#5aaaf0", "#3466d4", PEN, "assets/macos/Inkboard.icns");
    ico("#f0746b", "#c93f38", DOC, "assets/inkboard_pdf.ico");
}
