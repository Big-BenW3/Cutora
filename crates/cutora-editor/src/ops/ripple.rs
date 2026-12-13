//! Ripple close-gap: shift later clips left after delete.

/// Shift clips starting at/after `gap_start` left by `gap_dur`.
pub fn close_gap(
    track: &mut cutora_model::scene::Track,
    gap_start: i64,
    gap_dur: i64,
) {
    for seg in &mut track.segments {
        if seg.target.start >= gap_start + gap_dur {
            seg.target.start -= gap_dur;
        }
    }
    track.segments.sort_by_key(|s| s.target.start);
}
