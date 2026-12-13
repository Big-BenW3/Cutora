//! Validation: overlaps, material refs, durations.

use std::collections::HashSet;

/// Validation failure detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError(pub String);

/// Check overlaps (per lane), material resolution, non-negative durations.
pub fn validate_bundle(bundle: &cutora_model::ProjectBundle) -> Result<(), ValidationError> {
    let mats: HashSet<&str> = bundle.materials.iter().map(|m| m.id.as_str()).collect();
    for scene in &bundle.scenes {
        for track in &scene.tracks {
            let mut spans: Vec<(i64, i64, String)> = track
                .segments
                .iter()
                .map(|s| (s.target.start, s.target.end(), s.id.to_string()))
                .collect();
            spans.sort_by_key(|v| v.0);
            for w in spans.windows(2) {
                if w[0].1 > w[1].0 {
                    return Err(ValidationError(format!(
                        "overlap in track {}: {} vs {}",
                        track.id, w[0].2, w[1].2
                    )));
                }
            }
            for seg in &track.segments {
                if seg.target.duration < 0 {
                    return Err(ValidationError(format!("negative duration {}", seg.id)));
                }
                if !seg.material_id.is_empty() && !mats.contains(seg.material_id.as_str()) {
                    return Err(ValidationError(format!(
                        "missing material {} for segment {}",
                        seg.material_id, seg.id
                    )));
                }
            }
        }
    }
    Ok(())
}
