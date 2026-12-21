//! Safe, platform-independent adapters for external file-processing providers.
//!
//! Providers deliberately receive arguments as structured values and invoke an
//! executable directly. No shell is involved, so input paths and other values
//! cannot be interpreted as shell syntax by this crate.

mod adapters;
mod error;
mod model;
mod runner;

pub use adapters::{ffmpeg, libreoffice, qpdf, ExternalProvider, FfmpegProvider, LibreOfficeProvider, QpdfProvider};
pub use error::ProviderError;
pub use model::{Capability, Invocation, Provider, ProviderDescriptor, ProviderStatus};
pub use runner::{CommandRunner, CommandSpec, ProcessOutput, SystemCommandRunner};
