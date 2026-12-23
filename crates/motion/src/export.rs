//! Silent export: the animation as an animated GIF or an H.264 MP4 without a sound track.

use std::collections::BTreeSet;
use std::fmt;
use std::io::Cursor;

use brum_doc::Document;
use brum_render::Renderer;
use craft_media::isobmff::{AvcConfig, Brand, Mp4Writer, SampleEntry, TrackConfig, WriteSample, WriterOptions};
use craft_video::h264::{Encoder, EncoderConfig, PacketFormat, RateControl, YuvFrame};

use crate::{Frame, frame_at, frame_count, frame_time, layout, unsupported};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Gif,
    Mp4,
    WebP,
    /// One PNG for each frame, in a ZIP.
    PngSequence,
}

impl ExportFormat {
    pub fn id(self) -> &'static str {
        match self {
            ExportFormat::Gif => "gif",
            ExportFormat::Mp4 => "mp4",
            ExportFormat::WebP => "webp",
            ExportFormat::PngSequence => "png",
        }
    }
    pub fn from_id(id: &str) -> Option<ExportFormat> {
        [ExportFormat::Gif, ExportFormat::Mp4, ExportFormat::WebP, ExportFormat::PngSequence].into_iter().find(|f| f.id().eq_ignore_ascii_case(id.trim()))
    }
    /// The file extension the export is saved with.
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::PngSequence => "zip",
            other => other.id(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub format: ExportFormat,
    /// Output width in pixels; the height follows the first page's shape. `None`: 720 for a GIF,
    /// 1080 for an MP4 (never wider than 1920).
    pub width: Option<u32>,
    /// Frames per second; `None`: 25 for a GIF (its delays are in hundredths of a second), the
    /// animation's own rate for an MP4.
    pub fps: Option<u32>,
}

pub struct ExportReport {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub seconds: f64,
    /// What did not come out as drawn, in plain words.
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum ExportError {
    NoPages,
    Cancelled,
    Encode(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::NoPages => f.write_str("the document has no page to animate"),
            ExportError::Cancelled => f.write_str("the export was cancelled"),
            ExportError::Encode(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ExportError {}

fn even(v: u32) -> u32 {
    (v.max(2) + 1) & !1
}

/// The frame size: `width` wide (even), as tall as the first page's shape asks (even).
pub fn export_size(doc: &Document, width: u32) -> (u32, u32) {
    let w = even(width.clamp(2, 1920));
    let h = doc.artboards.first().map_or(w, |a| {
        let (rw, rh) = (a.rect.width().max(1e-6), a.rect.height().max(1e-6));
        (f64::from(w) * rh / rw).round().clamp(2.0, 4320.0) as u32
    });
    (w, even(h))
}

/// Warnings for what the animation holds that this build does not play.
pub fn warnings(doc: &Document) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for anim in doc.motion.anims.values() {
        for u in &anim.uses {
            if let Some(why) = unsupported(u.effect)
                && seen.insert(u.effect.id())
            {
                out.push(why.to_string());
            }
        }
    }
    out
}

enum Sink {
    Gif { out: craft_gif::write::AnimationWriter<Vec<u8>>, delay: u16 },
    Webp { frames: Vec<Vec<u8>>, delay_ms: u32 },
    Zip { out: craft_zip::Writer<Cursor<Vec<u8>>> },
    Mp4 { enc: Box<Encoder>, mp4: Box<Mp4Writer<Cursor<Vec<u8>>>>, track: usize },
}

/// An export that runs a few frames at a time, so a window can show progress and stop it.
pub struct ExportJob {
    doc: Document,
    lay: crate::Layout,
    r: Renderer,
    sink: Option<Sink>,
    w: u32,
    h: u32,
    fps: u32,
    total: u32,
    next: u32,
    warns: Vec<String>,
    /// The mixed stereo track of an MP4.
    audio: Option<[Vec<f32>; 2]>,
}

fn enc_err(e: impl fmt::Display) -> ExportError {
    ExportError::Encode(e.to_string())
}

impl ExportJob {
    /// Starts an export of `doc`; nothing is drawn until [`ExportJob::step`].
    pub fn new(doc: &Document, opts: ExportOptions) -> Result<ExportJob, ExportError> {
        if doc.artboards.is_empty() {
            return Err(ExportError::NoPages);
        }
        let lay = layout(doc);
        let (w, h) = export_size(doc, opts.width.unwrap_or(if matches!(opts.format, ExportFormat::Gif | ExportFormat::WebP) { 720 } else { 1080 }));
        let fps = opts.fps.unwrap_or(if matches!(opts.format, ExportFormat::Gif | ExportFormat::WebP) { 25 } else { doc.motion.fps }).clamp(1, 60);
        let total = frame_count(lay.total, fps);
        let mut warns = warnings(doc);
        let sink = match opts.format {
            ExportFormat::Gif => {
                let out = craft_gif::write::AnimationWriter::new(Vec::new(), w, h, craft_gif::write::Options::default()).map_err(enc_err)?;
                let delay = (100.0 / f64::from(fps)).round().max(1.0) as u16;
                if 100 % fps != 0 {
                    warns.push(format!("GIF delays are whole hundredths of a second: {fps} frames per second plays at {:.1}", 100.0 / f64::from(delay)));
                }
                Sink::Gif { out, delay }
            }
            ExportFormat::WebP => Sink::Webp { frames: Vec::new(), delay_ms: (1000.0 / f64::from(fps)).round().max(1.0) as u32 },
            ExportFormat::PngSequence => Sink::Zip { out: craft_zip::Writer::new() },
            ExportFormat::Mp4 => {
                let mut cfg = EncoderConfig::new(w, h, fps, 1);
                cfg.bframes = 0;
                cfg.keyint = fps * 2;
                cfg.rate = RateControl::Crf(20.0);
                cfg.format = PacketFormat::LengthPrefixed;
                cfg.threads = if cfg!(target_arch = "wasm32") { 1 } else { 0 };
                let enc = Encoder::new(cfg).map_err(|e| ExportError::Encode(format!("MP4 (H.264) could not start in this build: {e}")))?;
                let (sps, pps) = enc.sps_pps();
                let entry = SampleEntry::avc(AvcConfig::new(vec![sps], vec![pps], 4), w as u16, h as u16);
                let mut mp4 = Mp4Writer::new(Cursor::new(Vec::new()), WriterOptions::new(Brand::Mp4)).map_err(enc_err)?;
                let track = mp4.add_track(TrackConfig::new(entry, fps)).map_err(enc_err)?;
                Sink::Mp4 { enc: Box::new(enc), mp4: Box::new(mp4), track }
            }
        };
        let mut audio = None;
        if !doc.motion.sounds.is_empty() {
            if opts.format == ExportFormat::Mp4 {
                audio = Some(crate::sound::mix(&doc.motion.sounds, lay.total.seconds(), &sound_bytes).map_err(ExportError::Encode)?);
            } else {
                warns.push("Sound is only in the MP4: this file has none.".to_string());
            }
        }
        Ok(ExportJob { doc: doc.clone(), lay, r: Renderer::new(), sink: Some(sink), w, h, fps, total, next: 0, warns, audio })
    }

    /// Frames done and frames in all.
    pub fn progress(&self) -> (u32, u32) {
        (self.next, self.total)
    }

    /// Draws and encodes up to `frames` more frames. `Ok(Some(report))` when the file is complete.
    pub fn step(&mut self, frames: u32) -> Result<Option<ExportReport>, ExportError> {
        let (w, h, fps) = (self.w, self.h, self.fps);
        for _ in 0..frames.max(1) {
            if self.next >= self.total {
                break;
            }
            let f: Frame = frame_at(&mut self.r, &self.doc, &self.lay, frame_time(self.next, fps), w, h);
            match self.sink.as_mut() {
                Some(Sink::Gif { out, delay }) => out.write_frame(craft_gif::write::RgbaFrame { pixels: &f.rgba, delay_cs: *delay }).map_err(enc_err)?,
                Some(Sink::Webp { frames, .. }) => frames.push(f.rgba.clone()),
                Some(Sink::Zip { out }) => {
                    let img = craft_image_codecs::Image::from_raw(f.width, f.height, craft_image_codecs::ChannelLayout::Rgba, craft_image_codecs::SampleType::U8, f.rgba.clone()).map_err(enc_err)?;
                    let png = craft_image_codecs::encode(&img, craft_image_codecs::Format::Png, &craft_image_codecs::EncodeOptions::default()).map_err(enc_err)?;
                    out.add(&format!("frame-{:05}.png", self.next + 1), &png, craft_zip::Compression::Stored).map_err(enc_err)?;
                }
                Some(Sink::Mp4 { enc, mp4, track }) => {
                    let (y, u, v) = i420(&f);
                    let yuv = YuvFrame { y: &y, u: &u, v: &v, y_stride: w as usize, uv_stride: (w / 2) as usize };
                    let packets = enc.encode(&yuv, i64::from(self.next)).map_err(enc_err)?;
                    put(mp4, *track, packets)?;
                }
                None => return Err(ExportError::Cancelled),
            }
            self.next += 1;
        }
        if self.next < self.total {
            return Ok(None);
        }
        let bytes = match self.sink.take() {
            Some(Sink::Gif { out, .. }) => out.finish().map_err(enc_err)?,
            Some(Sink::Webp { frames, delay_ms }) => {
                let list: Vec<(&[u8], u32)> = frames.iter().map(|f| (f.as_slice(), delay_ms)).collect();
                craft_webp::anim::lossy_animation(w, h, &list, 80, &craft_webp::anim::AnimOptions::default()).map_err(enc_err)?
            }
            Some(Sink::Zip { out }) => out.finish().map_err(enc_err)?,
            Some(Sink::Mp4 { mut enc, mut mp4, track }) => {
                put(&mut mp4, track, enc.flush())?;
                if let Some(audio) = self.audio.take() {
                    put_audio(&mut mp4, &audio)?;
                }
                mp4.finish_faststart().map_err(enc_err)?.into_inner()
            }
            None => return Err(ExportError::Cancelled),
        };
        Ok(Some(ExportReport { bytes, width: w, height: h, fps, frames: self.total, seconds: self.lay.total.seconds(), warnings: std::mem::take(&mut self.warns) }))
    }
}

/// The bytes of a sound's file.
fn sound_bytes(s: &brum_doc::motion::Sound) -> Option<Vec<u8>> {
    brum_envelope::base64::decode(&s.data)
}

/// Adds the mixed track as AAC.
fn put_audio(mp4: &mut Mp4Writer<Cursor<Vec<u8>>>, audio: &[Vec<f32>; 2]) -> Result<(), ExportError> {
    let rate = crate::sound::RATE;
    let mut enc = craft_audio::aac::Encoder::new(craft_audio::aac::EncoderConfig::cbr(rate, 2, 128_000)).map_err(enc_err)?;
    let entry = SampleEntry::aac(enc.audio_specific_config(), 2, rate);
    let mut config = TrackConfig::new(entry, rate);
    config.media_start = Some(i64::from(enc.priming_samples()));
    let track = mp4.add_track(config).map_err(enc_err)?;
    let mut units = enc.encode(&[&audio[0], &audio[1]]);
    units.extend(enc.flush());
    for unit in units {
        let sample = WriteSample { data: &unit, duration: 1024, composition_offset: 0, is_sync: true };
        mp4.write_sample(track, sample).map_err(enc_err)?;
    }
    Ok(())
}

fn put(mp4: &mut Mp4Writer<Cursor<Vec<u8>>>, track: usize, packets: Vec<craft_video::h264::Packet>) -> Result<(), ExportError> {
    for p in packets {
        let sample = WriteSample { data: &p.data, duration: 1, composition_offset: (p.pts - p.dts) as i32, is_sync: p.keyframe };
        mp4.write_sample(track, sample).map_err(enc_err)?;
    }
    Ok(())
}

/// Renders every frame and encodes it in one go. `progress(done, total)` is told after each frame
/// and returns false to stop. An MP4 carries the document's sounds.
pub fn export(doc: &Document, opts: ExportOptions, progress: &mut dyn FnMut(u32, u32) -> bool) -> Result<ExportReport, ExportError> {
    let mut job = ExportJob::new(doc, opts)?;
    loop {
        if let Some(rep) = job.step(1)? {
            return Ok(rep);
        }
        let (done, total) = job.progress();
        if !progress(done, total) {
            return Err(ExportError::Cancelled);
        }
    }
}

/// 4:2:0 planes of a frame, BT.709 limited range (what the encoder signals).
fn i420(f: &Frame) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (w, h) = (f.width as usize, f.height as usize);
    let mut y = vec![0u8; w * h];
    let mut u = vec![0u8; (w / 2) * (h / 2)];
    let mut v = vec![0u8; (w / 2) * (h / 2)];
    let px = |x: usize, yy: usize| {
        let i = (yy * w + x) * 4;
        (f32::from(f.rgba[i]), f32::from(f.rgba[i + 1]), f32::from(f.rgba[i + 2]))
    };
    for yy in 0..h {
        for x in 0..w {
            let (r, g, b) = px(x, yy);
            y[yy * w + x] = (16.0 + 0.1826 * r + 0.6142 * g + 0.0620 * b).round().clamp(0.0, 255.0) as u8;
        }
    }
    for cy in 0..h / 2 {
        for cx in 0..w / 2 {
            let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (pr, pg, pb) = px(cx * 2 + dx, cy * 2 + dy);
                r += pr;
                g += pg;
                b += pb;
            }
            let (r, g, b) = (r / 4.0, g / 4.0, b / 4.0);
            u[cy * (w / 2) + cx] = (128.0 - 0.1006 * r - 0.3386 * g + 0.4392 * b).round().clamp(0.0, 255.0) as u8;
            v[cy * (w / 2) + cx] = (128.0 + 0.4392 * r - 0.3989 * g - 0.0403 * b).round().clamp(0.0, 255.0) as u8;
        }
    }
    (y, u, v)
}
