//! Export job handle helpers.

use crate::ExportError;

pub fn encode_frames(
    _frames: Vec<Vec<u8>>,
) -> Result<crate::ExportResult, ExportError> {
    Err(ExportError::Encode("use encode_rawvideo with (time, frame) pairs".into()))
}

pub fn mux_container(
    _format: crate::ExportFormat,
    _inputs: Vec<std::path::PathBuf>,
    _output: std::path::PathBuf,
) -> Result<(), ExportError> {
    Err(ExportError::Encode("mux handled by ffmpeg CLI in encode_rawvideo".into()))
}
