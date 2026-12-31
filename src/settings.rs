//! ⋯ 설정 패널과 글꼴 목록. 한 줄에 한 가지씩, 이름은 왼쪽에 두고 고르거나 켜는 것은 오른쪽에 둔다.
use crate::*;
use Act::*;

const W: f32 = 332.0; // 패널 폭
const PAD: f32 = 6.0; // 패널 가장자리에서 줄까지
const GAP: f32 = 10.0; // 줄 가장자리에서 내용까지
const ROW: f32 = 34.0;
const PICK: f32 = 200.0; // 오른쪽에서 고르는 칸의 폭

struct Rows { items: Vec<Item>, y: f32 }

impl Rows {
    fn new() -> Self { Self { items: vec![], y: M + PAD } }

    /// 줄 전체가 버튼 하나다.
    fn button(&mut self, act: Act, h: f32) {
        self.items.push((M + PAD, self.y, W - 2.0 * PAD, h, It::Btn(act)));
        self.y += h;
    }

    /// 이름 오른쪽에 `acts`를 같은 폭으로 놓는다. 여럿 가운데 하나를 고르는 것이면 한 칸으로 묶고, 아니면 버튼을 띄워 놓는다.
    fn pick(&mut self, image: &'static str, name: &'static str, one: bool, acts: impl ExactSizeIterator<Item = Act>) {
        let (x, gap) = (M + W - PAD - GAP - PICK, if one { 0.0 } else { 6.0 });
        let w = (PICK + gap) / acts.len() as f32;
        self.items.push((M + PAD, self.y, W - 2.0 * PAD - PICK, ROW, It::Caption(image, name)));
        if one { self.items.push((x, self.y + 3.0, PICK, ROW - 6.0, It::Track)); }
        self.items.extend(acts.enumerate().map(|(i, act)| (x + w * i as f32, self.y, w - gap, ROW, It::Btn(act))));
        self.y += ROW;
    }

    fn line(&mut self) {
        self.items.push((M + PAD + GAP, self.y + 5.0, W - 2.0 * (PAD + GAP), 1.0, It::Sep));
        self.y += 11.0;
    }

    fn end(self) -> (Vec<Item>, f32, f32) { (self.items, W + 2.0 * M, self.y + PAD + M) }
}

pub fn layout(a: &App) -> (Vec<Item>, f32, f32) {
    let mut r = Rows::new();
    for act in [OpenPdf, Lesson(32), SaveDoc, ClearDoc] { r.button(act, ROW); }
    r.line();
    for act in [FontMenu, Lesson(25)] { r.button(act, ROW); }
    r.line();
    r.pick("camera", "기본 캡처", true, [false, true].map(DefaultShot).into_iter());
    r.pick("folder", "저장 폴더", false, [OpenFolder, PickFolder].into_iter());
    for act in [Lesson(29), Lesson(30)] { r.button(act, ROW); }
    r.pick("history", "지난 판서", false, [OldLoad, OldErase].into_iter());
    r.line();
    if a.monitors.len() > 1 { r.pick("monitor", "판서 화면", true, (0..a.monitors.len()).map(MonitorPick)); }
    r.pick("move-diagonal", "툴바 크기", true, (0..UI_SCALES.len()).map(UiScale));
    let (image, name) = if a.fx.active(17) { ("scan", "조명 크기") } else { ("zoom-in", "확대 배율") };
    r.pick(image, name, false, [Effect(20), Effect(0), Effect(21)].into_iter());
    for act in [Shortcuts, ShareMenu] { r.button(act, ROW); }
    r.line();
    r.button(Close, ROW);
    r.end()
}

/// 모든 글꼴 목록의 한 쪽에 놓는 줄 수
pub const FONT_ROWS: usize = 14;
pub fn font_pages() -> usize { text::any_count().div_ceil(FONT_ROWS).max(1) }

/// 깔려 있는 글꼴을 모두 보여 주는 목록. 휠이나 아래 버튼으로 쪽을 넘긴다. 마지막 쪽에서도 높이는 그대로 둔다.
pub fn all_fonts(a: &App) -> (Vec<Item>, f32, f32) {
    let mut r = Rows::new();
    r.button(Back, ROW);
    r.line();
    let (top, from) = (r.y, a.font_page * FONT_ROWS);
    for i in from..(from + FONT_ROWS).min(text::any_count()) { r.button(FontAny(i), 30.0); }
    r.y = top + 30.0 * FONT_ROWS as f32;
    r.line();
    r.pick("file-text", "쪽", false, [-1, 0, 1].map(FontPage).into_iter());
    r.end()
}

pub fn share_panel(a: &App) -> (Vec<Item>, f32, f32) {
    let mut r = Rows::new();
    r.button(Back, ROW);
    r.line();
    for act in [ShareOn, SharePin] { r.button(act, ROW); }
    let mut wide = |it: It, h: f32, side: f32| {
        r.items.push((M + PAD + GAP + side, r.y, W - 2.0 * (PAD + GAP + side), h, it));
        r.y += h;
    };
    if a.share.on() {
        wide(It::Note(""), 6.0, 0.0);
        wide(It::Qr, W - 2.0 * (PAD + GAP + 56.0), 56.0);
        wide(It::Note(""), 8.0, 0.0);
        wide(It::Btn(ShareCopy), ROW, 0.0);
        wide(It::Btn(ShareBig), ROW, 0.0);
    }
    wide(It::Note("같은 와이파이나 사내망에 있는 사람이"), 26.0, 0.0);
    wide(It::Note("브라우저로 이 화면을 볼 수 있습니다."), 20.0, 0.0);
    r.y += 6.0;
    r.end()
}

/// 설정 패널 자리에 여는 글꼴 목록. 글꼴이 모두 깔려 있어도 툴바보다 높아지지 않게 줄이 조금 낮다.
pub fn font_list() -> (Vec<Item>, f32, f32) {
    let mut r = Rows::new();
    r.button(Back, ROW);
    r.line();
    for i in 0..text::avail_count() { r.button(FontChoice(i), 30.0); }
    r.line();
    r.button(FontPick, ROW);
    r.end()
}

pub const FG: [u8; 3] = [232, 234, 237];
pub const MUTED: [u8; 3] = [165, 173, 187];
pub const DIM: [u8; 3] = [107, 112, 120];
pub const BLUE: [u8; 3] = [157, 184, 255];
pub const RED: [u8; 3] = [255, 160, 154];
pub const ORANGE: [u8; 3] = [255, 175, 125];

/// 설정과 거기서 여는 패널의 항목이면 그리고 true
pub fn draw(pm: &mut PixmapMut, a: &App, (x, y, w, h, it): Item, s: f32, hover: bool) -> bool {
    let (left, right, cy) = (x + GAP * s, x + w - GAP * s, y + h / 2.0);
    let image = |pm: &mut PixmapMut, name: &str, cx: f32, [r, g, b]: [u8; 3]| icon(pm, lucide(name), &hex(r, g, b), cx, cy, 16.0 * s);
    let title = |pm: &mut PixmapMut, name: &str, label: &str, color: [u8; 3]| {
        image(pm, name, left + 8.0 * s, if color == FG { MUTED } else { color });
        text::draw_ui(pm, label, left + 27.0 * s, cy, 13.5 * s, 0.0, color);
    };
    let act = match it {
        It::Caption(name, label) => { title(pm, name, label, FG); return true; }
        It::Note(line) => { text::draw_ui(pm, line, x + w / 2.0, cy, 12.5 * s, 0.5, MUTED); return true; }
        It::Qr => { a.share.draw_qr(pm, (x, y, w), 8.0 * s); return true; }
        It::Track => { fill(pm, rrect(x, y, w, h, 7.0 * s), col(255, 255, 255, 15)); return true; }
        It::Btn(act) => act,
        _ => return false,
    };
    // 오른쪽 칸에서 고르는 것: (글자, 지금 고른 것인지)
    let cell = match act {
        DefaultShot(area) => Some((if area { "영역 선택" } else { "전체 화면" }.to_string(), a.lesson.area == area)),
        MonitorPick(i) => Some((format!("{}", i + 1), i == a.mon_idx)),
        UiScale(i) => Some((format!("{}", (UI_SCALES[i] * 100.0).round()), UI_SCALE.load(Relaxed) == i)),
        OpenFolder => Some(("열기".into(), false)),
        PickFolder => Some(("변경".into(), false)),
        OldLoad => Some(("불러오기".into(), false)),
        OldErase => Some(("지우기".into(), false)),
        Effect(_) => Some((a.fx.amount(), false)),
        FontPage(_) => Some((format!("{} / {}", a.font_page + 1, font_pages()), false)),
        ShareCopy => Some((a.share.label(), false)),
        ShareBig => Some(("전체 화면으로 안내".into(), true)),
        _ => None,
    };
    // 지금은 누를 수 없는 것
    let off = match act {
        SaveDoc | ClearDoc => a.pages.view.is_none(),
        OldLoad => !a.desk.old || a.pages.view.is_some(),
        OldErase => !desk::kept(a),
        _ => false,
    };
    let hover = hover && !off;
    if let Some((label, on)) = cell {
        if matches!(act, OpenFolder | PickFolder | OldLoad | OldErase | Effect(20 | 21) | FontPage(-1 | 1) | ShareCopy | ShareBig) {
            fill(pm, rrect(x, y + 3.0 * s, w, h - 6.0 * s, 7.0 * s), if act == ShareBig { col(79, 124, 255, if hover { 230 } else { 255 }) } else { col(255, 255, 255, if hover { 50 } else { 32 }) });
        } else if on || hover && !matches!(act, Effect(0) | FontPage(0)) {
            fill(pm, rrect(x + 2.0 * s, y + 5.0 * s, w - 4.0 * s, h - 10.0 * s, 5.0 * s), if on { col(79, 124, 255, 255) } else { col(255, 255, 255, 26) });
        }
        match act {
            Effect(20) => image(pm, "minus", x + w / 2.0, FG),
            Effect(21) => image(pm, "plus", x + w / 2.0, FG),
            FontPage(-1) => image(pm, "chevron-left", x + w / 2.0, FG),
            FontPage(1) => image(pm, "chevron-right", x + w / 2.0, FG),
            _ => text::draw_ui(pm, &label, x + w / 2.0, cy, 12.5 * s, 0.5, if on { [255; 3] } else if off { DIM } else { FG }),
        }
        return true;
    }
    let (name, label, color) = match act {
        OpenPdf => ("file-text", "PDF 열기", FG),
        Lesson(32) => ("link", "PDF 자동 연동", FG),
        SaveDoc => ("download", "판서 담아 PDF로 저장", if off { DIM } else { FG }),
        ClearDoc => ("trash", "모든 쪽 판서 지우기", if off { DIM } else { RED }),
        FontMenu => ("type", "글꼴", FG),
        Lesson(25) => ("shapes", "도형 자동 보정", FG),
        Lesson(29) => ("film", "GIF 함께 저장", FG),
        Lesson(30) if a.tape.playing.is_some() => ("square", "재생 중지", BLUE),
        Lesson(30) => ("play", "최근 판서 재생", FG),
        Shortcuts => ("keyboard", "단축키", FG),
        Close => ("power", "Inkboard 종료", RED),
        ShareMenu => ("share", "화면 공유", FG),
        ShareOn => ("share", "브라우저에서 보기", FG),
        SharePin => ("lock", "암호 묻기", FG),
        Back => ("chevron-left", match a.fly { Some(Fly::Share) => "화면 공유", Some(Fly::Fonts) => "모든 글꼴", _ => "글꼴" }, FG),
        FontAny(_) => ("check", "", BLUE),
        FontPick => ("search", "모든 글꼴", FG),
        FontChoice(_) => ("check", "", BLUE),
        _ => return false, // 툴바 버튼
    };
    if hover { fill(pm, rrect(x, y, w, h, 7.0 * s), col(255, 255, 255, 18)); }
    match act {
        FontChoice(i) => {
            if text::is_current(i) { image(pm, name, left + 8.0 * s, color); }
            text::draw_choice(pm, i, left + 27.0 * s, cy, 15.0 * s, FG);
        }
        FontAny(i) => {
            if text::current_any() == Some(i) { image(pm, name, left + 8.0 * s, color); }
            text::draw_any(pm, i, left + 27.0 * s, cy, 15.0 * s, right - left - 27.0 * s, FG);
        }
        _ => title(pm, name, label, color),
    }
    match act {
        Lesson(25 | 29 | 32) | ShareOn | SharePin => {
            let on = match act { Lesson(id) => lesson::is_on(a, id), SharePin => a.lesson.pin, _ => a.share.on() };
            fill(pm, rrect(right - 32.0 * s, cy - 9.0 * s, 32.0 * s, 18.0 * s, 9.0 * s), if on { col(79, 124, 255, 255) } else { col(255, 255, 255, 46) });
            if act == ShareOn && on { text::draw_ui(pm, &format!("{}명 보는 중", a.share.viewers()), right - 42.0 * s, cy, 12.5 * s, 1.0, BLUE); }
            if let Some(pin) = a.share.pin().filter(|_| act == SharePin) { text::draw_ui(pm, &pin, right - 42.0 * s, cy, 14.0 * s, 1.0, BLUE); }
            fill(pm, PathBuilder::from_circle(right - if on { 9.0 } else { 23.0 } * s, cy, 6.5 * s), col(255, 255, 255, 255));
        }
        FontMenu => {
            image(pm, "chevron-right", right - 3.0 * s, MUTED);
            text::draw_current(pm, right - 15.0 * s, cy, 13.0 * s, 170.0 * s, MUTED);
        }
        ShareMenu => {
            image(pm, "chevron-right", right - 3.0 * s, MUTED);
            if a.share.on() { text::draw_ui(pm, &format!("{}명 보는 중", a.share.viewers()), right - 15.0 * s, cy, 12.5 * s, 1.0, BLUE); }
        }
        Shortcuts if a.keys.conflicts() > 0 => text::draw_ui(pm, &format!("충돌 {}", a.keys.conflicts()), right, cy, 12.5 * s, 1.0, ORANGE),
        _ => {}
    }
    true
}
