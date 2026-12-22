//! The Layout studio's data: page setup (margins, columns, guides, master), master pages and stories.
//!
//! Pages are the document's artboards, in order. Everything the Layout studio adds is saved in the one
//! `layout` key of the document, which is left out of the file until it is used, so a document made
//! before Layout opens and saves exactly as it did, and an older Brum keeps the key as foreign data.
//! A story is the text that runs through a list of linked frames: the story is saved, and each frame
//! shows its slice of it (the frames are ordinary area-type objects, so every renderer and exporter
//! reads them without knowing about stories).

use serde::{Deserialize, Serialize};

use crate::{NodeId, TypeFragment};

/// The text a master page frame shows where the page's number goes.
pub const PAGE_NUMBER: &str = "\u{2039}#\u{203A}";

/// The default page margin: half an inch.
pub const DEFAULT_MARGIN: f64 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Margins { top: DEFAULT_MARGIN, left: DEFAULT_MARGIN, bottom: DEFAULT_MARGIN, right: DEFAULT_MARGIN }
    }
}

fn one() -> u32 {
    1
}

fn gutter_default() -> f64 {
    12.0
}

/// How a master page text frame sets its paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MasterAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// One object of a master page. Its rectangle is `[x, y, width, height]` from the page's top-left corner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum MasterItem {
    Rect { rect: [f64; 4], fill: [u8; 3] },
    /// Text; [`PAGE_NUMBER`] in it becomes the number of the page the master is applied to.
    Text { rect: [f64; 4], text: String, size: f64, color: [u8; 3], #[serde(default)] align: MasterAlign },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasterPage {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub margins: Margins,
    #[serde(default = "one")]
    pub columns: u32,
    #[serde(default = "gutter_default")]
    pub gutter: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<MasterItem>,
}

/// A page's setup, by the artboard that is the page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSetup {
    pub artboard: u32,
    #[serde(default)]
    pub margins: Margins,
    #[serde(default = "one")]
    pub columns: u32,
    #[serde(default = "gutter_default")]
    pub gutter: f64,
    /// Guides across the page: heights from the page's top edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub h_guides: Vec<f64>,
    /// Guides down the page: distances from the page's left edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub v_guides: Vec<f64>,
    /// The master page applied to this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<u32>,
    /// The objects the master made on this page (it makes them again when the master changes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub master_items: Vec<NodeId>,
    /// Master objects (by their place in the master's list) this page has made its own: the master leaves them
    /// alone here, and the page's copy is an ordinary object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<usize>,
    /// The page's margins, columns and gutter were set on the page itself: a change to its master leaves them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_setup: bool,
}

impl PageSetup {
    pub fn new(artboard: u32) -> Self {
        PageSetup { artboard, margins: Margins::default(), columns: 1, gutter: gutter_default(), h_guides: vec![], v_guides: vec![], master: None, master_items: vec![], overrides: vec![], own_setup: false }
    }
}

/// Text that runs through linked frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Story {
    pub id: u32,
    pub name: String,
    /// The whole text, with its paragraph attributes (what the frames show is cut from it).
    pub fragment: TypeFragment,
    /// The frames the story flows through, first to last.
    pub frames: Vec<NodeId>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The document has been set up for layout (a Layout command ran on it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<PageSetup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<MasterPage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stories: Vec<Story>,
    /// Which style a style is based on: `"para:Name"` or `"char:Name"` to the base style's name. The style
    /// takes the base's attributes first, then its own.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub style_bases: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub next_id: u32,
    /// Facing pages: pages sit in spreads of two, and a left-hand page's margins are mirrored (the left margin is
    /// the inside one).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub facing: bool,
    /// With facing pages, the first page starts a spread on its left (the default is the right-hand side, as a
    /// book's first page).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub start_left: bool,
    /// The number of the first page (0 is 1).
    #[serde(default, skip_serializing_if = "crate::skip::is_default")]
    pub first_number: u32,
}

impl Layout {
    /// The number of the page at `index` (0-based) in the document.
    pub fn page_number(&self, index: usize) -> usize {
        self.first_number.max(1) as usize + index
    }

    /// Whether the page at `index` is a left-hand page of a spread.
    pub fn is_left_hand(&self, index: usize) -> bool {
        self.facing && (index + usize::from(!self.start_left)).is_multiple_of(2)
    }

    /// The pages (indices) of the spread that holds page `index`: one page, or two when facing.
    pub fn spread_of(&self, index: usize, pages: usize) -> std::ops::Range<usize> {
        if !self.facing {
            return index..index + 1;
        }
        let first = if self.is_left_hand(index) { index } else { index.saturating_sub(usize::from(index > 0 && self.is_left_hand(index - 1))) };
        let end = if self.is_left_hand(first) && first + 1 < pages { first + 2 } else { first + 1 };
        first..end
    }

    pub fn alloc_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub fn page(&self, artboard: u32) -> Option<&PageSetup> {
        self.pages.iter().find(|p| p.artboard == artboard)
    }

    /// The setup of the page on `artboard`, made with the defaults when it has none.
    pub fn page_mut(&mut self, artboard: u32) -> &mut PageSetup {
        match self.pages.iter().position(|p| p.artboard == artboard) {
            Some(i) => &mut self.pages[i],
            None => {
                self.pages.push(PageSetup::new(artboard));
                let n = self.pages.len();
                &mut self.pages[n - 1]
            }
        }
    }

    pub fn master(&self, id: u32) -> Option<&MasterPage> {
        self.masters.iter().find(|m| m.id == id)
    }

    pub fn story(&self, id: u32) -> Option<&Story> {
        self.stories.iter().find(|s| s.id == id)
    }

    /// The story a frame belongs to.
    pub fn story_of(&self, frame: NodeId) -> Option<&Story> {
        self.stories.iter().find(|s| s.frames.contains(&frame))
    }
}
