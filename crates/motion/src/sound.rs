//! The animation's sound: decoding the files and mixing them into one stereo track, for the MP4 and for playing
//! along with the timeline.

use brum_doc::motion::Sound;
use craft_audio::{AudioBuffer, DecodeOptions};

/// The rate of the mixed track.
pub const RATE: u32 = 48_000;
/// The longest a sound file may be, in decoded samples over all channels (twenty minutes of stereo).
const MAX_SAMPLES: u64 = 2 * RATE as u64 * 1200;

/// Decodes an audio file (WAV, MP3, M4A, AAC or Ogg).
pub fn decode(bytes: &[u8], name: &str) -> Result<AudioBuffer, String> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let options = DecodeOptions::default().with_max_samples(MAX_SAMPLES);
    let (_, buffer) = craft_audio::decode_with(bytes, ext.as_deref(), &options).map_err(|e| format!("couldn't read {name}: {e}"))?;
    if buffer.sample_rate == 0 || buffer.channels.first().is_none_or(Vec::is_empty) {
        return Err(format!("{name} holds no sound"));
    }
    Ok(buffer)
}

/// Every sound of the animation in one stereo track `seconds` long; `bytes` gives a sound's file.
pub fn mix(sounds: &[Sound], seconds: f64, bytes: &dyn Fn(&Sound) -> Option<Vec<u8>>) -> Result<[Vec<f32>; 2], String> {
    let total = (seconds.clamp(0.0, 3600.0) * f64::from(RATE)).round() as usize;
    let mut out = [vec![0.0f32; total], vec![0.0f32; total]];
    for s in sounds {
        let data = bytes(s).ok_or_else(|| format!("{} is damaged", s.name))?;
        let buffer = decode(&data, &s.name)?;
        let rate = f64::from(buffer.sample_rate);
        let played = s.played();
        let first = (s.start.max(0.0) * f64::from(RATE)).round() as usize;
        let count = (played * f64::from(RATE)).round() as usize;
        for (side, track) in out.iter_mut().enumerate() {
            let Some(channel) = buffer.channels.get(side).or_else(|| buffer.channels.first()) else { continue };
            for (i, sample) in track.iter_mut().skip(first).take(count).enumerate() {
                let t = i as f64 / f64::from(RATE);
                // Linear resampling from the file's rate.
                let at = (s.trim_start + t) * rate;
                let j = at.floor() as usize;
                let Some(a) = channel.get(j) else { break };
                let b = channel.get(j + 1).unwrap_or(a);
                let v = a + (b - a) * (at - j as f64) as f32;
                let fade_in = if s.fade_in > 0.0 { (t / s.fade_in).min(1.0) } else { 1.0 };
                let fade_out = if s.fade_out > 0.0 { ((played - t) / s.fade_out).clamp(0.0, 1.0) } else { 1.0 };
                *sample += v * (s.volume * fade_in * fade_out) as f32;
            }
        }
    }
    for track in &mut out {
        for v in track.iter_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
    }
    Ok(out)
}
