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
    exiftool, exiftool_inspect, exiftool_strip_metadata, ffmpeg, ffmpeg_crop, ffmpeg_extract_audio,
    ffmpeg_extract_frame, ffmpeg_normalize, ffmpeg_probe, ffmpeg_rotate, ffmpeg_subtitles,
    ffmpeg_transcode, ffmpeg_trim, imagemagick, imagemagick_compress, imagemagick_convert,
    imagemagick_crop, imagemagick_flip, imagemagick_redact_flattened, imagemagick_resize,
    imagemagick_rotate, imagemagick_strip_profile, imagemagick_watermark, libreoffice,
    libreoffice_document_to_pdf, pandoc, pandoc_convert, qpdf, qpdf_check, qpdf_compress,
    qpdf_decrypt, qpdf_encrypt, qpdf_extract_pages, qpdf_json_inspect, qpdf_merge, qpdf_reorder,
    qpdf_rotate, qpdf_split, tesseract_ocr_pdf, ExifToolProvider, ExternalProvider, FfmpegProvider,
    ImageMagickProvider, LibreOfficeProvider, PandocProvider, QpdfProvider,
};
pub use error::ProviderError;
pub use model::{Capability, Invocation, Provider, ProviderDescriptor, ProviderStatus};
pub use runner::{CommandRunner, CommandSpec, ProcessOutput, SystemCommandRunner};
