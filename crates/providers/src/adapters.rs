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

/// Build an ExifTool metadata-write invocation that preserves the source and
/// writes a derived output file.
pub fn exiftool_set_metadata(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    title: &str,
    author: &str,
    description: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("exiftool", input.as_ref())?;
    let output = validate_output("exiftool", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        format!("-Title={title}"),
        format!("-Author={author}"),
        format!("-Description={description}"),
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

/// Build an FFmpeg concat-demuxer invocation. The manifest must contain one
/// `file` directive per input and is treated as data, never as shell syntax.
pub fn ffmpeg_concat_manifest(
    manifest: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let manifest = validate_input("ffmpeg", manifest.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&manifest))?;
    Ok(Invocation::new(vec![
        "-nostdin".into(),
        "-y".into(),
        "-f".into(),
        "concat".into(),
        "-safe".into(),
        "0".into(),
        "-i".into(),
        manifest,
        "-c".into(),
        "copy".into(),
        output,
    ]))
}

/// Build an FFmpeg concat-filter invocation for a set of media inputs. This
/// works for independently encoded files and re-encodes the result.
pub fn ffmpeg_merge(
    inputs: &[impl AsRef<Path>],
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    if inputs.len() < 2 {
        return Err(ProviderError::InvalidPath {
            provider: "ffmpeg",
            path: output.as_ref().to_path_buf(),
            message: "merge requires at least two inputs",
        });
    }
    let inputs: Vec<String> = inputs
        .iter()
        .map(|p| validate_input("ffmpeg", p.as_ref()))
        .collect::<Result<_, _>>()?;
    let output = validate_output("ffmpeg", output.as_ref(), &inputs)?;
    let mut args = vec!["-nostdin".into(), "-y".into()];
    for input in &inputs {
        args.extend(["-i".into(), input.clone()]);
    }
    let n = inputs.len();
    let mut filter = String::new();
    for i in 0..n {
        filter.push_str(&format!("[{i}:v:0][{i}:a:0]"));
    }
    filter.push_str(&format!("concat=n={n}:v=1:a=1[outv][outa]"));
    args.extend([
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[outv]".into(),
        "-map".into(),
        "[outa]".into(),
        output,
    ]);
    Ok(Invocation::new(args))
}

/// Build a two-pass loudness measurement invocation. Feed the JSON output to
/// [`ffmpeg_normalize_with_measurement`] for deterministic normalization.
pub fn ffmpeg_loudness_measure(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    Ok(Invocation::new(vec![
        "-nostdin".into(),
        "-i".into(),
        input,
        "-af".into(),
        "loudnorm=print_format=json".into(),
        "-f".into(),
        "null".into(),
        "-".into(),
    ]))
}

/// Build an FFmpeg loudness-normalization invocation using measured values.
pub fn ffmpeg_normalize_with_measurement(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    measurement: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    let filter = format!("loudnorm={measurement}");
    Ok(Invocation::new(vec![
        "-nostdin".into(),
        "-y".into(),
        "-i".into(),
        input,
        "-af".into(),
        filter,
        output,
    ]))
}

/// Build an FFmpeg invocation using an explicitly selected hardware encoder.
/// The encoder is not guessed: callers must probe `ffmpeg -encoders` first.
pub fn ffmpeg_hardware_encode(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    video_encoder: &str,
) -> Result<Invocation, ProviderError> {
    if video_encoder.trim().is_empty()
        || video_encoder
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ProviderError::InvalidPath {
            provider: "ffmpeg",
            path: output.as_ref().to_path_buf(),
            message: "invalid hardware encoder",
        });
    }
    let input = validate_input("ffmpeg", input.as_ref())?;
    let output = validate_output("ffmpeg", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-nostdin".into(),
        "-y".into(),
        "-i".into(),
        input,
        "-c:v".into(),
        video_encoder.to_owned(),
        "-c:a".into(),
        "copy".into(),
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

/// Apply an ICC profile to an image and write a derived output.
pub fn imagemagick_apply_profile(
    input: impl AsRef<Path>,
    profile: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("imagemagick", input.as_ref())?;
    let profile = validate_input("imagemagick", profile.as_ref())?;
    let output = validate_output(
        "imagemagick",
        output.as_ref(),
        &[input.clone(), profile.clone()],
    )?;
    Ok(Invocation::new(vec![
        input,
        "-profile".into(),
        profile,
        output,
    ]))
}

/// Convert an image into an explicitly selected ImageMagick colorspace.
pub fn imagemagick_convert_colorspace(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    colorspace: &str,
) -> Result<Invocation, ProviderError> {
    if colorspace.trim().is_empty()
        || colorspace
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(ProviderError::InvalidPath {
            provider: "imagemagick",
            path: output.as_ref().to_path_buf(),
            message: "invalid colorspace",
        });
    }
    let input = validate_input("imagemagick", input.as_ref())?;
    let output = validate_output("imagemagick", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        input,
        "-colorspace".into(),
        colorspace.to_owned(),
        output,
    ]))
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

/// OCR a PDF and produce a searchable PDF/A output with OCRmyPDF.
pub fn ocrmypdf(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("ocrmypdf", input.as_ref())?;
    let output = validate_output("ocrmypdf", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "--deskew".into(),
        "--output-type".into(),
        "pdfa-2".into(),
        input,
        output,
    ]))
}

/// Fill a PDF AcroForm from an FDF file, optionally flattening the result.
pub fn pdftk_fill_form(
    input: impl AsRef<Path>,
    fdf: impl AsRef<Path>,
    output: impl AsRef<Path>,
    flatten: bool,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("pdftk", input.as_ref())?;
    let fdf = validate_input("pdftk", fdf.as_ref())?;
    let output = validate_output("pdftk", output.as_ref(), &[input.clone(), fdf.clone()])?;
    let mut args = vec![input, "fill_form".into(), fdf, "output".into(), output];
    if flatten {
        args.push("flatten".into());
    }
    Ok(Invocation::new(args))
}

/// Inspect PDF annotations and AcroForm fields using qpdf's machine-readable output.
pub fn qpdf_form_annotation_inspect(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    qpdf_json_inspect(input)
}

/// Validate a PDF/A file with veraPDF. The result is intentionally stdout JSON
/// so callers can retain the complete validation report.
pub fn verapdf_validate(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("verapdf", input.as_ref())?;
    Ok(Invocation::new(vec![
        "--format".into(),
        "json".into(),
        input,
    ]))
}

/// Build a MuPDF annotation-preserving PDF rewrite/repair invocation.
pub fn mutool_clean_pdf(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("mutool", input.as_ref())?;
    let output = validate_output("mutool", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "clean".into(),
        "-gggg".into(),
        input,
        output,
    ]))
}

/// Convert Office/ODF/RTF documents to a selected LibreOffice export format.
pub fn libreoffice_convert(
    input: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
    format: &str,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("libreoffice", input.as_ref())?;
    let output_dir = validate_path(
        "libreoffice",
        output_dir.as_ref(),
        "output directory must not be empty",
    )?;
    if format.is_empty() || format.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ProviderError::InvalidPath {
            provider: "libreoffice",
            path: output_dir.into(),
            message: "invalid export format",
        });
    }
    Ok(Invocation::new(vec![
        "--headless".into(),
        "--convert-to".into(),
        format.to_owned(),
        "--outdir".into(),
        output_dir,
        input,
    ]))
}

/// Build a 7-Zip extraction invocation. Extraction must be followed by the
/// core archive validator before files are exposed to the user.
pub fn seven_zip_extract(
    input: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("7z", input.as_ref())?;
    let output_dir = validate_path(
        "7z",
        output_dir.as_ref(),
        "output directory must not be empty",
    )?;
    Ok(Invocation::new(vec![
        "x".into(),
        "-y".into(),
        "-bd".into(),
        format!("-o{output_dir}"),
        input,
    ]))
}

/// Build a deterministic 7-Zip archive creation invocation.
pub fn seven_zip_create(
    inputs: &[impl AsRef<Path>],
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    if inputs.is_empty() {
        return Err(ProviderError::InvalidPath {
            provider: "7z",
            path: output.as_ref().to_path_buf(),
            message: "archive creation requires at least one input",
        });
    }
    let inputs: Vec<String> = inputs
        .iter()
        .map(|path| validate_input("7z", path.as_ref()))
        .collect::<Result<_, _>>()?;
    let output = validate_output("7z", output.as_ref(), &inputs)?;
    let mut args = vec!["a".into(), "-bd".into(), "-y".into(), output];
    args.extend(inputs);
    Ok(Invocation::new(args))
}

/// Build a RAR extraction invocation. The caller must validate extracted paths
/// against the core archive policy before committing them.
pub fn unrar_extract(
    input: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("unrar", input.as_ref())?;
    let output_dir = validate_path(
        "unrar",
        output_dir.as_ref(),
        "output directory must not be empty",
    )?;
    Ok(Invocation::new(vec![
        "x".into(),
        "-idq".into(),
        input,
        format!("{output_dir}{}", std::path::MAIN_SEPARATOR),
    ]))
}

/// Build a standalone codec invocation for a TAR stream. The codec writes the
/// transformed bytes to stdout; the caller owns the binary-safe stream sink
/// and must pass the resulting TAR through `core::archive::extract_tar`.
pub fn compressed_tar_codec(
    codec: &str,
    input: impl AsRef<Path>,
    compress: bool,
) -> Result<Invocation, ProviderError> {
    let flag = match codec {
        "gzip" | "bzip2" | "xz" => "-c",
        "zstd" => "-q",
        _ => {
            return Err(ProviderError::InvalidPath {
                provider: "archive-codec",
                path: input.as_ref().to_path_buf(),
                message: "unsupported TAR codec",
            })
        }
    };
    let input = validate_input("archive-codec", input.as_ref())?;
    let mut args = Vec::new();
    if !compress {
        args.push("-d".into());
    }
    args.push(flag.to_owned());
    args.push(input);
    Ok(Invocation::new(args))
}

/// Convert a font through FontForge without invoking a shell.
pub fn fontforge_convert(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("fontforge", input.as_ref())?;
    let output = validate_output("fontforge", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec![
        "-lang=ff".into(),
        "-c".into(),
        "Open($1); Generate($2)".into(),
        input,
        output,
    ]))
}

/// Convert WOFF2 using the fontTools command-line entry point.
pub fn fonttools_woff2_decompress(
    input: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("fonttools", input.as_ref())?;
    let output_dir = validate_path(
        "fonttools",
        output_dir.as_ref(),
        "output directory must not be empty",
    )?;
    Ok(Invocation::new(vec![
        "ttLib.woff2".into(),
        "decompress".into(),
        input,
        "--output-dir".into(),
        output_dir,
    ]))
}

/// Build the fontTools WOFF2 compression invocation.
pub fn fonttools_woff2_compress(
    input: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("fonttools", input.as_ref())?;
    let output_dir = validate_path(
        "fonttools",
        output_dir.as_ref(),
        "output directory must not be empty",
    )?;
    Ok(Invocation::new(vec![
        "ttLib.woff2".into(),
        "compress".into(),
        input,
        "--output-dir".into(),
        output_dir,
    ]))
}

/// Convert a mesh/model with Assimp's format plugins.
pub fn assimp_convert(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
) -> Result<Invocation, ProviderError> {
    let input = validate_input("assimp", input.as_ref())?;
    let output = validate_output("assimp", output.as_ref(), std::slice::from_ref(&input))?;
    Ok(Invocation::new(vec!["export".into(), input, output]))
}

/// Inspect a mesh/model without writing an output file.
pub fn assimp_inspect(input: impl AsRef<Path>) -> Result<Invocation, ProviderError> {
    let input = validate_input("assimp", input.as_ref())?;
    Ok(Invocation::new(vec!["info".into(), input]))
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
    Capability {
        id: "image-color-profile",
        description: "Apply ICC profiles and convert colorspaces",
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
    Capability {
        id: "metadata-write",
        description: "Write basic title, author, and description metadata",
    },
];
const OCRPDF_CAPABILITIES: &[Capability] = &[Capability {
    id: "pdf-ocr",
    description: "OCR a PDF and emit searchable PDF/A",
}];
const PDFTK_CAPABILITIES: &[Capability] = &[Capability {
    id: "pdf-forms",
    description: "Fill and flatten AcroForms",
}];
const VERAPDF_CAPABILITIES: &[Capability] = &[Capability {
    id: "pdfa-validate",
    description: "Validate PDF/A conformance",
}];
const MUTOOL_CAPABILITIES: &[Capability] = &[Capability {
    id: "pdf-clean",
    description: "Rewrite PDFs while preserving annotations",
}];
const FONTFORGE_CAPABILITIES: &[Capability] = &[Capability {
    id: "font-convert",
    description: "Convert font formats",
}];
const ASSIMP_CAPABILITIES: &[Capability] = &[
    Capability {
        id: "mesh-inspect",
        description: "Inspect 3D meshes",
    },
    Capability {
        id: "mesh-convert",
        description: "Convert 3D mesh formats",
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
pub type OcrMyPdfProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type PdftkProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type VeraPdfProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type MuToolProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type FontForgeProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type AssimpProvider<R = SystemCommandRunner> = ExternalProvider<R>;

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

/// Resolve ImageMagick across the two supported command-line layouts.
/// ImageMagick 7 normally installs `magick`, while many ImageMagick 6
/// installations expose the same operations as the standalone `convert`.
pub fn imagemagick_with_fallback<R: CommandRunner + Clone>(runner: R) -> ImageMagickProvider<R> {
    let primary = imagemagick("magick", runner.clone());
    if primary.discover().available {
        primary
    } else {
        imagemagick("convert", runner)
    }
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

macro_rules! provider_constructor {
    ($name:ident, $ty:ident, $id:literal, $display:literal, $exe:literal, $caps:ident) => {
        pub fn $name<R>(executable: impl Into<PathBuf>, runner: R) -> $ty<R> {
            ExternalProvider::new(
                ProviderDescriptor {
                    id: $id,
                    display_name: $display,
                    executable: $exe,
                    capabilities: $caps,
                },
                executable,
                runner,
            )
        }
    };
}
provider_constructor!(
    ocrmypdf_provider,
    OcrMyPdfProvider,
    "ocrmypdf",
    "OCRmyPDF",
    "ocrmypdf",
    OCRPDF_CAPABILITIES
);
provider_constructor!(
    pdftk_provider,
    PdftkProvider,
    "pdftk",
    "PDFtk",
    "pdftk",
    PDFTK_CAPABILITIES
);
provider_constructor!(
    verapdf_provider,
    VeraPdfProvider,
    "verapdf",
    "veraPDF",
    "verapdf",
    VERAPDF_CAPABILITIES
);
provider_constructor!(
    mutool_provider,
    MuToolProvider,
    "mutool",
    "MuPDF tools",
    "mutool",
    MUTOOL_CAPABILITIES
);
provider_constructor!(
    fontforge_provider,
    FontForgeProvider,
    "fontforge",
    "FontForge",
    "fontforge",
    FONTFORGE_CAPABILITIES
);
provider_constructor!(
    assimp_provider,
    AssimpProvider,
    "assimp",
    "Assimp",
    "assimp",
    ASSIMP_CAPABILITIES
);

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
