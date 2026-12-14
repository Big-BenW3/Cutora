//! Text: fonts, SRT import, line layout + bitmap rasterizer.
//! Rendering (bitmap V1, outline fonts later) wired in the compositor.

use cutora_time::MediaTime;
use serde::{Deserialize, Serialize};

mod raster;
mod templates;
mod whisper;

pub use raster::{active_word_at, render_text_rgb};
pub use templates::{alpha_and_rise, entrance_progress, is_known_template, list_templates, slide_left_offset, typewriter_reveal, ENTRANCE_US};
pub use whisper::{find_whisper, parse_whisper_json, whisper_args, WhisperWord};

/// One caption word with ms-relative timing (SRT subtitle format).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionWord {
    pub text: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Parsed SRT subtitle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subtitle {
    pub words: Vec<CaptionWord>,
    pub language: Option<String>,
}

/// Import SRT text -> words with ms->us segment-relative conversion.
pub fn parse_srt(content: &str) -> Result<Subtitle, TextError> {
    let mut words = Vec::new();
    for block in content.split("\n\n") {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }
        let lines: Vec<&str> = block.lines().collect();
        if lines.len() < 3 {
            continue;
        }
        // Line 2 is the timestamp: 00:00:01,234 --> 00:00:04,567
        let ts = lines[1];
        let (start_ms, end_ms) = parse_timestamp_pair(ts)?;
        let text = lines[2..].join(" ");
        let text = strip_srt_tags(&text);
        for word in text.split_whitespace() {
            // Distribute segment duration across words (MVP simple split).
            let word_ms = if !words.is_empty() { (end_ms - start_ms) / word.split_whitespace().count().max(1) as i64 } else { end_ms - start_ms };
            let _ = word_ms;
            words.push(CaptionWord {
                text: word.to_owned(),
                start_ms,
                end_ms,
            });
        }
    }
    Ok(Subtitle { words, language: None })
}

/// Strip `<i>`, `<b>`, `<font ...>` style tags (keep inner text).
fn strip_srt_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn parse_timestamp_pair(ts: &str) -> Result<(i64, i64), TextError> {
    let parts: Vec<&str> = ts.split(" --> ").collect();
    if parts.len() != 2 {
        return Err(TextError::BadTimestamp(ts.to_owned()));
    }
    Ok((parse_srt_ms(parts[0])?, parse_srt_ms(parts[1])?))
}

/// Parse `00:00:01,234` -> ms.
fn parse_srt_ms(ts: &str) -> Result<i64, TextError> {
    let parts: Vec<&str> = ts.split(':').collect();
    if parts.len() != 3 {
        return Err(TextError::BadTimestamp(ts.to_owned()));
    }
    let h: i64 = parts[0].parse().map_err(|_| TextError::BadTimestamp(ts.to_owned()))?;
    let m: i64 = parts[1].parse().map_err(|_| TextError::BadTimestamp(ts.to_owned()))?;
    let sec_part: Vec<&str> = parts[2].split(',').collect();
    let s: i64 = sec_part[0].parse().map_err(|_| TextError::BadTimestamp(ts.to_owned()))?;
    let ms: i64 = sec_part.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    Ok(h * 3_600_000 + m * 60_000 + s * 1_000 + ms)
}

/// Convert subtitle words (ms-relative to segment) into MediaTime points.
#[must_use]
pub fn words_to_keypoints(sub: &Subtitle, segment_start_us: i64) -> Vec<(MediaTime, MediaTime, String)> {
    let mut out = Vec::new();
    for w in &sub.words {
        let start_us = segment_start_us + w.start_ms * 1_000;
        let end_us = segment_start_us + w.end_ms * 1_000;
        out.push((MediaTime(start_us), MediaTime(end_us), w.text.clone()));
    }
    out
}

/// Registered font (system_font_list + bundled).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub id: String,
    pub path: String,
    pub name: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("bad SRT timestamp {0}")]
    BadTimestamp(String),
    #[error("io: {0}")]
    Io(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_srt_basic() {
        let srt = "1\n00:00:01,000 --> 00:00:04,000\nHello world\n";
        let sub = parse_srt(srt).unwrap();
        assert_eq!(sub.words.len(), 2);
        assert_eq!(sub.words[0].text, "Hello");
        assert_eq!(sub.words[0].start_ms, 1000);
    }

    #[test]
    fn words_to_keypoints_converts_ms() {
        let sub = Subtitle {
            words: vec![CaptionWord { text: "hi".into(), start_ms: 1000, end_ms: 2000 }],
            language: None,
        };
        let pts = words_to_keypoints(&sub, 5_000_000);
        assert_eq!(pts[0].0, MediaTime(6_000_000));
        assert_eq!(pts[0].1, MediaTime(7_000_000));
        assert_eq!(pts[0].2, "hi");
    }
}
