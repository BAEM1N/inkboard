//! 일반 화면에 쓴 판서를 남겨 두었다가, 앱을 다시 연 뒤 설정에서 불러온다. 갑자기 꺼져도 남게 쓰는 동안 저장한다.
use crate::*;
use std::{path::PathBuf, time::Instant};

/// 지금 쓰는 판서와, 앞서 앱을 켰을 때 쓴 판서
const NOW: &str = "board.json";
const OLD: &str = "last-board.json";

#[derive(Default)]
pub struct Desk {
    /// 마지막으로 고친 때. 잠시 뒤 저장한다
    pub dirty: Option<Instant>,
    /// 불러올 지난 판서가 있는지
    pub old: bool,
}

fn file(name: &str) -> PathBuf {
    // 시험은 여럿이 한꺼번에 돌므로 저마다 다른 폴더를 쓴다
    if cfg!(test) { return config::dir().join(format!("desk-{:?}", std::thread::current().id())).join(name); }
    config::dir().join(name)
}

fn view(a: &App) -> pages::View { pages::View { id: 0, page: 0, x: 0, y: 0, w: a.w } }

/// 앱을 켤 때: 앞서 쓰던 판서를 지난 판서로 돌린다. 쓴 것이 없으면 더 앞의 것을 그대로 둔다.
pub fn start(a: &mut App) {
    if pages::written(&file(NOW)) { let _ = config::patiently(|| std::fs::rename(file(NOW), file(OLD))); }
    a.desk.old = file(OLD).exists();
}

/// PDF를 보지 않을 때만 부른다. PDF를 보는 동안 `shapes`는 그 쪽의 판서다.
pub fn save(a: &mut App) {
    if a.desk.dirty.is_none() || a.pages.view.is_some() { return; }
    // 저장하지 못했으면 다음 차례에 다시 해 본다
    a.desk.dirty = pages::store(&file(NOW), view(a), &a.shapes, Some(a.board as u8)).is_err().then(Instant::now);
}

pub fn autosave(a: &mut App) {
    if !a.drawing && a.desk.dirty.is_some_and(|t| t.elapsed().as_millis() > 1500) { save(a); }
}

/// 지난 판서를 지금 화면에 더한다. 되돌리기로 뺄 수 있다.
pub unsafe fn restore(a: &mut App) {
    a.ready();
    if !a.desk.old || a.pages.view.is_some() { return; }
    let Ok((ink, board)) = pages::read(&file(OLD), view(a)) else { return warn(a.toolbar, "지난 판서를 읽지 못했습니다.") };
    if !a.visible { a.set_visible(true); }
    a.picked.clear();
    if a.shapes.is_empty() { a.board = match board { Some(1) => Board::White, Some(2) => Board::Dark, _ => a.board }; }
    a.snapshot();
    a.shapes.splice(0..0, ink);
    a.redraw_all();
    save(a);
    // 이제 지금 판서에 들어 있다. 저장하지 못했으면 지난 판서를 남겨 둔다
    if a.desk.dirty.is_none() { let _ = std::fs::remove_file(file(OLD)); a.desk.old = false; }
    a.refresh_toolbar();
}

/// 지울 것이 있는지
pub fn kept(a: &App) -> bool { a.desk.old || tape::kept() }

/// 지난 판서와 최근 재생 기록을 지운다.
pub unsafe fn erase(a: &mut App) {
    if !kept(a) || !ask(a.toolbar, "지난 판서와 최근 판서 재생 기록을 지울까요?\n지우면 되돌릴 수 없습니다. PDF에 쓴 판서와 캡처한 파일은 그대로 둡니다.", ["취소", "지우기"], true) { return; }
    let _ = std::fs::remove_file(file(OLD));
    tape::forget();
    a.desk.old = file(OLD).exists();
    if kept(a) { warn(a.toolbar, "모두 지우지는 못했습니다. 잠시 뒤 다시 시도하세요."); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_comes_back_after_a_restart() {
        let pen = |x: f32| Shape { tool: Tool::Pen, color: [1, 2, 3], width: 4., pts: vec![(x, 20.), (x + 9., 30.)], text: String::new(), font: 0, rich: false };
        let mut a = App::for_test(400, 300);
        start(&mut a);
        assert!(!a.desk.old);
        a.add_shape(pen(40.));
        a.set_board(Board::Dark);
        save(&mut a);
        assert!(a.desk.dirty.is_none());
        // 두 배 넓은 화면에서 다시 켜고, 아무것도 쓰지 않은 채 한 번 더 켠다
        for _ in 0..2 { a = App::for_test(800, 600); start(&mut a); assert!(a.desk.old && a.shapes.is_empty()); }
        a.add_shape(pen(5.));
        a.do_undo();
        unsafe { restore(&mut a); }
        assert_eq!((a.shapes.len(), a.shapes[0].pts[0], a.shapes[0].width), (1, (80., 40.), 8.));
        assert_eq!((a.board as u8, a.desk.old, file(OLD).exists(), a.desk.dirty.is_some()), (2, false, false, false));
        a.assert_screen();
        a.do_undo();
        assert!(a.shapes.is_empty());
        a.do_redo();
        save(&mut a);
        a = App::for_test(400, 300);
        start(&mut a);
        assert!(a.desk.old);
        unsafe { erase(&mut a); }
        assert!(!a.desk.old && !file(OLD).exists());
        std::fs::remove_dir_all(file(NOW).parent().unwrap()).unwrap();
    }
}
