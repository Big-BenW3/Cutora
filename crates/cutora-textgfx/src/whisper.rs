//! Whisper transcription output parsing (auto captions).
//!
//! Runs `whisper.cpp` / `faster-whisper` / `openai-whisper` as a subprocess
//! (like ffmpeg: never linked); this module only parses the JSON both
//! `whisper.cpp -oj` and `faster-whisper` emit into word-level cues.
//! Missing binary = clean error with a fix (surfaces check first).

use serde::{Deserialize, Serialize};

/// One transcribed word with second-relative timing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WhisperWord {
    /// Word text.
    pub word: String,
    /// Start seconds.
    pub start: f64,
    /// End seconds.
    pub end: f64,
}

/// Whisper segment (faster-whisper / whisper.cpp compatible subset).
#[derive(Debug, Clone, Deserialize)]
struct WhisperSegment {
    #[serde(default)]
    words: Vec<WhisperWordJson>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct WhisperWordJson {
    #[serde(default)]
    word: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct WhisperDoc {
    #[serde(default)]
    segments: Vec<WhisperSegment>,
}

/// Parse whisper JSON output into word cues.
/// Falls back to splitting segment text across the segment span when the
/// engine emits no per-word timestamps.
pub fn parse_whisper_json(text: &str) -> Result<Vec<crate::CaptionWord>, String> {
    let doc: WhisperDoc =
        serde_json::from_str(text).map_err(|e| format!("bad whisper JSON: {e} (fix: check --output-json)"))?;
    let mut out = Vec::new();
    for seg in &doc.segments {
        if !seg.words.is_empty() {
            for w in &seg.words {
                let t = if !w.word.is_empty() { w.word.clone() } else { w.text.clone() };
                let t = t.trim().to_owned();
                if t.is_empty() {
                    continue;
                }
                out.push(crate::CaptionWord {
                    text: t,
                    start_ms: (w.start * 1000.0).round() as i64,
                    end_ms: (w.end * 1000.0).round().max(w.start * 1000.0 + 1.0) as i64,
                });
            }
        } else if !seg.text.trim().is_empty() {
            // Even split across words.
            let words: Vec<&str> = seg.text.split_whitespace().collect();
            if words.is_empty() {
                continue;
            }
            let span = ((seg.end - seg.start) * 1000.0).round() as i64;
            let per = (span / words.len() as i64).max(1);
            let base = (seg.start * 1000.0).round() as i64;
            for (i, w) in words.iter().enumerate() {
                out.push(crate::CaptionWord {
                    text: (*w).to_owned(),
                    start_ms: base + i as i64 * per,
                    end_ms: base + (i as i64 + 1) * per,
                });
            }
        }
    }
    if out.is_empty() {
        return Err("whisper output contained no words (fix: check the audio has speech)".to_owned());
    }
    Ok(out)
}

/// Exact argv for whisper.cpp transcription to JSON.
/// `whisper.cpp -m model -f wav -oj -of out_prefix`.
#[must_use]
pub fn whisper_args(binary: &str, model: &str, wav: &std::path::Path, out_prefix: &std::path::Path) -> Vec<String> {
    vec![
        binary.to_owned(),
        "-m".to_owned(),
        model.to_owned(),
        "-f".to_owned(),
        wav.to_string_lossy().into_owned(),
        "-oj".to_owned(),
        "-of".to_owned(),
        out_prefix.to_string_lossy().into_owned(),
    ]
}

/// Find a whisper binary on PATH (`whisper.cpp` / `whisper` / `faster-whisper`).
#[must_use]
pub fn find_whisper() -> Option<std::path::PathBuf> {
    for name in ["whisper.cpp", "whisper", "faster-whisper", "whisper.exe"] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_word_timestamps() {
        let json = r#"{"segments": [{"words": [
            {"word": " hello", "start": 1.0, "end": 1.5},
            {"word": "world", "start": 1.6, "end": 2.0}
        ]}]}"#;
        let words = parse_whisper_json(json).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "hello");
        assert_eq!(words[0].start_ms, 1000);
        assert_eq!(words[1].end_ms, 2000);
    }

    #[test]
    fn falls_back_to_segment_split() {
        let json = r#"{"segments": [{"text": "hi there", "start": 0.0, "end": 2.0}]}"#;
        let words = parse_whisper_json(json).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].start_ms, 0);
        assert_eq!(words[1].end_ms, 2000);
    }

    #[test]
    fn rejects_empty_output() {
        assert!(parse_whisper_json(r#"{"segments": []}"#).is_err());
        assert!(parse_whisper_json("not json").is_err());
    }

    #[test]
    fn args_are_exact() {
        let args = whisper_args("whisper.cpp", "ggml-base.en.bin", std::path::Path::new("a.wav"), std::path::Path::new("out/p"));
        let joined = args.join(" ");
        assert!(joined.contains("-m ggml-base.en.bin"), "{joined}");
        assert!(joined.contains("-f a.wav"), "{joined}");
        assert!(joined.contains("-oj"), "{joined}");
    }
}
