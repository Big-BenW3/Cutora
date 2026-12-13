//! Scene builder: active segments at playhead T -> ordered draw nodes.

use crate::{DrawNode, Transform};
use cutora_model::{ProjectBundle, Scene};
use cutora_media::Frame;
use cutora_time::MediaTime;

/// Build draw nodes for all segments active at playhead T.
pub fn build_scene(bundle: &ProjectBundle, scene_id: &str, t: MediaTime) -> Vec<DrawNode> {
    let mut nodes = Vec::new();
    let scene = match bundle.scenes.iter().find(|s| s.id == scene_id) {
        Some(s) => s,
        None => return nodes,
    };
    for track in &scene.tracks {
        for seg in &track.segments {
            if t.as_micros() >= seg.target.start && t.as_micros() < seg.target.end() {
                // Decode frame happens outside (media backend); here we place a
                // placeholder frame. Real decode wired in Phase 2 media+export.
                let frame = placeholder_frame();
                nodes.push(DrawNode {
                    seg_id: seg.id,
                    track_type: track.track_type,
                    frame,
                    transform: Transform::default(),
                    alpha: 1.0,
                    render_index: seg.render_index,
                });
            }
        }
    }
    nodes
}

fn placeholder_frame() -> Frame {
    Frame {
        width: 1080,
        height: 1920,
        rgb24: {
            let mut v = Vec::with_capacity(1080 * 1920 * 3);
            for _ in 0..(1080 * 1920) {
                v.extend_from_slice(&[0x1A, 0x1A, 0x1A]);
            }
            v
        },
    }
}
