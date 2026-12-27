//! 전역 단축키 표와 실행.
use crate::*;

/// Ctrl+Alt+Shift + 키 (일반 프로그램 단축키와 겹치지 않도록)
pub const HOTKEYS: [(i32, u16, &str); 29] = [
    (1, b'C' as u16, "전체 화면 캡처"),
    (2, b'D' as u16, "펜/커서"),
    (3, b'V' as u16, "보기"), // H는 다른 프로그램이 사용 중
    (4, b'Z' as u16, "되돌리기"),
    (5, b'Y' as u16, "다시실행"),
    (6, b'P' as u16, "펜"),
    (7, b'E' as u16, "지우개"),
    (8, b'L' as u16, "선"),
    (9, b'R' as u16, "도형"),
    (10, b'X' as u16, "전체삭제"),
    (11, b'B' as u16, "보드"),
    (12, 0xDD, "굵게"),
    (13, 0xDB, "가늘게"),
    (14, 0xBE, "다음 색"),
    (15, 0xBC, "이전 색"),
    (16, b'T' as u16, "툴바 숨기기"),
    (17, b'S' as u16, "스포트라이트"),
    (18, b'M' as u16, "돋보기"),
    (19, b'F' as u16, "화면 확대"),
    (20, 0xBD, "배율·조명 크기 줄이기"),
    (21, 0xBB, "배율·조명 크기 늘리기"),
    (22, b'Q' as u16, "효과 끄기"),
    (25, b'A' as u16, "도형 보정"),
    (26, b'K' as u16, "전체화면 KST 시계"),
    (27, b'U' as u16, "전체화면 타이머"),
    (28, b'G' as u16, "타이머 시작 / 정지"),
    (29, b'N' as u16, "GIF 함께 저장"),
    (30, b'O' as u16, "판서 재생"),
    (31, b'W' as u16, "영역 캡처"),
];

pub fn handle_hotkey(a: &mut App, id: i32) {
    unsafe {
        match id {
            _ if a.region.is_some() => return,
            26..=28 => time_screen::command(a, id),
            101 if a.fx.zoomed() => presenter::command(a, 20),
            102 if a.fx.zoomed() => presenter::command(a, 21),
            _ if a.time.open() => return,
            1 | 31 => export::capture(a, id == 31),
            2 => a.set_tool(if a.tool == Tool::Cursor { Tool::Pen } else { Tool::Cursor }),
            3 => { let v = !a.visible; a.set_visible(v) }
            4 => a.do_undo(),
            5 => a.do_redo(),
            6 => { a.pen_kind = Tool::Pen; a.set_tool(Tool::Pen); }
            7 => a.set_tool(Tool::Eraser),
            8 => toolbar_click(a, Act::LineGroup, 0.0, 0.0),
            9 => toolbar_click(a, Act::ShapeGroup, 0.0, 0.0),
            10 => a.clear_all(),
            11 => toolbar_click(a, Act::BoardGroup, 0.0, 0.0),
            12 | 13 => {
                a.size = if id == 12 { (a.size + 1).min(SIZES.len() - 1) } else { a.size.saturating_sub(1) };
                select::apply_style(a, false, true);
                pen_if_idle(a);
            }
            14 | 15 => {
                a.color = (a.color + if id == 14 { 1 } else { 7 }) % 8;
                select::apply_style(a, true, false);
                pen_if_idle(a);
            }
            16 => tray::toggle(a),
            17..=22 => presenter::command(a, id),
            25 | 29 | 30 => lesson::command(a, id),
            _ => {}
        }
    }
    a.refresh_toolbar();
}
