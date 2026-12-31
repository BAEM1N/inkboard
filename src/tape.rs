//! 판서 녹화와 재생. 남아 있는 획과 그 획을 다 그린 시각만 기억하고, 재생이나 저장을 할 때 순서대로 풀어 낸다.
use crate::*;
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

type Ink = Vec<Rc<Shape>>;
/// 마지막 녹화를 남기는 파일. 시험은 여럿이 한꺼번에 돌므로 저마다 다른 이름을 쓴다
fn file() -> String {
    if cfg!(test) { return format!("last-recording-{:?}.json", std::thread::current().id()); }
    "last-recording.json".into()
}

/// `ms` 시각에 `at` 자리의 도형 `remove`개를 빼고 `insert`를 넣는다.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Edit {
    pub ms: u64,
    pub at: usize,
    pub remove: usize,
    pub insert: Vec<Shape>,
}

/// GIF로 내보낸 구간. 저장이 끝나면 그 앞부분은 다음 녹화의 배경이 된다.
pub struct Boundary { start: Instant, captured: Instant }

#[derive(Default)]
pub struct Tape {
    edits: Vec<Edit>,
    /// 화면에 남은 도형과 다 그린 시각. 녹화 전부터 있던 것은 시각이 없다
    live: Vec<(Rc<Shape>, Option<Instant>)>,
    /// 지웠지만 되돌리기 기록에는 남아 있는 도형. 되살아나면 처음 그린 시각을 그대로 쓴다
    gone: Vec<(Rc<Shape>, Option<Instant>)>,
    pub recording: Option<Instant>,
    pub playing: Option<Instant>,
    /// 판서가 바뀌었는데 아직 `live`에 반영하지 않았다
    pub pending: bool,
    index: usize,
    frame: Ink,
}

/// 파일로 남기는 녹화
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved { faces: Vec<String>, edits: Vec<Edit> }

fn has_ink(edits: &[Edit]) -> bool { edits.iter().any(|e| !e.insert.is_empty()) }

fn save(edits: Vec<Edit>) -> bool {
    let faces = text::faces_in(edits.iter().flat_map(|e| &e.insert));
    serde_json::to_vec(&Saved { faces, edits }).is_ok_and(|v| config::save(&file(), v))
}

fn load() -> Option<Vec<Edit>> {
    let s = config::read(&file())?;
    // 1.2.0까지는 글꼴 이름 없이 목록만 적었다
    let Ok(mut saved) = serde_json::from_str::<Saved>(&s) else { return serde_json::from_str(&s).ok() };
    text::restore(saved.edits.iter_mut().flat_map(|e| &mut e.insert), &saved.faces);
    Some(saved.edits)
}

/// 남겨 둔 재생 기록이 있는지, 그리고 지우기
pub fn kept() -> bool { config::dir().join(file()).exists() }
pub fn forget() { config::remove(&file()); }

impl Tape {
    fn segment(&self) -> Vec<Edit> {
        let Some(start) = self.recording else { return vec![] };
        let mut edits = vec![Edit { ms: 0, at: 0, remove: 0, insert: vec![] }];
        let mut order = vec![];
        let mut timed = vec![];
        for (i, (stroke, when)) in self.live.iter().enumerate() {
            if let Some(t) = when {
                timed.push((*t, i));
            } else {
                order.push(i);
                edits[0].insert.push((**stroke).clone());
            }
        }
        timed.sort_unstable();
        let mut last = None;
        for (t, i) in timed {
            // 먼저 그린 획을 나중에 고쳐도 겹치는 순서는 그대로 둔다
            let at = if order.last().is_some_and(|&j| j > i) { order.partition_point(|&j| j < i) } else { order.len() };
            order.insert(at, i);
            let stroke = (*self.live[i].0).clone();
            let edit = edits.last_mut().unwrap();
            // 전체 삭제를 되돌린 것처럼 한꺼번에 나타난 도형은 한 장면에 넣는다
            if last.replace(t) == Some(t) && at == edit.at + edit.insert.len() {
                edit.insert.push(stroke);
                continue;
            }
            let ms = (t.saturating_duration_since(start).as_millis() as u64).max(edit.ms + 1);
            edits.push(Edit { ms, at, remove: 0, insert: vec![stroke] });
        }
        edits
    }

    /// 지금까지의 녹화와, 저장이 끝난 뒤 `accept`에 넘길 경계
    pub fn checkpoint(&mut self, ink: &[Rc<Shape>]) -> (Vec<Edit>, Boundary) {
        self.commit(ink);
        let captured = Instant::now();
        (self.segment(), Boundary { start: self.recording.unwrap_or(captured), captured })
    }

    pub fn accept(&mut self, b: Boundary) {
        if self.recording != Some(b.start) { return; }
        for (_, time) in self.live.iter_mut().chain(&mut self.gone) {
            if time.is_some_and(|t| t <= b.captured) { *time = None; }
        }
        self.recording = Some(b.captured);
    }

    pub fn cancel_playback(&mut self) {
        self.playing = None;
        self.frame.clear();
        self.edits.clear();
    }

    pub fn stop(&mut self) {
        self.cancel_playback();
        let edits = self.segment();
        self.recording = None;
        self.pending = false;
        (self.live, self.gone) = (vec![], vec![]);
        // 그린 것이 없으면 앞서 남긴 녹화를 그대로 둔다
        if has_ink(&edits) && !save(edits) { warn(null_mut(), "최근 판서 재생 기록을 저장하지 못했습니다."); }
    }

    pub fn start(&mut self, ink: &[Rc<Shape>]) {
        self.cancel_playback();
        self.pending = false;
        self.recording = Some(Instant::now());
        self.live = ink.iter().map(|s| (s.clone(), None)).collect();
        self.gone.clear();
    }

    pub fn ink_mut(&mut self) -> impl Iterator<Item = &mut Rc<Shape>> { self.live.iter_mut().chain(&mut self.gone).map(|(s, _)| s) }

    /// 바뀐 판서를 녹화에 반영한다. 처음 보는 도형에는 지금 시각을 적는다.
    pub fn commit(&mut self, ink: &[Rc<Shape>]) {
        if !std::mem::take(&mut self.pending) || self.recording.is_none() { return; }
        let now = Instant::now();
        let at = self.live.iter().zip(ink).take_while(|((s, _), r)| Rc::ptr_eq(s, r)).count();
        let mut old: HashMap<_, _> = self.live.drain(at..).chain(self.gone.drain(..)).map(|(s, t)| (Rc::as_ptr(&s), (s, t))).collect();
        self.live.extend(ink[at..].iter().map(|s| (s.clone(), old.remove(&Rc::as_ptr(s)).map_or(Some(now), |o| o.1))));
        self.gone = old.into_values().filter(|(s, _)| Rc::strong_count(s) > 1).collect();
    }

    /// 녹화 중이면 지금까지의 판서를, 아니면 마지막으로 남긴 녹화를 재생한다.
    pub fn play(&mut self) -> bool {
        self.cancel_playback();
        self.edits = if self.recording.is_some() { self.segment() } else { load().unwrap_or_default() };
        if !has_ink(&self.edits) {
            self.edits.clear();
            return false;
        }
        self.index = 0;
        self.playing = Some(Instant::now());
        self.advance(Duration::ZERO);
        self.playing.is_some()
    }

    /// `elapsed` 시각까지 진행한다. 화면이 바뀌면 true
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        let mut changed = false;
        let ms = elapsed.as_millis() as u64;
        while let Some(edit) = self.edits.get(self.index) {
            if ms < edit.ms { return changed; }
            let end = edit.at.saturating_add(edit.remove);
            // 파일이 망가졌으면 그만둔다
            if end > self.frame.len() || edit.insert.iter().any(|s| s.pts.is_empty() || !(0.01..=WIDEST).contains(&s.width)) {
                self.cancel_playback();
                return true;
            }
            self.frame.splice(edit.at..end, edit.insert.iter().cloned().map(Rc::new));
            self.index += 1;
            changed = true;
        }
        // 다 그린 모습을 1초 보여 주고 끝낸다
        if ms > self.edits.last().map_or(0, |e| e.ms).saturating_add(1000) {
            self.cancel_playback();
            return true;
        }
        changed
    }

    /// 화면에 보일 판서: 재생 중이면 재생 장면, 아니면 실제 판서
    pub fn visible<'a>(&'a self, live: &'a Ink) -> &'a Ink { if self.playing.is_some() { &self.frame } else { live } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stroke(x: f32) -> Rc<Shape> {
        Rc::new(Shape { tool: Tool::Pen, width: 2., pts: vec![(x, 2.)], color: [0; 3], font: 0, rich: false, text: String::new() })
    }

    #[test]
    fn clear_during_export_does_not_restore_previous_segment() {
        let mut t = Tape::default();
        t.start(&[stroke(1.)]);
        let (_, old) = t.checkpoint(&[stroke(1.)]);
        t.start(&[]);
        let ink = [stroke(2.)];
        t.pending = true;
        t.commit(&ink);
        t.accept(old);
        let (edits, _) = t.checkpoint(&ink);
        assert!(edits[0].insert.is_empty());
        assert_eq!(edits[1].insert[0].pts[0].0, 2.);
    }

    #[test]
    fn edited_stroke_keeps_its_layer_and_plays_last() {
        let mut t = Tape::default();
        let mut ink = vec![stroke(1.), stroke(2.), stroke(3.)];
        t.start(&ink);
        let start = t.recording.unwrap();
        for (i, ms) in [(3, 100), (4, 250), (0, 600)] {
            if i == 0 { ink[0] = stroke(6.); } else { ink.push(stroke(i as f32 + 1.)); }
            t.pending = true;
            t.commit(&ink);
            t.live[i].1 = Some(start + Duration::from_millis(ms));
        }
        let edits = t.segment();
        assert_eq!(edits.iter().map(|e| (e.ms, e.at)).collect::<Vec<_>>(), [(0, 0), (100, 2), (250, 3), (600, 0)]);
        assert_eq!(edits[0].insert.len(), 2);
        assert_eq!(edits.iter().flat_map(|e| &e.insert).map(|s| s.pts[0].0).collect::<Vec<_>>(), [2., 3., 4., 5., 6.]);
        assert!(t.play());
        t.advance(Duration::from_millis(600));
        assert_eq!(t.frame.iter().map(|s| s.pts[0].0).collect::<Vec<_>>(), [6., 2., 3., 4., 5.]);
    }

    /// 지웠다가 되돌린 획은 처음 그린 때로 돌아간다
    #[test]
    fn undone_erasing_keeps_the_time() {
        let mut t = Tape::default();
        let set = |t: &mut Tape, ink: &[Rc<Shape>]| { t.pending = true; t.commit(ink); };
        let mut ink = vec![stroke(1.), stroke(2.)];
        t.start(&ink);
        ink.push(stroke(3.));
        set(&mut t, &ink);
        set(&mut t, &ink[1..2]);
        assert_eq!(t.gone.len(), 2);
        let start = t.recording.unwrap();
        for (_, time) in &mut t.gone { if time.is_some() { *time = Some(start + Duration::from_millis(200)); } }
        set(&mut t, &ink);
        let scenes = |t: &Tape| t.segment().iter().map(|e| (e.ms, e.at, e.insert.len())).collect::<Vec<_>>();
        assert_eq!((t.gone.len(), scenes(&t)), (0, vec![(0, 0, 2), (200, 2, 1)]));
        // 한꺼번에 되살아난 획은 한 장면이다
        t.start(&[]);
        set(&mut t, &ink);
        assert_eq!(scenes(&t).iter().map(|s| s.2).collect::<Vec<_>>(), [0, 3]);
    }

    #[test]
    fn logging_drops_removed_ink() {
        let mut t = Tape::default();
        t.start(&[]);
        let mut live = vec![stroke(0.)];
        for i in 1..=10000 {
            live.push(stroke(i as f32));
            t.pending = true;
            t.commit(&live);
            live.pop();
            t.pending = true;
            t.commit(&live);
        }
        assert_eq!((t.live.len(), t.gone.len()), (1, 0));
        assert!(t.edits.is_empty());
        let (edits, _) = t.checkpoint(&live);
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[1].insert.len(), 1);
    }

    #[test]
    fn edits_replay_without_touching_original() {
        let mut t = Tape::default();
        let ink = vec![stroke(1.)];
        t.start(&[]);
        t.pending = true;
        t.commit(&ink);
        assert!(t.edits.is_empty());
        assert!(t.play());
        assert!(t.visible(&ink).is_empty());
        t.advance(Duration::from_millis(101));
        assert_eq!(t.visible(&ink).len(), 1);
        assert_eq!(ink.len(), 1);
        t.advance(Duration::from_secs(2));
        assert!(t.playing.is_none());
    }

    #[test]
    fn saved_recording_survives_an_empty_one() {
        config::remove(&file());
        let mut t = Tape::default();
        assert!(!t.play());
        let text = Rc::new(Shape { tool: Tool::Text, width: 20., pts: vec![(5., 5.), (9., 9.)], color: [0; 3], font: 0, rich: false, text: "가".into() });
        t.start(&[stroke(1.), text]);
        t.stop();
        let saved: Saved = serde_json::from_str(&config::read(&file()).unwrap()).unwrap();
        assert_eq!((saved.edits.len(), saved.faces[0].as_str()), (1, text::DEFAULT_FACE));
        // 아무것도 그리지 않고 끄면 앞서 남긴 녹화가 남는다
        t.start(&[]);
        assert!(!t.play());
        t.stop();
        assert!(t.play() && t.visible(&vec![]).len() == 2);
        // 1.2.0이 남긴 파일
        config::save(&file(), r#"[{"ms":0,"at":0,"remove":0,"insert":[{"tool":"Pen","color":[1,2,3],"width":3.0,"pts":[[1.0,2.0]],"text":"","font":0}]}]"#);
        assert!(t.play() && t.visible(&vec![])[0].color == [1, 2, 3]);
        config::save(&file(), r#"[{"ms":0,"at":0,"remove":0,"insert":[]}]"#);
        assert!(!t.play());
        config::remove(&file());
    }
}
