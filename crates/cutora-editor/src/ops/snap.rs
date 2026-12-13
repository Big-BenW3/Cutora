//! Magnet snap candidates: edges, playhead, markers.

/// Snap `t` to nearest candidate within `threshold_us`.
#[allow(dead_code)]
#[must_use]
pub fn snap(t: i64, candidates: &[i64], threshold_us: i64) -> i64 {
    let mut best = t;
    let mut best_dist = threshold_us;
    for c in candidates {
        let d = (t - *c).abs();
        if d <= best_dist {
            best_dist = d;
            best = *c;
        }
    }
    best
}

/// Collect edge candidates for a scene (segment edges + 0).
#[allow(dead_code)]
#[must_use]
pub fn edge_candidates(bundle: &cutora_model::ProjectBundle) -> Vec<i64> {
    let mut out = vec![0];
    for scene in &bundle.scenes {
        for track in &scene.tracks {
            for seg in &track.segments {
                out.push(seg.target.start);
                out.push(seg.target.end());
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}
