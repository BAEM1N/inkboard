use crate::*;

pub const TICK: usize = 41;
pub const FAST: usize = 42;

#[derive(Default)]
pub struct Lesson {
    pub hud: HWND,
    pub area: bool,
    pub gif: bool,
    pub correct: bool,
    last: String,
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Options {
    correct: bool,
    pdf_disabled: bool,
    area: bool,
    gif: bool,
}
fn options_path() -> std::path::PathBuf {
    config_path().with_file_name("capture.json")
}
pub unsafe fn save_options(a: &App) {
    if pages::write(
        &options_path(),
        &Options {
            correct: a.lesson.correct,
            pdf_disabled: a.pages.disabled,
            area: a.lesson.area,
            gif: a.lesson.gif,
        },
    )
    .is_err()
    {
        MessageBoxW(
            a.toolbar,
            wide("설정을 저장하지 못했습니다.").as_ptr(),
            wide("Inkboard").as_ptr(),
            MB_ICONWARNING,
        );
    }
}
unsafe fn window() -> HWND {
    CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    )
}
unsafe fn show(h: HWND, p: &Pixmap, x: i32, y: i32) {
    upload(h, p, Some(POINT { x, y }));
    SetWindowPos(
        h,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}
impl Lesson {
    pub unsafe fn new() -> Self {
        Self {
            hud: window(),
            ..Self::default()
        }
    }
    pub unsafe fn raise(&self) {
        for w in [self.hud] {
            if IsWindowVisible(w) != 0 {
                SetWindowPos(
                    w,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}
pub fn restore_options(a: &mut App) {
    let opts: Options = std::fs::read(options_path())
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    a.lesson.area = opts.area;
    a.lesson.gif = opts.gif;
    a.lesson.correct = opts.correct;
    a.pages.disabled = opts.pdf_disabled;
}
pub fn label(a: &App, id: i32) -> (&'static str, bool) {
    match id {
        25 => ("도형 자동 보정", a.lesson.correct),
        29 => ("GIF 함께 저장", a.lesson.gif),
        30 if a.tape.playing.is_some() => ("재생 중지", true),
        30 => ("최근 재생", false),
        32 => ("PDF 자동 연동", !a.pages.disabled),
        _ => ("", false),
    }
}
pub unsafe fn hud(a: &mut App) {
    let m = a.monitors[a.mon_idx];
    let f = &mut a.lesson;
    if a.export.is_none()
        && a.tape.recording.is_none()
        && a.tape.playing.is_none()
        && f.last.is_empty()
    {
        return;
    }
    let mut lines = vec![];
    if a.export.is_some() {
        lines.push("GIF 저장 중".into());
    }
    if a.tape.recording.is_some() {
        lines.push("● 판서 녹화 중".to_owned());
    }
    if a.tape.playing.is_some() {
        lines.push("▶ 판서 재생 중".to_owned());
    }
    if lines.is_empty() {
        if IsWindowVisible(f.hud) != 0 {
            ShowWindow(f.hud, SW_HIDE);
        }
        f.last.clear();
        return;
    }
    let scale = GetDpiForWindow(a.toolbar).max(96) as f32 / 96.;
    let key = format!("{}:{}:{}:{}", m.left, m.top, scale, lines.join("|"));
    if key == f.last {
        return;
    }
    f.last = key;
    let w = 212. * scale;
    let h = (12. + lines.len() as f32 * 36.) * scale;
    let mut pix = Pixmap::new(w.ceil() as u32, h.ceil() as u32).unwrap();
    let mut pm = pix.as_mut();
    fill(
        &mut pm,
        rrect(0., 0., w, h, 10. * scale),
        bgra([23, 28, 38], 230),
    );
    for (i, line) in lines.iter().enumerate() {
        let color = if line.starts_with("종료") || line.contains("녹화") {
            [255, 120, 110]
        } else if line.starts_with("KST") {
            [255; 3]
        } else {
            [157, 184, 255]
        };
        text::draw_str_center(
            &mut pm,
            line,
            w / 2.,
            (24. + 36. * i as f32) * scale,
            22. * scale,
            color,
        );
    }
    let pad = (16. * scale) as i32;
    show(f.hud, &pix, m.left + pad, m.top + pad);
}
pub unsafe fn fast(a: &mut App) {
    if let Some(t) = a.tape.playing {
        if a.tape.advance(t.elapsed()) {
            a.redraw_all();
        }
        if a.tape.playing.is_none() {
            hud(a);
            if a.fly == Some(Fly::More) {
                render_flyout();
            }
        }
    }
    if a.tape.playing.is_none() {
        KillTimer(a.toolbar, FAST);
    }
}
pub unsafe fn command(a: &mut App, id: i32) {
    if a.drawing {
        return;
    }
    text::commit_text(a);
    let f = &mut a.lesson;
    match id {
        25 => {
            f.correct = !f.correct;
            save_options(a);
        }
        29 => {
            f.gif = !f.gif;
            if f.gif {
                a.tape.start(&a.shapes);
            } else {
                a.tape.stop();
            }
            save_options(a);
            a.redraw_all();
        }
        30 => {
            select::clear();
            if a.tape.playing.is_none() {
                if !a.tape.play() {
                    MessageBoxW(
                        a.toolbar,
                        wide("재생할 녹화가 없습니다. 먼저 GIF 함께 저장을 켜고 판서하세요.")
                            .as_ptr(),
                        wide("Inkboard").as_ptr(),
                        MB_ICONINFORMATION,
                    );
                }
                if !a.visible {
                    a.set_visible(true);
                }
            } else {
                a.tape.cancel_playback();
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
    if a.tape.playing.is_some() {
        SetTimer(a.toolbar, FAST, 20, None);
    }
    hud(a);
    if a.fly.is_some() {
        render_flyout();
    }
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
