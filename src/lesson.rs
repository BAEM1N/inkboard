//! 수업용 부가 기능: 도형 보정, 판서 녹화와 재생, PDF 연동을 켜고 끄고, 진행 상태를 화면 왼쪽 위에 띄운다.
use crate::*;

/// 툴바 창의 타이머 번호
pub const TICK: usize = 41;
pub const FAST: usize = 42;
const FILE: &str = "capture.json";

#[derive(Default)]
pub struct Lesson {
    /// 녹화, 재생, GIF 저장 중임을 알리는 창
    pub hud: HWND,
    pub area: bool,
    pub gif: bool,
    pub correct: bool,
    /// 화면 공유를 볼 때 암호를 묻는지
    pub pin: bool,
    /// 마지막으로 띄운 내용. 비었으면 감춘 상태
    last: String,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Options {
    correct: bool,
    pdf_disabled: bool,
    area: bool,
    gif: bool,
    pin: bool,
}

pub fn save_options(a: &App) {
    let l = &a.lesson;
    let opts = Options { correct: l.correct, pdf_disabled: a.pages.disabled, area: l.area, gif: l.gif, pin: l.pin };
    if !config::save(FILE, serde_json::to_vec(&opts).unwrap_or_default()) { warn(a.toolbar, "설정을 저장하지 못했습니다."); }
}

pub fn restore_options(a: &mut App) {
    let opts: Options = config::read(FILE).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    (a.lesson.area, a.lesson.gif, a.lesson.correct) = (opts.area, opts.gif, opts.correct);
    a.lesson.pin = opts.pin;
    a.pages.disabled = opts.pdf_disabled;
}

/// 설정 패널의 스위치가 켜져 있는지
pub fn is_on(a: &App, id: i32) -> bool {
    match id {
        25 => a.lesson.correct,
        29 => a.lesson.gif,
        _ => !a.pages.disabled,
    }
}

/// 녹화나 재생이 진행 중이면 알리고, 끝나면 감춘다.
pub unsafe fn hud(a: &mut App) {
    let lines: Vec<(&str, [u8; 3])> = [
        (a.export.is_some(), "GIF 저장 중", settings::BLUE),
        (a.saving.is_some(), "PDF 저장 중", settings::BLUE),
        (a.tape.recording.is_some(), "판서 녹화 중", [255, 85, 75]),
        (a.tape.playing.is_some(), "판서 재생 중", settings::BLUE),
    ].into_iter().filter(|l| l.0).map(|l| (l.1, l.2)).collect();
    let (m, f) = (a.monitors[a.mon_idx], &mut a.lesson);
    if lines.is_empty() {
        if !std::mem::take(&mut f.last).is_empty() { ShowWindow(f.hud, SW_HIDE); }
        return;
    }
    let s = GetDpiForWindow(a.toolbar).max(96) as f32 / 96.;
    let key = format!("{}:{}:{s}:{lines:?}", m.left, m.top);
    if key == f.last { return; }
    f.last = key;
    let (w, h) = (2. * M + 148., 2. * M + 10. + lines.len() as f32 * 30.);
    let Some(mut pix) = panel((w * s).ceil() as u32, (h * s).ceil() as u32, s) else { return };
    let mut pm = pix.as_mut();
    for (i, (line, color)) in lines.iter().enumerate() {
        let y = (M + 20. + 30. * i as f32) * s;
        fill(&mut pm, PathBuilder::from_circle((M + 20.) * s, y, 4.5 * s), col(color[0], color[1], color[2], 255));
        text::draw_ui(&mut pm, line, (M + 35.) * s, y, 14.5 * s, 0., settings::FG);
    }
    let pad = (8. * s) as i32;
    upload(f.hud, &pix, Some(POINT { x: m.left + pad, y: m.top + pad }));
    ShowWindow(f.hud, SW_SHOWNOACTIVATE);
    keep_top(a);
}

/// 재생 중 20ms마다: 그 시각까지 그려진 판서로 바꾼다.
pub unsafe fn fast(a: &mut App) {
    if let Some(t) = a.tape.playing {
        let old = a.tape.visible(&a.shapes).clone();
        if a.tape.advance(t.elapsed()) {
            a.rebuild_changes(&old);
            a.present_partial();
        }
    }
    // 끝까지 갔거나 다른 일로 멈췄다
    if a.tape.playing.is_none() {
        KillTimer(a.toolbar, FAST);
        hud(a);
        if a.fly == Some(Fly::More) { render_flyout(a); }
    }
}

pub unsafe fn command(a: &mut App, id: i32) {
    a.ready();
    match id {
        25 => {
            a.lesson.correct = !a.lesson.correct;
            save_options(a);
        }
        29 => {
            a.lesson.gif = !a.lesson.gif;
            if a.lesson.gif { a.tape.start(&a.shapes); } else { a.tape.stop(); }
            save_options(a);
            a.redraw_all();
        }
        30 => {
            a.picked.clear();
            if a.tape.playing.is_some() {
                a.tape.cancel_playback();
            } else if a.tape.play() {
                if !a.visible { a.set_visible(true); }
            } else {
                warn(a.toolbar, "재생할 녹화가 없습니다. 먼저 GIF 함께 저장을 켜고 판서하세요.");
            }
            a.redraw_all();
        }
        32 => {
            a.pages.disabled = !a.pages.disabled;
            save_options(a);
            pages::sync(a);
        }
        _ => {}
    }
    if a.tape.playing.is_some() { SetTimer(a.toolbar, FAST, 20, None); }
    hud(a);
    a.refresh_toolbar();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previous_settings_load() {
        let old: Options = serde_json::from_str(r#"{"area":true,"gif":true}"#).unwrap();
        assert!(old.area && old.gif && !old.correct && !old.pdf_disabled);
    }
}
