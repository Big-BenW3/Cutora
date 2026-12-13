//! Headless tests for cutora-compositor: compose_frame produces correct RGBA output.

use cutora_compositor::{compose_frame, DrawNode, Transform};
use cutora_media::Frame;
use cutora_model::SegmentId;
use cutora_model::scene::TrackType;

fn red_frame() -> Frame {
    Frame {
        width: 4,
        height: 4,
        rgb24: {
            let mut v = Vec::with_capacity(16 * 3);
            for _ in 0..16 {
                v.extend_from_slice(&[255, 0, 0]);
            }
            v
        },
    }
}

fn blue_frame() -> Frame {
    Frame {
        width: 4,
        height: 4,
        rgb24: {
            let mut v = Vec::with_capacity(16 * 3);
            for _ in 0..16 {
                v.extend_from_slice(&[0, 0, 255]);
            }
            v
        },
    }
}

fn node(frame: Frame, render_index: i64, alpha: f32) -> DrawNode {
    DrawNode {
        seg_id: SegmentId::new(),
        track_type: TrackType::VideoMain,
        frame,
        transform: Transform::default(),
        alpha,
        mask_alpha: None,
        render_index,
    }
}

#[test]
fn composite_single_red_frame() {
    let nodes = vec![node(red_frame(), 0, 1.0)];
    let out = compose_frame(&nodes, 8, 8).unwrap();
    assert_eq!(out.len(), 8 * 8 * 4);
    // Centre pixel should be red.
    let base = (4 * 8 + 4) * 4;
    assert_eq!(&out[base..base + 3], &[255, 0, 0]);
    assert_eq!(out[base + 3], 255);
}

#[test]
fn composite_alpha_blends() {
    // Blue node on top of red node with alpha 0.5 -> blended magenta.
    let red = red_frame();
    let blue = blue_frame();
    let nodes = vec![
        node(red, 0, 1.0),
        node(blue, 0, 0.5),
    ];
    let out = compose_frame(&nodes, 4, 4).unwrap();
    let base = 0;
    // Bottom layer red (255,0,0), top layer blue (0,0,255) at 0.5 alpha.
    // out = 0.5*red + 0.5*blue = (127, 0, 127).
    assert_eq!(out[base..base + 3], [127, 0, 127]);
    assert_eq!(out[base + 3], 255);
}

#[test]
fn composite_clip_to_bounds() {
    // Frame larger than canvas should clip.
    let big = Frame {
        width: 100,
        height: 100,
        rgb24: vec![0; 100 * 100 * 3],
    };
    let nodes = vec![node(big, 0, 1.0)];
    let out = compose_frame(&nodes, 4, 4).unwrap();
    // Frame is all-black; RGB channels should be 0, alpha set to 255.
    for i in (0..out.len()).step_by(4) {
        assert_eq!(&out[i..i + 3], &[0, 0, 0]);
        assert_eq!(out[i + 3], 255);
    }
}

#[test]
fn composite_empty_returns_black() {
    let out = compose_frame(&[], 4, 4).unwrap();
    assert_eq!(out.len(), 4 * 4 * 4);
    for i in 0..out.len() {
        assert_eq!(out[i], 0);
    }
}

#[test]
fn render_index_orders_layers() {
    // Lower render_index draws first (bottom), higher draws on top.
    let red = red_frame();
    let blue = blue_frame();
    // red at index 0 (bottom), blue at index 10 (top), alpha 1.0 -> blue wins.
    let nodes = vec![
        node(red, 0, 1.0),
        node(blue, 10, 1.0),
    ];
    let out = compose_frame(&nodes, 4, 4).unwrap();
    let base = 0;
    assert_eq!(&out[base..base + 3], &[0, 0, 255]);
}

#[test]
fn malformed_frame_errors_instead_of_panicking() {
    // Buffer shorter than width*height*3 must error, never panic.
    let bad = Frame { width: 4, height: 4, rgb24: vec![0u8; 10] };
    let nodes = vec![node(bad, 0, 1.0)];
    let err = compose_frame(&nodes, 4, 4).unwrap_err();
    assert!(format!("{err:?}").contains("malformed frame"));
}

#[test]
fn zero_dimension_frame_errors() {
    let bad = Frame { width: 0, height: 4, rgb24: vec![] };
    let nodes = vec![node(bad, 0, 1.0)];
    assert!(compose_frame(&nodes, 4, 4).is_err());
    assert!(compose_frame(&[], 0, 4).is_err());
}
