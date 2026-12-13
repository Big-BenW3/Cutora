//! Compositor: scene builder + render.
//!
//! Phase 2 MVP: CPU composition of RGB24 frames (headless + gpu feature later).
//! Takes active segments at playhead T -> ordered draw nodes -> output frame.

use cutora_model::scene::TrackType;
use cutora_media::Frame;

mod scene_builder;

pub use scene_builder::build_scene;

/// One draw node in z-order.
#[derive(Debug, Clone)]
pub struct DrawNode {
    pub seg_id: cutora_model::SegmentId,
    pub track_type: TrackType,
    pub frame: Frame,
    /// NDC transform (x,y centre-origin, +y up) ported from CapCut segment.clip.
    pub transform: Transform,
    pub alpha: f32,
    pub render_index: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub scale: [f32; 2],
    pub position: [f32; 2], // NDC
    pub rotation_deg: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            scale: [1.0, 1.0],
            position: [0.0, 0.0],
            rotation_deg: 0.0,
            flip_h: false,
            flip_v: false,
        }
    }
}

/// Compose active segments at time T onto canvas WxH.
/// Headless: CPU alpha-blend in top-left origin RGB24 -> RGBA output.
///
/// # Errors
/// Returns [`ComposeError`] when a node frame buffer is shorter than
/// `width*height*3` (malformed decode) instead of panicking in the render path.
pub fn compose_frame(
    nodes: &[DrawNode],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, ComposeError> {
    if width == 0 || height == 0 {
        return Err(ComposeError::Other("compose_frame: zero canvas dimension".to_owned()));
    }
    let mut out = vec![0u8; (width * height * 4) as usize];
    // Sort by track render order (main lane first = tracks order), then render_index.
    let mut ordered: Vec<&DrawNode> = nodes.iter().collect();
    ordered.sort_by_key(|n| (n.render_index, n.track_type as i8));
    for node in ordered {
        if node.frame.width == 0 || node.frame.height == 0 {
            return Err(ComposeError::Other("malformed frame: zero dimension".to_owned()));
        }
        let need = node.frame.width as usize * node.frame.height as usize * 3;
        if node.frame.rgb24.len() < need {
            return Err(ComposeError::Other(format!(
                "malformed frame {}x{} (need {need} bytes, got {})",
                node.frame.width,
                node.frame.height,
                node.frame.rgb24.len()
            )));
        }
        blit_node(&mut out, width, height, node);
    }
    Ok(out)
}

fn blit_node(out: &mut [u8], width: u32, height: u32, node: &DrawNode) {
    let fw = node.frame.width as f32;
    let fh = node.frame.height as f32;
    // Fit scale to canvas (contain, matches CapCut crop behaviour).
    let fit = (width as f32 / fw).min(height as f32 / fh);
    let sx = fit * node.transform.scale[0];
    let sy = fit * node.transform.scale[1];
    let dw = fw * sx;
    let dh = fh * sy;
    // NDC -> px (centre origin, +y up -> flip to top-left down).
    let cx = (node.transform.position[0] + 1.0) * 0.5 * width as f32;
    let cy = (1.0 - node.transform.position[1]) * 0.5 * height as f32;
    let x0 = (cx - dw / 2.0).round() as i32;
    let y0 = (cy - dh / 2.0).round() as i32;
    for ty in 0..dh as i32 {
        for tx in 0..dw as i32 {
            let px = x0 + tx;
            let py = y0 + ty;
            if px < 0 || px >= width as i32 || py < 0 || py >= height as i32 {
                continue;
            }
            let fx = (tx as f32 / dw) * fw;
            let fy = (ty as f32 / dh) * fh;
            let fi = (fy as u32 * fw as u32 + fx as u32) as usize * 3;
            let src_r = node.frame.rgb24[fi];
            let src_g = node.frame.rgb24[fi + 1];
            let src_b = node.frame.rgb24[fi + 2];
            let base = (py as u32 * width + px as u32) as usize * 4;
            let a = node.alpha.clamp(0.0, 1.0);
            out[base] = ((1.0 - a) * out[base] as f32 + a * src_r as f32) as u8;
            out[base + 1] = ((1.0 - a) * out[base + 1] as f32 + a * src_g as f32) as u8;
            out[base + 2] = ((1.0 - a) * out[base + 2] as f32 + a * src_b as f32) as u8;
            out[base + 3] = 255;
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    #[error("compose failed: {0}")]
    Other(String),
}

pub type ComposeResult<T> = std::result::Result<T, ComposeError>;

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_model::SegmentId;

    #[test]
    fn composite_two_frames() {
        let frame = Frame {
            width: 4,
            height: 4,
            rgb24: {
                let mut v = Vec::with_capacity(16 * 3);
                for _ in 0..16 {
                    v.extend_from_slice(&[255, 0, 0]);
                }
                v
            },
        };
        let nodes = vec![DrawNode {
            seg_id: SegmentId::new(),
            track_type: TrackType::VideoMain,
            frame,
            transform: Transform::default(),
            alpha: 1.0,
            render_index: 0,
        }];
        let out = compose_frame(&nodes, 8, 8).unwrap();
        assert_eq!(out.len(), 8 * 8 * 4);
        // centre pixel should be red.
        let base = (4 * 8 + 4) * 4;
        assert_eq!(&out[base..base + 3], &[255, 0, 0]);
    }
}
