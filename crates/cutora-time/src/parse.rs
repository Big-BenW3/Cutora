//! User-facing time parser.

use super::{Fps, MediaTime, TimeError};

/// Parse `6.5s | 250ms | 9000us | 12f[@fps] | HH:MM:SS:FF`.
///
/// # Errors
/// Returns [`TimeError::Parse`] when the string is not recognised.
pub fn parse_time(s: &str, default_fps: Fps) -> Result<MediaTime, TimeError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(TimeError::Parse(s.to_owned()));
    }
    // Timecode HH:MM:SS:FF
    if let Some(t) = parse_timecode(s, default_fps) {
        return t;
    }
    // Frames: "12f", "12f@30", "12f@29.97"
    if let Some(stripped) = s.strip_suffix('f').or_else(|| {
        // "12f@30" ends with digit, handle below
        None
    }) {
        let _ = stripped;
    }
    if s.contains('f') && !s.contains(':') {
        return parse_frames(s, default_fps);
    }
    if let Some(v) = s.strip_suffix("ms") {
        let n: f64 = v.trim().parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        return Ok(MediaTime((n * 1000.0).round() as i64));
    }
    if let Some(v) = s.strip_suffix("us") {
        let n: f64 = v.trim().parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        return Ok(MediaTime(n.round() as i64));
    }
    if let Some(v) = s.strip_suffix('s') {
        let n: f64 = v.trim().parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        return Ok(MediaTime((n * 1_000_000.0).round() as i64));
    }
    Err(TimeError::Parse(s.to_owned()))
}

fn parse_frames(s: &str, default_fps: Fps) -> Result<MediaTime, TimeError> {
    // "12f" or "12f@30"
    let (frames_part, fps_part) = match s.split_once('f') {
        Some((a, b)) => (a, b),
        None => return Err(TimeError::Parse(s.to_owned())),
    };
    let frames: f64 = frames_part
        .trim()
        .parse()
        .map_err(|_| TimeError::Parse(s.to_owned()))?;
    let fps = if fps_part.is_empty() {
        default_fps
    } else if let Some(v) = fps_part.strip_prefix('@') {
        let n: f64 = v.parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        Fps::new(n).map_err(|_| TimeError::Parse(s.to_owned()))?
    } else {
        return Err(TimeError::Parse(s.to_owned()));
    };
    Ok(MediaTime(
        (frames * 1_000_000.0 / fps.0).round() as i64,
    ))
}

fn parse_timecode(s: &str, default_fps: Fps) -> Option<Result<MediaTime, TimeError>> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 4 {
        return None;
    }
    Some((|| {
        let h: f64 = parts[0].parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        let m: f64 = parts[1].parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        let sec: f64 = parts[2].parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        let fr: f64 = parts[3].parse().map_err(|_| TimeError::Parse(s.to_owned()))?;
        let total_secs = h * 3600.0 + m * 60.0 + sec + fr / default_fps.0;
        Ok(MediaTime((total_secs * 1_000_000.0).round() as i64))
    })())
}
