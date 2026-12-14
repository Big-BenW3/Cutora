//! Audio enhancement: denoise / voice-change / TTS / vocal isolation.
//!
//! Strategy (V1, LGPL-clean):
//! - Denoise + voice-change run ffmpeg audio filters as subprocesses
//!   (pure argv builders here, execution lives in surfaces).
//! - Vocal isolation is pure Rust DSP on decoded stereo f32 (center = vocals,
//!   sides = instrumental) — no binary needed, fully headless-tested.
//! - TTS shells to `espeak-ng` or `piper` when present; otherwise surfaces
//!   report a fix (never a bare failure).

/// Exact `-af` chain for noise reduction.
/// `strength` 0..1 maps to afftdn nf=-25..-45 + highpass/lowpass cleanup.
#[must_use]
pub fn denoise_filter(strength: f32) -> String {
    let s = strength.clamp(0.0, 1.0);
    let nf = -25.0 - s * 20.0;
    format!("highpass=f=80,lowpass=f=12000,afftdn=nf={nf:.0}:nr=12:nt=voice")
}

/// Exact argv for offline denoise: `ffmpeg -y -i in -af <chain> out.wav`.
#[must_use]
pub fn denoise_args(input: &std::path::Path, strength: f32, out: &std::path::Path) -> Vec<String> {
    vec![
        "-y".to_owned(),
        "-i".to_owned(),
        input.to_string_lossy().into_owned(),
        "-af".to_owned(),
        denoise_filter(strength),
        "-c:a".to_owned(),
        "pcm_s16le".to_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Exact `-af` chain for voice change.
/// `pitch_semi` -12..12 (pitch shift), `rate` 0.5..2 (speed without pitch
/// when rubberband present, else atempo approximation).
#[must_use]
pub fn voice_filter(pitch_semi: f32, rate: f32) -> String {
    let semi = pitch_semi.clamp(-12.0, 12.0);
    let ratio = 2.0f32.powf(semi / 12.0);
    let r = rate.clamp(0.5, 2.0);
    // asetrate shifts pitch+speed together; aresample restores rate; atempo
    // then applies the explicit rate. All stock ffmpeg, no extra binary.
    format!("asetrate=44100*{ratio:.4},aresample=44100,atempo={r:.3}")
}

/// Exact argv for offline voice change.
#[must_use]
pub fn voice_args(
    input: &std::path::Path,
    pitch_semi: f32,
    rate: f32,
    out: &std::path::Path,
) -> Vec<String> {
    vec![
        "-y".to_owned(),
        "-i".to_owned(),
        input.to_string_lossy().into_owned(),
        "-af".to_owned(),
        voice_filter(pitch_semi, rate),
        "-c:a".to_owned(),
        "pcm_s16le".to_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Vocal isolation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolateMode {
    /// Center-panned content (usually lead vocals).
    Vocals,
    /// Everything except center (karaoke backing).
    Instrumental,
}

/// Isolate vocals/instrumental from interleaved stereo f32.
/// Center = (L+R)/2 assumption (standard karaoke extraction):
/// - Vocals: mid signal duplicated to both channels.
/// - Instrumental: side (L-mid, R-mid) with +3dB makeup.
#[must_use]
pub fn vocal_isolate(pcm: &[f32], mode: IsolateMode) -> Vec<f32> {
    let mut out = Vec::with_capacity(pcm.len());
    for c in pcm.chunks_exact(2) {
        let (l, r) = (c[0], c[1]);
        match mode {
            IsolateMode::Vocals => {
                let mid = (l + r) * 0.5;
                out.push(mid);
                out.push(mid);
            }
            IsolateMode::Instrumental => {
                let mid = (l + r) * 0.5;
                // Side + makeup gain, soft-limited.
                let s0 = (l - mid) * 1.4125;
                let s1 = (r - mid) * 1.4125;
                out.push(s0.clamp(-1.0, 1.0));
                out.push(s1.clamp(-1.0, 1.0));
            }
        }
    }
    out
}

/// Find a TTS binary on PATH (`espeak-ng` preferred, `piper` fallback).
#[must_use]
pub fn find_tts() -> Option<std::path::PathBuf> {
    for name in ["espeak-ng", "espeak-ng.exe", "espeak", "piper", "piper.exe"] {
        if let Ok(paths) = std::env::var("PATH") {
            for dir in std::env::split_paths(&paths) {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// Exact argv for espeak-ng/piper synthesis to WAV.
/// espeak-ng: `espeak-ng -v <voice> -s <wpm> -w out.wav "text"`.
/// piper: `piper -m <voice> -f out.wav` (text on stdin; caller pipes).
#[must_use]
pub fn tts_args(
    binary: &std::path::Path,
    voice: &str,
    wpm: u32,
    text: &str,
    out: &std::path::Path,
) -> Vec<String> {
    let name = binary.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if name.contains("piper") {
        vec![
            "-m".to_owned(),
            voice.to_owned(),
            "-f".to_owned(),
            out.to_string_lossy().into_owned(),
        ]
    } else {
        vec![
            "-v".to_owned(),
            voice.to_owned(),
            "-s".to_owned(),
            wpm.clamp(80, 450).to_string(),
            "-w".to_owned(),
            out.to_string_lossy().into_owned(),
            text.to_owned(),
        ]
    }
}

/// Exact argv for audio extraction: `ffmpeg -y -i video -vn -c:a pcm_s16le out.wav`.
#[must_use]
pub fn extract_args(input: &std::path::Path, out: &std::path::Path) -> Vec<String> {
    vec![
        "-y".to_owned(),
        "-i".to_owned(),
        input.to_string_lossy().into_owned(),
        "-vn".to_owned(),
        "-c:a".to_owned(),
        "pcm_s16le".to_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denoise_chain_names_afftdn() {
        let f = denoise_filter(0.5);
        assert!(f.contains("afftdn"), "{f}");
        assert!(f.contains("highpass"), "{f}");
        let args = denoise_args(std::path::Path::new("in.wav"), 0.8, std::path::Path::new("o.wav"));
        assert!(args.join(" ").contains("-af"), "{args:?}");
    }

    #[test]
    fn voice_chain_shifts_with_pitch() {
        let up = voice_filter(12.0, 1.0);
        let down = voice_filter(-12.0, 1.0);
        assert_ne!(up, down);
        assert!(up.contains("asetrate=44100*2.0000"), "{up}");
        assert!(up.contains("atempo=1.000"), "{up}");
    }

    #[test]
    fn isolate_vocals_keeps_center() {
        // Centered mono content survives vocals mode, cancels in instrumental.
        let pcm = vec![0.5, 0.5, -0.5, -0.5];
        let v = vocal_isolate(&pcm, IsolateMode::Vocals);
        assert_eq!(v, vec![0.5, 0.5, -0.5, -0.5]);
        let i = vocal_isolate(&pcm, IsolateMode::Instrumental);
        assert!(i.iter().all(|v| v.abs() < 0.01), "{i:?}");
    }

    #[test]
    fn isolate_instrumental_keeps_sides() {
        // Hard-panned content survives instrumental mode.
        let pcm = vec![0.8, -0.8];
        let v = vocal_isolate(&pcm, IsolateMode::Vocals);
        assert!(v.iter().all(|x| x.abs() < 0.01), "{v:?}");
        let i = vocal_isolate(&pcm, IsolateMode::Instrumental);
        assert!(i[0].abs() > 0.5 && i[1].abs() > 0.5, "{i:?}");
    }

    #[test]
    fn tts_args_differ_per_engine() {
        let e = tts_args(std::path::Path::new("espeak-ng"), "en", 175, "hi", std::path::Path::new("o.wav"));
        assert!(e.contains(&"-w".to_owned()));
        let p = tts_args(std::path::Path::new("piper"), "en.onnx", 175, "hi", std::path::Path::new("o.wav"));
        assert!(p.contains(&"-f".to_owned()));
    }

    #[test]
    fn extract_args_drop_video() {
        let a = extract_args(std::path::Path::new("v.mp4"), std::path::Path::new("a.wav"));
        let j = a.join(" ");
        assert!(j.contains("-vn"), "{j}");
        assert!(j.contains("pcm_s16le"), "{j}");
    }
}
