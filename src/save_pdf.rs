//! 판서를 담은 PDF 만들기. 원래 PDF의 글자와 그림은 그대로 두고 쪽마다 판서 그림을 한 장 겹친다.
//! 손상된 PDF를 읽다가 멈춰도 판서 앱은 살아 있게, 자기 자신을 `--save-pdf`로 실행한 다른 프로세스가 만든다.
use crate::*;
use lopdf::{content::Content, dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::{io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

/// 판서 그림의 폭. A4로 인쇄하면 290dpi쯤 된다
const WIDE: i32 = 2400;
const NAME: &str = "InkboardInk";

type Result<T> = std::result::Result<T, String>;

/// 만들고 있는 PDF
pub struct Job { child: Child, to: PathBuf }

/// 지금 보는 PDF를 판서와 함께 캡처 폴더에 저장한다.
pub unsafe fn start(a: &mut App) {
    a.ready();
    let Some(pages::View { id, .. }) = a.pages.view else { return };
    if a.saving.is_some() { return warn(a.toolbar, "앞서 고른 PDF를 저장하고 있습니다. 끝난 뒤 다시 누르세요."); }
    if !pages::flush(a) { return warn(a.toolbar, "PDF 판서를 저장할 수 없습니다. 저장 공간을 확인하세요."); }
    if !pages::has_ink(id) { return warn(a.toolbar, "이 PDF에는 아직 판서가 없습니다."); }
    let Some(from) = documents::path_of(id) else { return warn(a.toolbar, "PDF 파일을 찾지 못했습니다. PDF를 다시 연 뒤 저장하세요.") };
    let dir = capture_dir();
    if std::fs::create_dir_all(&dir).is_err() { return warn(a.toolbar, "저장 폴더를 만들 수 없습니다."); }
    let to = free_name(&dir, &Path::new(&from).file_stem().unwrap_or_default().to_string_lossy());
    let mut run = match std::env::current_exe() { Ok(me) => Command::new(me), Err(_) => return };
    run.arg("--save-pdf").arg(&from).arg(format!("{id:x}")).arg(&to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    match run.spawn() {
        Ok(child) => { a.saving = Some(Job { child, to }); lesson::hud(a); }
        Err(_) => warn(a.toolbar, "PDF 저장을 시작하지 못했습니다."),
    }
}

/// 다 만들었으면 알린다. 타이머에서 부른다.
pub unsafe fn finish(a: &mut App) {
    let Some(mut job) = a.saving.take_if(|j| !matches!(j.child.try_wait(), Ok(None))) else { return };
    lesson::hud(a);
    let done = job.child.wait().is_ok_and(|s| s.success()) && job.to.exists();
    let name = job.to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if done {
        if ask(a.toolbar, &format!("판서를 담은 PDF를 저장했습니다.\n{name}"), ["닫기", "열기"], false) { open_path(&job.to); }
        return;
    }
    let mut why = vec![];
    if let Some(e) = &mut job.child.stderr { let _ = e.take(2000).read_to_end(&mut why); }
    let why = String::from_utf8_lossy(&why).lines().find_map(|l| l.strip_prefix("이유: ").map(str::to_string)).unwrap_or("PDF 파일이 손상되었거나 지원하지 않는 형식입니다.".into());
    warn(a.toolbar, &format!("판서를 담은 PDF를 저장하지 못했습니다.\n{why}"));
}

fn free_name(dir: &Path, stem: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{stem} (판서).pdf") } else { format!("{stem} (판서 {i}).pdf") })).find(|p| !p.exists()).unwrap()
}

/// `--save-pdf 원본 문서번호 저장할곳`으로 실행됐을 때. 끝난 상태를 종료 코드로 알린다.
pub fn run(mut args: impl Iterator<Item = String>) -> i32 {
    let (Some(from), Some(id), Some(to)) = (args.next(), args.next().and_then(|s| usize::from_str_radix(&s, 16).ok()), args.next()) else { return 2 };
    text::init_fonts();
    match write(&from, id, Path::new(&to)) {
        Ok(()) => 0,
        Err(e) => { eprintln!("이유: {e}"); 1 }
    }
}

fn write(from: &str, id: usize, to: &Path) -> Result<()> {
    let mut doc = Document::load(from).map_err(|e| if matches!(e, lopdf::Error::InvalidPassword) { LOCKED.to_string() } else { "PDF 파일을 읽지 못했습니다.".into() })?;
    if doc.is_encrypted() || doc.was_encrypted() { return Err(LOCKED.into()); }
    let mut drawn = 0;
    for (page, at) in doc.get_pages() {
        let view = pages::View { id, page: page as usize, x: 0, y: 0, w: WIDE };
        let ink = pages::load(view).map_err(|_| format!("{page}쪽의 판서 파일을 읽지 못했습니다."))?;
        if ink.is_empty() { continue; }
        drawn += overlay(&mut doc, at, &ink).ok_or(format!("{page}쪽의 크기를 알 수 없습니다."))? as usize;
    }
    if drawn == 0 { return Err("PDF의 쪽에 걸친 판서가 없습니다.".into()); }
    if doc.version.as_str() < "1.4" { doc.version = "1.4".into(); } // 투명한 그림은 1.4부터 있다
    let mut out = vec![];
    doc.save_to(&mut out).map_err(|_| "PDF를 만들지 못했습니다.")?;
    config::write(to, out).map_err(|e| e.to_string())
}
const LOCKED: &str = "암호나 권한이 걸린 PDF는 저장할 수 없습니다.";

/// 쪽이 직접 갖고 있거나 위에서 물려받은 값
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = page;
    for _ in 0..64 {
        let d = doc.get_dictionary(at).ok()?;
        if let Ok(v) = d.get_deref(key, doc) { return Some(v.clone()); }
        at = d.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// 왼쪽, 아래, 오른쪽, 위
fn area(doc: &Document, page: ObjectId, key: &[u8]) -> Option<[f32; 4]> {
    let v = inherited(doc, page, key)?;
    let n: Vec<f32> = v.as_array().ok()?.iter().filter_map(|o| doc.dereference(o).ok()?.1.as_float().ok()).collect();
    let [a, b, c, d] = n[..] else { return None };
    Some([a.min(c), b.min(d), a.max(c), b.max(d)])
}

/// 화면에 보이는 쪽. 잘린 부분을 빼고 돌려 놓은 모습이다
struct Sheet { area: [f32; 4], turn: i64 }

impl Sheet {
    fn of(doc: &Document, page: ObjectId) -> Option<Self> {
        let media = area(doc, page, b"MediaBox")?;
        let crop = area(doc, page, b"CropBox").unwrap_or(media);
        let cut = [crop[0].max(media[0]), crop[1].max(media[1]), crop[2].min(media[2]), crop[3].min(media[3])];
        let area = if cut[2] > cut[0] && cut[3] > cut[1] { cut } else { media };
        let turn = inherited(doc, page, b"Rotate").and_then(|r| r.as_i64().ok()).unwrap_or(0).rem_euclid(360);
        (area[2] > area[0] && area[3] > area[1]).then_some(Self { area, turn })
    }

    fn size(&self) -> (f32, f32) {
        let (w, h) = (self.area[2] - self.area[0], self.area[3] - self.area[1]);
        if matches!(self.turn, 90 | 270) { (h, w) } else { (w, h) }
    }

    /// 보이는 쪽의 왼쪽 위에서 잰 자리를 PDF 좌표로
    fn point(&self, u: f32, v: f32) -> (f32, f32) {
        let [x0, y0, x1, y1] = self.area;
        match self.turn { 90 => (x0 + v, y0 + u), 180 => (x1 - u, y0 + v), 270 => (x1 - v, y1 - u), _ => (x0 + u, y1 - v) }
    }
}

/// 투명하지 않은 부분: 왼쪽, 위, 오른쪽, 아래
fn inked(p: &Pixmap) -> Option<[usize; 4]> {
    let w = p.width() as usize;
    let mut r: Option<[usize; 4]> = None;
    for (y, row) in p.data().chunks_exact(w * 4).enumerate() {
        let Some(l) = row.chunks_exact(4).position(|p| p[3] > 0) else { continue };
        let e = w - row.rchunks_exact(4).position(|p| p[3] > 0).unwrap();
        r = Some(r.map_or([l, y, e, y + 1], |r| [r[0].min(l), r[1], r[2].max(e), y + 1]));
    }
    r
}

/// 그 쪽에 판서를 겹친다. 쪽 안에 걸친 판서가 없으면 Some(false)
fn overlay(doc: &mut Document, page: ObjectId, ink: &[std::rc::Rc<Shape>]) -> Option<bool> {
    let sheet = Sheet::of(doc, page)?;
    let (w, h) = sheet.size();
    let k = w / WIDE as f32;
    // 두루마리처럼 긴 쪽은 그림이 너무 커지지 않게 거칠게 그린다
    let fine = (24000. * k / h).min(1.);
    let mut pix = Pixmap::new((WIDE as f32 * fine).ceil() as u32, (h / k * fine).ceil() as u32)?;
    for s in ink { draw_shape(&mut pix.as_mut(), s, Transform::from_scale(fine, fine)); }
    let Some([l, t, r, b]) = inked(&pix) else { return Some(false) };
    let (mut rgb, mut alpha) = (Vec::with_capacity((r - l) * (b - t) * 3), Vec::with_capacity((r - l) * (b - t)));
    for row in pix.data().chunks_exact(pix.width() as usize * 4).take(b).skip(t) {
        for p in row[l * 4..r * 4].chunks_exact(4) {
            let a = p[3] as u32;
            rgb.extend([p[2], p[1], p[0]].map(|c| (c as u32 * 255 + a / 2).checked_div(a).unwrap_or(0).min(255) as u8));
            alpha.push(p[3]);
        }
    }
    let mut image = |space: &str, data: Vec<u8>, mask: Option<ObjectId>| {
        let mut d = dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => (r - l) as i64, "Height" => (b - t) as i64,
            "ColorSpace" => space, "BitsPerComponent" => 8,
        };
        if let Some(m) = mask { d.set("SMask", m); }
        let mut s = Stream::new(d, data);
        s.compress().ok()?;
        Some(doc.add_object(s))
    };
    let mask = image("DeviceGray", alpha, None)?;
    let image = image("DeviceRGB", rgb, Some(mask))?;

    // 여러 쪽이 나눠 쓰는 자원은 고치지 않고 이 쪽의 것을 따로 만든다
    let mut res = inherited(doc, page, b"Resources").and_then(|r| r.as_dict().ok().cloned()).unwrap_or_default();
    let mut images = res.get_deref(b"XObject", doc).and_then(|x| x.as_dict()).cloned().unwrap_or_else(|_| Dictionary::new());
    // 판서를 담은 PDF에 또 쓰고 저장해도 앞서 담은 그림이 남게 비어 있는 이름을 쓴다
    let name = (1..).map(|i| format!("{NAME}{i}")).find(|n| !images.has(n.as_bytes()))?;
    images.set(name.as_str(), image);
    res.set("XObject", images);

    // 원래 내용이 바꿔 놓은 좌표가 남지 않게 감싼다. 저장만 하고 되돌리지 않은 것도 되돌린다
    let old = doc.get_page_contents(page);
    let open = Content::decode(&doc.get_page_content(page)).map_or(0, |c| c.operations.iter().fold(0i32, |n, o| match o.operator.as_str() { "q" => n + 1, "Q" => (n - 1).max(0), _ => n }));
    let at = |x: usize, y: usize| sheet.point(x as f32 * k / fine, y as f32 * k / fine);
    let (o, right, up) = (at(l, b), at(r, b), at(l, t));
    let draw = format!("{}q {} {} {} {} {} {} cm /{name} Do Q\n", "\nQ".repeat(open as usize + 1) + "\n", right.0 - o.0, right.1 - o.1, up.0 - o.0, up.1 - o.1, o.0, o.1);
    let [first, last] = ["q\n".to_string(), draw].map(|s| doc.add_object(Stream::new(dictionary! {}, s.into_bytes())));
    let contents: Vec<Object> = [first].into_iter().chain(old).chain([last]).map(Object::from).collect();
    let p = doc.get_dictionary_mut(page).ok()?;
    p.set("Contents", contents);
    p.set("Resources", res);
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 한 쪽짜리 PDF. 자원과 크기는 위에서 물려받는다
    fn sample(more: Dictionary) -> (Document, ObjectId) {
        let mut doc = Document::with_version("1.3");
        let tree = doc.new_object_id();
        let text = doc.add_object(Stream::new(dictionary! {}, b"q 2 0 0 2 9 9 cm".to_vec()));
        let mut page = dictionary! { "Type" => "Page", "Parent" => tree, "Contents" => text };
        page.extend(&more);
        let page = doc.add_object(page);
        doc.objects.insert(tree, dictionary! {
            "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1, "MediaBox" => vec![0.into(), 0.into(), 400.into(), 300.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => dictionary! { "Type" => "Font" } } },
        }.into());
        let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", root);
        (doc, page)
    }

    /// 쪽의 폭을 1로 본 자리에 찍은 점
    fn dot(x: f32, y: f32) -> std::rc::Rc<Shape> {
        let w = WIDE as f32;
        std::rc::Rc::new(Shape { tool: Tool::Pen, color: [200, 30, 10], width: 24., pts: vec![(x * w, y * w), (x * w + 1., y * w)], text: String::new(), font: 0, rich: false })
    }

    /// 겹친 그림의 가운데가 PDF의 어느 자리인지
    fn center(doc: &Document, page: ObjectId) -> (f32, f32) {
        let last = *doc.get_page_contents(page).last().unwrap();
        let c = Content::decode(&doc.get_object(last).unwrap().as_stream().unwrap().content).unwrap();
        let cm = c.operations.iter().find(|o| o.operator == "cm").unwrap();
        let n: Vec<f32> = cm.operands.iter().map(|o| o.as_float().unwrap()).collect();
        (n[4] + (n[0] + n[2]) / 2., n[5] + (n[1] + n[3]) / 2.)
    }

    #[test]
    fn ink_lands_where_it_was_written() {
        let crop = |r: i64| dictionary! { "CropBox" => vec![100.into(), 50.into(), 300.into(), 150.into()], "Rotate" => r };
        // 보이는 쪽의 왼쪽에서 1/4, 위에서 폭의 1/10
        for (more, want) in [
            (dictionary! {}, (100., 260.)), (crop(0), (150., 130.)), (crop(90), (110., 75.)), (crop(180), (250., 70.)), (crop(-90), (290., 125.)),
        ] {
            let (mut doc, page) = sample(more);
            assert_eq!(overlay(&mut doc, page, &[dot(0.25, 0.1)]), Some(true));
            let got = center(&doc, page);
            assert!((got.0 - want.0).abs() < 0.5 && (got.1 - want.1).abs() < 0.5, "{got:?} ≠ {want:?}");
        }
    }

    #[test]
    fn the_page_keeps_its_own_content() {
        let (mut doc, page) = sample(dictionary! {});
        assert_eq!(overlay(&mut doc, page, &[dot(3., 3.)]), Some(false), "쪽 밖의 판서");
        assert_eq!(doc.get_page_contents(page).len(), 1);
        assert_eq!(overlay(&mut doc, page, &[dot(0.5, 0.5)]), Some(true));
        let mut out = vec![];
        doc.save_to(&mut out).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_pages()[&1];
        let d = doc.get_dictionary(page).unwrap();
        let res = d.get(b"Resources").unwrap().as_dict().unwrap();
        assert!(res.has(b"Font") && res.get(b"XObject").unwrap().as_dict().unwrap().len() == 1);
        let ops: Vec<String> = Content::decode(&doc.get_page_content(page)).unwrap().operations.into_iter().map(|o| o.operator).collect();
        assert_eq!(ops, ["q", "q", "cm", "Q", "Q", "q", "cm", "Do", "Q"]);
        // 저장한 것에 또 써서 저장한다
        let mut doc = doc;
        assert_eq!(overlay(&mut doc, page, &[dot(0.2, 0.2)]), Some(true));
        let images = inherited(&doc, page, b"Resources").unwrap().as_dict().unwrap().get(b"XObject").unwrap().as_dict().unwrap().len();
        assert_eq!(images, 2, "앞서 담은 판서도 남는다");
    }

    #[test]
    fn names_do_not_overwrite() {
        let dir = config::dir().join("save-pdf");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(free_name(&dir, "1강").ends_with("1강 (판서).pdf"));
        std::fs::write(dir.join("1강 (판서).pdf"), "").unwrap();
        assert!(free_name(&dir, "1강").ends_with("1강 (판서 2).pdf"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
