//! 펜이 떠 있는데 태블릿이 약한 필압으로 "닿음"을 보낼 때 획이 그려지지 않게 거른다(Windows).
//! 기준은 %APPDATA%\Inkboard\pen_min_pressure.txt (0~1024, 0이면 끔). 없으면 기본값.
use std::sync::OnceLock;

const DEFAULT: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event { Down, Move, Up }

#[derive(PartialEq, Debug)]
pub enum Step {
    /// 받은 신호 그대로 처리
    Pass,
    /// 기준을 넘었으니 여기서 획을 시작
    Start,
    /// 너무 약해졌으니 획을 끝냄
    Stop,
    /// 무시
    Drop,
}

#[derive(Default)]
pub struct Gate { waiting: bool }

impl Gate {
    /// `contact`: 태블릿이 닿았다고 하는지, `drawing`: 펜 획을 그리는 중인지
    pub fn step(&mut self, ev: Event, contact: bool, drawing: bool, force: u32, min: u32) -> Step {
        match ev {
            Event::Down => {
                self.waiting = force < min;
                if !self.waiting { Step::Pass } else if drawing { Step::Stop } else { Step::Drop }
            }
            Event::Move if !contact => { self.waiting = false; Step::Pass }
            // 약하게 쓰는 획이 끊기지 않게 끝낼 때는 기준을 절반으로 둔다
            Event::Move if drawing && force < min / 2 => { self.waiting = true; Step::Stop }
            Event::Move if self.waiting && force >= min => { self.waiting = false; Step::Start }
            Event::Move => Step::Pass,
            Event::Up => { self.waiting = false; Step::Pass }
        }
    }
}

pub fn min() -> u32 {
    static MIN: OnceLock<u32> = OnceLock::new();
    *MIN.get_or_init(|| {
        crate::config::read("pen_min_pressure.txt").and_then(|s| s.trim().parse().ok()).map_or(DEFAULT, |v: u32| v.min(1024))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;

    #[test]
    fn light_contact_never_draws() {
        let mut g = Gate::default();
        assert_eq!(g.step(Down, true, false, 5, 30), Step::Drop);
        for f in [3, 12, 29] { assert_eq!(g.step(Move, true, false, f, 30), Step::Pass); }
        assert_eq!(g.step(Up, false, false, 0, 30), Step::Pass);
    }

    #[test]
    fn press_starts_and_lift_stops() {
        let mut g = Gate::default();
        assert_eq!(g.step(Down, true, false, 5, 30), Step::Drop);
        assert_eq!(g.step(Move, true, false, 30, 30), Step::Start);
        assert_eq!(g.step(Move, true, true, 20, 30), Step::Pass); // 약해져도 이어진다
        assert_eq!(g.step(Move, true, true, 10, 30), Step::Stop);
        assert_eq!(g.step(Move, true, false, 10, 30), Step::Pass); // 떠 있는 동안
        assert_eq!(g.step(Move, true, false, 200, 30), Step::Start); // 다시 누르면 새 획
    }

    #[test]
    fn normal_and_disabled() {
        let mut g = Gate::default();
        assert_eq!(g.step(Down, true, false, 100, 30), Step::Pass);
        assert_eq!(g.step(Move, true, true, 100, 30), Step::Pass);
        assert_eq!(g.step(Down, true, false, 0, 0), Step::Pass);
        assert_eq!(g.step(Move, true, true, 0, 0), Step::Pass);
        assert_eq!(g.step(Down, true, false, u32::MAX, 30), Step::Pass); // 필압이 없는 펜
    }
}
