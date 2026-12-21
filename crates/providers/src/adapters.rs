use crate::runner::{build_spec, CommandRunner};
use crate::{
    Capability, CommandSpec, Invocation, ProcessOutput, Provider, ProviderDescriptor,
    ProviderError, ProviderStatus, SystemCommandRunner,
};
use std::path::{Path, PathBuf};

/// Build an FFmpeg transcode invocation.
///
/// The returned values are kept as separate arguments and are never passed
/// through a shell. `-y` is intentional: callers should choose a distinct
/// output path or explicitly use the operation's overwrite semantics.
pub fn ffmpeg_transcode(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        input,
        output,
    ]))
}

/// Build an FFmpeg metadata/stream probe invocation producing JSON on stdout.
pub fn ffmpeg_probe(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    Ok(Invocation::new(vec![
        "-v",
        "error",
        "-show_format",
        "-show_streams",
        "-of",
        "json",
        &input,
    ]))
}

/// Build an FFmpeg invocation that removes video and writes the audio stream.
pub fn ffmpeg_extract_audio(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        input,
        "-vn".to_owned(),
        output,
    ]))
}

/// Build a headless LibreOffice document-to-PDF conversion.
///
/// LibreOffice chooses the output filename from the input stem. The supplied
/// output is therefore validated as the expected destination, while its
/// parent directory is passed using `--outdir`.
pub fn libreoffice_document_to_pdf(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("libreoffice", input.as_ref())?;
    let output_path = output.as_ref();
    let _output = validate_output("libreoffice", output_path, std::slice::from_ref(&input))?;
    if output_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("pdf"))
        != Some(true)
    {
        return Err(ProviderError::InvalidPath {
            provider: "libreoffice",
            path: output_path.to_path_buf(),
            message: "document output must use a .pdf extension",
        });
    }
    let outdir = output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Ok(Invocation::new(vec![
        "--headless",
        "--convert-to",
        "pdf",
        "--outdir",
        &path_text(outdir),
        input.as_str(),
    ]))
}

/// Build a QPDF page-merge invocation.
pub fn qpdf_merge(
    inputs: &[impl AsRef<Path>],
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    if inputs.is_empty() {
        return Err(ProviderError::InvalidPath {
            provider: "qpdf",
            path: PathBuf::new(),
            message: "merge requires at least one input",
        });
    }
    let inputs: Vec<String> = inputs
        .iter()
        .map(|path| validate_input("qpdf", path.as_ref()))
        .collect::<Result<_, _>>()?;
    let output = validate_output("qpdf", output.as_ref(), &inputs)?;
    let mut args = vec!["--empty".to_owned(), "--pages".to_owned()];
    args.extend(inputs);
    args.extend(["--".to_owned(), output]);
    Ok(Invocation::new(args))
}

/// Build a QPDF structural validation invocation.
pub fn qpdf_check(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    Ok(Invocation::new(vec!["--check", input.as_str()]))
}

/// Build an ImageMagick image conversion invocation.
pub fn imagemagick_convert(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![input, output]))
}

/// Build a Pandoc document conversion invocation.
pub fn pandoc_convert(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("pandoc", input.as_ref())?;
    let output = validate_output("pandoc", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![input, "-o".to_owned(), output]))
}

/// Build an ExifTool JSON metadata inspection invocation.
pub fn exiftool_inspect(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("exiftool", input.as_ref())?;
    Ok(Invocation::new(vec!["-j", input.as_str()]))
}

/// Build an ExifTool metadata-stripping invocation writing to a separate output file.
pub fn exiftool_strip_metadata(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("exiftool", input.as_ref())?;
    let output = validate_output("exiftool", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-all=".to_owned(),
        "-o".to_owned(),
        output,
        input,
    ]))
}

/// Build an ImageMagick resize invocation (e.g. geometry `800x600`).
pub fn imagemagick_resize(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    geometry: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-resize".to_owned(),
        geometry.to_owned(),
        output,
    ]))
}

/// Build an ImageMagick crop invocation (e.g. geometry `320x240+10+10`).
pub fn imagemagick_crop(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    geometry: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-crop".to_owned(),
        geometry.to_owned(),
        "+repage".to_owned(),
        output,
    ]))
}

/// Build an ImageMagick rotate invocation (degrees).
pub fn imagemagick_rotate(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    degrees: i32,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-rotate".to_owned(),
        degrees.to_string(),
        output,
    ]))
}

/// Build an ImageMagick quality-compression invocation (`1..=100`).
pub fn imagemagick_compress(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    quality: u8,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-quality".to_owned(),
        quality.clamp(1, 100).to_string(),
        output,
    ]))
}

/// Build a flattened permanent redaction invocation using ImageMagick.
pub fn imagemagick_redact_flattened(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    let rect = format!("rectangle {x},{y} {},{}", x + width, y + height);
    Ok(Invocation::new(vec![
        "-density".to_owned(),
        "150".to_owned(),
        input,
        "-fill".to_owned(),
        "black".to_owned(),
        "-draw".to_owned(),
        rect,
        output,
    ]))
}

/// Build an FFmpeg trim invocation (`start` and `duration` as seconds or `HH:MM:SS`).
pub fn ffmpeg_trim(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    start: &str,
    duration: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-ss".to_owned(),
        start.to_owned(),
        "-t".to_owned(),
        duration.to_owned(),
        "-i".to_owned(),
        input,
        output,
    ]))
}

/// Build an FFmpeg loudness-normalization invocation.
pub fn ffmpeg_normalize(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        input,
        "-af".to_owned(),
        "loudnorm".to_owned(),
        output,
    ]))
}

/// Build a QPDF page-rotation invocation (`angle` e.g. `+90`, `pages` e.g. `1-z`).
pub fn qpdf_rotate(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    angle: &str,
    pages: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        format!("--rotate={angle}:{pages}"),
        input,
        output,
    ]))
}

/// Build a QPDF page-extraction invocation (`pages` e.g. `1-3`).
pub fn qpdf_extract_pages(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    pages: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "--empty".to_owned(),
        "--pages".to_owned(),
        input,
        pages.to_owned(),
        "--".to_owned(),
        output,
    ]))
}

/// Build a QPDF stream-compression invocation.
pub fn qpdf_compress(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "--object-streams=generate".to_owned(),
        "--compress-streams=y".to_owned(),
        "--recompress-flate".to_owned(),
        input,
        output,
    ]))
}

/// Build a QPDF AES-256 encryption invocation.
pub fn qpdf_encrypt(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    user_password: &str,
    owner_password: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "--encrypt".to_owned(),
        user_password.to_owned(),
        owner_password.to_owned(),
        "256".to_owned(),
        "--".to_owned(),
        input,
        output,
    ]))
}

/// Build a QPDF authorized decryption invocation.
pub fn qpdf_decrypt(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    password: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        format!("--password={password}"),
        "--decrypt".to_owned(),
        input,
        output,
    ]))
}

/// Build an ImageMagick flip invocation (`horizontal` or `vertical`).
pub fn imagemagick_flip(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    vertical: bool,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        if vertical { "-flip" } else { "-flop" }.to_owned(),
        output,
    ]))
}

/// Build an ImageMagick text-watermark invocation.
pub fn imagemagick_watermark(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    label: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-gravity".to_owned(),
        "SouthEast".to_owned(),
        "-pointsize".to_owned(),
        "18".to_owned(),
        "-fill".to_owned(),
        "rgba(255,255,255,0.7)".to_owned(),
        "-annotate".to_owned(),
        "+12+12".to_owned(),
        label.to_owned(),
        output,
    ]))
}

/// Build an ImageMagick color-profile / metadata-strip invocation.
pub fn imagemagick_strip_profile(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![input, "-strip".to_owned(), output]))
}

/// Build an FFmpeg single-frame extraction invocation at timestamp `ts`.
pub fn ffmpeg_extract_frame(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    timestamp: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-ss".to_owned(),
        timestamp.to_owned(),
        "-i".to_owned(),
        input,
        "-vframes".to_owned(),
        "1".to_owned(),
        output,
    ]))
}

/// Build a QPDF split-pages invocation (`--split-pages=1` into `out_pattern`, e.g. `page-%d.pdf`).
pub fn qpdf_split(
    input: impl AsRef<Path>,
    output_pattern: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output(
        "qpdf",
        output_pattern.as_ref(),
        std::slice::from_ref(&input),
    )?;
    Ok(Invocation::new(vec![
        "--split-pages=1".to_owned(),
        input,
        output,
    ]))
}

/// Build a QPDF page-reorder / selection invocation (`--empty --pages input pages -- output`).
pub fn qpdf_reorder(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    pages: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    let output = validate_output("qpdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "--empty".to_owned(),
        "--pages".to_owned(),
        input,
        pages.to_owned(),
        "--".to_owned(),
        output,
    ]))
}

/// Build an FFmpeg video crop invocation (`-vf crop=W:H:X:Y`).
pub fn ffmpeg_crop(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    crop_expr: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        input,
        "-vf".to_owned(),
        format!("crop={crop_expr}"),
        output,
    ]))
}

/// Build an FFmpeg video rotation invocation (`transpose=1` for 90cw, `2` for 90ccw, `hflip,vflip` for 180).
pub fn ffmpeg_rotate(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    degrees: i32,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    let filter = match degrees.rem_euclid(360) {
        90 => "transpose=1",
        180 => "hflip,vflip",
        270 => "transpose=2",
        _ => "null",
    };
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        input,
        "-vf".to_owned(),
        filter.to_owned(),
        output,
    ]))
}

/// Build an FFmpeg soft-subtitle muxing invocation.
pub fn ffmpeg_subtitles(
    video_input: impl AsRef<Path>,
    subtitle_input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let video = validate_input("ffmpeg", video_input.as_ref())?;
    let subs = validate_input("ffmpeg", subtitle_input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), &[video.clone(), subs.clone()])?;
    Ok(Invocation::new(vec![
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        video,
        "-i".to_owned(),
        subs,
        "-c".to_owned(),
        "copy".to_owned(),
        output,
    ]))
}

/// Build a QPDF `--json` structural, form, and metadata inspection invocation.
pub fn qpdf_json_inspect(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("qpdf", input.as_ref())?;
    Ok(Invocation::new(vec!["--json".to_owned(), input]))
}

/// Build a Tesseract OCR invocation producing a searchable PDF (`output_stem.pdf`).
pub fn tesseract_ocr_pdf(
    input: impl AsRef<Path>,
    output_stem: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("tesseract", input.as_ref())?;
    let stem = validate_output(
        "tesseract",
        output_stem.as_ref(),
        std::slice::from_ref(&input),
    )?;
    Ok(Invocation::new(vec![input, stem, "pdf".to_owned()]))
}

fn validate_input(provider: &'static str, path: &Path) -> Result<String, ProviderError> {
    validate_path(provider, path, "input path must not be empty")
}

fn validate_output(
    provider: &'static str,
    path: &Path,
    inputs: &[String],
) -> Result<String, ProviderError> {
    let output = validate_path(provider, path, "output path must not be empty")?;
    if inputs.iter().any(|input| input == &output) {
        return Err(ProviderError::InvalidPath {
            provider,
            path: path.to_path_buf(),
            message: "output path must differ from every input",
        });
    }
    Ok(output)
}

fn validate_path(
    provider: &'static str,
    path: &Path,
    empty_message: &'static str,
) -> Result<String, ProviderError> {
    if path.as_os_str().is_empty() {
        return Err(ProviderError::InvalidPath {
            provider,
            path: path.to_path_buf(),
            message: empty_message,
        });
    }
    let text = path.to_string_lossy();
    if text.contains('\0') {
        return Err(ProviderError::InvalidPath {
            provider,
            path: path.to_path_buf(),
            message: "path must not contain NUL",
        });
    }
    if text.chars().any(|character| character.is_control()) {
        return Err(ProviderError::InvalidPath {
            provider,
            path: path.to_path_buf(),
            message: "path must not contain control characters",
        });
    }
    Ok(text.into_owned())
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

const FFMPEG_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "transcode",
        description: "Transcode audio and video",
    },
    Capability {
        id: "probe",
        description: "Inspect multimedia streams and metadata",
    },
    Capability {
        id: "extract-audio",
        description: "Extract an audio stream from media",
    },
];
const LIBREOFFICE_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "document-convert",
        description: "Convert office documents through headless LibreOffice",
    },
    Capability {
        id: "document-export-pdf",
        description: "Export supported documents to PDF",
    },
];
const QPDF_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "pdf-linearize",
        description: "Linearize PDF files",
    },
    Capability {
        id: "pdf-merge",
        description: "Merge PDF files",
    },
    Capability {
        id: "pdf-inspect",
        description: "Inspect PDF structure",
    },
];
const IMAGEMAGICK_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "image-convert",
        description: "Convert and resize raster and vector images",
    },
    Capability {
        id: "image-compress",
        description: "Re-encode and compress images",
    },
];
const PANDOC_CAPABILITIES: &[Capability] = &[Capability {
    id: "markup-convert",
    description: "Convert Markdown, HTML, LaTeX, EPUB, and DOCX documents",
}];
const EXIFTOOL_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "metadata-inspect",
        description: "Inspect EXIF, XMP, and IPTC metadata as JSON",
    },
    Capability {
        id: "metadata-strip",
        description: "Remove embedded metadata into a new file",
    },
];

#[derive(Debug, Clone)]
pub struct ExternalProvider<R> {
    descriptor: ProviderDescriptor,
    executable: PathBuf,
    runner: R,
}

impl<R> ExternalProvider<R> {
    pub fn new(descriptor: ProviderDescriptor, executable: impl Into<PathBuf>, runner: R) -> Self {
        Self {
            descriptor,
            executable: executable.into(),
            runner,
        }
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    fn command(&self, args: &[String]) -> CommandSpec {
        build_spec(&self.executable, args)
    }
}

impl<R: CommandRunner> Provider for ExternalProvider<R> {
    fn descriptor(&self) -> ProviderDescriptor {
        self.descriptor
    }

    fn discover(&self) -> ProviderStatus {
        let flag = match self.descriptor.id {
            "ffmpeg" => "-version",
            "exiftool" => "-ver",
            _ => "--version",
        };
        let probe = self.runner.run(&self.command(&[flag.into()]));
        match probe {
            Ok(output) if output.status == Some(0) => ProviderStatus {
                descriptor: self.descriptor,
                available: true,
                version: first_line(&output.stdout).or_else(|| first_line(&output.stderr)),
                detail: output.stdout.trim().to_owned(),
            },
            Ok(output) => ProviderStatus {
                descriptor: self.descriptor,
                available: false,
                version: None,
                detail: format!(
                    "version probe exited with {:?}: {}",
                    output.status,
                    output.stderr.trim()
                ),
            },
            Err(error) => ProviderStatus {
                descriptor: self.descriptor,
                available: false,
                version: None,
                detail: error.to_string(),
            },
        }
    }

    fn execute(&self, invocation: &Invocation) -> Result<ProcessOutput, ProviderError> {
        let output = self.runner.run(&self.command(&invocation.args))?;
        if output.status != Some(0) {
            return Err(ProviderError::Failed {
                provider: self.descriptor.id,
                status: output.status,
                stderr: output.stderr.clone(),
            });
        }
        Ok(output)
    }
}

pub type FfmpegProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type LibreOfficeProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type QpdfProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type ImageMagickProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type PandocProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type ExifToolProvider<R = SystemCommandRunner> = ExternalProvider<R>;

pub fn ffmpeg<R>(executable: impl Into<PathBuf>, runner: R) -> FfmpegProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "ffmpeg",
            display_name: "FFmpeg",
            executable: "ffmpeg",
            capabilities: FFMPEG_CAPABILITIES,
        },
        executable,
        runner,
    )
}

pub fn libreoffice<R>(executable: impl Into<PathBuf>, runner: R) -> LibreOfficeProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "libreoffice",
            display_name: "LibreOffice",
            executable: "libreoffice",
            capabilities: LIBREOFFICE_CAPABILITIES,
        },
        executable,
        runner,
    )
}

pub fn qpdf<R>(executable: impl Into<PathBuf>, runner: R) -> QpdfProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "qpdf",
            display_name: "QPDF",
            executable: "qpdf",
            capabilities: QPDF_CAPABILITIES,
        },
        executable,
        runner,
    )
}

pub fn imagemagick<R>(executable: impl Into<PathBuf>, runner: R) -> ImageMagickProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "imagemagick",
            display_name: "ImageMagick",
            executable: "magick",
            capabilities: IMAGEMAGICK_CAPABILITIES,
        },
        executable,
        runner,
    )
}

pub fn pandoc<R>(executable: impl Into<PathBuf>, runner: R) -> PandocProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "pandoc",
            display_name: "Pandoc",
            executable: "pandoc",
            capabilities: PANDOC_CAPABILITIES,
        },
        executable,
        runner,
    )
}

pub fn exiftool<R>(executable: impl Into<PathBuf>, runner: R) -> ExifToolProvider<R> {
    ExternalProvider::new(
        ProviderDescriptor {
            id: "exiftool",
            display_name: "ExifTool",
            executable: "exiftool",
            capabilities: EXIFTOOL_CAPABILITIES,
        },
        executable,
        runner,
    )
}

fn first_line(value: &str) -> Option<String> {
    value
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct FakeRunner {
        calls: Arc<Mutex<Vec<CommandSpec>>>,
        response: ProcessOutput,
    }

    impl FakeRunner {
        fn with(response: ProcessOutput) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                response,
            }
        }
        fn calls(&self) -> Vec<CommandSpec> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl CommandRunner for FakeRunner {
        fn run(&self, spec: &CommandSpec) -> Result<ProcessOutput, ProviderError> {
            self.calls.lock().unwrap().push(spec.clone());
            Ok(self.response.clone())
        }
    }

    #[test]
    fn discovery_reports_version_and_passes_structured_args() {
        let fake = FakeRunner::with(ProcessOutput {
            status: Some(0),
            stdout: "ffmpeg version 7.0\n".into(),
            stderr: String::new(),
        });
        let provider = ffmpeg("fake-ffmpeg", fake.clone());
        let status = provider.discover();
        assert!(status.available);
        assert_eq!(status.version.as_deref(), Some("ffmpeg version 7.0"));

        provider
            .execute(&Invocation::new([
                "-i",
                "input file.mp4",
                "output file.webm",
            ]))
            .unwrap();
        let calls = fake.calls();
        assert_eq!(calls[0].args, vec!["-version"]);
        assert_eq!(
            calls[1].args,
            vec!["-i", "input file.mp4", "output file.webm"]
        );
    }

    #[test]
    fn failed_process_is_returned_as_provider_error() {
        let fake = FakeRunner::with(ProcessOutput {
            status: Some(2),
            stdout: String::new(),
            stderr: "bad input".into(),
        });
        let provider = qpdf("fake-qpdf", fake);
        let error = provider
            .execute(&Invocation::new(["--check", "bad.pdf"]))
            .unwrap_err();
        assert!(error.to_string().contains("qpdf failed"));
        assert!(error.to_string().contains("bad input"));
    }

    #[test]
    fn unavailable_probe_is_reported_without_panicking() {
        let fake = FakeRunner::with(ProcessOutput {
            status: Some(127),
            stdout: String::new(),
            stderr: "not found".into(),
        });
        let provider = libreoffice("fake-libreoffice", fake);
        let status = provider.discover();
        assert!(!status.available);
        assert!(status.detail.contains("not found"));
    }
}
