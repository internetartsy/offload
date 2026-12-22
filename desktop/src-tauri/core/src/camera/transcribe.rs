//! Speech to text for a clip, saved as a .srt subtitle file beside it.
//!
//! The sound is decoded with symphonia (the same reader the waveform uses),
//! mixed to mono and resampled to the 16 kHz that Whisper expects. The
//! speech model is a ggml Whisper file the person picks on their own
//! computer; Offload never downloads one. Running the model needs the
//! `transcribe` cargo feature, which builds whisper.cpp (cmake and a C
//! compiler). Without it, everything here but [`run`] still works.
//!
//! Only ever creates a new file: an existing .srt is never replaced.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// The sample rate Whisper reads.
pub const RATE: u32 = 16_000;
/// Clips longer than this are refused, so one mistake can't tie the
/// computer up for hours.
pub const LONGEST_SECONDS: f64 = 2.0 * 60.0 * 60.0;

/// One line of speech, in milliseconds from the start of the clip.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// What a transcription made.
#[derive(Debug, Serialize)]
pub struct Transcript {
    pub srt: PathBuf,
    pub lines: Vec<Line>,
}

/// The .srt path for a clip: same folder, same name, `.srt` extension.
pub fn path_for(clip: &Path) -> PathBuf {
    clip.with_extension("srt")
}

/// The clip's first audio track as mono samples at 16 kHz.
pub fn mono_16k(clip: &Path) -> Result<Vec<f32>, String> {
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

    let (mut mono, mut samples, mut rate) = (Vec::<f32>::new(), Vec::<f32>::new(), 0u32);
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        let buf = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        rate = buf.spec().rate();
        let channels = buf.spec().channels().count().max(1);
        buf.copy_to_vec_interleaved(&mut samples);
        mono.extend(samples.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32));
        if rate > 0 && mono.len() as f64 / f64::from(rate) > LONGEST_SECONDS {
            return Err("This clip is longer than two hours, too long to turn into text.".into());
        }
    }
    if mono.is_empty() || rate == 0 {
        return Err(no_audio());
    }
    Ok(resample(&mono, rate, RATE))
}

/// Linear resampling from `from` Hz to `to` Hz. Plenty for speech.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(from) / f64::from(to);
    let len = ((input.len() as f64) / ratio).floor() as usize;
    (0..len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let at = pos.floor() as usize;
            let next = input.get(at + 1).copied().unwrap_or(input[at]);
            let frac = (pos - at as f64) as f32;
            input[at] + (next - input[at]) * frac
        })
        .collect()
}

/// `00:01:02,345` from milliseconds.
fn stamp(ms: u64) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// The lines as SubRip text. Empty lines are dropped.
pub fn to_srt(lines: &[Line]) -> String {
    let mut out = String::new();
    for (n, l) in lines.iter().filter(|l| !l.text.trim().is_empty()).enumerate() {
        out.push_str(&format!("{}\n{} --> {}\n{}\n\n", n + 1, stamp(l.start_ms), stamp(l.end_ms), l.text.trim()));
    }
    out
}

/// Write `lines` as a .srt next to `clip`. Refuses when there is no speech,
/// and never replaces a file that already exists.
pub fn write_beside(clip: &Path, lines: &[Line]) -> Result<PathBuf, String> {
    let text = to_srt(lines);
    if text.is_empty() {
        return Err("No speech was found in this clip.".into());
    }
    let path = path_for(clip);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} is already there, so nothing was written.", path.display())
        } else {
            format!("Couldn't save {}: {e}", path.display())
        }
    })?;
    file.write_all(text.as_bytes()).map_err(|e| format!("Couldn't save {}: {e}", path.display()))?;
    Ok(path)
}

/// Turn `clip`'s speech into text with the Whisper model at `model`, and save
/// it beside the clip. `language` is a code such as "en" or "ta", or `None`
/// to let the model work it out.
#[cfg(feature = "transcribe")]
pub fn run(clip: &Path, model: &Path, language: Option<&str>) -> Result<Transcript, String> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    if path_for(clip).exists() {
        return Err(format!("{} is already there, so nothing was written.", path_for(clip).display()));
    }
    let audio = mono_16k(clip)?;
    let ctx = WhisperContext::new_with_params(model, WhisperContextParameters::default())
        .map_err(|_| "Couldn't open that speech model. Pick a ggml Whisper .bin file.".to_string())?;
    let mut state = ctx.create_state().map_err(|e| format!("Couldn't start the speech model: {e}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(language.unwrap_or("auto")));
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    params.set_n_threads(threads as i32);
    state.full(params, &audio).map_err(|e| format!("The speech model stopped: {e}"))?;
    let lines: Vec<Line> = state
        .as_iter()
        .map(|s| Line {
            start_ms: (s.start_timestamp().max(0) as u64) * 10,
            end_ms: (s.end_timestamp().max(0) as u64) * 10,
            text: s.to_str_lossy().map(|t| t.into_owned()).unwrap_or_default(),
        })
        .collect();
    let srt = write_beside(clip, &lines)?;
    Ok(Transcript { srt, lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("offload-transcribe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn line(start_ms: u64, end_ms: u64, text: &str) -> Line {
        Line { start_ms, end_ms, text: text.into() }
    }

    #[test]
    fn the_test_clip_reads_as_two_seconds_at_16k() {
        let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/audio/quiet-then-tone.mp4");
        let audio = mono_16k(&clip).unwrap();
        let seconds = audio.len() as f64 / f64::from(RATE);
        assert!((seconds - 2.0).abs() < 0.1, "{seconds} s");
        assert!(audio.iter().all(|s| s.is_finite() && s.abs() <= 1.01));
    }

    #[test]
    fn resampling_keeps_the_length_in_time_and_the_shape() {
        let ramp: Vec<f32> = (0..48_000).map(|i| i as f32 / 48_000.0).collect();
        let out = resample(&ramp, 48_000, RATE);
        assert_eq!(out.len(), 16_000);
        assert!((out[8_000] - 0.5).abs() < 0.001);
        assert_eq!(resample(&ramp, RATE, RATE).len(), ramp.len());
    }

    #[test]
    fn subtitles_are_numbered_and_timed_and_skip_empty_lines() {
        let srt = to_srt(&[line(0, 1_500, " Hello there "), line(1_500, 2_000, "  "), line(3_723_456, 3_725_000, "Bye")]);
        assert_eq!(srt, "1\n00:00:00,000 --> 00:00:01,500\nHello there\n\n2\n01:02:03,456 --> 01:02:05,000\nBye\n\n");
    }

    #[test]
    fn subtitles_are_saved_beside_the_clip_and_never_replace_one() {
        let d = dir("beside");
        let clip = d.join("DJI_0001.MP4");
        std::fs::write(&clip, b"footage").unwrap();
        let path = write_beside(&clip, &[line(0, 1000, "Hi")]).unwrap();
        assert_eq!(path, d.join("DJI_0001.srt"));
        let err = write_beside(&clip, &[line(0, 1000, "Other")]).unwrap_err();
        assert!(err.contains("already there"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "1\n00:00:00,000 --> 00:00:01,000\nHi\n\n");
        assert_eq!(std::fs::read(&clip).unwrap(), b"footage");
        assert!(write_beside(&d.join("quiet.MP4"), &[line(0, 1, " ")]).is_err());
        assert!(!d.join("quiet.srt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Needs a real model: OFFLOAD_WHISPER_MODEL=/path/ggml-tiny.en.bin
    /// cargo test -p offload-core --features transcribe -- --ignored
    #[cfg(feature = "transcribe")]
    #[test]
    #[ignore]
    fn a_real_model_runs_on_the_test_clip() {
        let model = std::env::var("OFFLOAD_WHISPER_MODEL").expect("set OFFLOAD_WHISPER_MODEL");
        let d = dir("model");
        let clip = d.join("tone.mp4");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/audio/quiet-then-tone.mp4"), &clip).unwrap();
        let _ = run(&clip, Path::new(&model), Some("en"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
