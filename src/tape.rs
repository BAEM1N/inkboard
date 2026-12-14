//! Keep only live ink references and completion times. Materialize frames on demand.
use crate::*;
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
type Ink = Vec<Rc<Shape>>;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Edit {
    pub ms: u64,
    pub at: usize,
    pub remove: usize,
    pub insert: Vec<Shape>,
}
pub struct Boundary {
    start: Instant,
    captured: Instant,
}
#[derive(Default)]
pub struct Tape {
    edits: Vec<Edit>,
    live: Vec<(Rc<Shape>, Option<Instant>)>,
    pub recording: Option<Instant>,
    pub playing: Option<Instant>,
    pub pending: bool,
    index: usize,
    frame: Ink,
}
fn file() -> std::path::PathBuf {
    config_path().with_file_name("last-recording.json")
}
impl Tape {
    fn segment(&self) -> Vec<Edit> {
        let start = self.recording.unwrap();
        let mut edits = vec![Edit {
            ms: 0,
            at: 0,
            remove: 0,
            insert: vec![],
        }];
        for (i, (stroke, when)) in self.live.iter().enumerate() {
            // Layer order must match the PNG even when an earlier stroke was edited.
            let ms = when.map_or(0, |t| t.saturating_duration_since(start).as_millis() as u64);
            if when.is_none() && edits.len() == 1 {
                edits[0].insert.push((**stroke).clone());
            } else {
                let ms = ms.max(edits.last().unwrap().ms + 1);
                edits.push(Edit {
                    ms,
                    at: i,
                    remove: 0,
                    insert: vec![(**stroke).clone()],
                });
            }
        }
        edits
    }
    pub fn checkpoint(&mut self, ink: &[Rc<Shape>]) -> (Vec<Edit>, Boundary) {
        self.commit(ink);
        let boundary = Boundary {
            start: self.recording.unwrap(),
            captured: Instant::now(),
        };
        (self.segment(), boundary)
    }
    pub fn accept(&mut self, b: Boundary) {
        if self.recording != Some(b.start) {
            return;
        }
        for (_, time) in &mut self.live {
            if time.is_some_and(|t| t <= b.captured) {
                *time = None;
            }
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
        if self.recording.is_some() {
            if pages::write(&file(), &self.segment()).is_err() {
                unsafe {
                    MessageBoxW(
                        null_mut(),
                        wide("최근 판서 재생 기록을 저장하지 못했습니다.").as_ptr(),
                        wide("Inkboard").as_ptr(),
                        MB_ICONWARNING,
                    );
                }
            }
        }
        self.recording = None;
        self.pending = false;
        self.live = vec![];
    }
    pub fn start(&mut self, ink: &[Rc<Shape>]) {
        self.cancel_playback();
        self.pending = false;
        self.recording = Some(Instant::now());
        self.live = ink.iter().map(|s| (s.clone(), None)).collect();
    }
    pub fn commit(&mut self, ink: &[Rc<Shape>]) {
        if !std::mem::take(&mut self.pending) || self.recording.is_none() {
            return;
        }
        let now = Instant::now();
        let at = self
            .live
            .iter()
            .zip(ink)
            .take_while(|((s, _), r)| Rc::ptr_eq(s, r))
            .count();
        if at == self.live.len() {
            self.live
                .extend(ink[at..].iter().map(|s| (s.clone(), Some(now))));
            return;
        }
        let old: std::collections::HashMap<_, _> = self.live[at..]
            .iter()
            .map(|(s, t)| (Rc::as_ptr(s), *t))
            .collect();
        self.live.truncate(at);
        self.live.extend(ink[at..].iter().map(|s| {
            (
                s.clone(),
                old.get(&Rc::as_ptr(s)).copied().unwrap_or(Some(now)),
            )
        }));
    }
    pub fn play(&mut self) -> bool {
        self.cancel_playback();
        if self.recording.is_some() {
            self.edits = self.segment();
        } else {
            if let Some(edits) = std::fs::read(file())
                .ok()
                .and_then(|v| serde_json::from_slice(&v).ok())
            {
                self.edits = edits;
            }
        }
        if self.edits.is_empty() {
            return false;
        }
        self.index = 0;
        self.playing = Some(Instant::now());
        self.advance(Duration::ZERO);
        self.playing.is_some()
    }
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        let mut changed = false;
        let ms = elapsed.as_millis() as u64;
        while let Some(edit) = self.edits.get(self.index) {
            if ms < edit.ms {
                return changed;
            }
            let end = edit.at.saturating_add(edit.remove);
            if end > self.frame.len()
                || edit
                    .insert
                    .iter()
                    .any(|s| s.pts.is_empty() || !(0.01..=512.).contains(&s.width))
            {
                self.cancel_playback();
                return true;
            }
            self.frame
                .splice(edit.at..end, edit.insert.iter().cloned().map(Rc::new));
            self.index += 1;
            changed = true;
        }
        if ms > self.edits.last().map_or(0, |e| e.ms).saturating_add(1000) {
            self.cancel_playback();
            return true;
        }
        changed
    }
    pub fn visible<'a>(&'a self, live: &'a Ink) -> &'a Ink {
        if self.playing.is_some() {
            &self.frame
        } else {
            live
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stroke(x: f32) -> Rc<Shape> {
        Rc::new(Shape {
            tool: Tool::Pen,
            width: 2.,
            pts: vec![(x, 2.)],
            color: [0; 3],
            font: 0,
            text: String::new(),
        })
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
        assert_eq!(t.live.len(), 1);
        assert!(t.edits.is_empty());
        let (edits, _) = t.checkpoint(&live);
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[1].insert.len(), 1);
    }
    #[test]
    fn edits_replay_without_touching_original() {
        let mut t = Tape::default();
        let ink = vec![Rc::new(Shape {
            tool: Tool::Pen,
            width: 2.,
            pts: vec![(1., 2.)],
            color: [0; 3],
            font: 0,
            text: String::new(),
        })];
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
}
