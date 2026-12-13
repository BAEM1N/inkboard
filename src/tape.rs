//! Record edits as changes to the ordered stroke list. Playback never edits live ink.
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
    count: usize,
    baseline: Ink,
}
#[derive(Default)]
pub struct Tape {
    edits: Vec<Edit>,
    previous: Ink,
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
    // Encoding may take longer than the next stroke. Keep the old segment
    // until both files are durable, then rebase edits made during encoding.
    pub fn checkpoint(&mut self, ink: &Ink) -> (Vec<Edit>, Boundary) {
        self.commit(ink);
        let start = self.recording.expect("capture during recording");
        (
            self.edits.clone(),
            Boundary {
                start,
                captured: Instant::now(),
                count: self.edits.len(),
                baseline: ink.clone(),
            },
        )
    }
    pub fn accept(&mut self, b: Boundary) {
        if self.recording != Some(b.start) {
            return;
        }
        let offset = b.captured.duration_since(b.start).as_millis() as u64;
        self.edits.drain(..b.count);
        for edit in &mut self.edits {
            edit.ms = edit.ms.saturating_sub(offset);
        }
        self.edits.insert(
            0,
            Edit {
                ms: 0,
                at: 0,
                remove: 0,
                insert: b.baseline.iter().map(|s| (**s).clone()).collect(),
            },
        );
        self.recording = Some(b.captured);
    }
    pub fn stop(&mut self) {
        if self.recording.take().is_some() {
            self.previous.clear();
            if pages::write(&file(), &self.edits).is_err() {
                unsafe {
                    MessageBoxW(
                        null_mut(),
                        wide("녹화를 저장할 수 없습니다. 현재 세션에서 재생할 수 있습니다.")
                            .as_ptr(),
                        wide("Inkboard").as_ptr(),
                        MB_ICONWARNING,
                    );
                }
            }
        }
        self.playing = None;
        self.pending = false;
        self.frame.clear();
    }
    pub fn start(&mut self, ink: &Ink) {
        self.stop();
        self.edits.clear();
        self.recording = Some(Instant::now());
        self.edits.push(Edit {
            ms: 0,
            at: 0,
            remove: 0,
            insert: ink.iter().map(|s| (**s).clone()).collect(),
        });
        self.previous = ink.clone();
    }
    pub fn commit(&mut self, ink: &Ink) {
        if !self.pending {
            return;
        }
        self.pending = false;
        let Some(t) = self.recording else {
            return;
        };
        let old = &self.previous;
        let at = old
            .iter()
            .zip(ink)
            .take_while(|(l, r)| Rc::ptr_eq(l, r))
            .count();
        let tail = old[at..]
            .iter()
            .rev()
            .zip(ink[at..].iter().rev())
            .take_while(|(l, r)| Rc::ptr_eq(l, r))
            .count();
        if at + tail == old.len() && old.len() == ink.len() {
            return;
        }
        let ms = t.elapsed().as_millis() as u64;
        self.edits.push(Edit {
            ms,
            at,
            remove: old.len() - tail - at,
            insert: ink[at..ink.len() - tail]
                .iter()
                .map(|s| (**s).clone())
                .collect(),
        });
        self.previous = ink.clone();
    }
    pub fn play(&mut self) -> bool {
        self.stop();
        if self.edits.is_empty() {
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
                self.stop();
                return true;
            }
            self.frame
                .splice(edit.at..end, edit.insert.iter().cloned().map(Rc::new));
            self.index += 1;
            changed = true;
        }
        if ms > self.edits.last().map_or(0, |e| e.ms).saturating_add(1000) {
            self.stop();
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
    #[test]
    fn edits_replay_without_touching_original() {
        let mut t = Tape::default();
        let mut ink = vec![Rc::new(Shape {
            tool: Tool::Pen,
            width: 2.,
            pts: vec![(1., 2.)],
            color: [0; 3],
            font: 0,
            text: String::new(),
        })];
        t.start(&ink);
        ink.clear();
        t.pending = true;
        t.commit(&ink);
        t.recording = None;
        t.edits[1].ms = 100;
        assert!(t.play());
        assert_eq!(t.visible(&ink).len(), 1);
        t.advance(Duration::from_millis(101));
        assert!(t.visible(&ink).is_empty());
        assert!(ink.is_empty());
        t.advance(Duration::from_secs(2));
        assert!(t.playing.is_none());
    }
}
