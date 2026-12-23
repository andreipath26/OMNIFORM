//! Deterministic contract coverage for every provider invocation builder.
//!
//! These tests deliberately do not require external binaries.  Live provider
//! execution belongs in `live_p02.rs`; this file makes sure that an exported
//! adapter always produces the exact, shell-free argument vector expected by
//! its provider and rejects unsafe path inputs.

use omniform_providers::*;
use std::path::Path;
use std::sync::{Arc, Mutex};

fn args(invocation: Invocation) -> Vec<String> {
    invocation.args
}

#[test]
fn media_adapters_cover_merge_measurement_and_hardware_paths() {
    assert_eq!(
        args(ffmpeg_merge(&["a.mp4", "b.mp4"], "merged.mp4").unwrap()),
        vec![
            "-nostdin",
            "-y",
            "-i",
            "a.mp4",
            "-i",
            "b.mp4",
            "-filter_complex",
            "[0:v:0][0:a:0][1:v:0][1:a:0]concat=n=2:v=1:a=1[outv][outa]",
            "-map",
            "[outv]",
            "-map",
            "[outa]",
            "merged.mp4"
        ]
    );
    assert_eq!(
        args(ffmpeg_loudness_measure("in.wav").unwrap()),
        vec![
            "-nostdin",
            "-i",
            "in.wav",
            "-af",
            "loudnorm=print_format=json",
            "-f",
            "null",
            "-"
        ]
    );
    assert_eq!(
        args(
            ffmpeg_normalize_with_measurement(
                "in.wav",
                "out.wav",
                "measured_I=-18.0:measured_LRA=4.0"
            )
            .unwrap()
        ),
        vec![
            "-nostdin",
            "-y",
            "-i",
            "in.wav",
            "-af",
            "loudnorm=measured_I=-18.0:measured_LRA=4.0",
            "out.wav"
        ]
    );
    assert_eq!(
        args(ffmpeg_hardware_encode("in.mp4", "out.mp4", "h264_nvenc").unwrap()),
        vec![
            "-nostdin",
            "-y",
            "-i",
            "in.mp4",
            "-c:v",
            "h264_nvenc",
            "-c:a",
            "copy",
            "out.mp4"
        ]
    );
    assert!(ffmpeg_merge(&["only-one.mp4"], "out.mp4").is_err());
    assert!(ffmpeg_hardware_encode("in.mp4", "out.mp4", "bad encoder").is_err());
}

#[test]
fn image_and_metadata_adapters_preserve_argument_boundaries() {
    assert_eq!(
        args(imagemagick_resize("in.png", "out.png", "800x600").unwrap()),
        vec!["in.png", "-resize", "800x600", "out.png"]
    );
    assert_eq!(
        args(imagemagick_crop("in.png", "out.png", "320x240+2+3").unwrap()),
        vec!["in.png", "-crop", "320x240+2+3", "+repage", "out.png"]
    );
    assert_eq!(
        args(imagemagick_watermark("in.png", "out.png", "hello; do-not-shell").unwrap())
            .last()
            .unwrap(),
        "out.png"
    );
    assert!(
        args(imagemagick_watermark("in.png", "out.png", "hello; do-not-shell").unwrap())
            .contains(&"hello; do-not-shell".to_owned())
    );
    assert_eq!(
        args(exiftool_inspect("photo.jpg").unwrap()),
        vec!["-j", "photo.jpg"]
    );
    assert_eq!(
        args(exiftool_strip_metadata("photo.jpg", "clean.jpg").unwrap()),
        vec!["-all=", "-o", "clean.jpg", "photo.jpg"]
    );
    assert_eq!(
        args(
            exiftool_set_metadata("input.jpg", "output.jpg", "Title", "Author", "Description")
                .unwrap()
        ),
        vec![
            "-Title=Title",
            "-Author=Author",
            "-Description=Description",
            "-o",
            "output.jpg",
            "input.jpg"
        ]
    );
    assert_eq!(
        args(imagemagick_apply_profile("input.jpg", "sRGB.icc", "profiled.jpg").unwrap()),
        vec!["input.jpg", "-profile", "sRGB.icc", "profiled.jpg"]
    );
    assert_eq!(
        args(imagemagick_convert_colorspace("input.jpg", "gray.jpg", "Gray").unwrap()),
        vec!["input.jpg", "-colorspace", "Gray", "gray.jpg"]
    );
    assert!(imagemagick_convert_colorspace("input.jpg", "gray.jpg", "bad space").is_err());
}

#[test]
fn pdf_document_archive_font_and_mesh_adapters_are_exported_contracts() {
    assert_eq!(
        args(qpdf_form_annotation_inspect("form.pdf").unwrap()),
        vec!["--json", "form.pdf"]
    );
    assert_eq!(
        args(ocrmypdf("scan.pdf", "searchable.pdf").unwrap()),
        vec![
            "--deskew",
            "--output-type",
            "pdfa-2",
            "scan.pdf",
            "searchable.pdf"
        ]
    );
    assert_eq!(
        args(pdftk_fill_form("form.pdf", "values.fdf", "filled.pdf", true).unwrap()),
        vec![
            "form.pdf",
            "fill_form",
            "values.fdf",
            "output",
            "filled.pdf",
            "flatten"
        ]
    );
    assert_eq!(
        args(verapdf_validate("archive.pdf").unwrap()),
        vec!["--format", "json", "archive.pdf"]
    );
    assert_eq!(
        args(mutool_clean_pdf("in.pdf", "clean.pdf").unwrap()),
        vec!["clean", "-gggg", "in.pdf", "clean.pdf"]
    );
    assert_eq!(
        args(libreoffice_convert("input.docx", "out", "docx").unwrap()),
        vec![
            "--headless",
            "--convert-to",
            "docx",
            "--outdir",
            "out",
            "input.docx"
        ]
    );
    assert_eq!(
        args(seven_zip_extract("input.7z", "out").unwrap()),
        vec!["x", "-y", "-bd", "-oout", "input.7z"]
    );
    assert_eq!(
        args(seven_zip_create(&["one.txt", "two.txt"], "bundle.7z").unwrap()),
        vec!["a", "-bd", "-y", "bundle.7z", "one.txt", "two.txt"]
    );
    assert_eq!(
        args(unrar_extract("input.rar", "out").unwrap()),
        vec![
            "x",
            "-idq",
            "input.rar",
            &format!("out{}", std::path::MAIN_SEPARATOR)
        ]
    );
    assert_eq!(
        args(compressed_tar_codec("zstd", "input.tar", false).unwrap()),
        vec!["-d", "-q", "input.tar"]
    );
    assert_eq!(
        args(fontforge_convert("input.ttf", "output.otf").unwrap()),
        vec![
            "-lang=ff",
            "-c",
            "Open($1); Generate($2)",
            "input.ttf",
            "output.otf"
        ]
    );
    assert_eq!(
        args(fonttools_woff2_decompress("input.woff2", "fonts").unwrap()),
        vec![
            "ttLib.woff2",
            "decompress",
            "input.woff2",
            "--output-dir",
            "fonts"
        ]
    );
    assert_eq!(
        args(fonttools_woff2_compress("input.ttf", "fonts").unwrap()),
        vec![
            "ttLib.woff2",
            "compress",
            "input.ttf",
            "--output-dir",
            "fonts"
        ]
    );
    assert_eq!(
        args(assimp_convert("input.obj", "output.gltf").unwrap()),
        vec!["export", "input.obj", "output.gltf"]
    );
    assert_eq!(
        args(assimp_inspect("input.obj").unwrap()),
        vec!["info", "input.obj"]
    );
    assert_eq!(
        args(tesseract_ocr_pdf("scan.png", "scan").unwrap()),
        vec!["scan.png", "scan", "pdf"]
    );
}

#[test]
fn all_adapters_reject_nul_and_same_input_output_paths() {
    assert!(imagemagick_convert("same.png", "same.png").is_err());
    assert!(ffmpeg_transcode("same.mp4", "same.mp4").is_err());
    assert!(qpdf_merge(&["a.pdf"], "a.pdf").is_err());
    assert!(libreoffice_convert("in.docx", "out", "pdf").is_ok());
    assert!(assimp_convert("in.obj", "in.obj").is_err());
    assert!(ffmpeg_probe(Path::new("bad\0path")).is_err());
    assert!(seven_zip_extract("archive.7z", "").is_err());
    assert!(compressed_tar_codec("rar", "archive.rar", false).is_err());
}

#[test]
fn provider_descriptors_have_complete_matrix_metadata() {
    // A provider is not matrix-complete if it can execute commands but reports
    // no stable identity or capability metadata to discovery/doctor callers.
    let providers = [
        (
            ffmpeg("ffmpeg", SystemCommandRunner),
            "ffmpeg",
            "ffmpeg",
            &["transcode", "probe", "extract-audio"] as &[&str],
        ),
        (
            libreoffice("soffice", SystemCommandRunner),
            "libreoffice",
            "soffice",
            &["document-convert", "document-export-pdf"],
        ),
        (
            qpdf("qpdf", SystemCommandRunner),
            "qpdf",
            "qpdf",
            &["pdf-linearize", "pdf-merge", "pdf-inspect"],
        ),
        (
            imagemagick("magick", SystemCommandRunner),
            "imagemagick",
            "magick",
            &["image-convert", "image-compress", "image-color-profile"],
        ),
        (
            pandoc("pandoc", SystemCommandRunner),
            "pandoc",
            "pandoc",
            &["markup-convert"],
        ),
        (
            exiftool("exiftool", SystemCommandRunner),
            "exiftool",
            "exiftool",
            &["metadata-inspect", "metadata-strip", "metadata-write"],
        ),
        (
            ocrmypdf_provider("ocrmypdf", SystemCommandRunner),
            "ocrmypdf",
            "ocrmypdf",
            &["pdf-ocr"],
        ),
        (
            pdftk_provider("pdftk", SystemCommandRunner),
            "pdftk",
            "pdftk",
            &["pdf-forms"],
        ),
        (
            verapdf_provider("verapdf", SystemCommandRunner),
            "verapdf",
            "verapdf",
            &["pdfa-validate"],
        ),
        (
            mutool_provider("mutool", SystemCommandRunner),
            "mutool",
            "mutool",
            &["pdf-clean"],
        ),
        (
            fontforge_provider("fontforge", SystemCommandRunner),
            "fontforge",
            "fontforge",
            &["font-convert"],
        ),
        (
            assimp_provider("assimp", SystemCommandRunner),
            "assimp",
            "assimp",
            &["mesh-inspect", "mesh-convert"],
        ),
    ];

    for (provider, id, executable, capability_ids) in providers {
        let descriptor = provider.descriptor();
        assert_eq!(descriptor.id, id);
        assert_eq!(descriptor.executable, executable);
        assert!(!descriptor.display_name.trim().is_empty());
        assert_eq!(
            descriptor
                .capabilities
                .iter()
                .map(|capability| capability.id)
                .collect::<Vec<_>>(),
            capability_ids,
            "{id} capability metadata drifted"
        );
        assert!(descriptor
            .capabilities
            .iter()
            .all(|capability| !capability.description.trim().is_empty()));
    }
}

#[derive(Clone)]
struct ImageMagickProbeRunner {
    statuses: Arc<Mutex<Vec<i32>>>,
}

impl CommandRunner for ImageMagickProbeRunner {
    fn run(&self, spec: &CommandSpec) -> Result<ProcessOutput, ProviderError> {
        assert_eq!(spec.args, vec![std::ffi::OsString::from("--version")]);
        let status = self.statuses.lock().unwrap().remove(0);
        Ok(ProcessOutput {
            status: Some(status),
            stdout: if status == 0 {
                "ImageMagick 6.9\n".into()
            } else {
                String::new()
            },
            stderr: String::new(),
        })
    }
}

#[test]
fn imagemagick_resolver_falls_back_to_convert_for_image_magick6() {
    let runner = ImageMagickProbeRunner {
        statuses: Arc::new(Mutex::new(vec![127, 0])),
    };
    let provider = imagemagick_with_fallback(runner);

    assert_eq!(provider.executable(), Path::new("convert"));
    assert!(provider.discover().available);
}
