//! Compositor: scene builder + CPU render.
//!
//! Takes active segments at playhead T -> ordered draw nodes -> output frame.
//! Headless CPU path (GPU WGSL equivalents run on-device with the same math).

use cutora_model::scene::TrackType;
use cutora_media::Frame;

mod library;
mod scene_builder;
mod stack;
mod transform;

pub use library::MediaLibrary;
pub use scene_builder::{build_scene, build_scene_with, build_scene_with_luts};
pub use stack::apply_effect_stack;
pub use transform::{eval_masks, eval_transform};

/// One draw node in z-order.
#[derive(Debug, Clone)]
pub struct DrawNode {
    /// Clip id.
    pub seg_id: cutora_model::SegmentId,
    /// Lane kind.
    pub track_type: TrackType,
    /// Decoded (effect-processed) frame.
    pub frame: Frame,
    /// NDC transform (x,y centre-origin, +y up) from the segment clip.
    pub transform: Transform,
    /// Global opacity 0..1 (keyframed alpha x fades).
    pub alpha: f32,
    /// Per-pixel coverage 0..255 at frame resolution (chroma + masks).
    /// `None` = fully opaque.
    pub mask_alpha: Option<Vec<u8>>,
    /// Draw order.
    pub render_index: i64,
}

impl DrawNode {
    /// Convenience constructor for tests and simple callers (fully opaque).
    #[must_use]
    pub fn opaque(
        seg_id: cutora_model::SegmentId,
        track_type: TrackType,
        frame: Frame,
        transform: Transform,
        alpha: f32,
        render_index: i64,
    ) -> Self {
        Self { seg_id, track_type, frame, transform, alpha, mask_alpha: None, render_index }
    }
}

/// NDC transform.
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    /// Scale factors.
    pub scale: [f32; 2],
    /// NDC position.
    pub position: [f32; 2], // NDC
    /// Rotation degrees clockwise.
    pub rotation_deg: f32,
    /// Mirror flags.
    pub flip_h: bool,
    /// Mirror flags.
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
        if let Some(mask) = &node.mask_alpha {
            let need_m = node.frame.width as usize * node.frame.height as usize;
            if mask.len() < need_m {
                return Err(ComposeError::Other(format!(
                    "malformed mask {}x{} (need {need_m} bytes, got {})",
                    node.frame.width,
                    node.frame.height,
                    mask.len()
                )));
            }
        }
        blit_node(&mut out, width, height, node);
    }
    Ok(out)
}

fn blit_node(out: &mut [u8], width: u32, height: u32, node: &DrawNode) {
    let fw = node.frame.width as f32;
    let fh = node.frame.height as f32;
    if fw <= 0.0 || fh <= 0.0 {
        return;
    }
    // Fit scale to canvas (contain behaviour).
    let fit = (width as f32 / fw).min(height as f32 / fh);
    let sx = fit * node.transform.scale[0];
    let sy = fit * node.transform.scale[1];
    if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
        return;
    }
    let dw = fw * sx;
    let dh = fh * sy;
    if dw < 1.0 || dh < 1.0 {
        return;
    }
    // NDC -> px (centre origin, +y up -> flip to top-left down).
    let cx = (node.transform.position[0] + 1.0) * 0.5 * width as f32;
    let cy = (1.0 - node.transform.position[1]) * 0.5 * height as f32;
    let x0 = (cx - dw / 2.0).round() as i32;
    let y0 = (cy - dh / 2.0).round() as i32;
    let dw_i = dw.ceil() as i32;
    let dh_i = dh.ceil() as i32;
    // Inverse rotation (sample the source for each dest pixel).
    let rad = (-node.transform.rotation_deg).to_radians();
    let (sin, cos) = rad.sin_cos();
    let base_alpha = node.alpha.clamp(0.0, 1.0);
    if base_alpha <= 0.0 {
        return;
    }
    let fw_i = node.frame.width as i32;
    let fh_i = node.frame.height as i32;
    for ty in 0..dh_i {
        for tx in 0..dw_i {
            let px = x0 + tx;
            let py = y0 + ty;
            if px < 0 || px >= width as i32 || py < 0 || py >= height as i32 {
                continue;
            }
            // Dest-rect centred coords, inverse rotate + unflip.
            let nx = tx as f32 + 0.5 - dw / 2.0;
            let ny = ty as f32 + 0.5 - dh / 2.0;
            let mut rx = nx * cos - ny * sin;
            let mut ry = nx * sin + ny * cos;
            if node.transform.flip_h {
                rx = -rx;
            }
            if node.transform.flip_v {
                ry = -ry;
            }
            let fx = rx + dw / 2.0;
            let fy = ry + dh / 2.0;
            let src_x = (fx / dw * fw).floor() as i32;
            let src_y = (fy / dh * fh).floor() as i32;
            if src_x < 0 || src_x >= fw_i || src_y < 0 || src_y >= fh_i {
                continue;
            }
            let fi = (src_y as u32 * node.frame.width + src_x as u32) as usize * 3;
            if fi + 2 >= node.frame.rgb24.len() {
                continue;
            }
            let mut a = base_alpha;
            if let Some(mask) = &node.mask_alpha {
                let mi = (src_y as u32 * node.frame.width + src_x as u32) as usize;
                a *= mask[mi] as f32 / 255.0;
            }
            if a <= 0.0 {
                continue;
            }
            let src_r = node.frame.rgb24[fi];
            let src_g = node.frame.rgb24[fi + 1];
            let src_b = node.frame.rgb24[fi + 2];
            let base = (py as u32 * width + px as u32) as usize * 4;
            out[base] = ((1.0 - a) * out[base] as f32 + a * src_r as f32) as u8;
            out[base + 1] = ((1.0 - a) * out[base + 1] as f32 + a * src_g as f32) as u8;
            out[base + 2] = ((1.0 - a) * out[base + 2] as f32 + a * src_b as f32) as u8;
            out[base + 3] = 255;
        }
    }
}

#[derive(Debug, thiserror::Error)]
/// Compose failure (malformed frame/mask, never a panic).
pub enum ComposeError {
    /// Render rejected: malformed input.
    #[error("compose failed: {0}")]
    Other(String),
}

/// Render result.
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
        let nodes = vec![DrawNode::opaque(
            SegmentId::new(),
            TrackType::VideoMain,
            frame,
            Transform::default(),
            1.0,
            0,
        )];
        let out = compose_frame(&nodes, 8, 8).unwrap();
        assert_eq!(out.len(), 8 * 8 * 4);
        // centre pixel should be red.
        let base = (4 * 8 + 4) * 4;
        assert_eq!(&out[base..base + 3], &[255, 0, 0]);
    }

    #[test]
    fn mask_alpha_cuts_hole() {
        let frame = Frame {
            width: 2,
            height: 2,
            rgb24: vec![255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0],
        };
        // Mask: top-left transparent, rest opaque.
        let node = DrawNode {
            seg_id: SegmentId::new(),
            track_type: TrackType::VideoMain,
            frame,
            transform: Transform::default(),
            alpha: 1.0,
            mask_alpha: Some(vec![0, 255, 255, 255]),
            render_index: 0,
        };
        let out = compose_frame(&[node], 2, 2).unwrap();
        // Top-left stays black (background shows through).
        assert_eq!(&out[0..3], &[0, 0, 0]);
        // Top-right is red.
        assert_eq!(&out[4..7], &[255, 0, 0]);
    }

    #[test]
    fn flip_h_mirrors() {
        let frame = Frame {
            width: 2,
            height: 1,
            rgb24: vec![255, 0, 0, 0, 0, 255],
        };
        let node = DrawNode {
            seg_id: SegmentId::new(),
            track_type: TrackType::VideoMain,
            frame,
            transform: Transform { flip_h: true, ..Transform::default() },
            alpha: 1.0,
            mask_alpha: None,
            render_index: 0,
        };
        let out = compose_frame(&[node], 2, 1).unwrap();
        // Flipped: left pixel blue, right pixel red.
        assert_eq!(&out[0..3], &[0, 0, 255]);
        assert_eq!(&out[4..7], &[255, 0, 0]);
    }
}
