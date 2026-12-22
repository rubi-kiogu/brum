//! Ready-made starting points on Home: a sized document with a first composition to edit.

use serde_json::json;

use crate::BrumApp;

mod posts;

pub(crate) const INK: &str = "#2d2825";
pub(crate) const PAPER: &str = "#f5f1ea";
pub(crate) const COSMIC: &str = "#7b93e8";
pub(crate) const GUAVA: &str = "#fea9a4";
pub(crate) const PISTACHIO: &str = "#d6d25d";
pub(crate) const SKY: &str = "#cfe8fa";
pub(crate) const BUTTER: &str = "#feed9d";
const BRAND_BLOOM: &str = "#e96d7f";

/// One piece of a composition, placed in fractions of the page.
pub(crate) enum Part {
    Box(f32, f32, f32, f32, &'static str),
    Dot(f32, f32, f32, f32, &'static str),
    /// Left edge, baseline, size as a fraction of the page width, the words and their colour.
    Words(f32, f32, f32, &'static str, &'static str),
    /// [`Part::Words`] centred on its x, with letter spacing in thousandths of the size.
    Centred(f32, f32, f32, i32, &'static str, &'static str),
    /// A box with rounded corners, the radius as a fraction of its width.
    Rounded(f32, f32, f32, f32, &'static str, f32),
}

use Part::{Box as B, Centred as C, Dot as D, Rounded as R, Words as W};

pub(crate) struct Size {
    pub name: &'static str,
    /// The size as a person says it.
    pub size: &'static str,
    pub width: f32,
    pub height: f32,
    pub millimetres: bool,
}

/// Empty pages in the sizes in use.
pub(crate) const SIZES: &[Size] = &[
    Size { name: "Social post", size: "1080 × 1350 px", width: 1080.0, height: 1350.0, millimetres: false },
    Size { name: "Story and reel", size: "1080 × 1920 px", width: 1080.0, height: 1920.0, millimetres: false },
    Size { name: "Presentation", size: "1920 × 1080 px", width: 1920.0, height: 1080.0, millimetres: false },
    Size { name: "LinkedIn banner", size: "1584 × 396 px", width: 1584.0, height: 396.0, millimetres: false },
    Size { name: "YouTube thumbnail", size: "1280 × 720 px", width: 1280.0, height: 720.0, millimetres: false },
    Size { name: "Business card", size: "90 × 50 mm", width: 90.0, height: 50.0, millimetres: true },
    Size { name: "A3", size: "297 × 420 mm", width: 297.0, height: 420.0, millimetres: true },
    Size { name: "A4", size: "210 × 297 mm", width: 210.0, height: 297.0, millimetres: true },
    Size { name: "A5", size: "148 × 210 mm", width: 148.0, height: 210.0, millimetres: true },
];

/// A ready composition on one of [`SIZES`] (or a landscape sheet), made of editable shapes and type. The flat blocks
/// stand where photos go.
pub(crate) struct Template {
    pub name: &'static str,
    pub category: &'static str,
    pub page: Size,
    pub parts: fn() -> Vec<Part>,
}

const fn page(size: &'static str, width: f32, height: f32, millimetres: bool) -> Size {
    Size { name: "", size, width, height, millimetres }
}
const POST: Size = page("1080 × 1350 px", 1080.0, 1350.0, false);
const STORY: Size = page("1080 × 1920 px", 1080.0, 1920.0, false);
const WIDE: Size = page("1920 × 1080 px", 1920.0, 1080.0, false);

const DAYS: [&str; 31] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23",
    "24", "25", "26", "27", "28", "29", "30", "31",
];

/// `columns` × `rows` cells filling the rectangle, `gap` apart (both as fractions of the page's width and height).
fn grid(x: f32, y: f32, w: f32, h: f32, columns: usize, rows: usize, gap: (f32, f32)) -> impl Iterator<Item = (usize, f32, f32, f32, f32)> {
    let cw = (w - gap.0 * (columns as f32 - 1.0)) / columns as f32;
    let ch = (h - gap.1 * (rows as f32 - 1.0)) / rows as f32;
    (0..columns * rows).map(move |i| (i, x + (i % columns) as f32 * (cw + gap.0), y + (i / columns) as f32 * (ch + gap.1), cw, ch))
}

/// Nine posts that read as one feed: photo tiles taking turns with type cards, a note, a check and stripes.
fn feed_preview() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, PAPER), D(0.05, 0.04, 0.16, 0.128, INK), W(0.26, 0.085, 0.045, "yourbrand", INK),
        W(0.26, 0.125, 0.027, "What you do, said in one line", INK), W(0.26, 0.158, 0.027, "yourdomain.com", INK),
    ];
    for (i, x, y, w, h) in grid(0.0, 0.2, 1.0, 0.8, 3, 3, (0.006, 0.0048)) {
        // Fractions of this tile.
        let at = |px: f32, py: f32, pw: f32, ph: f32, c| B(x + px * w, y + py * h, pw * w, ph * h, c);
        let dot = |px: f32, py: f32, pw: f32, ph: f32, c| D(x + px * w, y + py * h, pw * w, ph * h, c);
        let say = |px: f32, py: f32, size: f32, words, c| W(x + px * w, y + py * h, size * w, words, c);
        match i {
            0 => v.extend([at(0.0, 0.0, 1.0, 1.0, BUTTER), say(0.1, 0.45, 0.24, "Coming", INK), say(0.1, 0.68, 0.24, "soon", INK)]),
            1 => v.extend([at(0.0, 0.0, 1.0, 1.0, SKY), dot(0.3, 0.14, 0.4, 0.31, GUAVA), at(0.18, 0.5, 0.64, 0.5, COSMIC)]),
            2 => {
                v.push(at(0.0, 0.0, 1.0, 1.0, INK));
                v.extend(grid(x, y, w, h, 4, 4, (0.0, 0.0)).filter(|(j, ..)| (j % 4 + j / 4) % 2 == 0).map(|(_, cx, cy, cw, ch)| B(cx, cy, cw, ch, GUAVA)));
                v.extend([at(0.14, 0.34, 0.72, 0.32, PAPER), say(0.22, 0.54, 0.14, "Big news", INK)]);
            }
            3 => v.extend([at(0.0, 0.0, 1.0, 1.0, PISTACHIO), at(0.12, 0.1, 0.76, 0.66, PAPER), at(0.18, 0.15, 0.64, 0.46, SKY), say(0.2, 0.72, 0.09, "Behind it", INK)]),
            4 => v.extend([at(0.0, 0.0, 1.0, 1.0, PAPER), say(0.12, 0.34, 0.12, "Three things", INK), say(0.12, 0.5, 0.08, "1. Listen first", INK), say(0.12, 0.64, 0.08, "2. Draw it", INK), say(0.12, 0.78, 0.08, "3. Test it", INK)]),
            5 => v.extend([at(0.0, 0.0, 1.0, 1.0, GUAVA), dot(0.08, 0.3, 0.56, 0.44, INK), dot(0.42, 0.18, 0.46, 0.36, BUTTER)]),
            6 => {
                v.push(at(0.0, 0.0, 1.0, 1.0, COSMIC));
                v.extend((0..4).map(|j| at(0.08 + j as f32 * 0.25, 0.0, 0.1, 1.0, SKY)));
                v.extend([at(0.1, 0.62, 0.8, 0.24, PAPER), say(0.17, 0.78, 0.11, "Client love", INK)]);
            }
            7 => v.extend([at(0.0, 0.0, 1.0, 1.0, INK), say(0.1, 0.55, 0.28, "Book", BUTTER), say(0.1, 0.8, 0.28, "now", BUTTER)]),
            _ => v.extend([at(0.0, 0.0, 1.0, 1.0, SKY), at(0.0, 0.62, 1.0, 0.38, PISTACHIO), dot(0.58, 0.12, 0.26, 0.2, BUTTER), say(0.1, 0.86, 0.1, "Next up", INK)]),
        }
    }
    v
}

/// Six ways to alternate two looks across a feed, to choose before making the posts.
fn feed_patterns() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 1.0, 1.0, PAPER), W(0.07, 0.1, 0.085, "Feed patterns", INK)];
    let names = ["Checkered", "Row by row", "One column", "Diagonal", "Pairs", "Framed"];
    for (i, x, y, w, h) in grid(0.07, 0.15, 0.86, 0.8, 2, 3, (0.1, 0.035)) {
        for (j, cx, cy, cw, ch) in grid(x, y, w, h - 0.04, 3, 3, (0.008, 0.0064)) {
            let (column, row) = (j % 3, j / 3);
            let on = match i {
                0 => j % 2 == 0,
                1 => row % 2 == 0,
                2 => column == 1,
                3 => column == row,
                4 => (j / 2) % 2 == 0,
                _ => j != 4,
            };
            v.push(B(cx, cy, cw, ch, if on { COSMIC } else { SKY }));
        }
        v.push(W(x, y + h - 0.006, 0.03, names[i], INK));
    }
    v
}

/// Pictures, notes and swatches pinned to one board.
fn moodboard() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, INK), B(0.05, 0.05, 0.42, 0.42, PAPER), B(0.075, 0.07, 0.37, 0.32, SKY), D(0.23, 0.03, 0.05, 0.04, BUTTER),
        W(0.09, 0.44, 0.035, "Morning light", INK), B(0.52, 0.09, 0.43, 0.24, GUAVA), B(0.52, 0.36, 0.2, 0.2, PISTACHIO),
        B(0.75, 0.36, 0.2, 0.36, COSMIC), B(0.08, 0.52, 0.36, 0.3, BUTTER), D(0.23, 0.5, 0.05, 0.04, GUAVA),
        W(0.12, 0.6, 0.065, "Mood", INK), W(0.12, 0.67, 0.065, "board", INK), W(0.12, 0.75, 0.028, "Warm, calm, honest", INK),
        B(0.48, 0.6, 0.24, 0.24, PAPER), B(0.5, 0.615, 0.2, 0.17, SKY),
    ];
    for (i, x, y, w, h) in grid(0.05, 0.87, 0.9, 0.08, 5, 1, (0.012, 0.0)) {
        v.push(B(x, y, w, h, [PAPER, SKY, GUAVA, BUTTER, COSMIC][i]));
    }
    v
}

fn brand_board() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, PAPER), B(0.03, 0.05, 0.4, 0.55, INK), W(0.1, 0.36, 0.06, "Logo here", BUTTER),
        B(0.445, 0.05, 0.25, 0.9, GUAVA), B(0.71, 0.05, 0.26, 0.43, SKY), B(0.71, 0.5, 0.26, 0.45, COSMIC),
        W(0.73, 0.62, 0.06, "Aa", PAPER), W(0.73, 0.73, 0.02, "Headline face", PAPER), W(0.73, 0.89, 0.016, "Body face for long reading", PAPER),
    ];
    for (i, x, y, w, h) in grid(0.03, 0.63, 0.4, 0.32, 5, 1, (0.006, 0.0)) {
        v.push(B(x, y, w, h, [INK, COSMIC, BUTTER, PISTACHIO, BRAND_BLOOM][i]));
    }
    v
}

/// A month plan: a heavy title with its month, seven labelled columns of five weeks, each day with its idea, and a
/// strategy column beside them.
fn content_calendar() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, PAPER), W(0.025, 0.11, 0.052, "Social media content plan", INK), W(0.66, 0.072, 0.012, "For the month of", INK),
        W(0.66, 0.108, 0.012, "Month and year", INK), B(0.025, 0.145, 0.73, 0.004, INK), B(0.025, 0.205, 0.73, 0.002, INK),
        B(0.77, 0.04, 0.205, 0.93, SKY), W(0.79, 0.12, 0.03, "The strategy", INK), B(0.79, 0.79, 0.165, 0.045, GUAVA),
        C(0.872, 0.822, 0.014, 0, "Brand tags", INK),
    ];
    for (i, line) in ["Week one opens with", "what is new and why it", "matters. Week two shows", "the process. Week three", "lets clients speak. Week",
        "four invites people to", "book, with one clear", "action in every post."].into_iter().enumerate() {
        v.push(W(0.79, 0.18 + i as f32 * 0.035, 0.0105, line, INK));
    }
    for (i, tag) in ["yourbrand", "behind the scenes", "client stories", "new work"].into_iter().enumerate() {
        v.push(W(0.79, 0.87 + i as f32 * 0.026, 0.0095, tag, INK));
    }
    for (i, day) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].into_iter().enumerate() {
        v.push(C(0.077 + i as f32 * 0.1043, 0.185, 0.0125, 80, day, INK));
    }
    let ideas = [("Studio note", "One thing we", "learned this week"), ("Behind it", "Show the desk", "and the sketches"), ("Quick tip", "Teach one small", "useful thing"),
        ("Client story", "A real result,", "in their words"), ("Spotlight", "One service and", "who it is for"), ("Calendar", "Dates worth", "knowing"), ("Question", "Ask, then answer", "the replies")];
    for (i, x, y, w, h) in grid(0.025, 0.215, 0.73, 0.755, 7, 5, (0.0, 0.0)) {
        v.extend([B(x, y, w, 0.0016, INK), B(x, y, 0.001, h, INK)]);
        let (title, first, second) = ideas[(i + i / 7) % 7];
        v.extend([
            W(x + 0.006, y + 0.035, 0.0105, title, INK), B(x + 0.006, y + 0.045, w * 0.62, 0.0014, INK),
            W(x + 0.006, y + 0.078, 0.0095, first, INK), W(x + 0.006, y + 0.101, 0.0095, second, INK),
        ]);
    }
    v.extend([B(0.025, 0.969, 0.73, 0.002, INK), B(0.754, 0.215, 0.001, 0.755, INK)]);
    v
}

/// Four weeks side by side, each a picture over what it is about, and a daily table at the side.
fn weekly_calendar() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, INK), W(0.035, 0.17, 0.048, "Weekly content calendar", BUTTER), B(0.73, 0.07, 0.235, 0.13, PAPER),
        W(0.745, 0.125, 0.014, "Month:", INK), W(0.745, 0.17, 0.014, "Year:", INK),
    ];
    for (i, x, y, w, _) in grid(0.035, 0.25, 0.66, 0.69, 4, 1, (0.012, 0.0)) {
        v.push(B(x, y, w, 0.24, [SKY, GUAVA, PISTACHIO, COSMIC][i]));
        let rows = [("Week", "Platform", ["Week 1", "Week 2", "Week 3", "Week 4"][i]), ("Focus area", "Theme", ["Tips", "Process", "Clients", "Offers"][i]),
            ("Content type", "Format", ["Reel", "Carousel", "Story", "Post"][i]), ("Goal", "Why", ["Reach", "Trust", "Replies", "Bookings"][i])];
        for (j, (label, _, value)) in rows.into_iter().enumerate() {
            let top = y + 0.27 + j as f32 * 0.105;
            v.extend([B(x, top, w, 0.0016, PAPER), W(x + 0.004, top + 0.038, 0.011, label, BUTTER), W(x + 0.004, top + 0.072, 0.0105, value, PAPER)]);
        }
    }
    v.extend([B(0.73, 0.25, 0.235, 0.69, PAPER), C(0.8475, 0.32, 0.022, 0, "Daily content", INK), C(0.8475, 0.37, 0.022, 0, "planner", INK),
        W(0.742, 0.43, 0.01, "Day", INK), W(0.815, 0.43, 0.01, "Visual", INK), W(0.895, 0.43, 0.01, "Hashtag", INK)]);
    for (i, day) in ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"].into_iter().enumerate() {
        let top = 0.455 + i as f32 * 0.094;
        v.extend([B(0.742, top, 0.211, 0.0016, INK), W(0.742, top + 0.052, 0.0095, day, INK), W(0.815, top + 0.052, 0.0095, "Photo", INK), W(0.895, top + 0.052, 0.0095, "Topic", INK)]);
    }
    v
}

/// A full picture with a two by two set of pictures inset over it, each with a small note in its corner.
fn travel_frame() -> Vec<Part> {
    vec![
        B(0.0, 0.0, 1.0, 1.0, COSMIC), B(0.0, 0.58, 1.0, 0.42, INK), B(0.132, 0.082, 0.369, 0.419, INK), B(0.501, 0.082, 0.369, 0.419, SKY),
        B(0.132, 0.501, 0.369, 0.419, GUAVA), B(0.501, 0.501, 0.369, 0.419, PISTACHIO), W(0.163, 0.114, 0.018, "23 / 10 / 2026", PAPER),
        W(0.7, 0.486, 0.018, "First place", INK), W(0.163, 0.904, 0.018, "Second place", INK),
    ]
}

/// Four portraits with thin paper gutters, edge to edge.
fn four_up() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 1.0, 1.0, PAPER)];
    for (i, x, y, w, h) in grid(0.006, 0.0048, 0.988, 0.9904, 2, 2, (0.008, 0.0064)) {
        v.push(B(x, y, w, h, [GUAVA, SKY, PISTACHIO, BUTTER][i]));
    }
    v
}

/// A centred column: picture, spaced title and a short paragraph, picture, address.
fn brand_story() -> Vec<Part> {
    vec![
        B(0.0, 0.0, 1.0, 1.0, INK), B(0.274, 0.058, 0.452, 0.262, SKY), C(0.5, 0.405, 0.058, 40, "BRAND", PAPER),
        C(0.5, 0.453, 0.058, 40, "STORYTELLING", PAPER), C(0.5, 0.508, 0.024, 10, "PEOPLE TRUST A BRAND THAT SOUNDS LIKE ITSELF.", PAPER),
        C(0.5, 0.533, 0.024, 10, "SHOW UP THE SAME WAY, AGAIN AND AGAIN,", PAPER), C(0.5, 0.558, 0.024, 10, "AND THEY WILL KNOW YOU.", PAPER),
        B(0.274, 0.615, 0.452, 0.262, GUAVA), C(0.5, 0.95, 0.022, 20, "WWW.YOURDOMAIN.COM", PAPER),
    ]
}

/// Three pictures scattered on white with room around them, each numbered, and two small blocks of text.
fn numbered_collection() -> Vec<Part> {
    let small = |x: f32, y: f32, words| W(x, y, 0.022, words, INK);
    vec![
        B(0.0, 0.0, 1.0, 1.0, PAPER), B(0.07, 0.07, 0.25, 0.28, GUAVA), B(0.37, 0.04, 0.17, 0.33, SKY), W(0.1, 0.055, 0.024, "(3)", BRAND_BLOOM),
        small(0.62, 0.09, "SPRING IS THE TIME TO"), small(0.62, 0.11, "REFRESH WHAT PEOPLE"), small(0.62, 0.13, "SEE FIRST."),
        B(0.08, 0.53, 0.38, 0.44, BUTTER), W(0.19, 0.515, 0.024, "(2)", BRAND_BLOOM), B(0.55, 0.42, 0.45, 0.58, COSMIC),
        W(0.73, 0.405, 0.024, "(1)", BRAND_BLOOM), small(0.25, 0.845, "SOFT PINKS AND BLUES"), small(0.25, 0.865, "MAKE A FRESH, CALM"),
        small(0.25, 0.885, "LOOK FOR WEEKENDS."),
    ]
}

/// A planning sheet: three posts side by side, each with its caption underneath.
fn post_planner() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 1.0, 1.0, PAPER), W(0.028, 0.115, 0.055, "social media posts", INK)];
    for (i, x, _, w, _) in grid(0.028, 0.18, 0.944, 0.66, 3, 1, (0.031, 0.0)) {
        v.push(B(x, 0.18, w, 0.66, [INK, SKY, COSMIC][i]));
        match i {
            0 => v.extend([C(x + w / 2.0, 0.24, 0.016, 250, "NEW PROJECTS", PAPER), B(x + 0.06, 0.3, w - 0.12, 0.4, GUAVA), C(x + w / 2.0, 0.8, 0.028, 0, "your brand", PAPER)]),
            1 => v.extend(grid(x + 0.055, 0.32, w - 0.11, 0.38, 2, 2, (0.008, 0.012)).map(|(j, gx, gy, gw, gh)| B(gx, gy, gw, gh, [INK, GUAVA, PISTACHIO, COSMIC][j]))),
            _ => v.extend([B(x + 0.018, 0.205, w - 0.036, 0.61, PAPER), C(x + w / 2.0, 0.285, 0.024, 0, "your brand", INK), B(x + 0.08, 0.36, w - 0.16, 0.38, PISTACHIO)]),
        }
        v.extend([
            B(x, 0.865, w, 0.11, SKY), W(x + 0.008, 0.895, 0.011, "Caption", INK), W(x + 0.008, 0.93, 0.01, ["Design with heart and", "Design tip of the day.", "Every calm space is"][i], INK),
            W(x + 0.008, 0.955, 0.01, ["purpose, every day.", "Do not chase trends.", "a set of decisions."][i], INK),
        ]);
    }
    v
}

/// A rule, a spaced question, three colour capsules with their codes, and two pictures.
fn palette_post() -> Vec<Part> {
    let mut v = vec![
        B(0.0, 0.0, 1.0, 1.0, PAPER), B(0.184, 0.096, 0.632, 0.0016, INK), C(0.5, 0.17, 0.038, 60, "WHAT IS THE MINIMALIST", INK),
        C(0.5, 0.203, 0.038, 60, "AESTHETIC STYLE?", INK),
    ];
    for (i, x, y, w, h) in grid(0.217, 0.265, 0.566, 0.265, 3, 1, (0.018, 0.0)) {
        let dot = w * 0.72;
        v.extend([
            R(x, y, w, h, SKY, 0.5), D(x + (w - dot) / 2.0, y + 0.028, dot, dot * 0.8, [INK, COSMIC, GUAVA][i]),
            C(x + w / 2.0, y + 0.19, 0.026, 0, ["#2d2825", "#7b93e8", "#fea9a4"][i], INK),
        ]);
    }
    v.extend([B(0.184, 0.578, 0.31, 0.265, PISTACHIO), B(0.506, 0.578, 0.31, 0.265, GUAVA), C(0.5, 0.92, 0.022, 200, "YOURDOMAIN.COM", INK)]);
    v
}

/// Two tall pictures side by side with a small spaced name and lines where they meet.
fn split_campaign() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 0.5, 1.0, GUAVA), B(0.5, 0.0, 0.5, 1.0, INK), C(0.56, 0.455, 0.026, 400, "BRUM", PAPER)];
    for (i, line) in ["YOUR BRAND", "SPRING AND SUMMER", "COLLECTION", "IS MADE", "FOR YOU"].into_iter().enumerate() {
        v.push(C(0.56, 0.49 + i as f32 * 0.0165, 0.015, 120, line, PAPER));
    }
    v
}

/// A numbered margin and three wide pictures running off the right edge.
fn film_strip() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 1.0, 1.0, PAPER)];
    for i in 0..3 {
        let top = 0.08 + i as f32 * 0.286;
        v.extend([W(0.1, top + 0.012, 0.018, ["(01)", "(02)", "(03)"][i], INK), B(0.323, top, 0.677, 0.268, [SKY, COSMIC, GUAVA][i])]);
    }
    v
}

/// A picture edge to edge, a heavy name at the foot and the season beside it.
fn wordmark_cover() -> Vec<Part> {
    vec![
        B(0.0, 0.0, 1.0, 1.0, BRAND_BLOOM), B(0.2, 0.08, 0.62, 0.92, GUAVA), W(0.07, 0.07, 0.022, "Spring is the perfect time to refresh", PAPER),
        W(0.07, 0.092, 0.022, "what people see with brighter colours.", PAPER), W(0.06, 0.945, 0.12, "YOURBRAND", PAPER),
        W(0.74, 0.928, 0.02, "SS 2027", PAPER), W(0.74, 0.948, 0.02, "YOURDOMAIN.COM", PAPER),
    ]
}

/// The first set, then the social posts.
pub(crate) fn all() -> impl Iterator<Item = &'static Template> {
    TEMPLATES.iter().chain(posts::POSTS)
}

const TEMPLATES: &[Template] = &[
    Template { name: "Feed preview", category: "Feed and mood boards", page: POST, parts: feed_preview },
    Template { name: "Content plan", category: "Calendars and planning", page: page("297 × 210 mm", 297.0, 210.0, true), parts: content_calendar },
    Template { name: "Weekly calendar", category: "Calendars and planning", page: WIDE, parts: weekly_calendar },
    Template { name: "Post planner", category: "Calendars and planning", page: WIDE, parts: post_planner },
    Template { name: "Feed patterns", category: "Feed and mood boards", page: POST, parts: feed_patterns },
    Template { name: "Mood board", category: "Feed and mood boards", page: POST, parts: moodboard },
    Template { name: "Framed four", category: "Creator posts", page: POST, parts: travel_frame },
    Template { name: "Four portraits", category: "Creator posts", page: POST, parts: four_up },
    Template { name: "Brand story", category: "Branding", page: POST, parts: brand_story },
    Template { name: "Numbered collection", category: "Editorial posts", page: POST, parts: numbered_collection },
    Template { name: "Style palette", category: "Branding", page: POST, parts: palette_post },
    Template { name: "Split campaign", category: "Editorial posts", page: POST, parts: split_campaign },
    Template { name: "Film strip", category: "Editorial posts", page: POST, parts: film_strip },
    Template { name: "Wordmark cover", category: "Editorial posts", page: POST, parts: wordmark_cover },
    Template { name: "Brand board", category: "Branding", page: WIDE, parts: brand_board },
];

fn new_page(app: &mut BrumApp, size: &Size, name: &str) -> Result<(f32, f32), String> {
    let per = if size.millimetres { 72.0 / 25.4 } else { 1.0 };
    let (w, h) = (size.width * per, size.height * per);
    let units = if size.millimetres { "Millimeters" } else { "Pixels" };
    app.run("file.new", json!({ "width": w, "height": h, "units": units, "name": name }))?;
    app.run("app.studio", json!({ "studio": "vector" }))?;
    Ok((w, h))
}

/// An empty document in one of [`SIZES`].
pub(crate) fn blank(app: &mut BrumApp, size: usize) -> Result<(), String> {
    let size = SIZES.get(size).ok_or("unknown size")?;
    new_page(app, size, size.name)?;
    app.ui.home = None;
    Ok(())
}

/// Point type in the Season faces where this machine has them, the default face otherwise. `fraction` picks the face:
/// display sizes take Season Mix.
fn text(app: &mut BrumApp, at: (f32, f32), fraction: f32, size: f32, (tracking, centred): (i32, bool), words: &str, colour: &str) -> Result<(), String> {
    let family = if fraction >= 0.04 { "Season Mix" } else { "Season Sans" };
    app.run("text.create", json!({ "x": at.0, "y": at.1, "size": size, "text": words, "color": colour, "font": family }))?;
    if centred || tracking != 0 {
        app.run("text.setStyle", json!({ "tracking": tracking, "justify": if centred { "center" } else { "left" } }))?;
    }
    Ok(())
}

/// A new document made from `template`, in the Vector studio, or Layout for the letterhead.
pub(crate) fn open(app: &mut BrumApp, template: usize) -> Result<(), String> {
    let t = all().nth(template).ok_or("unknown template")?;
    let (w, h) = new_page(app, &t.page, t.name)?;
    for part in (t.parts)() {
        match part {
            B(x, y, pw, ph, colour) | D(x, y, pw, ph, colour) => {
                let shape = if matches!(part, D(..)) { "shape.ellipse" } else { "shape.rectangle" };
                app.run(shape, json!({ "x": x * w, "y": y * h, "width": pw * w, "height": ph * h }))?;
                app.run("paint.setStroke", json!({ "none": true }))?;
                app.run("paint.setFill", json!({ "color": colour }))?;
            }
            R(x, y, pw, ph, colour, radius) => {
                app.run("shape.rectangle", json!({ "x": x * w, "y": y * h, "width": pw * w, "height": ph * h, "radius": radius * pw * w }))?;
                app.run("paint.setStroke", json!({ "none": true }))?;
                app.run("paint.setFill", json!({ "color": colour }))?;
            }
            W(x, y, size, words, colour) => text(app, (x * w, y * h), size, size * w, (0, false), words, colour)?,
            C(x, y, size, tracking, words, colour) => text(app, (x * w, y * h), size, size * w, (tracking, true), words, colour)?,
        }
    }
    app.run("select.none", json!({})).ok();
    app.ui.home = None;
    Ok(())
}
