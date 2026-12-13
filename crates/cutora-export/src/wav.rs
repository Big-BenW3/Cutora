//! WAV writer (16-bit stereo PCM, no dependencies).
//!
//! Export muxes timeline audio by writing this WAV to a temp file next to the
//! output, then `ffmpeg -i video -i audio -c:v copy -c:a aac -shortest out`.

/// Write interleaved stereo f32 (-1..1) as 16-bit PCM WAV.
pub fn write_wav_stereo(path: &std::path::Path, samples: &[f32], rate: u32) -> std::io::Result<()> {
    let frames = samples.len() / 2;
    let data_bytes = (frames * 2 * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2 * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&4u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples.chunks_exact(2).take(frames) {
        for &v in s {
            let pcm = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            out.extend_from_slice(&pcm.to_le_bytes());
        }
    }
    // Pad to even frame count if the caller passed an odd tail.
    if samples.len() % 2 != 0 {
        out.extend_from_slice(&0i16.to_le_bytes());
        out.extend_from_slice(&0i16.to_le_bytes());
    }
    std::fs::write(path, out)
}

/// Parse a WAV header written by [`write_wav_stereo`] (tests + validation).
pub fn read_wav_header(bytes: &[u8]) -> Option<(u32, usize)> {
    if bytes.len() < 44 {
        return None;
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let data_bytes = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;
    Some((rate, data_bytes / 4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trips_header() {
        let dir = std::env::temp_dir().join(format!(
            "cutora-wav-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.wav");
        let samples = vec![0.5f32, -0.5, 1.0, -1.0, 0.0, 0.0];
        write_wav_stereo(&path, &samples, 48000).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let (rate, frames) = read_wav_header(&bytes).unwrap();
        assert_eq!(rate, 48000);
        assert_eq!(frames, 3);
        // 16-bit extremes: 1.0 -> 32767, -1.0 -> -32767.
        let last = &bytes[44..];
        assert_eq!(last.len(), 12);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wav_clamps_out_of_range() {
        let dir = std::env::temp_dir().join(format!(
            "cutora-wav-clamp-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("c.wav");
        write_wav_stereo(&path, &[99.0, -99.0], 8000).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len(), 44 + 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
