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
    assimp_convert, assimp_inspect, assimp_provider, compressed_tar_codec, exiftool,
    exiftool_inspect, exiftool_set_metadata, exiftool_strip_metadata, ffmpeg,
    ffmpeg_concat_manifest, ffmpeg_crop, ffmpeg_extract_audio, ffmpeg_extract_frame,
    ffmpeg_hardware_encode, ffmpeg_loudness_measure, ffmpeg_merge, ffmpeg_normalize,
    ffmpeg_normalize_with_measurement, ffmpeg_probe, ffmpeg_rotate, ffmpeg_subtitles,
    ffmpeg_transcode, ffmpeg_trim, fontforge_convert, fontforge_provider, fonttools_woff2_compress,
    fonttools_woff2_decompress, imagemagick, imagemagick_apply_profile, imagemagick_compress,
    imagemagick_convert, imagemagick_convert_colorspace, imagemagick_crop, imagemagick_flip,
    imagemagick_with_fallback,
    imagemagick_redact_flattened, imagemagick_resize, imagemagick_rotate,
    imagemagick_strip_profile, imagemagick_watermark, libreoffice, libreoffice_convert,
    libreoffice_document_to_pdf, mutool_clean_pdf, mutool_provider, ocrmypdf, ocrmypdf_provider,
    pandoc, pandoc_convert, pdftk_fill_form, pdftk_provider, qpdf, qpdf_check, qpdf_compress,
    qpdf_decrypt, qpdf_encrypt, qpdf_extract_pages, qpdf_form_annotation_inspect,
    qpdf_json_inspect, qpdf_merge, qpdf_reorder, qpdf_rotate, qpdf_split, seven_zip_create,
    seven_zip_extract, tesseract_ocr_pdf, unrar_extract, verapdf_provider, verapdf_validate,
    AssimpProvider, ExifToolProvider, ExternalProvider, FfmpegProvider, FontForgeProvider,
    ImageMagickProvider, LibreOfficeProvider, MuToolProvider, OcrMyPdfProvider, PandocProvider,
    PdftkProvider, QpdfProvider, VeraPdfProvider,
};
pub use error::ProviderError;
pub use model::{Capability, Invocation, Provider, ProviderDescriptor, ProviderStatus};
pub use runner::{CommandRunner, CommandSpec, ProcessOutput, SystemCommandRunner};
