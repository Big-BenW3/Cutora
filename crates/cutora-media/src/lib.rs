//! Media I/O: probe, decode, seek, thumbnails, waveforms.
//!
//! The real backend drives the pinned FFmpeg 8.1.3 `ffmpeg`/`ffprobe` CLIs
//! as subprocesses (see `ffmpeg.rs`): no in-process linking, so this stays
//! LGPL-clean, needs no unsafe, and every code path is unit-testable.
//! The stub backend is always available for tests and headless CI.

mod errors;
mod ffmpeg;
mod ports;
mod stub;
mod types;

pub use errors::MediaError;
pub use ffmpeg::{
    MIX_RATE, WAVE_RATE, audio_f32, decode_frame_at, decode_interpolated_frame,
    interpolate_args, parse_probe_json, peaks_from_mono, pick_middle_frame, probe_with,
    read_f32le_frames, read_raw_frame, thumb_png, us_to_sec, FfmpegBins, FfmpegMedia,
    StreamDecoder,
};
pub use ports::{DecodeBackend, ProbeBackend, ThumbBackend, WaveBackend};
pub use stub::{StubDecode, StubProbe};
pub use types::{AssetId, Frame, ProbeInfo, StreamInfo};

pub type Result<T> = std::result::Result<T, MediaError>;
