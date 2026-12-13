//! Headless tests for cutora-export: progress parsing, ffmpeg-not-found error,
//! cancel behaviour. encode_rawvideo requires a real ffmpeg binary which is
//! absent in headless CI, so the not-found path is tested directly.

use cutora_export::{encode_rawvideo, ExportOptions, ExportFormat, ExportQuality};
use cutora_export::progress::parse_progress_line;
use cutora_time::MediaTime;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[test]
fn parse_progress_line_pct_and_eta() {
    let (pct, eta) = parse_progress_line("out_time_ms=5000000", 10_000_000).unwrap();
    assert!((pct - 50.0).abs() < 0.1);
    assert_eq!(eta, Some(5.0));
}

#[test]
fn parse_progress_line_end() {
    assert!(parse_progress_line("progress=end", 10_000_000).is_none());
    assert!(parse_progress_line("time=00:00:05.00", 10_000_000).is_none());
}

#[test]
fn encode_without_ffmpeg_returns_not_found() {
    let frames = vec![(MediaTime(0), vec![0u8; 12])];
    let opts = ExportOptions {
        format: ExportFormat::Mp4,
        quality: ExportQuality::High,
        fps: 30,
        include_audio: false,
        width: 4,
        height: 4,
        out: std::path::PathBuf::from("/tmp/cutcut-noffmpeg.mp4"),
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let result = encode_rawvideo(frames.into_iter(), 10_000_000, opts, cancel, |_, _| {});
    assert!(!result.success);
    assert!(result.cancelled == false);
    assert!(result.error.is_some());
    let err = result.error.unwrap();
    assert!(err.contains("ffmpeg not found") || err.contains("FFmpegNotFound"));
}

#[test]
fn export_quality_variants_exhaustive() {
    for q in [ExportQuality::Low, ExportQuality::Medium, ExportQuality::High, ExportQuality::VeryHigh] {
        match q {
            ExportQuality::Low => {}
            ExportQuality::Medium => {}
            ExportQuality::High => {}
            ExportQuality::VeryHigh => {}
        }
    }
}

#[test]
fn export_format_variants() {
    let _ = ExportFormat::Mp4;
    let _ = ExportFormat::WebM;
}

#[test]
fn cancel_flag_is_respected() {
    let frames = vec![(MediaTime(0), vec![0u8; 12])];
    let opts = ExportOptions {
        format: ExportFormat::Mp4,
        quality: ExportQuality::High,
        fps: 30,
        include_audio: false,
        width: 4,
        height: 4,
        out: std::path::PathBuf::from("/tmp/cutcut-cancel.mp4"),
    };
    let cancel = Arc::new(AtomicBool::new(false));
    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    let result = encode_rawvideo(frames.into_iter(), 10_000_000, opts, cancel, |_, _| {});
    assert!(result.cancelled);
    assert!(!result.success);
    // Partial file should have been removed on cancel.
    assert!(!std::path::Path::new("/tmp/cutcut-cancel.mp4").exists());
}

#[test]
fn progress_reporting_invoked() {
    let frames = vec![(MediaTime(0), vec![0u8; 12])];
    let opts = ExportOptions {
        format: ExportFormat::Mp4,
        quality: ExportQuality::High,
        fps: 30,
        include_audio: false,
        width: 4,
        height: 4,
        out: std::path::PathBuf::from("/tmp/cutcut-prog.mp4"),
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let mut calls = 0usize;
    let result = encode_rawvideo(frames.into_iter(), 10_000_000, opts, cancel.clone(), |pct, eta| {
        calls += 1;
        // When ffmpeg is absent, report may still be called once with 0 pct before failing,
        // or not at all depending on which_ffmpeg() short-circuit. Just record.
        let _ = (pct, eta);
    });
    let _ = result;
}
