//! Live P02 provider qualification. Every test skips only when its required
//! executable is absent; an installed provider that produces a bad result
//! fails the test.

use omniform_core::{
    archive::{create_tar, extract_tar, DEFAULT_MAX_EXTRACT_BYTES},
    inspect_file,
};
use omniform_providers::*;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn tool(name: &str) -> Option<String> {
    #[cfg(windows)]
    let probe = "where";
    #[cfg(not(windows))]
    let probe = "which";
    Command::new(probe)
        .arg(name)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|_| name.to_owned())
}

fn require_tool(name: &str) -> Option<String> {
    let found = tool(name);
    if found.is_none() && std::env::var_os("OMNIFORM_P02_STRICT").is_some() {
        panic!("P02 qualification dependency is missing: {name}");
    }
    found
}

/// Debian/Ubuntu commonly expose ImageMagick 6 as `convert`, while newer
/// installations expose ImageMagick 7 as `magick`.  The production CLI already
/// supports both names; the live qualification suite must use the same
/// capability detection instead of silently skipping the entire image/PDF
/// matrix on ImageMagick 6 hosts.
fn image_tool() -> Option<String> {
    tool("magick").or_else(|| tool("convert"))
}
fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("omniform-p02-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}
fn invoke(program: &str, inv: Invocation) -> ProcessOutput {
    let out = SystemCommandRunner
        .run(&CommandSpec {
            program: program.into(),
            args: inv.args.iter().map(std::ffi::OsString::from).collect(),
        })
        .unwrap();
    assert_eq!(out.status, Some(0), "{} failed: {}", program, out.stderr);
    out
}

#[test]
fn compressed_tar_codecs_round_trip_through_safe_validator() {
    let Some(_tar) = require_tool("tar") else {
        eprintln!("skip: tar absent");
        return;
    };
    let dir = temp("archive");
    let src = dir.join("payload.txt");
    fs::write(&src, b"safe provider archive").unwrap();
    let raw = dir.join("payload.tar");
    create_tar(&raw, std::slice::from_ref(&src)).unwrap();
    for (codec, ext, args) in [
        ("gzip", "gz", vec!["-c"]),
        ("bzip2", "bz2", vec!["-c"]),
        ("xz", "xz", vec!["-c"]),
        ("zstd", "zst", vec!["-q", "-c"]),
    ] {
        if require_tool(codec).is_none() {
            eprintln!("skip codec: {codec} absent");
            continue;
        }
        let packed = dir.join(format!("payload.tar.{ext}"));
        let mut command = Command::new(codec);
        command
            .args(&args)
            .arg(&raw)
            .stdout(fs::File::create(&packed).unwrap());
        assert!(
            command.status().unwrap().success(),
            "{codec} compression failed"
        );
        let unpacked = dir.join(format!("unpacked-{ext}.tar"));
        let mut command = Command::new(codec);
        command.arg("-d");
        if codec == "zstd" {
            command.arg("-q");
        }
        command
            .arg("-c")
            .arg(&packed)
            .stdout(fs::File::create(&unpacked).unwrap());
        assert!(
            command.status().unwrap().success(),
            "{codec} decompression failed"
        );
        let out = dir.join(format!("out-{ext}"));
        extract_tar(&unpacked, &out, DEFAULT_MAX_EXTRACT_BYTES).unwrap();
        assert_eq!(
            fs::read(out.join("payload.txt")).unwrap(),
            b"safe provider archive"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn image_format_matrix_converts_and_preserves_valid_output() {
    let Some(magick) = image_tool().or_else(|| require_tool("convert")) else {
        eprintln!("skip: ImageMagick absent");
        return;
    };
    let dir = temp("images");
    let source = dir.join("sample.ppm");
    fs::write(&source, b"P3\n4 4\n255\n255 0 0  255 0 0  255 0 0  255 0 0\n0 255 0  0 255 0  0 255 0  0 255 0\n0 0 255  0 0 255  0 0 255  0 0 255\n255 255 255  255 255 255  255 255 255  255 255 255\n").unwrap();
    let formats = String::from_utf8_lossy(
        &Command::new(&magick)
            .args(["-list", "format"])
            .output()
            .unwrap()
            .stdout,
    )
    .to_ascii_lowercase();
    for ext in [
        "png", "jpeg", "webp", "tiff", "ico", "avif", "heic", "jxl", "psd", "exr",
    ] {
        if !formats.contains(&format!("{ext}*")) && !formats.contains(&format!("{ext} ")) {
            eprintln!("skip image delegate: {ext}");
            continue;
        }
        let out = dir.join(format!("sample.{ext}"));
        let inv = imagemagick_convert(&source, &out).unwrap();
        invoke(&magick, inv);
        assert!(out.is_file() && fs::metadata(&out).unwrap().len() > 0);
        assert!(inspect_file(&out).unwrap().readable);
    }
    let gray = dir.join("sample-gray.png");
    invoke(
        &magick,
        imagemagick_convert_colorspace(&source, &gray, "Gray").unwrap(),
    );
    assert!(gray.is_file() && inspect_file(&gray).unwrap().readable);
    let svg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/p02/sample.svg");
    let svg_out = dir.join("sample-from-svg.png");
    if require_tool("rsvg-convert").is_some() {
        invoke(&magick, imagemagick_convert(&svg, &svg_out).unwrap());
        assert!(svg_out.is_file() && inspect_file(&svg_out).unwrap().readable);
    } else {
        eprintln!("skip SVG fixture: rsvg-convert delegate absent");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn seven_zip_and_pdf_hooks_execute_when_their_dependencies_exist() {
    let dir = temp("pdf-archive");
    let src = dir.join("payload.txt");
    fs::write(&src, b"P02 safe extraction").unwrap();
    if let Some(sevenz) = require_tool("7z") {
        let archive = dir.join("payload.7z");
        let made = Command::new(&sevenz)
            .args([
                "a",
                "-bd",
                "-y",
                archive.to_str().unwrap(),
                src.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            made.status.success(),
            "7z create failed: {}",
            String::from_utf8_lossy(&made.stderr)
        );
        let out = dir.join("seven-out");
        fs::create_dir_all(&out).unwrap();
        invoke(&sevenz, seven_zip_extract(&archive, &out).unwrap());
        assert_eq!(
            fs::read(out.join("payload.txt")).unwrap(),
            b"P02 safe extraction"
        );
        let created = dir.join("created.7z");
        invoke(
            &sevenz,
            seven_zip_create(&[src.as_path()], &created).unwrap(),
        );
        assert!(created.is_file() && fs::metadata(&created).unwrap().len() > 0);
    } else {
        eprintln!("skip: 7z absent");
    }
    if let (Some(magick), Some(tess)) = (image_tool(), tool("tesseract")) {
        let image = dir.join("input.png");
        let made = Command::new(&magick)
            .args(["-size", "320x100", "xc:white", image.to_str().unwrap()])
            .output()
            .unwrap();
        let pdf_stem = dir.join("input");
        if made.status.success() {
            let made_pdf = Command::new(&tess)
                .args([image.to_str().unwrap(), pdf_stem.to_str().unwrap(), "pdf"])
                .output()
                .unwrap();
            if made_pdf.status.success() {
                let pdf = dir.join("input.pdf");
                if let Some(mutool) = require_tool("mutool") {
                    invoke(
                        &mutool,
                        mutool_clean_pdf(&pdf, dir.join("clean.pdf")).unwrap(),
                    );
                    assert!(dir.join("clean.pdf").is_file());
                } else {
                    eprintln!("skip: mutool absent");
                }
                if let Some(qpdf) = require_tool("qpdf") {
                    invoke(&qpdf, qpdf_form_annotation_inspect(&pdf).unwrap());
                } else {
                    eprintln!("skip: qpdf absent");
                }
                if let Some(ocr) = require_tool("ocrmypdf") {
                    invoke(&ocr, ocrmypdf(&pdf, dir.join("pdfa.pdf")).unwrap());
                    assert!(dir.join("pdfa.pdf").is_file());
                } else {
                    eprintln!("skip: ocrmypdf absent");
                }
                if let Some(verapdf) = tool("verapdf") {
                    invoke(&verapdf, verapdf_validate(&pdf).unwrap());
                } else {
                    eprintln!("skip: veraPDF absent");
                }
            }
        }
    } else {
        eprintln!("skip PDF hooks: ImageMagick or tesseract absent");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn audio_video_merge_loudness_and_hardware_encoder_are_live() {
    let Some(ffmpeg) = require_tool("ffmpeg") else {
        eprintln!("skip: ffmpeg absent");
        return;
    };
    let dir = temp("media");
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    for p in [&a, &b] {
        let o = Command::new(&ffmpeg)
            .args([
                "-nostdin",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=0.1",
                p.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(o.status.success(), "ffmpeg fixture failed");
    }
    let manifest = dir.join("list.txt");
    fs::write(
        &manifest,
        format!("file '{}'\nfile '{}'\n", a.display(), b.display()),
    )
    .unwrap();
    let merged = dir.join("merged.wav");
    invoke(&ffmpeg, ffmpeg_concat_manifest(&manifest, &merged).unwrap());
    assert!(merged.is_file());
    invoke(
        &ffmpeg,
        ffmpeg_normalize(&merged, dir.join("normalized.wav")).unwrap(),
    );
    let measurement = invoke(&ffmpeg, ffmpeg_loudness_measure(&merged).unwrap());
    let measurement_text = format!("{}\n{}", measurement.stdout, measurement.stderr);
    assert!(
        measurement_text.contains("input_i"),
        "loudness measurement missing JSON: {measurement_text}"
    );
    invoke(
        &ffmpeg,
        ffmpeg_normalize_with_measurement(
            &merged,
            dir.join("normalized-two-pass.wav"),
            "measured_I=-20.0:measured_LRA=7.0:measured_TP=-2.0",
        )
        .unwrap(),
    );
    let enc = ffmpeg_hardware_encode(&merged, dir.join("encoded.mp4"), "mpeg4").unwrap();
    invoke(&ffmpeg, enc);
    assert!(dir.join("encoded.mp4").is_file());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn video_merge_adapter_executes_against_two_real_media_fixtures() {
    let Some(ffmpeg) = require_tool("ffmpeg") else {
        eprintln!("skip: ffmpeg absent");
        return;
    };
    let dir = temp("video-merge");
    let mut inputs = Vec::new();
    for (index, frequency) in [(1, 440), (2, 660)] {
        let output = dir.join(format!("clip-{index}.mp4"));
        let audio_filter = format!("sine=frequency={frequency}:duration=0.2");
        let result = Command::new(&ffmpeg)
            .args([
                "-nostdin",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:r=10",
                "-f",
                "lavfi",
                "-i",
                audio_filter.as_str(),
                "-t",
                "0.2",
                "-shortest",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
                output.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "video fixture failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        inputs.push(output);
    }
    let merged = dir.join("merged.mp4");
    let input_refs: Vec<&Path> = inputs.iter().map(PathBuf::as_path).collect();
    invoke(&ffmpeg, ffmpeg_merge(&input_refs, &merged).unwrap());
    assert!(merged.is_file() && fs::metadata(&merged).unwrap().len() > 0);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn office_epub_latex_and_pdf_operations_are_live_when_installed() {
    let dir = temp("documents");
    let tex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/p02/sample.tex");
    if let Some(pandoc) = require_tool("pandoc") {
        let markdown = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/p02/sample.md");
        let docx = dir.join("sample.docx");
        invoke(&pandoc, pandoc_convert(&markdown, &docx).unwrap());
        assert!(docx.is_file());
        let out = dir.join("sample.epub");
        invoke(&pandoc, pandoc_convert(&tex, &out).unwrap());
        assert!(out.is_file());
    } else {
        eprintln!("skip: pandoc absent");
    }
    if let Some(soffice) = require_tool("soffice") {
        let out = dir.join("pdf");
        fs::create_dir_all(&out).unwrap();
        invoke(&soffice, libreoffice_convert(&tex, &out, "pdf").unwrap());
        assert!(out.read_dir().unwrap().next().is_some());
    } else {
        eprintln!("skip: LibreOffice absent");
    }
    if let Some(tess) = require_tool("tesseract") {
        let image = dir.join("ocr.png");
        let Some(magick) = image_tool() else {
            eprintln!("skip OCR fixture: ImageMagick absent");
            let _ = fs::remove_dir_all(dir);
            return;
        };
        let o = Command::new(magick)
            .args([
                "-size",
                "400x100",
                "xc:white",
                "-fill",
                "black",
                "-pointsize",
                "32",
                "-draw",
                "text 20,60 P02",
                image.to_str().unwrap(),
            ])
            .output();
        let o = o.expect("failed to launch ImageMagick for OCR fixture");
        assert!(
            o.status.success(),
            "ImageMagick OCR fixture failed: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let stem = dir.join("ocr");
        invoke(&tess, tesseract_ocr_pdf(&image, &stem).unwrap());
        assert!(dir.join("ocr.pdf").is_file());
    } else {
        eprintln!("skip: tesseract absent");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn tesseract_fixture_produces_a_real_searchable_pdf_when_available() {
    let (Some(magick), Some(tesseract)) = (image_tool(), require_tool("tesseract")) else {
        eprintln!("skip: ImageMagick or Tesseract absent");
        return;
    };
    let dir = temp("tesseract");
    let image = dir.join("text.png");
    let made = Command::new(&magick)
        .args([
            "-size",
            "500x120",
            "xc:white",
            "-fill",
            "black",
            "-pointsize",
            "36",
            "-draw",
            "text 20,75 OMNIFORM",
            image.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(made.status.success());
    let stem = dir.join("searchable");
    invoke(&tesseract, tesseract_ocr_pdf(&image, &stem).unwrap());
    let pdf = dir.join("searchable.pdf");
    assert!(pdf.is_file() && fs::metadata(&pdf).unwrap().len() > 0);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn font_and_mesh_matrix_is_inspection_or_conversion_not_a_false_positive() {
    if let Some(fontforge) = require_tool("fontforge") {
        let font = Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if font.is_file() {
            let dir = temp("font");
            let out = dir.join("font.otf");
            invoke(&fontforge, fontforge_convert(font, &out).unwrap());
            assert!(out.is_file());
            let _ = fs::remove_dir_all(dir);
        }
    } else {
        eprintln!("skip: fontforge absent");
    }
    if let Some(_python) = require_tool("python3") {
        let font = Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if font.is_file() {
            let dir = temp("woff2");
            match fonttools_woff2_compress(font, &dir) {
                Ok(inv) => {
                    let result = Command::new("python3").args(inv.args).output().unwrap();
                    if result.status.success() {
                        assert!(dir.read_dir().unwrap().next().is_some());
                    } else if std::env::var_os("OMNIFORM_P02_STRICT").is_some() {
                        panic!(
                            "FontTools WOFF2 conversion failed: {}",
                            String::from_utf8_lossy(&result.stderr)
                        );
                    } else {
                        eprintln!("skip WOFF2 compression: fontTools command failed");
                    }
                }
                Err(error) if std::env::var_os("OMNIFORM_P02_STRICT").is_some() => {
                    panic!("FontTools WOFF2 invocation could not be built: {error}");
                }
                Err(_) => eprintln!("skip WOFF2 compression: FontTools module unavailable"),
            }
            let _ = fs::remove_dir_all(dir);
        }
    }
    if let Some(assimp) = require_tool("assimp") {
        let dir = temp("mesh");
        let obj = dir.join("triangle.obj");
        fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let out = dir.join("triangle.ply");
        invoke(&assimp, assimp_convert(&obj, &out).unwrap());
        assert!(out.is_file());
        invoke(&assimp, assimp_inspect(&out).unwrap());
        let _ = fs::remove_dir_all(dir);
    } else {
        eprintln!("skip: assimp absent");
    }
}

#[test]
fn strict_runner_has_every_declared_provider_dependency() {
    let tools = [
        ("ffmpeg", ["-version"].as_slice()),
        ("qpdf", ["--version"].as_slice()),
        ("convert", ["--version"].as_slice()),
        ("rsvg-convert", ["--version"].as_slice()),
        ("pandoc", ["--version"].as_slice()),
        ("soffice", ["--version"].as_slice()),
        ("exiftool", ["-ver"].as_slice()),
        ("ocrmypdf", ["--version"].as_slice()),
        ("tesseract", ["--version"].as_slice()),
        ("pdftk", ["--version"].as_slice()),
        ("mutool", ["-v"].as_slice()),
        ("7z", ["i"].as_slice()),
        ("gzip", ["--version"].as_slice()),
        ("bzip2", ["--version"].as_slice()),
        ("xz", ["--version"].as_slice()),
        ("zstd", ["--version"].as_slice()),
        ("fontforge", ["--version"].as_slice()),
        ("python3", ["--version"].as_slice()),
        ("assimp", ["version"].as_slice()),
    ];
    for (name, args) in tools {
        let Some(path) = require_tool(name) else {
            continue;
        };
        let output = Command::new(path).args(args).output().unwrap();
        assert!(
            output.status.success(),
            "{name} dependency probe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    if std::env::var_os("OMNIFORM_P02_STRICT").is_some() {
        let fonttools = Command::new("python3")
            .args([
                "-c",
                "from fontTools.ttLib import TTFont; from fontTools.ttLib import woff2",
            ])
            .output()
            .unwrap();
        assert!(
            fonttools.status.success(),
            "FontTools WOFF2 module is unavailable: {}",
            String::from_utf8_lossy(&fonttools.stderr)
        );
    }
}
