//! Headless tests for cutora-time: parsing, frame quantisation, round-trip.
//! These run with no disk I/O.

use cutora_time::{parse_time, frames_to_micros_truncate, Fps, MediaTime, TimeError};

#[test]
fn frames_40_at_30_truncates_like_capcut() {
    // CapCut truncates, not rounds: 40f@30 = 1333333.33 -> 1333333
    let us = frames_to_micros_truncate(40, Fps::F30);
    assert!((us - 1_333_333).abs() <= 1, "got {us}");
}

#[test]
fn frames_185_at_30_truncates() {
    // 185 * 1e6 / 30 = 6166666.66 -> CapCut truncates -> 6166666
    assert_eq!(frames_to_micros_truncate(185, Fps::F30), 6_166_666);
}

#[test]
fn parse_seconds() {
    assert_eq!(parse_time("6.5s", Fps::F30).unwrap(), MediaTime(6_500_000));
    assert_eq!(parse_time("0s", Fps::F30).unwrap(), MediaTime(0));
    assert_eq!(parse_time("120s", Fps::F30).unwrap(), MediaTime(120_000_000));
}

#[test]
fn parse_ms_us() {
    assert_eq!(parse_time("250ms", Fps::F30).unwrap(), MediaTime(250_000));
    assert_eq!(parse_time("9000us", Fps::F30).unwrap(), MediaTime(9_000));
}

#[test]
fn parse_frames() {
    assert_eq!(parse_time("12f@30", Fps::F30).unwrap(), MediaTime(400_000));
    assert_eq!(parse_time("30f@30", Fps::F30).unwrap(), MediaTime(1_000_000));
    assert_eq!(parse_time("1f@24", Fps::F24).unwrap(), MediaTime(41_667));
}

#[test]
fn parse_timecode() {
    // 00:00:07:12 at 30fps = 7s + 12/30s = 7.4s = 7400000us
    assert_eq!(parse_time("00:00:07:12", Fps::F30).unwrap(), MediaTime(7_400_000));
    // 01:00:00:00 at 30fps = 3600s
    assert_eq!(parse_time("01:00:00:00", Fps::F30).unwrap(), MediaTime(3_600_000_000));
}

#[test]
fn parse_errors_on_bad_input() {
    assert!(parse_time("", Fps::F30).is_err());
    assert!(parse_time("abc", Fps::F30).is_err());
    assert!(parse_time("12f@0", Fps::F30).is_err());
    assert!(parse_time("00:00:07", Fps::F30).is_err()); // missing frame field
}

#[test]
fn round_trip_parse_display() {
    let fps = Fps::F30;
    for s in ["6.5s", "250ms", "9000us", "12f@30", "00:00:07:12", "0s"] {
        let t = parse_time(s, fps).unwrap();
        let reparsed = parse_time(&format!("{}us", t.as_micros()), fps).unwrap();
        assert_eq!(t, reparsed, "round-trip failed for {s}");
    }
}

#[test]
fn media_time_arithmetic() {
    let a = MediaTime(1_000_000);
    let b = MediaTime(500_000);
    assert_eq!((a + b).as_micros(), 1_500_000);
    assert_eq!((a - b).as_micros(), 500_000);
    assert!(a > b);
    assert!(a != b);
}

#[test]
fn round_to_frame_snaps_to_boundary() {
    // 30fps frame = 33333/33334 us alternating; 1500000us should land on a frame
    let t = MediaTime(1_500_000).round_to_frame(Fps::F30);
    // 1500000 / 33333.33 = 45.0 exactly -> 45 frames -> 1500000
    assert_eq!(t.as_micros(), 1_500_000);
}

#[test]
fn fps_validation_rejects_bad() {
    assert!(Fps::new(0.0).is_err());
    assert!(Fps::new(-1.0).is_err());
    assert!(Fps::new(f64::NAN).is_err());
    assert!(Fps::new(30.0).is_ok());
    assert!(Fps::new(29.97).is_ok());
}

#[test]
fn as_secs_f64_conversion() {
    assert!((MediaTime(1_500_000).as_secs_f64() - 1.5).abs() < 0.001);
    assert_eq!(MediaTime(0).as_secs_f64(), 0.0);
}
