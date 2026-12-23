//! Brum Motion: poses a document at a time, renders frames and exports them.
//!
//! A motion frame is "pose the document at time t, then render the page": [`pose`] moves, scales,
//! turns and fades the animated objects from their drawn (rest) pose, and the renderer draws the
//! result as it draws any document. Page transitions are blended on the rendered frames.

mod export;
mod frames;
mod pose;
pub mod sound;

use brum_doc::Document;
use brum_doc::motion::{DEFAULT_SCENE, Transition};
use craft_time::Tick;

pub use export::{ExportError, ExportJob, ExportFormat, ExportOptions, ExportReport, export, export_size, warnings};
pub use frames::{Frame, frame_at, page_frame};
pub use pose::{pose, unsupported};

/// One page in time: where its scene starts and how long it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub artboard: u32,
    pub start: Tick,
    pub duration: Tick,
    pub transition: Option<Transition>,
}

/// The pages in time, in artboard order. The scenes follow each other; a transition plays over the
/// start of the page it leads into.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub entries: Vec<Entry>,
    pub total: Tick,
}

pub fn layout(doc: &Document) -> Layout {
    let mut entries = Vec::new();
    let mut at = Tick::ZERO;
    for (i, a) in doc.artboards.iter().enumerate() {
        let scene = doc.motion.scene(a.id);
        let duration = scene.map_or(DEFAULT_SCENE, |s| s.duration);
        let transition = if i == 0 { None } else { scene.and_then(|s| s.transition_in) };
        entries.push(Entry { artboard: a.id, start: at, duration, transition });
        at = at.saturating_add(duration);
    }
    Layout { entries, total: at }
}

impl Layout {
    /// The page playing at `t` and the time into it; past the end it is the last page's last moment.
    pub fn locate(&self, t: Tick) -> Option<(usize, Tick)> {
        let last = self.entries.len().checked_sub(1)?;
        let t = t.max(Tick::ZERO);
        for (i, e) in self.entries.iter().enumerate() {
            if t < e.start.saturating_add(e.duration) || i == last {
                return Some((i, t.saturating_sub(e.start).min(e.duration)));
            }
        }
        None
    }
}

/// The frame count for `total` at `fps` (at least one).
pub fn frame_count(total: Tick, fps: u32) -> u32 {
    let n = (total.seconds() * f64::from(fps.max(1))).ceil();
    (n as u32).max(1)
}

/// The time of frame `i` at `fps`.
pub fn frame_time(i: u32, fps: u32) -> Tick {
    Tick::from_units(i64::from(i), i64::from(fps.max(1)))
}
