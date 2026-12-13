//! Headless integration tests for cutora-textgfx: SRT import edge cases and word keypoints.

use cutora_textgfx::{parse_srt, words_to_keypoints, Subtitle, CaptionWord};
use cutora_time::MediaTime;

#[test]
fn parse_srt_empty() {
    let sub = parse_srt("").unwrap();
    assert!(sub.words.is_empty());
    assert!(sub.language.is_none());
}

#[test]
fn parse_srt_whitespace_only() {
    let sub = parse_srt("   \n\n  ").unwrap();
    assert!(sub.words.is_empty());
}

#[test]
fn parse_srt_single_word() {
    let srt = "1\n00:00:01,000 --> 00:00:02,000\nHello\n";
    let sub = parse_srt(srt).unwrap();
    assert_eq!(sub.words.len(), 1);
    assert_eq!(sub.words[0].text, "Hello");
    assert_eq!(sub.words[0].start_ms, 1000);
    assert_eq!(sub.words[0].end_ms, 2000);
}

#[test]
fn parse_srt_strips_html_tags() {
    let srt = "1\n00:00:01,000 --> 00:00:02,000\n<i>Hello</i> <b>World</b>\n";
    let sub = parse_srt(srt).unwrap();
    assert_eq!(sub.words.len(), 2);
    assert_eq!(sub.words[0].text, "Hello");
    assert_eq!(sub.words[1].text, "World");
}

#[test]
fn parse_srt_bad_timestamp_errors() {
    let srt = "1\nnot-a-timestamp --> 00:00:02,000\nHello\n";
    let err = parse_srt(srt).unwrap_err();
    assert!(format!("{err:?}").contains("BadTimestamp"));
}

#[test]
fn parse_srt_multiple_blocks() {
    let srt = "1\n00:00:01,000 --> 00:00:02,000\nFirst\n\n2\n00:00:03,000 --> 00:00:05,000\nSecond third\n";
    let sub = parse_srt(srt).unwrap();
    assert_eq!(sub.words.len(), 3);
    assert_eq!(sub.words[0].text, "First");
    assert_eq!(sub.words[1].text, "Second");
    assert_eq!(sub.words[2].text, "third");
}

#[test]
fn words_to_keypoints_converts_ms_to_us() {
    let sub = Subtitle {
        words: vec![
            CaptionWord { text: "a".to_owned(), start_ms: 0, end_ms: 500 },
            CaptionWord { text: "b".to_owned(), start_ms: 500, end_ms: 1000 },
        ],
        language: None,
    };
    let pts = words_to_keypoints(&sub, 10_000_000);
    assert_eq!(pts.len(), 2);
    assert_eq!(pts[0].0, MediaTime(10_000_000));
    assert_eq!(pts[0].1, MediaTime(10_500_000));
    assert_eq!(pts[0].2, "a");
    assert_eq!(pts[1].0, MediaTime(10_500_000));
    assert_eq!(pts[1].1, MediaTime(11_000_000));
    assert_eq!(pts[1].2, "b");
}

#[test]
fn words_to_keypoints_empty() {
    let sub = Subtitle { words: vec![], language: None };
    let pts = words_to_keypoints(&sub, 5_000_000);
    assert!(pts.is_empty());
}
