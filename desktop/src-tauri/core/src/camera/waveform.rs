//! The clip preview's waveform: the peaks of a saved clip's audio, read in
//! Rust (symphonia) so the window never has to decode a 4K file to draw it.

use std::path::Path;

use serde::Serialize;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// How many bars the preview draws; enough for a 760 px wide dialog.
pub const BARS: usize = 600;
/// Peaks are first kept per 10 ms, then folded into `BARS`.
const STEPS_PER_SECOND: u32 = 100;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Waveform {
    /// Length of the audio, in seconds.
    pub duration: f64,
    /// `BARS` peaks (fewer for a very short clip), each 0.0 to 1.0.
    pub peaks: Vec<f32>,
}

/// The waveform of `clip`'s first audio track. An error when the clip has no
/// audio or its audio isn't AAC or PCM; the preview then shows no waveform.
pub fn of(clip: &Path) -> Result<Waveform, String> {
    let file = std::fs::File::open(clip).map_err(|e| format!("Couldn't open {}: {e}", clip.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = clip.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let no_audio = || "This clip has no sound Offload can read.".to_string();
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| no_audio())?;
    let track = format.default_track(TrackType::Audio).ok_or_else(no_audio)?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(no_audio)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| no_audio())?;

    let mut steps: Vec<f32> = Vec::new();
    let (mut peak, mut in_step, mut frames, mut rate) = (0f32, 0u64, 0u64, 0u32);
    let mut samples: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(_)) => break,
            Err(_) => break,
        };
        if packet.track_id != id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        rate = buf.spec().rate();
        let channels = buf.spec().channels().count().max(1);
        let step = u64::from((rate / STEPS_PER_SECOND).max(1));
        buf.copy_to_vec_interleaved(&mut samples);
        for frame in samples.chunks(channels) {
            peak = frame.iter().fold(peak, |m, s| m.max(s.abs()));
            in_step += 1;
            if in_step == step {
                steps.push(peak);
                (peak, in_step) = (0.0, 0);
            }
        }
        frames += (samples.len() / channels) as u64;
    }
    if in_step > 0 {
        steps.push(peak);
    }
    if frames == 0 || rate == 0 {
        return Err(no_audio());
    }
    Ok(Waveform { duration: frames as f64 / f64::from(rate), peaks: fold(&steps, BARS) })
}

/// Fold `steps` into at most `bars` peaks, scaled so the loudest is 1.0.
fn fold(steps: &[f32], bars: usize) -> Vec<f32> {
    let per = steps.len().div_ceil(bars).max(1);
    let peaks: Vec<f32> = steps.chunks(per).map(|c| c.iter().copied().fold(0.0, f32::max)).collect();
    let loudest = peaks.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return peaks;
    }
    peaks.into_iter().map(|p| (p / loudest).min(1.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures").join(name)
    }

    #[test]
    fn a_quiet_second_then_a_tone_reads_as_flat_then_loud() {
        let w = of(&fixture("audio/quiet-then-tone.mp4")).unwrap();
        assert!((w.duration - 2.0).abs() < 0.1, "duration {}", w.duration);
        assert!(w.peaks.len() <= BARS && w.peaks.len() > 100, "{} bars", w.peaks.len());
        let half = w.peaks.len() / 2;
        let quiet = w.peaks[..half - 10].iter().copied().fold(0.0, f32::max);
        let loud = w.peaks[half + 10..].iter().copied().fold(1.0, f32::min);
        assert!(quiet < 0.05, "first second should be silent, got {quiet}");
        assert!(loud > 0.5, "second second should be loud, got {loud}");
    }

    #[test]
    fn a_clip_with_no_sound_says_so() {
        let e = of(&fixture("clips/tiny.mov")).unwrap_err();
        assert!(e.contains("no sound"), "{e}");
    }

    #[test]
    fn folding_keeps_the_loudest_in_each_bar_and_scales_to_one() {
        assert_eq!(fold(&[0.1, 0.5, 0.2, 0.25], 2), vec![1.0, 0.5]);
        assert_eq!(fold(&[0.0, 0.0], 4), vec![0.0, 0.0]);
    }
}
