//! Timeline gestures → editor commands. Pure mapping, headless-tested.
//!
//! Pointer/keyboard input never mutates the timeline directly: every gesture
//! builds a [`cutora_editor::Command`] and goes through `Editor::dispatch`,
//! exactly like CLI/MCP actions. Dragging a clip middle moves it (`Move`
//! with member offsets preserved by the caller), dragging an edge trims,
//! scissors splits, Delete removes (ripple when enabled).

use cutora_editor::{Command, Edge};
use cutora_model::ids::{SegmentId, TrackId};

/// Which edge of a clip is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipEdge {
    /// Head (left) edge.
    Head,
    /// Tail (right) edge.
    Tail,
}

impl From<ClipEdge> for Edge {
    fn from(e: ClipEdge) -> Self {
        match e {
            ClipEdge::Head => Edge::Head,
            ClipEdge::Tail => Edge::Tail,
        }
    }
}

/// A pointer gesture on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gesture {
    /// Drag clip body by `delta_us` (caller adds member offsets for groups).
    DragMiddle {
        /// Clip being dragged.
        seg: SegmentId,
        /// Signed delta, µs.
        delta_us: i64,
        /// Clip start before drag, µs.
        from_us: i64,
    },
    /// Drag a clip edge to an absolute timeline position.
    DragEdge {
        /// Clip being trimmed.
        seg: SegmentId,
        /// Edge under the pointer.
        edge: ClipEdge,
        /// Absolute drop position, µs.
        to_us: i64,
    },
    /// Scissors / `S` at an absolute timeline position.
    Scissors {
        /// Clip under the playhead.
        seg: SegmentId,
        /// Absolute split point, µs.
        at_us: i64,
    },
    /// Delete / trash (ripple when enabled).
    Delete {
        /// Clip to remove.
        seg: SegmentId,
        /// Close the gap afterwards.
        ripple: bool,
    },
    /// Move a clip to another lane at an absolute position.
    MoveToTrack {
        /// Clip being moved.
        seg: SegmentId,
        /// Absolute drop position, µs.
        to_us: i64,
        /// Destination lane.
        to_track: TrackId,
    },
}

impl Gesture {
    /// Map the gesture to the single editor command it performs.
    /// Time is quantised to frames on dispatch (see `cutora_editor`).
    #[must_use]
    pub fn to_command(self) -> Command {
        match self {
            Gesture::DragMiddle { seg, delta_us, from_us } => Command::Move {
                seg,
                to_us: from_us + delta_us,
                to_track: None,
            },
            Gesture::DragEdge { seg, edge, to_us } => Command::Trim {
                seg,
                edge: edge.into(),
                to_us,
            },
            Gesture::Scissors { seg, at_us } => Command::Split { seg, at_us },
            Gesture::Delete { seg, ripple } => Command::Delete { seg, ripple },
            Gesture::MoveToTrack { seg, to_us, to_track } => Command::Move {
                seg,
                to_us,
                to_track: Some(to_track),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_middle_becomes_move() {
        let seg = SegmentId::new();
        let cmd = Gesture::DragMiddle { seg, delta_us: 2_000_000, from_us: 1_000_000 }.to_command();
        assert_eq!(
            cmd,
            Command::Move { seg, to_us: 3_000_000, to_track: None }
        );
    }

    #[test]
    fn drag_edge_becomes_trim() {
        let seg = SegmentId::new();
        let cmd = Gesture::DragEdge { seg, edge: ClipEdge::Head, to_us: 500_000 }.to_command();
        assert_eq!(
            cmd,
            Command::Trim { seg, edge: Edge::Head, to_us: 500_000 }
        );
        let cmd = Gesture::DragEdge { seg, edge: ClipEdge::Tail, to_us: 9_000_000 }.to_command();
        assert_eq!(
            cmd,
            Command::Trim { seg, edge: Edge::Tail, to_us: 9_000_000 }
        );
    }

    #[test]
    fn scissors_becomes_split() {
        let seg = SegmentId::new();
        let cmd = Gesture::Scissors { seg, at_us: 4_000_000 }.to_command();
        assert_eq!(cmd, Command::Split { seg, at_us: 4_000_000 });
    }

    #[test]
    fn delete_maps_ripple_flag() {
        let seg = SegmentId::new();
        let cmd = Gesture::Delete { seg, ripple: true }.to_command();
        assert_eq!(cmd, Command::Delete { seg, ripple: true });
    }

    #[test]
    fn move_to_track_maps_destination() {
        let seg = SegmentId::new();
        let track = TrackId::new();
        let cmd = Gesture::MoveToTrack { seg, to_us: 2_000_000, to_track: track }.to_command();
        assert_eq!(
            cmd,
            Command::Move { seg, to_us: 2_000_000, to_track: Some(track) }
        );
    }
}
