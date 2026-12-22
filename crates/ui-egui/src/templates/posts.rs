//! Social posts: twenty for content creators and twenty editorial ones. The flat blocks stand where photos go.

use super::Part::{self, Box as B, Centred as C, Dot as D, Rounded as R, Words as W};
use super::{BRAND_BLOOM as BLOOM, BUTTER, COSMIC, GUAVA, INK, PAPER, PISTACHIO, POST, SKY, STORY, Template, grid};

const CREATOR: &str = "Creator posts";
const EDITORIAL: &str = "Editorial posts";

/// The page filled with `colour`.
fn ground(colour: &'static str) -> Part {
    B(0.0, 0.0, 1.0, 1.0, colour)
}

/// Photo blocks in a grid, coloured in turn.
fn photos(x: f32, y: f32, w: f32, h: f32, columns: usize, rows: usize, gap: f32) -> impl Iterator<Item = Part> {
    let colours = [SKY, GUAVA, PISTACHIO, COSMIC, BUTTER];
    grid(x, y, w, h, columns, rows, (gap, gap * 0.8)).map(move |(i, x, y, w, h)| B(x, y, w, h, colours[i % colours.len()]))
}

/// Lines of text, one under another.
fn lines(x: f32, y: f32, size: f32, colour: &'static str, words: &[&'static str]) -> impl Iterator<Item = Part> {
    words.iter().enumerate().map(move |(i, s)| W(x, y + i as f32 * size * 1.1, size, s, colour))
}

fn middle(x: f32, y: f32, size: f32, colour: &'static str, words: &[&'static str]) -> impl Iterator<Item = Part> {
    words.iter().enumerate().map(move |(i, s)| C(x, y + i as f32 * size * 0.95, size, 0, s, colour))
}

fn day_in_my_life() -> Vec<Part> {
    let mut v = vec![ground(BUTTER), W(0.07, 0.12, 0.13, "A day in", INK), W(0.07, 0.22, 0.13, "my life", INK)];
    v.extend(photos(0.07, 0.27, 0.86, 0.6, 2, 2, 0.025));
    for (x, y, t) in [(0.1, 0.31, "7:00"), (0.55, 0.31, "11:30"), (0.1, 0.615, "15:00"), (0.55, 0.615, "21:00")] {
        v.extend([R(x - 0.012, y - 0.022, 0.13, 0.03, PAPER, 0.3), W(x, y, 0.028, t, INK)]);
    }
    v.push(C(0.5, 0.94, 0.026, 120, "SWIPE FOR THE REST", INK));
    v
}

fn photo_dump_card() -> Vec<Part> {
    let mut v: Vec<Part> = photos(0.0, 0.0, 1.0, 1.0, 2, 2, 0.006).collect();
    v.extend([R(0.2, 0.39, 0.6, 0.21, PAPER, 0.05), C(0.5, 0.47, 0.075, 0, "Monthly", INK), C(0.5, 0.53, 0.075, 0, "photo dump", INK), C(0.5, 0.575, 0.024, 100, "SWIPE", INK)]);
    v
}

fn tips_cover() -> Vec<Part> {
    let mut v = vec![ground(INK), W(0.08, 0.1, 0.028, "Save this one", BUTTER)];
    v.extend(lines(0.08, 0.34, 0.17, PAPER, &["5 things", "I wish", "I knew", "sooner"]));
    v.extend([R(0.62, 0.86, 0.3, 0.07, BUTTER, 0.17), C(0.77, 0.905, 0.032, 0, "Swipe  >", INK)]);
    v
}

fn booking() -> Vec<Part> {
    let mut v = vec![ground(GUAVA), B(0.08, 0.06, 0.84, 0.46, PAPER), C(0.5, 0.61, 0.026, 250, "NOW BOOKING", INK)];
    v.extend(middle(0.5, 0.71, 0.11, INK, &["January", "dates are open"]));
    v.extend([R(0.28, 0.86, 0.44, 0.07, INK, 0.11), C(0.5, 0.905, 0.032, 0, "Link in bio", PAPER)]);
    v
}

fn creator_quote() -> Vec<Part> {
    let mut v = vec![ground(COSMIC), C(0.5, 0.22, 0.3, 0, "\u{201c}", BUTTER)];
    v.extend(middle(0.5, 0.42, 0.085, PAPER, &["Make the thing", "you wanted", "to find."]));
    v.extend([D(0.44, 0.74, 0.12, 0.096, BUTTER), C(0.5, 0.88, 0.028, 80, "@yourhandle", PAPER)]);
    v
}

fn giveaway() -> Vec<Part> {
    let mut v = vec![ground(PISTACHIO), C(0.5, 0.17, 0.2, 0, "Giveaway", INK), B(0.2, 0.22, 0.6, 0.36, PAPER)];
    for (i, t) in ["Follow this account", "Like and save this post", "Tag a friend below"].into_iter().enumerate() {
        let y = 0.66 + i as f32 * 0.085;
        v.extend([D(0.14, y - 0.035, 0.06, 0.048, INK), C(0.17, y - 0.002, 0.028, 0, ["1", "2", "3"][i], PAPER), W(0.23, y, 0.038, t, INK)]);
    }
    v.push(C(0.5, 0.95, 0.024, 100, "ENDS FRIDAY", INK));
    v
}

fn new_video() -> Vec<Part> {
    vec![
        ground(INK), B(0.06, 0.07, 0.88, 0.52, COSMIC), D(0.4, 0.25, 0.2, 0.16, PAPER), C(0.515, 0.352, 0.08, 0, ">", INK),
        W(0.06, 0.72, 0.1, "New video", BUTTER), W(0.06, 0.8, 0.1, "is up", BUTTER), W(0.06, 0.88, 0.032, "How I plan a month of content", PAPER),
        W(0.06, 0.93, 0.026, "12 min watch", PAPER),
    ]
}

fn favourites() -> Vec<Part> {
    let mut v = vec![ground(PAPER), C(0.5, 0.11, 0.09, 0, "This month's", INK), C(0.5, 0.18, 0.09, 0, "favourites", INK)];
    v.extend(photos(0.06, 0.23, 0.88, 0.7, 2, 3, 0.03));
    for (i, x, y, _, h) in grid(0.06, 0.23, 0.88, 0.7, 2, 3, (0.03, 0.024)) {
        v.extend([R(x + 0.02, y + h - 0.045, 0.22, 0.032, PAPER, 0.2), W(x + 0.035, y + h - 0.022, 0.024, ["Notebook", "Lamp", "Coffee", "Playlist", "Jacket", "Book"][i], INK)]);
    }
    v
}

fn ask_me() -> Vec<Part> {
    vec![
        ground(SKY), C(0.5, 0.2, 0.14, 0, "Ask me", INK), C(0.5, 0.3, 0.14, 0, "anything", INK), R(0.1, 0.4, 0.8, 0.3, PAPER, 0.06),
        R(0.1, 0.4, 0.8, 0.09, INK, 0.06), C(0.5, 0.458, 0.034, 0, "Your question", PAPER), C(0.5, 0.6, 0.038, 0, "Type something...", INK),
        C(0.5, 0.82, 0.03, 0, "I answer the best ones on Friday", INK), D(0.44, 0.86, 0.12, 0.096, GUAVA),
    ]
}

fn before_after() -> Vec<Part> {
    vec![
        ground(PAPER), B(0.0, 0.0, 0.497, 0.82, INK), B(0.503, 0.0, 0.497, 0.82, GUAVA), R(0.05, 0.05, 0.22, 0.042, PAPER, 0.1),
        C(0.16, 0.079, 0.03, 0, "Before", INK), R(0.73, 0.05, 0.22, 0.042, PAPER, 0.1), C(0.84, 0.079, 0.03, 0, "After", INK),
        C(0.5, 0.9, 0.07, 0, "Same room, one week", INK), C(0.5, 0.955, 0.028, 0, "Swipe to see how", INK),
    ]
}

fn scrapbook() -> Vec<Part> {
    let mut v = vec![ground(INK)];
    for (x, y, c) in [(0.05, 0.04, SKY), (0.52, 0.09, GUAVA), (0.09, 0.52, PISTACHIO), (0.55, 0.57, COSMIC)] {
        v.extend([R(x, y, 0.42, 0.38, PAPER, 0.03), B(x + 0.025, y + 0.02, 0.37, 0.28, c), W(x + 0.04, y + 0.35, 0.028, "good day", INK)]);
    }
    v.extend([R(0.18, 0.445, 0.64, 0.085, BUTTER, 0.08), C(0.5, 0.505, 0.065, 0, "little moments", INK)]);
    v
}

fn camera_roll() -> Vec<Part> {
    let mut v = vec![ground(PAPER), W(0.04, 0.07, 0.055, "Recents", INK), W(0.74, 0.066, 0.028, "32 items", INK)];
    v.extend(photos(0.0, 0.1, 1.0, 0.9, 3, 4, 0.006));
    v.extend([D(0.86, 0.34, 0.08, 0.064, PAPER), C(0.9, 0.384, 0.04, 0, "\u{2713}", INK)]);
    v
}

fn viewfinder() -> Vec<Part> {
    let mut v = vec![ground(COSMIC)];
    for (x, y) in [(0.33, 0.33), (0.6, 0.33), (0.33, 0.55), (0.6, 0.55)] {
        v.extend([B(x, y, 0.07, 0.004, PAPER), B(x, y, 0.005, 0.055, PAPER)]);
    }
    v.extend([B(0.0, 0.8, 1.0, 0.2, INK), C(0.25, 0.855, 0.026, 100, "VIDEO", PAPER), C(0.5, 0.855, 0.026, 100, "PHOTO", BUTTER), C(0.75, 0.855, 0.026, 100, "SQUARE", PAPER)]);
    v.extend([D(0.43, 0.88, 0.14, 0.112, PAPER), D(0.45, 0.896, 0.1, 0.08, GUAVA), C(0.5, 0.1, 0.07, 0, "outfit check", PAPER)]);
    v
}

fn launch() -> Vec<Part> {
    vec![
        ground(GUAVA), W(0.06, 0.07, 0.026, "NEW LAUNCH", INK), B(0.34, 0.062, 0.32, 0.002, INK), W(0.72, 0.07, 0.026, "NEW LAUNCH", INK),
        C(0.5, 0.24, 0.2, 0, "FRESH", INK), C(0.5, 0.37, 0.2, 0, "DROP", PAPER), D(0.2, 0.42, 0.6, 0.42, PAPER), B(0.36, 0.5, 0.28, 0.3, BUTTER),
        W(0.06, 0.7, 0.09, "$24", INK), W(0.06, 0.74, 0.03, "each", INK), W(0.72, 0.7, 0.03, "Small batch", INK), W(0.72, 0.735, 0.03, "since 2026", INK),
        C(0.5, 0.94, 0.032, 80, "ORDER FROM FRIDAY", INK),
    ]
}

fn little_note() -> Vec<Part> {
    vec![
        ground(PISTACHIO), B(0.34, 0.14, 0.32, 0.5, INK), W(0.55, 0.43, 0.022, "DAILY NOTE", PAPER), W(0.55, 0.52, 0.034, "rest is", PAPER),
        W(0.55, 0.55, 0.034, "part of", PAPER), W(0.55, 0.58, 0.034, "the work", PAPER), W(0.88, 0.3, 0.022, "// 001", INK), W(0.06, 0.95, 0.022, "@yourhandle", INK),
    ]
}

fn polaroid() -> Vec<Part> {
    vec![ground(INK), R(0.14, 0.11, 0.72, 0.74, PAPER, 0.015), B(0.18, 0.14, 0.64, 0.56, SKY), C(0.62, 0.79, 0.11, 0, "love this", INK), C(0.5, 0.94, 0.024, 200, "A KEPT DAY", PAPER)]
}

fn type_and_photos() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.55, 0.06, 0.39, 0.34, INK), B(0.06, 0.58, 0.49, 0.36, GUAVA), B(0.57, 0.58, 0.37, 0.36, COSMIC)];
    v.extend(lines(0.06, 0.1, 0.034, INK, &["slow", "    mornings", "        only"]));
    v.extend(lines(0.56, 0.46, 0.034, INK, &["23.01.26", "slow mornings", "vol. 1"]));
    v
}

fn appointments() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.08, 0.04, 0.84, 0.92, SKY), C(0.5, 0.14, 0.12, 0, "Open slots", INK), C(0.5, 0.2, 0.03, 100, "THIS WEEK", INK)];
    for (i, (day, time)) in [("Tuesday", "10:00  and  15:00"), ("Wednesday", "12:00"), ("Friday", "09:00  and  17:00"), ("Saturday", "11:00")].into_iter().enumerate() {
        let y = 0.27 + i as f32 * 0.14;
        v.extend([R(0.14, y, 0.72, 0.11, PAPER, 0.04), W(0.19, y + 0.045, 0.045, day, INK), W(0.19, y + 0.087, 0.03, time, INK)]);
    }
    v.push(C(0.5, 0.9, 0.03, 0, "Message me to book", INK));
    v
}

fn this_or_that() -> Vec<Part> {
    vec![
        B(0.0, 0.0, 1.0, 0.5, BUTTER), B(0.0, 0.5, 1.0, 0.5, COSMIC), C(0.5, 0.2, 0.15, 0, "Coffee", INK), C(0.5, 0.84, 0.15, 0, "Matcha", PAPER),
        D(0.39, 0.412, 0.22, 0.176, PAPER), C(0.5, 0.522, 0.07, 0, "or", INK), C(0.5, 0.34, 0.03, 0, "comment 1", INK), C(0.5, 0.69, 0.03, 0, "comment 2", PAPER),
    ]
}

fn thank_you() -> Vec<Part> {
    let mut v = vec![ground(BLOOM), C(0.5, 0.3, 0.36, 0, "10K", PAPER), C(0.5, 0.42, 0.09, 0, "thank you", PAPER)];
    v.extend(photos(0.08, 0.52, 0.84, 0.3, 3, 1, 0.025));
    v.extend(middle(0.5, 0.9, 0.032, PAPER, &["For every save, reply and share.", "More is coming."]));
    v
}

fn magazine_cover() -> Vec<Part> {
    let mut v = vec![ground(GUAVA), B(0.2, 0.18, 0.6, 0.82, INK), C(0.5, 0.17, 0.29, 0, "MUSE", PAPER), W(0.06, 0.04, 0.022, "ISSUE 04", INK), W(0.78, 0.04, 0.022, "WINTER 2026", INK)];
    v.extend(lines(0.05, 0.55, 0.045, PAPER, &["The quiet", "studio"]));
    v.extend(lines(0.66, 0.74, 0.045, PAPER, &["Making", "by hand"]));
    v.extend([B(0.05, 0.6, 0.2, 0.002, PAPER), W(0.05, 0.94, 0.028, "Ten people on doing less", PAPER)]);
    v
}

fn front_page() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.05, 0.05, 0.9, 0.003, INK), C(0.5, 0.14, 0.14, 0, "THE DAILY", INK), B(0.05, 0.165, 0.9, 0.003, INK),
        C(0.5, 0.195, 0.022, 150, "VOL. 1   YOUR TOWN   TWO COINS", INK), B(0.05, 0.215, 0.9, 0.001, INK), C(0.5, 0.3, 0.092, 0, "BIG NEWS TODAY", INK), B(0.05, 0.33, 0.9, 0.002, INK),
        B(0.37, 0.36, 0.58, 0.32, COSMIC), R(0.4, 0.72, 0.52, 0.2, PAPER, 0.0), B(0.4, 0.72, 0.52, 0.002, INK), B(0.4, 0.92, 0.52, 0.002, INK)];
    v.extend(lines(0.05, 0.385, 0.036, INK, &["A studio", "opens its", "doors"]));
    v.extend(lines(0.05, 0.53, 0.019, INK, &["After a year of working", "from the kitchen table,", "the team has a room with", "light, two long desks", "and a kettle that works.", "Friends are welcome on", "Fridays from four.", "Bring something to show."]));
    v.extend(middle(0.66, 0.785, 0.038, INK, &["\u{201c}We wanted a place", "that made us", "want to start.\u{201d}"]));
    v
}

fn pull_quote() -> Vec<Part> {
    let mut v = vec![ground(PAPER), W(0.08, 0.16, 0.2, "\u{201c}", BLOOM)];
    v.extend(lines(0.08, 0.26, 0.095, INK, &["Taste is what", "you keep after", "you have tried", "everything."]));
    v.extend([B(0.08, 0.74, 0.16, 0.004, INK), W(0.08, 0.8, 0.032, "Name Surname", INK), W(0.08, 0.84, 0.026, "Art director", INK), D(0.72, 0.75, 0.2, 0.16, SKY)]);
    v
}

fn interview() -> Vec<Part> {
    let mut v = vec![ground(SKY), B(0.0, 0.0, 1.0, 0.58, INK), W(0.06, 0.68, 0.09, "In conversation", INK)];
    v.extend(lines(0.06, 0.75, 0.03, INK, &["On slow work,", "good tools and", "saying no."]));
    v.extend(lines(0.52, 0.75, 0.022, INK, &["Q  Where do ideas start?", "A  On the walk in, mostly.", "Q  And where do they end?", "A  When the client smiles", "    before reading a word."]));
    v
}

fn contents() -> Vec<Part> {
    let mut v = vec![ground(PAPER), W(0.06, 0.14, 0.14, "Inside", INK), B(0.06, 0.18, 0.88, 0.004, INK), B(0.55, 0.22, 0.39, 0.7, PISTACHIO)];
    for (i, (page, a, b)) in [("04", "A room of one's", "own colour"), ("12", "Notes from", "the archive"), ("20", "Five desks,", "five habits"), ("28", "The last word", "on margins")].into_iter().enumerate() {
        let y = 0.27 + i as f32 * 0.17;
        v.extend([W(0.06, y, 0.07, page, BLOOM), W(0.2, y - 0.022, 0.036, a, INK), W(0.2, y + 0.01, 0.036, b, INK), B(0.06, y + 0.06, 0.43, 0.001, INK)]);
    }
    v
}

fn photo_essay() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.0, 0.0, 0.66, 0.62, COSMIC), B(0.68, 0.0, 0.32, 0.3, GUAVA), B(0.68, 0.32, 0.32, 0.3, INK), B(0.0, 0.635, 0.4, 0.365, PISTACHIO)];
    v.extend(lines(0.46, 0.72, 0.085, INK, &["Winter", "light"]));
    v.extend(lines(0.46, 0.85, 0.024, INK, &["Six frames taken between", "three and four in the", "afternoon, when the walls", "turn warm."]));
    v
}

fn numbered_list() -> Vec<Part> {
    let mut v = vec![ground(BUTTER), W(0.07, 0.1, 0.075, "What we are reading", INK), B(0.07, 0.13, 0.86, 0.003, INK)];
    for (i, t) in ["A history of blue", "The open studio", "Letters on craft", "Paper and patience"].into_iter().enumerate() {
        let y = 0.18 + i as f32 * 0.195;
        v.extend([W(0.07, y + 0.11, 0.17, ["1", "2", "3", "4"][i], INK), B(0.24, y, 0.2, 0.16, [COSMIC, GUAVA, INK, PISTACHIO][i]), W(0.49, y + 0.06, 0.042, t, INK), W(0.49, y + 0.1, 0.024, "Why it stayed with us", INK)]);
    }
    v
}

fn column_spread() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.06, 0.05, 0.88, 0.4, GUAVA), W(0.06, 0.55, 0.11, "On margins", INK), W(0.06, 0.6, 0.03, "Why empty space is not waste", INK), B(0.06, 0.63, 0.88, 0.002, INK)];
    for x in [0.06, 0.365, 0.67] {
        v.extend(lines(x, 0.67, 0.0185, INK, &["Room around a thing", "tells the reader it is", "worth looking at. A", "crowded page asks to", "be skimmed, and it", "usually is. Leave the", "gap. Then leave a", "little more than feels", "safe, and read it", "again tomorrow with", "fresh eyes."]));
    }
    v.push(W(0.88, 0.97, 0.022, "p. 12", INK));
    v
}

fn big_word() -> Vec<Part> {
    let mut v = vec![ground(INK), B(0.3, 0.1, 0.4, 0.62, SKY), C(0.5, 0.57, 0.34, 0, "FORM", PAPER)];
    v.extend(middle(0.5, 0.83, 0.03, PAPER, &["An issue about shape,", "weight and the things", "we decide to leave out."]));
    v.extend([W(0.06, 0.05, 0.022, "NO. 07", PAPER), W(0.83, 0.05, 0.022, "2026", PAPER)]);
    v
}

fn split_cover() -> Vec<Part> {
    let mut v = vec![B(0.0, 0.0, 1.0, 0.5, GUAVA), B(0.0, 0.5, 1.0, 0.5, BLOOM), B(0.44, 0.47, 0.12, 0.05, INK)];
    v.extend(middle(0.5, 0.11, 0.09, INK, &["Two ways", "to see red"]));
    v.extend([C(0.5, 0.9, 0.028, 200, "THE COLOUR ISSUE", PAPER), C(0.5, 0.945, 0.022, 100, "YOURDOMAIN.COM", PAPER)]);
    v
}

fn framed_pair() -> Vec<Part> {
    vec![
        ground(INK), B(0.07, 0.07, 0.4, 0.42, PAPER), B(0.085, 0.082, 0.37, 0.396, GUAVA), B(0.34, 0.16, 0.59, 0.62, COSMIC), B(0.07, 0.54, 0.4, 0.39, PAPER), B(0.085, 0.552, 0.37, 0.366, SKY),
        W(0.52, 0.11, 0.024, "STUDIO CO", PAPER), W(0.86, 0.11, 0.024, "005", PAPER), W(0.52, 0.9, 0.024, "COLLECTION", PAPER), W(0.83, 0.9, 0.024, "2026", PAPER),
    ]
}

fn mood_quad() -> Vec<Part> {
    let mut v: Vec<Part> = photos(0.0, 0.0, 1.0, 1.0, 2, 2, 0.004).collect();
    v.extend([B(0.34, 0.455, 0.32, 0.09, PAPER), C(0.5, 0.505, 0.04, 0, "Material", INK), C(0.5, 0.532, 0.02, 200, "STUDY 02", INK)]);
    v
}

fn recipe() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.0, 0.0, 1.0, 0.46, PISTACHIO), D(0.28, 0.07, 0.44, 0.352, PAPER), W(0.07, 0.56, 0.09, "Sunday toast", INK), W(0.07, 0.61, 0.028, "Ten minutes, serves two", INK), B(0.07, 0.64, 0.86, 0.002, INK)];
    v.extend(lines(0.07, 0.69, 0.026, INK, &["2 thick slices of bread", "1 ripe peach", "Soft cheese", "Honey and black pepper"]));
    v.extend(lines(0.55, 0.69, 0.026, INK, &["Toast until deep gold.", "Spread the cheese while", "warm, fan the fruit over,", "finish with honey."]));
    v
}

fn place_guide() -> Vec<Part> {
    let mut v = vec![ground(COSMIC), C(0.5, 0.1, 0.028, 250, "A SHORT GUIDE TO", PAPER), C(0.5, 0.2, 0.15, 0, "Old Town", PAPER)];
    v.extend(photos(0.06, 0.25, 0.88, 0.46, 3, 1, 0.02));
    for (i, (a, b)) in [("Coffee", "Corner Bar"), ("Lunch", "The Long Table"), ("Books", "Page & Co")].into_iter().enumerate() {
        let x = 0.2 + i as f32 * 0.3;
        v.extend([C(x, 0.78, 0.036, 0, a, BUTTER), C(x, 0.815, 0.024, 0, b, PAPER)]);
    }
    v.extend([B(0.06, 0.86, 0.88, 0.002, PAPER), C(0.5, 0.92, 0.026, 0, "Save it for your next free day", PAPER)]);
    v
}

fn obituary_of_trends() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.04, 0.032, 0.92, 0.936, INK), B(0.048, 0.039, 0.904, 0.922, PAPER)];
    v.extend(middle(0.5, 0.17, 0.11, INK, &["In and out", "for 2027"]));
    v.extend([B(0.499, 0.33, 0.002, 0.55, INK), C(0.27, 0.36, 0.06, 0, "In", INK), C(0.73, 0.36, 0.06, 0, "Out", BLOOM)]);
    for (i, (a, b)) in [("Real texture", "Flat gloss"), ("Long captions", "Forty tags"), ("Own photos", "Stock smiles"), ("Fewer posts", "Daily panic"), ("Serif titles", "All one size")].into_iter().enumerate() {
        let y = 0.45 + i as f32 * 0.09;
        v.extend([C(0.27, y, 0.036, 0, a, INK), C(0.73, y, 0.036, 0, b, INK)]);
    }
    v
}

fn caption_cover() -> Vec<Part> {
    let mut v = vec![ground(PISTACHIO), B(0.0, 0.0, 1.0, 0.78, INK)];
    v.extend(lines(0.06, 0.85, 0.06, INK, &["The people who", "still draw first"]));
    v.extend([W(0.06, 0.96, 0.022, "Story by Name Surname", INK), W(0.86, 0.96, 0.022, "p. 03", INK)]);
    v
}

fn timeline() -> Vec<Part> {
    let mut v = vec![ground(SKY), W(0.08, 0.12, 0.09, "How it was made", INK), B(0.2, 0.19, 0.004, 0.73, INK)];
    for (i, (when, what)) in [("Mon", "Listen to the client"), ("Tue", "Collect and pin"), ("Wed", "Sketch on paper"), ("Thu", "Build two routes"), ("Fri", "Choose one")].into_iter().enumerate() {
        let y = 0.24 + i as f32 * 0.15;
        v.extend([D(0.18, y - 0.018, 0.044, 0.035, INK), W(0.06, y + 0.008, 0.032, when, INK), W(0.27, y + 0.008, 0.042, what, INK), B(0.27, y + 0.035, 0.36, 0.07, PAPER)]);
    }
    v
}

fn index_card() -> Vec<Part> {
    let mut v = vec![ground(GUAVA), R(0.08, 0.2, 0.84, 0.64, PAPER, 0.03), B(0.08, 0.3, 0.84, 0.002, BLOOM), W(0.13, 0.275, 0.05, "Word of the week", INK), W(0.13, 0.42, 0.13, "patina", INK), W(0.13, 0.47, 0.03, "noun", INK)];
    v.extend(lines(0.13, 0.55, 0.036, INK, &["The soft change a surface", "earns by being used.", "Proof that something", "was loved, not stored."]));
    v.push(C(0.5, 0.92, 0.026, 200, "COLLECT MORE ON FRIDAYS", INK));
    v
}

fn profile() -> Vec<Part> {
    let mut v = vec![ground(PAPER), B(0.0, 0.0, 0.42, 1.0, COSMIC), W(0.48, 0.12, 0.024, "MEET THE MAKER", INK)];
    v.extend(lines(0.48, 0.21, 0.085, INK, &["Name", "Surname"]));
    v.extend(lines(0.48, 0.42, 0.026, INK, &["Ceramicist. Works from", "a shed with one window", "and a very old radio.", "Makes cups that are", "a little too good to use."]));
    v.extend([B(0.48, 0.62, 0.46, 0.3, BUTTER), B(0.33, 0.7, 0.2, 0.16, INK)]);
    v
}

const fn post(name: &'static str, category: &'static str, parts: fn() -> Vec<Part>) -> Template {
    Template { name, category, page: POST, parts }
}

const fn story(name: &'static str, parts: fn() -> Vec<Part>) -> Template {
    Template { name, category: CREATOR, page: STORY, parts }
}

pub(super) const POSTS: &[Template] = &[
    post("Day in my life", CREATOR, day_in_my_life), post("Photo dump card", CREATOR, photo_dump_card), post("Tips carousel cover", CREATOR, tips_cover),
    post("Booking announcement", CREATOR, booking), post("Creator quote", CREATOR, creator_quote), post("Giveaway", CREATOR, giveaway), post("New video", CREATOR, new_video),
    post("Favourites", CREATOR, favourites), story("Ask me anything", ask_me), post("Before and after", CREATOR, before_after), post("Scrapbook", CREATOR, scrapbook),
    post("Camera roll", CREATOR, camera_roll), story("Viewfinder", viewfinder), post("Product drop", CREATOR, launch), post("Daily note", CREATOR, little_note),
    post("Polaroid", CREATOR, polaroid), post("Type and photos", CREATOR, type_and_photos), story("Open slots", appointments), post("This or that", CREATOR, this_or_that),
    post("Follower thank you", CREATOR, thank_you),
    post("Magazine cover", EDITORIAL, magazine_cover), post("Front page", EDITORIAL, front_page), post("Pull quote", EDITORIAL, pull_quote), post("Interview", EDITORIAL, interview),
    post("Contents page", EDITORIAL, contents), post("Photo essay", EDITORIAL, photo_essay), post("Reading list", EDITORIAL, numbered_list), post("Three columns", EDITORIAL, column_spread),
    post("Big word cover", EDITORIAL, big_word), post("Split cover", EDITORIAL, split_cover), post("Framed collection", EDITORIAL, framed_pair), post("Material study", EDITORIAL, mood_quad),
    post("Recipe page", EDITORIAL, recipe), post("Place guide", EDITORIAL, place_guide), post("In and out", EDITORIAL, obituary_of_trends), post("Story cover", EDITORIAL, caption_cover),
    post("Process timeline", EDITORIAL, timeline), post("Word of the week", EDITORIAL, index_card), post("Maker profile", EDITORIAL, profile),
];
