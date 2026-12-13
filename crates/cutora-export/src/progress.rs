//! Progress parsing from ffmpeg `-progress pipe:1` output.

/// Parse one line of ffmpeg -progress output into pct/eta.
pub fn parse_progress_line(line: &str, total_us: i64) -> Option<(f32, Option<f32>)> {
    if let Some(rest) = line.strip_prefix("out_time_ms=") {
        let us: i64 = rest.trim().parse().ok()?;
        let pct = (us as f64 / total_us as f64 * 100.0).clamp(0.0, 100.0) as f32;
        let eta = if us > 0 {
            let elapsed_sec = us as f64 / 1_000_000.0;
            let total_sec = total_us as f64 / 1_000_000.0;
            Some((total_sec - elapsed_sec).max(0.0) as f32)
        } else {
            None
        };
        Some((pct, eta))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_out_time() {
        let (pct, eta) = parse_progress_line("out_time_ms=5000000", 10_000_000).unwrap();
        assert!((pct - 50.0).abs() < 0.1);
        assert_eq!(eta, Some(5.0));
    }
}
