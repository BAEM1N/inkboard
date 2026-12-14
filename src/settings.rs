use crate::*;
const W: f32 = 334.;
pub fn layout(a: &App) -> (Vec<Item>, f32, f32) {
    use Act::*;
    let mut items = vec![];
    let mut y = 18.;
    let mut row = |title: &'static str, actions: Vec<Act>, gap: bool| {
        if gap {
            items.push((22., y + 5., W - 12., 1., It::Sep));
            y += 12.;
        }
        let offset = if title.is_empty() { 0. } else { 108. };
        if offset > 0. {
            items.push((16., y, offset, 34., It::Caption(title)));
        }
        let step = (W - offset + 4.) / actions.len() as f32;
        for (i, act) in actions.into_iter().enumerate() {
            items.push((
                16. + offset + step * i as f32,
                y,
                step - 4.,
                34.,
                It::Btn(act),
            ));
        }
        y += 38.;
    };
    for (n, chunk) in (0..a.monitors.len())
        .collect::<Vec<_>>()
        .chunks(5)
        .enumerate()
    {
        row(
            if n == 0 { "판서 화면" } else { " " },
            chunk.iter().copied().map(MonitorPick).collect(),
            false,
        );
    }
    row(
        "툴바 크기",
        (0..UI_SCALES.len()).map(UiScale).collect(),
        false,
    );
    row(
        if a.fx.active(17) {
            "조명 반경"
        } else {
            "확대 배율"
        },
        vec![Effect(20), Effect(0), Effect(21)],
        false,
    );
    row(
        "기본 캡처",
        vec![DefaultShot(false), DefaultShot(true)],
        true,
    );
    row("저장 폴더", vec![OpenFolder, PickFolder], false);
    row("", vec![Lesson(29)], false);
    row("", vec![Lesson(25)], true);
    row("", vec![Lesson(32)], false);
    row("", vec![OpenPdf, FontMenu, Lesson(30)], false);
    row("", vec![Shortcuts, Close], true);
    (items, W + 32., y + 14.)
}
pub fn draw(pm: &mut PixmapMut, a: &App, (x, y, w, h, it): Item, s: f32, hover: bool) -> bool {
    use Act::*;
    let cy = y + h / 2.;
    let fg = [232, 234, 237];
    let muted = [174, 184, 199];
    let blue = [157, 184, 255];
    let left = |pm: &mut PixmapMut, t: &str, color| {
        let px = 13. * s;
        text::draw_str_center(
            pm,
            t,
            x + 10. * s + text::measure(0, t, px).0 / 2.,
            cy,
            px,
            color,
        );
    };
    let act = match it {
        It::Caption(t) => {
            left(pm, t, muted);
            return true;
        }
        It::Btn(act) => act,
        _ => return false,
    };
    let mut selected = false;
    let mut color = fg;
    let label = match act {
        MonitorPick(n) => {
            selected = n == a.mon_idx;
            format!("{}", n + 1)
        }
        DefaultShot(area) => {
            selected = area == a.lesson.area;
            if area {
                "영역 선택"
            } else {
                "전체 화면"
            }
            .into()
        }
        OpenFolder => "열기".into(),
        PickFolder => "변경".into(),
        OpenPdf => "PDF 열기".into(),
        FontMenu => "글꼴 선택".into(),
        Shortcuts => {
            let n = a.keys.conflicts();
            if n > 0 {
                color = [255, 175, 125];
                format!("단축키 설정 · 충돌 {n}")
            } else {
                "단축키 설정".into()
            }
        }
        Close => {
            color = [255, 160, 154];
            "Inkboard 종료".into()
        }
        Effect(id @ (0 | 20 | 21)) => a.fx.label(id),
        Lesson(30) => {
            let (t, on) = lesson::label(a, 30);
            selected = on;
            t.into()
        }
        Lesson(id) => {
            let (t, on) = lesson::label(a, id);
            if hover {
                fill(pm, rrect(x, y, w, h, 6. * s), col(255, 255, 255, 18));
            }
            left(pm, t, fg);
            let end = x + w - 10. * s;
            fill(
                pm,
                rrect(end - 34. * s, cy - 10. * s, 34. * s, 20. * s, 10. * s),
                if on {
                    col(157, 184, 255, 255)
                } else {
                    col(82, 89, 102, 255)
                },
            );
            fill(
                pm,
                PathBuilder::from_circle(end - (if on { 10. } else { 24. }) * s, cy, 7. * s),
                if on {
                    col(20, 32, 58, 255)
                } else {
                    col(235, 239, 247, 255)
                },
            );
            text::draw_str_center(
                pm,
                if on { "켜짐" } else { "꺼짐" },
                end - 59. * s,
                cy,
                12. * s,
                if on { blue } else { muted },
            );
            return true;
        }
        _ => return false,
    };
    if selected {
        color = blue;
    }
    if act != Effect(0) {
        fill(
            pm,
            rrect(x, y, w, h, 6. * s),
            if selected {
                col(55, 77, 126, 180)
            } else {
                col(255, 255, 255, if hover { 32 } else { 12 })
            },
        );
    }
    text::draw_str_center(pm, &label, x + w / 2., cy, 13. * s, color);
    true
}
