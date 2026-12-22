//! Fitting an image to the frame that holds it.

use craft_geom::{Affine, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Scale evenly until the frame is covered; what overflows is clipped.
    Fill,
    /// Scale evenly until the whole image shows inside the frame.
    Fit,
    /// Stretch to the frame's width and height (the picture may distort).
    Stretch,
    /// Natural size (one image pixel is one point), centred; clipped by the frame.
    Center,
    /// Shrink the frame to the shape of the image shown whole at the frame's size.
    FrameToContent,
}

impl Fit {
    pub const ALL: [Fit; 5] = [Fit::Fill, Fit::Fit, Fit::Stretch, Fit::Center, Fit::FrameToContent];

    pub fn id(self) -> &'static str {
        match self {
            Fit::Fill => "fill",
            Fit::Fit => "fit",
            Fit::Stretch => "stretch",
            Fit::Center => "center",
            Fit::FrameToContent => "frameToContent",
        }
    }

    pub fn from_id(s: &str) -> Option<Fit> {
        Fit::ALL.into_iter().find(|f| f.id().eq_ignore_ascii_case(s.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Fit::Fill => "Fill frame",
            Fit::Fit => "Fit to frame",
            Fit::Stretch => "Stretch to frame",
            Fit::Center => "Centre",
            Fit::FrameToContent => "Frame to image",
        }
    }
}

/// Where an image of `w` × `h` pixels goes for `frame`: the matrix from the image's pixels to the page, and
/// the frame to use (only [`Fit::FrameToContent`] changes it).
pub fn place(frame: Rect, w: u32, h: u32, fit: Fit) -> (Affine, Rect) {
    let (iw, ih) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let (fw, fh) = (frame.width().max(1e-6), frame.height().max(1e-6));
    let (cx, cy) = ((frame.x0 + frame.x1) / 2.0, (frame.y0 + frame.y1) / 2.0);
    let centred = |sx: f64, sy: f64| Affine::translate((cx - iw * sx / 2.0, cy - ih * sy / 2.0)) * Affine::scale_non_uniform(sx, sy);
    match fit {
        Fit::Fill => {
            let k = (fw / iw).max(fh / ih);
            (centred(k, k), frame)
        }
        Fit::Fit => {
            let k = (fw / iw).min(fh / ih);
            (centred(k, k), frame)
        }
        Fit::Stretch => (centred(fw / iw, fh / ih), frame),
        Fit::Center => (centred(1.0, 1.0), frame),
        Fit::FrameToContent => {
            let k = (fw / iw).min(fh / ih);
            let (nw, nh) = (iw * k, ih * k);
            let r = Rect::new(cx - nw / 2.0, cy - nh / 2.0, cx + nw / 2.0, cy + nh / 2.0);
            (centred(k, k), r)
        }
    }
}
