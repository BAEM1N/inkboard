//! 툴바와 설정 패널을 창 없이 그려 본다(시험에서만 쓴다).
//! `INKBOARD_SHOTS=폴더 cargo test --release pictures`를 돌리면 상태별 그림을 그 폴더에 남기고 `tests/smoke/layout.tsv`를 다시 만든다.
use super::*;

fn keep(mut pix: Pixmap, dir: &std::ffi::OsStr, name: &str) {
    for p in pix.data_mut().chunks_exact_mut(4) { p.swap(0, 2); }
    pix.save_png(std::path::Path::new(dir).join(format!("{name}.png"))).unwrap();
}

/// 버튼 이름. 동작 시험의 layout.tsv에 쓴다
fn label(act: Act) -> String {
    let tool = |t: Tool| match t { Tool::Cursor => "Cursor", Tool::Select => "Select", Tool::Pen => "Pen", Tool::Highlighter => "Highlighter", Tool::Text => "Text", Tool::Line => "Line", Tool::Dashed => "Dashed", Tool::Arrow => "Arrow", Tool::Rect => "Rect", Tool::Ellipse => "Ellipse", Tool::Eraser => "Eraser" };
    match act {
        Act::Visible => "Visible".into(), Act::PointerMenu => "PointerMenu".into(), Act::Clock => "Clock".into(), Act::Tool(t) => format!("Tool:{}", tool(t)),
        Act::PenGroup => "PenGroup".into(), Act::LineGroup => "LineGroup".into(), Act::ShapeGroup => "ShapeGroup".into(), Act::SizeBtn => "SizeBtn".into(), Act::BoardGroup => "BoardGroup".into(),
        Act::Undo => "Undo".into(), Act::Redo => "Redo".into(), Act::Clear => "Clear".into(), Act::Capture => "Capture".into(), Act::Color(i) => format!("Color:{i}"), Act::More => "More".into(),
        Act::Effect(i) => format!("Effect:{i}"), Act::FullShot => "FullShot".into(), Act::AreaShot => "AreaShot".into(), Act::Size(i) => format!("Size:{i}"),
        Act::Board(b) => format!("Board:{}", match b { Board::Transparent => "T", Board::White => "W", Board::Dark => "D" }), Act::Preset(i) => format!("Preset:{i}"),
        Act::Sv => "Sv".into(), Act::Hue => "Hue".into(), Act::MonitorPick(i) => format!("Monitor:{i}"), Act::UiScale(i) => format!("UiScale:{i}"),
        Act::DefaultShot(b) => format!("DefaultShot:{b}"), Act::OpenFolder => "OpenFolder".into(), Act::PickFolder => "PickFolder".into(), Act::Lesson(i) => format!("Lesson:{i}"),
        Act::OpenPdf => "OpenPdf".into(), Act::ClearDoc => "ClearDoc".into(), Act::FontMenu => "FontMenu".into(), Act::Shortcuts => "Shortcuts".into(), Act::Close => "Close".into(),
        Act::FontChoice(i) => format!("Font:{i}"), Act::FontPick => "FontPick".into(), Act::Back => "Back".into(), Act::FontAny(_) => "FontAny".into(), Act::FontPage(i) => format!("FontPage:{i}"), Act::ShareMenu => "ShareMenu".into(), Act::ShareOn => "ShareOn".into(), Act::ShareCopy => "ShareCopy".into(), Act::ShareBig => "ShareBig".into(), Act::SharePin => "SharePin".into(), Act::SaveDoc => "SaveDoc".into(), Act::OldLoad => "OldLoad".into(), Act::OldErase => "OldErase".into(), _ => "?".into(),
    }
}
/// 동작 시험이 누르는 버튼의 자리표. 배치를 바꿨으면 INKBOARD_SHOTS를 주고 돌려 다시 만든다
#[test]
fn layout_file_is_current() {
    let mut a = App::for_test(2560, 1440);
    for i in 1..3 { a.monitors.push(RECT { left: 2560 * i, top: 0, right: 2560 * (i + 1), bottom: 1440 }); }
    let mut out = String::new();
    let mut add = |name: &str, items: Vec<Item>| for (x, y, w, h, it) in items { if let It::Btn(act) = it { out += &format!("{name}\t{}\t{}\t{}\n", label(act), x + w / 2., y + h / 2.); } };
    add("tb", tb_items().0);
    for (n, f) in [("Pointers", Fly::Pointers), ("Shots", Fly::Shots), ("Pen", Fly::Pen), ("Line", Fly::Line), ("Shape", Fly::Shape), ("Size", Fly::Size), ("Board", Fly::Board), ("Color", Fly::Color), ("More", Fly::More), ("Font", Fly::Font), ("Fonts", Fly::Fonts), ("Share", Fly::Share)] { add(n, fly_items(f, &a).0); }
    a.share = share::Share::sample(0);
    add("Shared", fly_items(Fly::Share, &a).0);
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/smoke/layout.tsv");
    if std::env::var("INKBOARD_SHOTS").is_ok() { std::fs::write(file, &out).unwrap(); }
    // 글꼴 목록은 PC마다 다르다
    let fixed = |s: &str| s.lines().filter(|l| !l.starts_with("Font\t") && !l.ends_with("FontAny") && !l.contains("\tFontAny\t")).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(fixed(&std::fs::read_to_string(file).unwrap()), fixed(&out), "버튼 자리가 바뀌었다. INKBOARD_SHOTS=폴더 cargo test pictures 로 layout.tsv를 다시 만든다");
}

#[test]
fn draw_alerts() {
    let Some(dir) = std::env::var_os("INKBOARD_SHOTS") else { return };
    for (n, (text, buttons, danger)) in [
        ("이 PDF의 모든 쪽 판서를 지울까요?\n지우면 되돌릴 수 없습니다.", vec!["취소", "모두 지우기"], true),
        ("PNG와 GIF를 저장하지 못했습니다. 다시 저장할까요?\n액세스가 거부되었습니다. (os error 5)", vec!["저장 안 함", "다시 저장"], false),
        ("재생할 녹화가 없습니다. 먼저 GIF 함께 저장을 켜고 판서하세요.", vec!["확인"], false),
        ("다른 프로그램과 충돌하거나 등록할 수 없는 단축키입니다. 설정에서 변경하세요.\n전체 화면 캡처, 영역 드래그 캡처, 판서 보이기/숨기기, 도형 자동 보정, 최근 녹화 재생/중지", vec!["확인"], false),
        ("PDF 판서를 저장하지 못해 끝내지 않았습니다. 저장 공간을 확인하세요.\n저장하지 않고 끝내려면 종료를 한 번 더 누르세요.", vec!["확인"], false),
        ("‘전체 삭제’에 이미 지정된 단축키입니다.", vec!["확인"], false),
    ].into_iter().enumerate() {
        keep(alert::Alert::new(text, &buttons, danger, 1.5).draw().unwrap(), &dir, &format!("alert_{n}"));
    }
}

#[test]
fn draw_panels() {
    let Some(dir) = std::env::var_os("INKBOARD_SHOTS") else { return };
    let save = |a: &App, f: Fly, s: f32, hover: Option<Act>, name: &str| {
        let (items, w, h) = fly_items(f, a);
        keep(draw_items(a, items, (w * s).ceil() as u32, (h * s).ceil() as u32, s, hover).unwrap(), &dir, name);
    };
    let mut a = App::for_test(2560, 1440);
    a.pages.disabled = false;
    a.fly = Some(Fly::More);
    for i in 1..3 { a.monitors.push(RECT { left: 2560 * i, top: 0, right: 2560 * (i + 1), bottom: 1440 }); }
    a.keys.failed.iter_mut().for_each(|f| *f = false);
    save(&a, Fly::More, 2., None, "1_basic");
    a.lesson.gif = true;
    a.fx.change(17);
    a.keys.failed[0] = true;
    a.pages.view = Some(pages::View { id: 1, page: 1, x: 0, y: 0, w: 100 });
    save(&a, Fly::More, 2., Some(Act::OpenPdf), "2_on");
    save(&a, Fly::More, 1., None, "3_small");
    save(&a, Fly::Font, 2., None, "4_font");
    let s = 1.5;
    let (items, h) = tb_items();
    keep(draw_items(&a, items, ((PW + 2. * M) * s).ceil() as u32, (h * s).ceil() as u32, s, None).unwrap(), &dir, "5_toolbar");
    save(&a, Fly::More, s, Some(Act::Lesson(29)), "6_more");
    for i in 3..8 { a.monitors.push(RECT { left: 2560 * i, top: 0, right: 2560 * (i + 1), bottom: 1440 }); }
    a.mon_idx = 4;
    a.tape.playing = Some(std::time::Instant::now());
    a.keys.failed.iter_mut().for_each(|f| *f = true);
    for _ in 0..9 { a.fx.change(21); }
    { let mut f = text::fonts(); let file = f.list[0].1.clone(); f.list.push(("아주 긴 이름의 손글씨체 레귤러 Extended Light Display".into(), file)); f.cur = f.list.len() - 1; }
    save(&a, Fly::More, 2., Some(Act::PickFolder), "7_many");
    a.monitors.truncate(1);
    a.mon_idx = 0;
    a.fx.change(18);
    for _ in 0..9 { a.fx.change(21); }
    { let mut f = text::fonts(); f.cur = 0; }
    a.tape.playing = None;
    save(&a, Fly::More, 2., Some(Act::UiScale(3)), "8_one");
    a.fly = Some(Fly::Fonts);
    a.font_page = 2;
    save(&a, Fly::Fonts, 2., None, "9_fonts");
    a.fly = Some(Fly::Share);
    save(&a, Fly::Share, 2., None, "share_off");
    a.share = share::Share::sample(12);
    save(&a, Fly::Share, 2., None, "share_on");
    a.fly = Some(Fly::More);
    save(&a, Fly::More, 1.5, None, "share_more");
    a.fly = Some(Fly::Color);
    a.pick_slot = 3;
    a.color = 3;
    a.pick_hsv = rgb2hsv(a.palette[3]);
    save(&a, Fly::Color, 2., None, "color");
}

#[test]
fn draw_shortcuts() {
    let Some(dir) = std::env::var_os("INKBOARD_SHOTS") else { return };
    let mut k = shortcuts::Keys::load();
    keep(k.picture(1.5, None, None), &dir, "keys_0");
    (k.failed[4], k.failed[19]) = (true, true);
    keep(k.picture(1.5, Some(6), Some(0x41)), &dir, "keys_1");
    keep(k.picture(1.5, Some(7), Some(0)), &dir, "keys_2");
    keep(k.picture(1.0, Some(20), None), &dir, "keys_3");
}

#[cfg(windows)]
#[test]
fn draw_tray_menu() {
    let Some(dir) = std::env::var_os("INKBOARD_SHOTS") else { return };
    keep(tray::draw_menu(&App::for_test(800, 600), Some(1), 2.).unwrap(), &dir, "tray");
}

/// 마크다운과 수식을 그려 본다.
#[test]
fn draw_markup() {
    let Some(dir) = std::env::var_os("INKBOARD_SHOTS") else { return };
    let mut pix = Pixmap::new(1500, 1000).unwrap();
    pix.fill(tiny_skia::Color::WHITE);
    let left = "# 이차방정식의 근\n근의 공식은 **반드시** 외우고, *유도 과정*도 써 보세요.\n$$x=\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}$$\n## 확인할 것\n- 판별식 $D=b^2-4ac$의 부호\n  - $D>0$이면 근이 두 개\n- [x] 예제 풀기\n- [ ] ~~숙제~~ `print(\"안녕\")`\n1. 순서 목록\n> 인용한 문장\n---\n그대로: \\$5, \\# 제목 아님, 2*3*4, $10";
    let right = "### 표와 코드\n| 지표 | 식 | 값 |\n|:--|:-:|--:|\n| 정확도 | $\\frac{\\text{맞은 수}}{\\text{전체}}$ | 0.93 |\n| F1 | $\\frac{2PR}{P+R}$ | 0.9 |\n```\nfor i in range(3):\n    print(i)  # 주석\n```\n$\\int_0^\\infty e^{-x^2}dx=\\frac{\\sqrt{\\pi}}{2}$, $x_{최대}$\n$$\n\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}\\begin{pmatrix}x\\\\y\\end{pmatrix}=\\sum_{i=1}^{n}\\color{red}{w_i}x_i\n$$\n틀린 수식 $\\frac{1}{$";
    for (text, x) in [(left, 40.), (right, 800.)] {
        let mut s = Shape { tool: Tool::Text, color: [0x2b, 0x2d, 0x31], width: 28., pts: vec![(x, 30.)], text: text.into(), font: 0, rich: true };
        text::fit(&mut s);
        draw_shape(&mut pix.as_mut(), &s, Transform::identity());
    }
    keep(pix, &dir, "markup");
}
