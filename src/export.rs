//! 화면 캡처: PNG로 저장하고 클립보드에 넣는다. 녹화 중이면 배경 한 장과 획 순서로 GIF도 만든다.
//! GIF는 다른 스레드에서 만든다. 필요한 그림과 글꼴을 넘겨받으므로 앱 상태를 건드리지 않는다.
use crate::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    thread::JoinHandle,
};
use tape::Edit;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Fonts = std::collections::HashMap<usize, text::Font>;

/// 저장 중인 GIF
pub struct Job {
    worker: JoinHandle<std::result::Result<(), Failed>>,
    boundary: tape::Boundary,
    png: PathBuf,
    card: Option<Surface>,
}

/// GIF를 만드는 데 필요한 것. 그동안 쪽을 넘기면 녹화가 새로 시작되므로, 다시 저장할 수 있게 실패하면 돌려받는다
struct Work { to: PathBuf, bg: Pixmap, edits: Vec<Edit>, fonts: Fonts }
/// 저장하지 못한 까닭과 하던 일
type Failed = (String, Box<Work>);

/// 같은 이름의 PNG나 GIF가 없는 경로
pub fn destination(dir: &Path, stem: &str) -> PathBuf {
    (1..)
        .map(|i| dir.join(if i == 1 { format!("{stem}.png") } else { format!("{stem} ({i}).png") }))
        .find(|p| !p.exists() && !p.with_extension("gif").exists())
        .unwrap()
}

/// 새 파일을 만든다. 도중에 실패하면 쓰다 만 파일을 지운다.
fn create(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> Result<()>) -> Result<()> {
    let mut out = BufWriter::new(OpenOptions::new().create_new(true).write(true).open(path)?);
    let result = write(&mut out).and_then(|_| Ok(out.flush()?));
    drop(out);
    if result.is_err() { let _ = fs::remove_file(path); }
    result
}

fn png(path: &Path, img: &Pixmap) -> Result<()> {
    let mut pixels = img.data().to_vec();
    for c in pixels.chunks_exact_mut(4) { c.swap(0, 2); }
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

fn draw(img: &mut Pixmap, s: &Shape, fonts: &Fonts, t: Transform) {
    let pm = &mut img.as_mut();
    match fonts.get(&s.font) {
        Some(font) if s.tool == Tool::Text => text::draw_with_font(pm, s, t, font),
        _ if s.tool == Tool::Text => {}
        _ => draw_shape(pm, s, t),
    }
}

/// 새 획이 칠해지는 부분. 프레임마다 화면 전체를 담지 않고 이 부분만 담는다.
fn bounds(img: &Pixmap, strokes: &[Shape]) -> Option<RECT> {
    let area = strokes.iter().fold(None, |r, s| join(r, Some(ink_area(s))))?;
    clip(area, img.width() as i32, img.height() as i32)
}

fn frame(img: &Pixmap, r: RECT) -> gif::Frame<'static> {
    let (x0, y0, x1, y1) = (r.left as usize, r.top as usize, r.right as usize, r.bottom as usize);
    let mut rgb = Vec::with_capacity((x1 - x0) * (y1 - y0) * 3);
    for row in img.data().chunks_exact(img.width() as usize * 4).take(y1).skip(y0) {
        for p in row[x0 * 4..x1 * 4].chunks_exact(4) { rgb.extend_from_slice(&[p[2], p[1], p[0]]); }
    }
    let mut f = gif::Frame::from_rgb_speed((x1 - x0) as u16, (y1 - y0) as u16, &rgb, 20);
    (f.left, f.top) = (x0 as u16, y0 as u16);
    f.dispose = gif::DisposalMethod::Keep;
    f
}

/// PNG와 GIF를 함께 저장한다. 하나라도 실패하면 둘 다 남기지 않는다.
fn pair(path: &Path, mut img: Pixmap, edits: &[Edit], fonts: &Fonts) -> Result<()> {
    if edits.is_empty() { return Err("빈 녹화".into()); }
    let gif = path.with_extension("gif");
    create(&gif, |out| {
        let mut encoder = gif::Encoder::new(out, img.width().try_into()?, img.height().try_into()?, &[])?;
        encoder.set_repeat(gif::Repeat::Infinite)?;
        let whole = RECT { left: 0, top: 0, right: img.width() as i32, bottom: img.height() as i32 };
        let mut order = vec![];
        let mut frames = vec![];
        for (i, e) in edits.iter().enumerate() {
            // 뒤에 끼워 넣을 자리를 셀 때는 영역 밖의 획도 포함한다
            let top = e.at == order.len();
            order.splice(e.at..e.at, e.insert.iter().map(|s| (i, s)));
            let Some(r) = (if i == 0 { Some(whole) } else { bounds(&img, &e.insert) }) else { continue };
            frames.push((i, r, top));
        }
        let bg = frames.iter().any(|&(_, _, top)| !top).then(|| img.clone());
        // 다음 장면이 언제 나오는지 알아야 보여 줄 시간이 정해지므로 한 장면씩 늦게 적는다
        let mut last: Option<(gif::Frame, u64)> = None;
        for &(i, r, top) in &frames {
            let e = &edits[i];
            let rect = tiny_skia::IntRect::from_ltrb(r.left, r.top, r.right, r.bottom).unwrap();
            let before = (i > 0).then(|| img.clone_rect(rect).unwrap());
            if top {
                for s in &e.insert { draw(&mut img, s, fonts, Transform::identity()); }
            } else {
                // 형광펜이 두 번 칠해지지 않도록 이 부분만 배경부터 다시 그린다
                let mut part = bg.as_ref().unwrap().clone_rect(rect).unwrap();
                let t = Transform::from_translate(-r.left as f32, -r.top as f32);
                for &(j, s) in &order {
                    if j > i { continue; }
                    let b = ink_area(s);
                    if b.2 < r.left as f32 || b.0 > r.right as f32 || b.3 < r.top as f32 || b.1 > r.bottom as f32 { continue; }
                    draw(&mut part, s, fonts, t);
                }
                let (stride, row) = (img.width() as usize * 4, part.width() as usize * 4);
                for (y, line) in part.data().chunks_exact(row).enumerate() {
                    let at = (r.top as usize + y) * stride + r.left as usize * 4;
                    img.data_mut()[at..at + row].copy_from_slice(line);
                }
            }
            // 도형의 범위만 걸치고 보이는 것은 그대로면 장면으로 치지 않는다
            if before.is_some_and(|b| b.data() == img.clone_rect(rect).unwrap().data()) { continue; }
            if let Some((mut f, ms)) = last.replace((frame(&img, r), e.ms)) {
                f.delay = (e.ms.saturating_sub(ms) / 10).clamp(5, 300) as u16;
                encoder.write_frame(&f)?;
            }
        }
        if let Some((mut f, _)) = last {
            f.delay = 150;
            encoder.write_frame(&f)?;
        }
        encoder.into_inner()?;
        Ok(())
    })?;
    png(path, &img).inspect_err(|_| { let _ = fs::remove_file(&gif); })
}

/// 다 만든 GIF를 마무리한다. `wait`이면 끝날 때까지 기다린다(앱을 끝낼 때).
pub unsafe fn finish(a: &mut App, wait: bool) {
    let Some(Job { worker, boundary, png, card }) = a.export.take_if(|j| wait || j.worker.is_finished()) else { return };
    match worker.join() {
        Ok(Ok(())) => {
            a.tape.accept(boundary);
            if !wait {
                if let Some(card) = card { toast::show(a, card, png); }
                a.show_saved();
            }
        }
        Ok(Err((why, mut work))) if !wait => {
            a.export_asking = true; // 묻는 동안에는 단축키로 새 캡처를 시작하지 않는다
            let again = ask(a.toolbar, &format!("PNG와 GIF를 저장하지 못했습니다. 다시 저장할까요?\n{why}"), ["저장 안 함", "다시 저장"], false);
            a.export_asking = false;
            if again {
                // 그사이 저장 폴더를 바꿨을 수 있다
                let dir = capture_dir();
                let _ = fs::create_dir_all(&dir);
                work.to = destination(&dir, &png.file_stem().unwrap_or_default().to_string_lossy());
                start(a, work, boundary, card);
            }
        }
        result => {
            let why = result.ok().and_then(|r| r.err()).map(|f| f.0).unwrap_or_default();
            warn(a.toolbar, &format!("PNG와 GIF를 저장하지 못했습니다.\n{why}"));
        }
    }
    if !wait { lesson::hud(a); }
}

/// GIF를 따로 도는 스레드에서 만든다.
unsafe fn start(a: &mut App, work: Box<Work>, boundary: tape::Boundary, card: Option<Surface>) {
    let png = work.to.clone();
    let worker = std::thread::Builder::new().name("inkboard-gif".into()).spawn(move || {
        let done = pair(&work.to, work.bg.clone(), &work.edits, &work.fonts);
        done.map_err(|e| (e.to_string(), work))
    });
    match worker {
        Ok(worker) => {
            a.export = Some(Job { worker, boundary, png, card });
            lesson::hud(a);
        }
        Err(_) => warn(a.toolbar, "GIF 저장을 시작하지 못했습니다. 녹화는 계속됩니다."),
    }
}

/// 판서 화면을 캡처한다. `select`면 저장할 부분을 끌어서 고르게 한다.
pub unsafe fn capture(a: &mut App, select: bool) {
    if a.region.is_some() { return; }
    finish(a, false);
    if a.export_asking { return; }
    if a.export.is_some() { return warn(a.toolbar, "이전 GIF를 저장 중입니다. 저장이 끝난 뒤 다시 캡처하세요."); }
    a.settle();
    text::commit_text(a);
    pages::sync(a);
    if a.tape.playing.is_some() {
        a.tape.cancel_playback();
        a.redraw_all();
        lesson::hud(a);
    }
    let recording = a.tape.recording.is_some();
    if recording && !a.visible { return warn(a.toolbar, "판서를 보이게 한 뒤 녹화 구간을 캡처하세요."); }
    let dir = capture_dir();
    if fs::create_dir_all(&dir).is_err() { return warn(a.toolbar, "캡처 폴더를 만들 수 없습니다."); }
    let mut t: SYSTEMTIME = std::mem::zeroed();
    GetLocalTime(&mut t);
    let stem = format!("{:04}-{:02}-{:02} {:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let path = destination(&dir, &stem);
    let Some(mut img) = Pixmap::new(a.w as u32, a.h as u32) else { return };

    // 찍는 동안 우리 창을 감춘다. 녹화 중이면 판서를 뺀 배경이 필요해서 판서와 발표 효과도 감춘다
    close_fly(a);
    toast::hide(a);
    ShowWindow(a.toolbar, SW_HIDE);
    let hud = recording && IsWindowVisible(a.lesson.hud) != 0;
    if recording { a.fx.hide(); }
    if hud { ShowWindow(a.lesson.hud, SW_HIDE); }
    let ok = if recording && a.board != Board::Transparent {
        img.fill(bg_color(a.board));
        true
    } else {
        // 판서 창을 숨기면 그 위의 우리 창까지 사라지므로 투명하게만 만든다
        let alpha = |a: &App, v| a.view.as_ref().is_some_and(|s| s.show(a.overlay, None, v, None));
        let cleared = !recording || alpha(a, 0);
        Sleep(120);
        let ok = cleared && screen(&mut img, a.monitors[a.mon_idx]);
        if recording && !alpha(a, 255) { a.present(); }
        ok
    };
    if !a.toolbar_hidden { ShowWindow(a.toolbar, SW_SHOWNOACTIVATE); }
    if hud { ShowWindow(a.lesson.hud, SW_SHOWNOACTIVATE); }
    if recording {
        presenter::command(a, 0);
        keep_top(a);
    }
    if !ok { return warn(a.toolbar, "화면을 읽지 못해 저장하지 않았습니다."); }

    let bg = recording.then(|| img.clone());
    if recording {
        for s in &a.shapes { draw_shape(&mut img.as_mut(), s, Transform::identity()); }
    }
    if select { region::begin(a, img, bg, path); } else { save(a, img, bg, path, (0, 0)); }
}

/// 찍은 그림을 클립보드에 넣고 저장한다. `bg`가 있으면 GIF도 만든다. `origin`은 판서 화면에서 그림의 왼쪽 위 자리다.
pub unsafe fn save(a: &mut App, img: Pixmap, bg: Option<Pixmap>, path: PathBuf, origin: (i32, i32)) {
    let copy = |a: &App| copy_to_clipboard(a.toolbar, img.data(), img.width() as i32, img.height() as i32);
    let copied = copy(a);
    save_files(a, &img, bg, path, origin);
    // 다른 프로그램이 잠시 쓰고 있었을 수 있어 한 번 더 해 본다
    if !copied && !copy(a) { warn(a.toolbar, "캡처한 그림을 클립보드에 복사하지 못했습니다. 다른 프로그램이 클립보드를 쓰고 있습니다."); }
}

unsafe fn save_files(a: &mut App, img: &Pixmap, bg: Option<Pixmap>, path: PathBuf, origin: (i32, i32)) {
    let card = toast::make_card(img, tb_scale(a.toolbar));
    let Some(bg) = bg else {
        if png(&path, img).is_err() { return warn(a.toolbar, "PNG 저장에 실패했습니다."); }
        if let Some(card) = card { toast::show(a, card, path); }
        return a.show_saved();
    };
    let (mut edits, boundary) = a.tape.checkpoint(&a.shapes);
    let mut fonts = Fonts::new();
    for s in edits.iter_mut().flat_map(|e| &mut e.insert) {
        for (x, y) in &mut s.pts { (*x, *y) = (*x - origin.0 as f32, *y - origin.1 as f32); }
        if s.tool == Tool::Text { fonts.entry(s.font).or_insert_with(|| text::font(s.font)); }
    }
    start(a, Box::new(Work { to: path, bg, edits, fonts }), boundary, card);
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
    let Some(mut shot) = Surface::new(img.width() as i32, img.height() as i32) else { return false };
    let dc = GetDC(null_mut());
    let ok = BitBlt(shot.dc(), 0, 0, shot.w, shot.h, dc, r.left, r.top, SRCCOPY | CAPTUREBLT) != 0;
    ReleaseDC(null_mut(), dc);
    img.data_mut().copy_from_slice(shot.pixels());
    for p in img.data_mut().chunks_exact_mut(4) { p[3] = 255; }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    fn ink(x: f32) -> Shape {
        Shape { tool: Tool::Line, width: 6., color: [220, 60, 40], pts: vec![(x, 6.), (x, 26.)], font: 0, rich: false, text: String::new() }
    }
    fn canvas(w: u32, h: u32) -> Pixmap {
        let mut image = Pixmap::new(w, h).unwrap();
        image.fill(Color::WHITE);
        image
    }
    fn frames(path: &Path) -> Vec<(u16, Vec<u8>)> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut reader = options.read_info(File::open(path).unwrap()).unwrap();
        let width = reader.width() as usize;
        let mut pixels = vec![0; width * reader.height() as usize * 4];
        let mut states = vec![];
        while let Some(frame) = reader.read_next_frame().unwrap() {
            assert!(frame.delay > 0);
            let w = frame.width as usize;
            for (y, row) in frame.buffer.chunks_exact(w * 4).enumerate() {
                let j = ((frame.top as usize + y) * width + frame.left as usize) * 4;
                pixels[j..j + w * 4].copy_from_slice(row);
            }
            states.push((frame.delay, pixels.clone()));
        }
        states
    }
    /// 저장하는 동안 쪽을 넘겨 녹화가 새로 시작됐어도, 실패한 GIF를 다시 저장하면 앞 쪽의 획이 들어간다
    #[test]
    fn a_failed_gif_can_be_saved_again_after_a_page_turn() {
        let mut a = App::for_test(80, 40);
        a.tape.start(&[]);
        a.add_shape(ink(30.));
        a.tape.pending = true;
        let nowhere = config::dir().join("없는 폴더").join("다시 저장.png");
        unsafe { save_files(&mut a, &canvas(80, 40), Some(canvas(80, 40)), nowhere, (0, 0)); }
        a.tape.start(&[]);
        let begun = a.tape.recording;
        while !a.export.as_ref().unwrap().worker.is_finished() { std::thread::sleep(std::time::Duration::from_millis(5)); }
        unsafe { finish(&mut a, false); } // 시험에서는 묻는 말에 예로 답한다
        let png = a.export.as_ref().expect("다시 저장하는 중").png.clone();
        unsafe { finish(&mut a, true); }
        let shots = frames(&png.with_extension("gif"));
        assert!(png.exists() && shots.len() == 2 && shots[0].1 != shots[1].1);
        assert_eq!(a.tape.recording, begun, "새 쪽의 녹화는 그대로다");
        for f in [png.clone(), png.with_extension("gif")] { fs::remove_file(f).unwrap(); }
    }

    fn render(name: &str, edits: &[Edit]) -> (Pixmap, Vec<(u16, Vec<u8>)>) {
        fs::create_dir_all("target").unwrap();
        let path = destination(Path::new("target"), &format!("{name}-{}", std::process::id()));
        pair(&path, canvas(64, 32), edits, &Fonts::new()).unwrap();
        let png = Pixmap::load_png(&path).unwrap();
        let gif = path.with_extension("gif");
        let states = frames(&gif);
        fs::remove_file(gif).unwrap();
        fs::remove_file(path).unwrap();
        (png, states)
    }
    #[test]
    fn changed_pen_stays_under_highlighter() {
        let pen = Rc::new(Shape { tool: Tool::Pen, pts: vec![(20., 16.), (44., 16.)], ..ink(10.) });
        let mark = Rc::new(Shape { tool: Tool::Highlighter, color: [245, 210, 40], width: 12., ..ink(32.) });
        let mut live = [pen, mark];
        let mut tape = tape::Tape::default();
        tape.start(&live);
        Rc::make_mut(&mut live[0]).color = [30, 60, 160];
        tape.pending = true;
        let (edits, _) = tape.checkpoint(&live);
        let (png, states) = render("ink-overlap", &edits);
        let mut expected = canvas(64, 32);
        for s in &live { draw_shape(&mut expected.as_mut(), s, Transform::identity()); }
        for p in expected.data_mut().chunks_exact_mut(4) { p.swap(0, 2); }
        assert_eq!(states.len(), 2);
        assert_eq!(states[0].1[(16 * 64 + 24) * 4], 255);
        assert!(states[0].1[(16 * 64 + 32) * 4 + 2] < 255);
        assert!(png.data() == expected.data());
        assert!(states[1].1 == png.data());
    }
    #[test]
    fn cropped_delays_skip_outside_strokes() {
        let mut edits = vec![Edit { ms: 0, at: 0, remove: 0, insert: vec![] }];
        for (ms, at, x) in [(100, 0, 10.), (200, 0, 90.), (500, 1, 12.), (700, 3, 80.), (900, 4, -30.)] {
            edits.push(Edit { ms, at, remove: 0, insert: vec![ink(x)] });
        }
        // 테두리는 모두 밖에 있고 범위만 걸친 사각형
        let ring = Shape { tool: Tool::Rect, pts: vec![(-40., -40.), (140., 90.)], ..ink(0.) };
        edits.push(Edit { ms: 1500, at: 5, remove: 0, insert: vec![ring] });
        edits[3].insert[0].color = [30, 60, 160];
        let (_, states) = render("ink-crop", &edits);
        assert_eq!(states.iter().map(|s| s.0).collect::<Vec<_>>(), [10, 40, 150]);
        assert_eq!(states[2].1[(15 * 64 + 10) * 4], 220);
        assert_eq!(states[2].1[(15 * 64 + 14) * 4], 30);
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
        let states: Vec<_> = frames(&gif_path).iter().map(|(_, p)| (p[(15 * 64 + 10) * 4], p[(15 * 64 + 40) * 4])).collect();
        assert_eq!(states, [(255, 255), (255, 220)]);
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
                    font: 0, rich: false,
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
        let fonts = Fonts::from([(0, text::font(0))]);
        let p = destination(Path::new("target"), "inkboard-example");
        pair(&p, canvas(620, 300), &edits, &fonts).unwrap();
        println!("{}", p.display());
    }
}
