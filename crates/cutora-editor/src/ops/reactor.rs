//! Post-dispatch reactor: prune empty overlay/audio lanes, keep main.

/// Remove empty non-main lanes (main lane always survives).
pub fn after_each(bundle: &mut cutora_model::ProjectBundle) {
    for scene in &mut bundle.scenes {
        scene.tracks.retain(|t| {
            matches!(
                t.track_type,
                cutora_model::scene::TrackType::VideoMain
            ) || !t.segments.is_empty()
        });
        // Keep segments sorted.
        for track in &mut scene.tracks {
            track.segments.sort_by_key(|s| s.target.start);
        }
    }
}
