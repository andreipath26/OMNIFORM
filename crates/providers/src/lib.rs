//! Safe, platform-independent adapters for external file-processing providers.
//!
//! Providers deliberately receive arguments as structured values and invoke an
//! executable directly. No shell is involved, so input paths and other values
//! cannot be interpreted as shell syntax by this crate.

mod adapters;
mod error;
mod model;
mod runner;

pub use adapters::{
    ffmpeg, ffmpeg_extract_audio, ffmpeg_probe, ffmpeg_transcode, libreoffice,
    libreoffice_document_to_pdf, qpdf, qpdf_check, qpdf_merge, ExternalProvider, FfmpegProvider,
    LibreOfficeProvider, QpdfProvider,
};
pub use error::ProviderError;
pub use model::{Capability, Invocation, Provider, ProviderDescriptor, ProviderStatus};
pub use runner::{CommandRunner, CommandSpec, ProcessOutput, SystemCommandRunner};
