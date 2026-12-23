//! Motion: the data the Motion studio keeps in the document (pure data + serde).
//!
//! One optional field on [`crate::Document`] holds it, so one undo history covers every studio and
//! a document without motion saves exactly as before. Times are [`Tick`]s (integers, so 24, 25, 30
//! and 60 fps all land exactly). Every effect is a preset applied to one object on one page
//! (artboard); the object's drawn pose is its rest pose, and the effect is an offset on top of it.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_time::Tick;
use serde::{Deserialize, Serialize};

use crate::NodeId;

/// The motions an object can have. `Typewriter` and `Draw` change what is shown rather than where
/// it is, so they act on text and on strokes only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Fade,
    Slide,
    Pop,
    Rise,
    Wipe,
    Scale,
    Spin,
    /// Travels from where it is drawn to a spot ([`Use::to`]).
    Move,
    Typewriter,
    Draw,
}

impl Effect {
    pub const ALL: [Effect; 10] = [
        Effect::Typewriter,
        Effect::Draw,
        Effect::Move,
        Effect::Fade,
        Effect::Slide,
        Effect::Pop,
        Effect::Rise,
        Effect::Wipe,
        Effect::Scale,
        Effect::Spin,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Effect::Fade => "fade",
            Effect::Slide => "slide",
            Effect::Pop => "pop",
            Effect::Rise => "rise",
            Effect::Wipe => "wipe",
            Effect::Scale => "scale",
            Effect::Spin => "spin",
            Effect::Move => "move",
            Effect::Typewriter => "typewriter",
            Effect::Draw => "draw",
        }
    }

    pub fn from_id(id: &str) -> Option<Effect> {
        Effect::ALL.into_iter().find(|e| e.id().eq_ignore_ascii_case(id.trim()))
    }
}

/// When in the page the effect plays: as the object comes in, as it leaves, or over and over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    In,
    Out,
    Loop,
}

impl Phase {
    pub fn id(self) -> &'static str {
        match self {
            Phase::In => "in",
            Phase::Out => "out",
            Phase::Loop => "loop",
        }
    }
    pub fn from_id(id: &str) -> Option<Phase> {
        [Phase::In, Phase::Out, Phase::Loop].into_iter().find(|p| p.id().eq_ignore_ascii_case(id.trim()))
    }
}

/// The short list of easings: how the speed changes over the effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    #[default]
    Smooth,
    Snappy,
    Bounce,
}

impl Ease {
    pub const ALL: [Ease; 3] = [Ease::Smooth, Ease::Snappy, Ease::Bounce];

    pub fn id(self) -> &'static str {
        match self {
            Ease::Smooth => "smooth",
            Ease::Snappy => "snappy",
            Ease::Bounce => "bounce",
        }
    }
    pub fn from_id(id: &str) -> Option<Ease> {
        Ease::ALL.into_iter().find(|e| e.id().eq_ignore_ascii_case(id.trim()))
    }

    /// The eased progress for `t` in 0..=1 (0 at 0, 1 at 1; Bounce overshoots on the way).
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            // Ease in and out.
            Ease::Smooth => t * t * (3.0 - 2.0 * t),
            // Fast start, soft landing (cubic ease out).
            Ease::Snappy => 1.0 - (1.0 - t).powi(3),
            // Ease out with a small overshoot that settles (back ease out).
            Ease::Bounce => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
        }
    }
}

/// A direction for Slide and Wipe, and for page transitions that travel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    #[default]
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];

    pub fn id(self) -> &'static str {
        match self {
            Dir::Left => "left",
            Dir::Right => "right",
            Dir::Up => "up",
            Dir::Down => "down",
        }
    }
    pub fn from_id(id: &str) -> Option<Dir> {
        Dir::ALL.into_iter().find(|d| d.id().eq_ignore_ascii_case(id.trim()))
    }
    /// The unit step towards where the motion starts from (Left: from the left edge).
    pub fn from_vector(self) -> (f64, f64) {
        match self {
            Dir::Left => (-1.0, 0.0),
            Dir::Right => (1.0, 0.0),
            Dir::Up => (0.0, -1.0),
            Dir::Down => (0.0, 1.0),
        }
    }
}

/// Draw's two ways of writing on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawMode {
    /// Each stroke is drawn in turn, then the fill appears.
    #[default]
    Strokes,
    /// A pen tip follows the line like handwriting, leaving ink behind.
    Pen,
}

impl DrawMode {
    pub fn id(self) -> &'static str {
        match self {
            DrawMode::Strokes => "strokes",
            DrawMode::Pen => "pen",
        }
    }
    pub fn from_id(id: &str) -> Option<DrawMode> {
        [DrawMode::Strokes, DrawMode::Pen].into_iter().find(|m| m.id().eq_ignore_ascii_case(id.trim()))
    }
}

fn default_cps() -> f64 {
    14.0
}
fn is_default_cps(v: &f64) -> bool {
    (*v - default_cps()).abs() < 1e-9
}

/// One effect on one object: when it starts (from the start of its page), how long it runs, how it
/// eases and where it comes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Use {
    pub effect: Effect,
    #[serde(default)]
    pub phase: Phase,
    /// From the start of the object's page.
    pub start: Tick,
    pub duration: Tick,
    #[serde(default)]
    pub ease: Ease,
    #[serde(default)]
    pub dir: Dir,
    /// Typewriter: characters per second (the duration follows from the text and this).
    #[serde(default = "default_cps", skip_serializing_if = "is_default_cps")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub mode: DrawMode,
    /// Move: where the object ends up, as an offset from where it is drawn, in document points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<[f64; 2]>,
}

impl Use {
    pub fn new(effect: Effect, phase: Phase, start: Tick, duration: Tick) -> Use {
        Use { effect, phase, start, duration, ease: Ease::default(), dir: Dir::default(), speed: default_cps(), mode: DrawMode::default(), to: None }
    }
}

/// An object's motion: the page it belongs to and its effects, in the order they were added.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Anim {
    /// The artboard ([`crate::Artboard::id`]) the object was on when it was given motion.
    pub scene: u32,
    pub uses: Vec<Use>,
}

/// How one page gives way to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransitionKind {
    Fade,
    Slide,
    Wipe,
    Push,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 4] = [TransitionKind::Fade, TransitionKind::Slide, TransitionKind::Wipe, TransitionKind::Push];

    pub fn id(self) -> &'static str {
        match self {
            TransitionKind::Fade => "fade",
            TransitionKind::Slide => "slide",
            TransitionKind::Wipe => "wipe",
            TransitionKind::Push => "push",
        }
    }
    pub fn from_id(id: &str) -> Option<TransitionKind> {
        TransitionKind::ALL.into_iter().find(|k| k.id().eq_ignore_ascii_case(id.trim()))
    }
}

/// The transition into a page, from the page before it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration: Tick,
    #[serde(default)]
    pub ease: Ease,
    #[serde(default)]
    pub dir: Dir,
}

/// One page (artboard) as a scene of the animation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub artboard: u32,
    pub duration: Tick,
    /// Into this page, from the page before it; the first page has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_in: Option<Transition>,
}

/// How long a page lasts when it has no scene of its own.
pub const DEFAULT_SCENE: Tick = Tick(3 * craft_time::TICKS_PER_SECOND);
/// The frame rate of a new animation.
pub const DEFAULT_FPS: u32 = 30;
/// The longest a page may last (ten minutes).
pub const MAX_SCENE: Tick = Tick(600 * craft_time::TICKS_PER_SECOND);

fn default_fps() -> u32 {
    DEFAULT_FPS
}
fn is_default_fps(v: &u32) -> bool {
    *v == DEFAULT_FPS
}

/// One sound on the animation's timeline: a whole audio file, and which part of it plays when and how loud.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub name: String,
    /// The audio file as given (WAV, MP3, M4A, AAC or Ogg), base64. Shared, so undo steps do not copy it.
    pub data: std::sync::Arc<str>,
    /// How long the file plays, in seconds.
    pub seconds: f64,
    /// When it starts, in seconds from the start of the animation.
    #[serde(default)]
    pub start: f64,
    /// Seconds cut from the file's beginning and end.
    #[serde(default)]
    pub trim_start: f64,
    #[serde(default)]
    pub trim_end: f64,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    /// 1 is the file's own loudness.
    pub volume: f64,
}

impl Sound {
    /// Seconds of the file that play after trimming.
    pub fn played(&self) -> f64 {
        (self.seconds - self.trim_start - self.trim_end).max(0.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    #[serde(default = "default_fps", skip_serializing_if = "is_default_fps")]
    pub fps: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Scene>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anims: BTreeMap<NodeId, Arc<Anim>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Sound>,
}

impl Default for Motion {
    fn default() -> Self {
        Motion { fps: DEFAULT_FPS, scenes: Vec::new(), anims: BTreeMap::new(), sounds: Vec::new() }
    }
}

impl Motion {
    pub fn is_empty(&self) -> bool {
        self.scenes.is_empty() && self.anims.is_empty() && self.sounds.is_empty()
    }

    pub fn scene(&self, artboard: u32) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.artboard == artboard)
    }

    /// The scene of `artboard`, made with the default length when it has none yet.
    pub fn scene_mut(&mut self, artboard: u32) -> &mut Scene {
        let i = match self.scenes.iter().position(|s| s.artboard == artboard) {
            Some(i) => i,
            None => {
                self.scenes.push(Scene { artboard, duration: DEFAULT_SCENE, transition_in: None });
                self.scenes.len() - 1
            }
        };
        &mut self.scenes[i]
    }
}
