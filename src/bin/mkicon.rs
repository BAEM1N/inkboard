//! 앱 아이콘(.ico) 생성기 (개발용). 실행: cargo run --release --bin mkicon
//! assets/inkboard.ico, assets/inkboard_pdf.ico 를 만든다.

use resvg::{tiny_skia, usvg};

const PEN: &str = r#"<path d="M12 20h9"/><path d="M16.376 3.622a1 1 0 0 1 3.002 3.002L7.368 18.635a2 2 0 0 1-.855.506l-2.872.838a.5.5 0 0 1-.62-.62l.838-2.872a2 2 0 0 1 .506-.854z"/>"#;
const DOC: &str = r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#;

fn svg(c1: &str, c2: &str, glyph: &str, small: bool) -> String {
    // 작은 크기에서는 선을 굵게 해서 뭉개지지 않게
    let sw = if small { 2.6 } else { 2.1 };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient></defs>
<rect x="0.6" y="0.6" width="22.8" height="22.8" rx="5.4" fill="url(#g)"/>
<rect x="0.6" y="0.6" width="22.8" height="11.4" rx="5.4" fill="#ffffff" fill-opacity="0.07"/>
<g transform="translate(4.6 4.6) scale(0.616)" fill="none" stroke="#ffffff" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round">{glyph}</g>
</svg>"##
    )
}

fn png(svg: &str, n: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("svg");
    let mut pix = tiny_skia::Pixmap::new(n, n).unwrap();
    let k = n as f32 / 24.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    // premultiplied → straight RGBA
    let mut rgba = pix.data().to_vec();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 { for i in 0..3 { p[i] = ((p[i] as u32 * 255 + a / 2) / a).min(255) as u8; } }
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
    let imgs: Vec<Vec<u8>> = sizes.iter().map(|&n| png(&svg(c1, c2, glyph, n <= 32), n)).collect();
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

fn main() {
    std::fs::create_dir_all("assets").unwrap();
    ico("#5aaaf0", "#3466d4", PEN, "assets/inkboard.ico");
    ico("#f0746b", "#c93f38", DOC, "assets/inkboard_pdf.ico");
}
