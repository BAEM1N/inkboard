//! Export a fixed background plus ordered ink changes. The encoder owns its
//! pixel buffers and font copies; it never accesses the live window state.
use crate::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    thread::JoinHandle,
};
use tape::Edit;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Fonts = std::collections::HashMap<usize, fontdue::Font>;
pub struct Job {
    worker: JoinHandle<std::result::Result<(), String>>,
    boundary: tape::Boundary,
    png: PathBuf,
    card: Option<Pixmap>,
    copied: bool,
}

pub fn destination(dir: &Path, stem: &str) -> PathBuf {
    for i in 1.. {
        let name = if i == 1 {
            stem.to_owned()
        } else {
            format!("{stem} ({i})")
        };
        let path = dir.join(format!("{name}.png"));
        if !path.exists() && !path.with_extension("gif").exists() {
            return path;
        }
    }
    unreachable!()
}

fn create(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> Result<()>) -> Result<()> {
    let file = OpenOptions::new().create_new(true).write(true).open(path)?;
    let mut out = BufWriter::new(file);
    let result = write(&mut out).and_then(|_| Ok(out.flush()?));
    drop(out);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}
fn png(path: &Path, img: &Pixmap) -> Result<()> {
    let mut pixels = img.data().to_vec();
    for c in pixels.chunks_exact_mut(4) {
        c.swap(0, 2);
    }
    create(path, |out| {
        let mut enc = png::Encoder::new(out, img.width(), img.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
        Ok(())
    })
}

fn draw(img: &mut Pixmap, s: &Shape, fonts: &Fonts) {
    if s.tool == Tool::Text {
        if let Some(font) = fonts.get(&s.font) {
            text::draw_with_font(&mut img.as_mut(), s, Transform::identity(), font);
        }
    } else {
        draw_shape(&mut img.as_mut(), s, Transform::identity());
    }
}

// New recordings are append-only. Limit encoding to the new stroke instead of
// copying and comparing two entire monitor buffers on every frame.
fn bounds(image: &Pixmap, strokes: &[Shape]) -> Option<(usize, usize, usize, usize)> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for s in strokes {
        if s.tool == Tool::Text {
            return Some((0, 0, w, h));
        }
        let pad = if s.tool == Tool::Arrow {
            (s.width * 4.).max(16.)
        } else {
            0.
        } + s.width
            + 3.;
        for &(x, y) in &s.pts {
            x0 = x0.min((x - pad).floor() as usize);
            y0 = y0.min((y - pad).floor() as usize);
            x1 = x1.max(((x + pad).ceil() as usize).min(w));
            y1 = y1.max(((y + pad).ceil() as usize).min(h));
        }
    }
    (x0 < x1 && y0 < y1).then_some((x0, y0, x1, y1))
}
fn frame(
    image: &Pixmap,
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    delay: u16,
) -> gif::Frame<'static> {
    let w = image.width() as usize;
    let mut rgb = Vec::with_capacity((x1 - x0) * (y1 - y0) * 3);
    for row in image.data().chunks_exact(w * 4).take(y1).skip(y0) {
        for p in row[x0 * 4..x1 * 4].chunks_exact(4) {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
    }
    let mut f = gif::Frame::from_rgb_speed((x1 - x0) as u16, (y1 - y0) as u16, &rgb, 20);
    f.left = x0 as u16;
    f.top = y0 as u16;
    f.delay = delay;
    f.dispose = gif::DisposalMethod::Keep;
    f
}

fn pair(path: &Path, bg: Pixmap, edits: &[Edit], fonts: &Fonts) -> Result<()> {
    if edits.is_empty() {
        return Err("빈 녹화".into());
    }
    let gif = path.with_extension("gif");
    let mut image = bg;
    create(&gif, |out| {
        let mut encoder = gif::Encoder::new(
            out,
            image.width().try_into()?,
            image.height().try_into()?,
            &[],
        )?;
        encoder.set_repeat(gif::Repeat::Infinite)?;
        for (i, e) in edits.iter().enumerate() {
            let rect = if i == 0 {
                (0, 0, image.width() as usize, image.height() as usize)
            } else if let Some(rect) = bounds(&image, &e.insert) {
                rect
            } else {
                continue;
            };
            for s in &e.insert {
                draw(&mut image, s, fonts);
            }
            let delay = edits.get(i + 1).map_or(150, |next| {
                (next.ms.saturating_sub(e.ms) / 10).clamp(5, 300) as u16
            });
            encoder.write_frame(&frame(&image, rect, delay))?;
        }
        encoder.into_inner()?;
        Ok(())
    })?;
    if let Err(e) = png(path, &image) {
        let _ = fs::remove_file(gif);
        return Err(e);
    }
    Ok(())
}

pub unsafe fn finish(a: &mut App, wait: bool) {
    if !a
        .export
        .as_ref()
        .is_some_and(|j| wait || j.worker.is_finished())
    {
        return;
    }
    let job = a.export.take().unwrap();
    match job.worker.join() {
        Ok(Ok(())) => {
            a.tape.accept(job.boundary);
            if !wait {
                if let Some(card) = job.card {
                    toast::show(a, card, job.png);
                }
                a.flash(if job.copied {
                    "PNG + GIF 저장 및 복사"
                } else {
                    "PNG + GIF 저장"
                });
            }
        }
        result => warning(
            a,
            &format!(
                "PNG와 GIF를 저장하지 못했습니다. 녹화 기록을 유지합니다.\n{}",
                result.ok().and_then(|r| r.err()).unwrap_or_default()
            ),
        ),
    }
    if !wait {
        lesson::hud(a);
    }
}
unsafe fn warning(a: &App, msg: &str) {
    MessageBoxW(
        a.toolbar,
        wide(msg).as_ptr(),
        wide("Inkboard 캡처").as_ptr(),
        MB_ICONWARNING,
    );
}

pub unsafe fn capture(a: &mut App, select: bool) {
    if a.region.is_some() {
        return;
    }
    finish(a, false);
    if a.export.is_some() {
        warning(
            a,
            "이전 GIF를 저장 중입니다. 저장이 끝난 뒤 다시 캡처하세요.",
        );
        return;
    }
    if a.drawing {
        return;
    }
    text::commit_text(a);
    pages::sync(a);
    if a.tape.playing.is_some() {
        a.tape.cancel_playback();
        a.redraw_all();
    }
    let recording = a.tape.recording.is_some();
    if recording && !a.visible {
        warning(a, "판서를 보이게 한 뒤 녹화 구간을 캡처하세요.");
        return;
    }
    let dir = capture_dir();
    if fs::create_dir_all(&dir).is_err() {
        warning(a, "캡처 폴더를 만들 수 없습니다.");
        return;
    }
    let mut t: SYSTEMTIME = std::mem::zeroed();
    GetLocalTime(&mut t);
    let stem = format!(
        "{:04}-{:02}-{:02} {:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let path = destination(&dir, &stem);
    let (w, h) = (a.w, a.h);
    let mut img = Pixmap::new(w as u32, h as u32).unwrap();
    let r = a.monitors[a.mon_idx];
    close_fly(a);
    toast::hide(a);
    ShowWindow(a.toolbar, SW_HIDE);
    let mut hidden = vec![];
    if recording {
        a.fx.hide();
        for win in [a.lesson.hud] {
            if IsWindowVisible(win) != 0 {
                ShowWindow(win, SW_HIDE);
                hidden.push(win);
            }
        }
    }
    let ok = if recording && a.board != Board::Transparent {
        img.fill(bg_color(a.board));
        true
    } else {
        // Only clear the ink pixels. Hiding the overlay HWND would hide its owned windows.
        let cleared = !recording || overlay_alpha(a, 0);
        Sleep(120);
        let ok = cleared && screen(&mut img, r);
        if recording && !overlay_alpha(a, 255) {
            a.present();
        }
        ok
    };
    if !tray::toolbar_hidden() {
        ShowWindow(a.toolbar, SW_SHOWNOACTIVATE);
    }
    for win in hidden {
        ShowWindow(win, SW_SHOWNOACTIVATE);
    }
    if recording {
        presenter::command(a, 0);
        tray::keep_top(a);
    }
    if !ok {
        warning(a, "화면을 읽지 못해 저장하지 않았습니다.");
        return;
    }
    let bg = recording.then(|| img.clone());
    if recording {
        for s in &a.shapes {
            draw_shape(&mut img.as_mut(), s, Transform::identity());
        }
    }
    if select {
        region::begin(a, img, bg, path);
    } else {
        save(a, img, bg, path, (0, 0));
    }
}

pub unsafe fn save(
    a: &mut App,
    img: Pixmap,
    bg: Option<Pixmap>,
    path: PathBuf,
    origin: (i32, i32),
) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let copied = copy_to_clipboard(a.toolbar, img.data(), w, h);
    let card = toast::make_card(img.data(), w, h, tb_scale(a.toolbar));
    if let Some(background) = bg {
        let (mut edits, boundary) = a.tape.checkpoint(&a.shapes);
        // Translate only the exported copy. The next recording still uses monitor coordinates.
        for s in edits.iter_mut().flat_map(|edit| &mut edit.insert) {
            for (x, y) in &mut s.pts {
                *x -= origin.0 as f32;
                *y -= origin.1 as f32;
            }
        }
        let mut fonts = Fonts::new();
        for s in edits
            .iter()
            .flat_map(|e| &e.insert)
            .filter(|s| s.tool == Tool::Text)
        {
            if !fonts.contains_key(&s.font) {
                if let Some(f) = text::copy_font(s.font) {
                    fonts.insert(s.font, f);
                }
            }
        }
        let dest = path.clone();
        match std::thread::Builder::new()
            .name("inkboard-gif".into())
            .spawn(move || pair(&dest, background, &edits, &fonts).map_err(|e| e.to_string()))
        {
            Ok(worker) => {
                a.export = Some(Job {
                    worker,
                    boundary,
                    png: path,
                    card,
                    copied,
                });
                lesson::hud(a);
            }
            Err(_) => warning(a, "GIF 저장을 시작하지 못했습니다. 녹화는 계속됩니다."),
        }
    } else if png(&path, &img).is_ok() {
        if let Some(card) = card {
            toast::show(a, card, path);
        }
        a.flash(if copied {
            "캡처 저장 + 클립보드 복사"
        } else {
            "캡처 저장됨"
        });
    } else {
        warning(a, "PNG 저장에 실패했습니다.");
    }
}

unsafe fn overlay_alpha(a: &App, alpha: u8) -> bool {
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let src = POINT { x: 0, y: 0 };
    let size = SIZE { cx: a.w, cy: a.h };
    UpdateLayeredWindow(
        a.overlay,
        null_mut(),
        null(),
        &size,
        a.mem_dc,
        &src,
        0,
        &blend,
        ULW_ALPHA,
    ) != 0
}
#[cfg(target_os = "macos")]
unsafe fn screen(img: &mut Pixmap, r: RECT) -> bool {
    match capture_screen(r) {
        Some(v) if v.len() == img.data().len() => { img.data_mut().copy_from_slice(&v); true }
        _ => false,
    }
}
#[cfg(windows)]
unsafe fn screen(img: &mut Pixmap, r: RECT) -> bool {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let sdc = GetDC(null_mut());
    let mdc = CreateCompatibleDC(sdc);
    let hbm = CreateCompatibleBitmap(sdc, w, h);
    let old = SelectObject(mdc, hbm);
    let ok = BitBlt(mdc, 0, 0, w, h, sdc, r.left, r.top, SRCCOPY | CAPTUREBLT) != 0;
    SelectObject(mdc, old);
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let lines = GetDIBits(
        mdc,
        hbm,
        0,
        h as u32,
        img.data_mut().as_mut_ptr() as _,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    DeleteObject(hbm);
    DeleteDC(mdc);
    ReleaseDC(null_mut(), sdc);
    for c in img.data_mut().chunks_exact_mut(4) {
        c[3] = 255;
    }
    ok && lines == h
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    fn ink(x: f32) -> Shape {
        Shape {
            tool: Tool::Line,
            width: 6.,
            color: [220, 60, 40],
            pts: vec![(x, 6.), (x, 26.)],
            font: 0,
            text: String::new(),
        }
    }
    fn canvas(w: u32, h: u32) -> Pixmap {
        let mut image = Pixmap::new(w, h).unwrap();
        image.fill(Color::WHITE);
        image
    }
    #[test]
    fn export_segment() {
        let dir = PathBuf::from("target").join(format!("ink-export-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = destination(&dir, "pair");
        let mut tape = tape::Tape::default();
        let mut live = vec![];
        tape.start(&live);
        live.push(Rc::new(ink(10.)));
        tape.pending = true;
        tape.commit(&live);
        live.clear();
        tape.pending = true;
        tape.commit(&live);
        live.push(Rc::new(ink(40.)));
        tape.pending = true;
        let (edits, boundary) = tape.checkpoint(&live);
        pair(&path, canvas(64, 32), &edits, &Fonts::new()).unwrap();
        let png = Pixmap::load_png(&path).unwrap();
        assert_eq!(png.pixel(10, 15).unwrap().red(), 255);
        assert_eq!(png.pixel(40, 15).unwrap().red(), 220);
        let gif_path = path.with_extension("gif");
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut reader = options.read_info(File::open(&gif_path).unwrap()).unwrap();
        let mut pixels = [0u8; 64 * 32 * 4];
        let mut states = vec![];
        while let Some(frame) = reader.read_next_frame().unwrap() {
            assert!(frame.delay > 0);
            let w = frame.width as usize;
            for (y, row) in frame.buffer.chunks_exact(w * 4).enumerate() {
                let j = ((frame.top as usize + y) * 64 + frame.left as usize) * 4;
                pixels[j..j + w * 4].copy_from_slice(row);
            }
            states.push((pixels[(15 * 64 + 10) * 4], pixels[(15 * 64 + 40) * 4]));
        }
        assert_eq!(states, [(255, 255), (255, 220)]);
        drop(reader);
        live.push(Rc::new(ink(50.)));
        tape.pending = true;
        tape.commit(&live);
        tape.accept(boundary);
        let (next, _) = tape.checkpoint(&live);
        assert_eq!(next.len(), 2);
        assert_eq!(next[0].insert[0].pts[0].0, 40.);
        assert_eq!(next[1].insert[0].pts[0].0, 50.);
        assert_ne!(destination(&dir, "pair"), path);
        fs::remove_file(&gif_path).unwrap();
        assert!(pair(&path, canvas(64, 32), &next, &Fonts::new()).is_err());
        assert!(!gif_path.exists());
        assert_eq!(tape.checkpoint(&live).0.len(), 2);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    #[ignore = "Create a synthetic whiteboard sample for the README"]
    fn readme_example() {
        let mut edits = vec![Edit {
            ms: 0,
            at: 0,
            remove: 0,
            insert: vec![],
        }];
        let navy = [32, 50, 75];
        let blue = [28, 80, 175];
        let red = [215, 65, 51];
        let mut add = |tool, pts, width, color, text: &str| {
            edits.push(Edit {
                ms: edits.len() as u64 * 480,
                at: edits.len() - 1,
                remove: 0,
                insert: vec![Shape {
                    tool,
                    pts,
                    width,
                    color,
                    text: text.into(),
                    font: 0,
                }],
            });
        };
        let a = (85., 55.);
        let b = (85., 235.);
        let c = (325., 235.);
        add(Tool::Line, vec![a, b], 4., navy, "");
        add(Tool::Line, vec![b, c], 4., navy, "");
        add(
            Tool::Pen,
            vec![(85., 215.), (105., 215.), (105., 235.)],
            3.,
            navy,
            "",
        );
        add(Tool::Line, vec![a, c], 5., blue, "");
        add(Tool::Text, vec![(46., 128.)], 26., navy, "3");
        add(Tool::Text, vec![(195., 243.)], 26., navy, "4");
        add(Tool::Text, vec![(206., 95.)], 28., blue, "x");
        add(Tool::Text, vec![(365., 58.)], 25., navy, "x² = 3² + 4²");
        add(Tool::Text, vec![(365., 108.)], 25., navy, "x² = 25");
        add(Tool::Text, vec![(365., 169.)], 32., blue, "x = 5");
        add(
            Tool::Pen,
            vec![(363., 218.), (385., 216.), (420., 217.), (468., 215.)],
            4.,
            red,
            "",
        );
        add(Tool::Ellipse, vec![(190., 86.), (241., 138.)], 3., red, "");
        let fonts = Fonts::from([(0, text::copy_font(0).unwrap())]);
        let p = destination(Path::new("target"), "inkboard-example");
        pair(&p, canvas(620, 300), &edits, &fonts).unwrap();
        println!("{}", p.display());
    }
}
