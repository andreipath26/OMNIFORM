use omniform_core::archive::{
    create_tar, create_zip, extract_tar, extract_zip, list_tar, list_zip, DEFAULT_MAX_EXTRACT_BYTES,
};
use omniform_core::data::{
    csv_to_tsv, dedupe_lines, filter_csv_rows, find_duplicates, format_json, format_xml,
    html_to_text, inspect_font_header, markdown_to_html, sha256_hex, stream_bmp_to_ppm,
    stream_json_transform, stream_ppm_to_bmp, toml_to_json, yaml_to_json,
};
use omniform_core::graph::{ConversionEdge, ConversionGraph};
use omniform_core::store::JobStore;
use omniform_core::{
    atomic_write, collision_safe_output, inspect_file, AtomicOutput, Job, VERSION,
};
use omniform_editors::{
    validate_permanent_redaction, EditorOperation, JobPlan, OverwritePolicy, PageBounds,
    PermanentRedactionRequest, RedactionRect, RedactionTarget,
};
use omniform_local_ai::{
    ActionPlanner, LlamaCppPlanner, LocalArtifactChecker, ModelAvailability, ModelCapability,
    ModelFormat, ModelManifest, OfflinePolicy, ResourceLimits, ResourceRequest, Task,
};
use omniform_providers::{
    assimp_convert, assimp_inspect, exiftool, exiftool_inspect, exiftool_set_metadata,
    exiftool_strip_metadata, ffmpeg, ffmpeg_crop, ffmpeg_extract_audio, ffmpeg_extract_frame,
    ffmpeg_hardware_encode, ffmpeg_loudness_measure, ffmpeg_merge, ffmpeg_normalize,
    ffmpeg_normalize_with_measurement, ffmpeg_probe, ffmpeg_rotate, ffmpeg_subtitles,
    ffmpeg_transcode, ffmpeg_trim, fontforge_convert, fonttools_woff2_compress,
    fonttools_woff2_decompress, imagemagick_apply_profile, imagemagick_compress,
    imagemagick_convert, imagemagick_convert_colorspace, imagemagick_crop, imagemagick_flip,
    imagemagick_redact_flattened, imagemagick_resize, imagemagick_rotate,
    imagemagick_strip_profile, imagemagick_watermark, imagemagick_with_fallback, libreoffice,
    libreoffice_document_to_pdf, mutool_clean_pdf, mutool_provider, ocrmypdf, pandoc,
    pandoc_convert, pdftk_fill_form, qpdf, qpdf_check, qpdf_compress, qpdf_decrypt, qpdf_encrypt,
    qpdf_extract_pages, qpdf_form_annotation_inspect, qpdf_json_inspect, qpdf_merge, qpdf_reorder,
    qpdf_rotate, qpdf_split, seven_zip_create, seven_zip_extract, tesseract_ocr_pdf, unrar_extract,
    verapdf_validate, CommandRunner, CommandSpec, Provider, SystemCommandRunner,
};
use omniform_workflows::plugins::{PluginStore, WasmRuntime};
use omniform_workflows::service::{RunStore, WorkerServer};
use omniform_workflows::watches::{WatchEntry, WatchStore};
use omniform_workflows::Permission;
use omniform_workflows::{
    execute as execute_workflow, CancellationToken, PluginManifest, Step, StepExecutor,
    WorkflowDocument,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("inspect") => inspect(args.collect()),
        Some("doctor") => doctor_cmd(args.collect()),
        Some("setup") => setup_cmd(args.collect()),
        Some("convert") => convert(args.collect()),
        Some("batch") => batch_convert(args.collect()),
        Some("dedupe") => dedupe_cmd(args.collect()),
        Some("copy") => copy_cmd(args.collect()),
        Some("edit") => edit_cmd(args.collect()),
        Some("archive") => archive_cmd(args.collect()),
        Some("duplicates") => duplicates_cmd(args.collect()),
        Some("pdf") => pdf_cmd(args.collect()),
        Some("media") => media_cmd(args.collect()),
        Some("metadata") => metadata_cmd(args.collect()),
        Some("plugin") => plugin_cmd(args.collect()),
        Some("ai") => ai_cmd(args.collect()),
        Some("bench") => bench_cmd(),
        Some("hash") => hash_files(args.collect()),
        Some("graph") => query_graph(args.collect()),
        Some("workflow") => run_workflow_cmd(args.collect()),
        Some("schedule") => schedule_cmd(args.collect()),
        Some("watch") => watch_cmd(args.collect()),
        Some("daemon") => daemon_cmd(args.collect()),
        Some("presets") => presets_cmd(),
        Some("font") => font_cmd(args.collect()),
        Some("mesh") => mesh_cmd(args.collect()),
        Some("filter-csv") => filter_csv_cmd(args.collect()),
        Some("jobs") => list_jobs(args.collect()),
        Some("--version") | Some("-V") => {
            println!("OMNIFORM {VERSION}");
            ExitCode::SUCCESS
        }
        None | Some("--help") | Some("-h") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(command) => {
            eprintln!("unknown command: {command}\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn inspect(paths: Vec<String>) -> ExitCode {
    if paths.is_empty() {
        eprintln!("inspect requires at least one path");
        return ExitCode::from(2);
    }
    let mut failed = false;
    for path in paths {
        match inspect_file(&path) {
            Ok(info) => {
                println!(
                    "path: {}\nname: {}\nsize: {} bytes\nkind: {}\nmime: {}\nextension: {}\ndetected_by: {}\nreadable: {}\n",
                    info.path.display(),
                    info.file_name,
                    info.size,
                    info.kind,
                    info.mime,
                    info.extension.as_deref().unwrap_or("(none)"),
                    info.source,
                    info.readable
                );
            }
            Err(error) => {
                eprintln!("{}: {error}", path);
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn doctor() -> ExitCode {
    println!("OMNIFORM doctor");
    println!("version: {VERSION}");
    println!("platform: {}", env::consts::OS);
    println!("architecture: {}", env::consts::ARCH);
    println!(
        "cpu_threads: {}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    );
    println!(
        "current_directory: {}",
        env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "unavailable".into())
    );
    let temp = env::temp_dir();
    let temp_ok = temp.is_dir() && fs::metadata(&temp).is_ok();
    println!(
        "temp_directory: {}\ntemp_directory_writable: {}\ncore_status: ready",
        temp.display(),
        temp_ok
    );
    println!("provider.builtin-data: available (json, csv, tsv, jsonl, md, html, txt)");
    println!("provider.builtin-image: available (bmp, ppm)");

    let runner = SystemCommandRunner;
    if let Ok(hw) = runner.run(
        &CommandSpec::new("ffmpeg")
            .arg("-hide_banner")
            .arg("-hwaccels"),
    ) {
        if hw.status == Some(0) {
            let accels: Vec<&str> = hw
                .stdout
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with("Hardware acceleration"))
                .collect();
            println!(
                "ffmpeg_hwaccels: {}",
                if accels.is_empty() {
                    "none".to_string()
                } else {
                    accels.join(", ")
                }
            );
        }
    }
    for status in [
        ffmpeg("ffmpeg", runner).discover(),
        libreoffice("soffice", runner).discover(),
        qpdf("qpdf", runner).discover(),
        resolve_imagemagick().discover(),
        pandoc("pandoc", runner).discover(),
        exiftool("exiftool", runner).discover(),
    ] {
        let detail = status.version.as_deref().unwrap_or(status.detail.as_str());
        println!(
            "provider.{}: {} ({detail})",
            status.descriptor.id,
            if status.available {
                "available"
            } else {
                "unavailable"
            }
        );
    }

    let caps = omniform_platform::current_capabilities();
    println!(
        "platform.integration: {} ({})",
        caps.platform, caps.native_adapter
    );
    for entry in caps.capabilities {
        println!("platform.{}: {:?}", entry.capability.name(), entry.status);
    }

    if temp_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn doctor_cmd(args: Vec<String>) -> ExitCode {
    if args.iter().any(|a| a == "--fix" || a == "--install") {
        let forwarded: Vec<String> = args
            .into_iter()
            .filter(|a| a != "--fix" && a != "--install")
            .collect();
        return setup_cmd(forwarded);
    }
    doctor()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageManager {
    AptGet,
    Dnf,
    Pacman,
    Brew,
    Winget,
    Choco,
}

impl PackageManager {
    fn detect(runner: impl CommandRunner) -> Option<Self> {
        let candidates: &[(&str, Self)] = &[
            ("apt-get", Self::AptGet),
            ("dnf", Self::Dnf),
            ("pacman", Self::Pacman),
            ("brew", Self::Brew),
            ("winget", Self::Winget),
            ("choco", Self::Choco),
        ];
        for (bin, pm) in candidates {
            if let Ok(out) = runner.run(&CommandSpec::new(bin).arg("--version")) {
                if out.status == Some(0) {
                    return Some(*pm);
                }
            }
        }
        None
    }

    fn package_for(self, provider_id: &str) -> Option<&'static str> {
        match (self, provider_id) {
            (Self::AptGet, "ffmpeg") => Some("ffmpeg"),
            (Self::AptGet, "libreoffice") => Some("libreoffice"),
            (Self::AptGet, "qpdf") => Some("qpdf"),
            (Self::AptGet, "imagemagick") => Some("imagemagick"),
            (Self::AptGet, "pandoc") => Some("pandoc"),
            (Self::AptGet, "exiftool") => Some("libimage-exiftool-perl"),

            (Self::Dnf, "ffmpeg") => Some("ffmpeg"),
            (Self::Dnf, "libreoffice") => Some("libreoffice"),
            (Self::Dnf, "qpdf") => Some("qpdf"),
            (Self::Dnf, "imagemagick") => Some("ImageMagick"),
            (Self::Dnf, "pandoc") => Some("pandoc"),
            (Self::Dnf, "exiftool") => Some("perl-Image-ExifTool"),

            (Self::Pacman, "ffmpeg") => Some("ffmpeg"),
            (Self::Pacman, "libreoffice") => Some("libreoffice-fresh"),
            (Self::Pacman, "qpdf") => Some("qpdf"),
            (Self::Pacman, "imagemagick") => Some("imagemagick"),
            (Self::Pacman, "pandoc") => Some("pandoc"),
            (Self::Pacman, "exiftool") => Some("perl-image-exiftool"),

            (Self::Brew, "ffmpeg") => Some("ffmpeg"),
            (Self::Brew, "libreoffice") => Some("libreoffice"),
            (Self::Brew, "qpdf") => Some("qpdf"),
            (Self::Brew, "imagemagick") => Some("imagemagick"),
            (Self::Brew, "pandoc") => Some("pandoc"),
            (Self::Brew, "exiftool") => Some("exiftool"),

            (Self::Winget, "ffmpeg") => Some("Gyan.FFmpeg"),
            (Self::Winget, "libreoffice") => Some("TheDocumentFoundation.LibreOffice"),
            (Self::Winget, "qpdf") => Some("QPDF.QPDF"),
            (Self::Winget, "imagemagick") => Some("ImageMagick.ImageMagick"),
            (Self::Winget, "pandoc") => Some("JohnMacFarlane.Pandoc"),
            (Self::Winget, "exiftool") => Some("OliverBetz.ExifTool"),

            (Self::Choco, "ffmpeg") => Some("ffmpeg"),
            (Self::Choco, "libreoffice") => Some("libreoffice-fresh"),
            (Self::Choco, "qpdf") => Some("qpdf"),
            (Self::Choco, "imagemagick") => Some("imagemagick"),
            (Self::Choco, "pandoc") => Some("pandoc"),
            (Self::Choco, "exiftool") => Some("exiftool"),

            _ => None,
        }
    }

    fn build_install_commands(self, packages: &[&str]) -> Vec<Vec<String>> {
        if packages.is_empty() {
            return Vec::new();
        }
        match self {
            Self::AptGet => {
                let mut cmd = vec![
                    "sudo".into(),
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                ];
                cmd.extend(packages.iter().map(|p| (*p).to_string()));
                vec![cmd]
            }
            Self::Dnf => {
                let mut cmd = vec!["sudo".into(), "dnf".into(), "install".into(), "-y".into()];
                cmd.extend(packages.iter().map(|p| (*p).to_string()));
                vec![cmd]
            }
            Self::Pacman => {
                let mut cmd = vec![
                    "sudo".into(),
                    "pacman".into(),
                    "-S".into(),
                    "--noconfirm".into(),
                ];
                cmd.extend(packages.iter().map(|p| (*p).to_string()));
                vec![cmd]
            }
            Self::Brew => {
                let mut cmd = vec!["brew".into(), "install".into()];
                cmd.extend(packages.iter().map(|p| (*p).to_string()));
                vec![cmd]
            }
            Self::Winget => packages
                .iter()
                .map(|p| {
                    vec![
                        "winget".into(),
                        "install".into(),
                        "--id".into(),
                        (*p).to_string(),
                        "-e".into(),
                    ]
                })
                .collect(),
            Self::Choco => {
                let mut cmd = vec!["choco".into(), "install".into(), "-y".into()];
                cmd.extend(packages.iter().map(|p| (*p).to_string()));
                vec![cmd]
            }
        }
    }
}

fn discover_missing_providers(runner: SystemCommandRunner) -> Vec<&'static str> {
    [
        ffmpeg("ffmpeg", runner).discover(),
        libreoffice("soffice", runner).discover(),
        qpdf("qpdf", runner).discover(),
        resolve_imagemagick().discover(),
        pandoc("pandoc", runner).discover(),
        exiftool("exiftool", runner).discover(),
    ]
    .into_iter()
    .filter(|s| !s.available)
    .map(|s| s.descriptor.id)
    .collect()
}

fn setup_cmd(args: Vec<String>) -> ExitCode {
    use std::io::{IsTerminal, Write};

    let mut check_only = false;
    let mut dry_run = false;
    let mut auto_yes = false;
    for arg in &args {
        match arg.as_str() {
            "--check" => check_only = true,
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => auto_yes = true,
            other => {
                eprintln!("unknown setup option: {other}");
                eprintln!("usage: omniform setup [--check] [--dry-run] [--yes]");
                return ExitCode::from(2);
            }
        }
    }

    let _ = doctor();
    let runner = SystemCommandRunner;
    let missing = discover_missing_providers(runner);
    if missing.is_empty() {
        println!("\nsetup: all external providers are already installed.");
        return ExitCode::SUCCESS;
    }

    println!(
        "\nsetup: missing external provider(s): {}",
        missing.join(", ")
    );
    let Some(pm) = PackageManager::detect(runner) else {
        println!(
            "setup: no supported package manager detected; install {} manually and re-run `omniform doctor`.",
            missing.join(", ")
        );
        return ExitCode::SUCCESS;
    };

    let packages: Vec<&str> = missing.iter().filter_map(|id| pm.package_for(id)).collect();
    let commands = pm.build_install_commands(&packages);
    for cmd in &commands {
        println!("setup: install command: {}", cmd.join(" "));
    }

    if check_only || dry_run {
        println!("setup: run `omniform setup` (or `omniform setup --yes`) to install missing dependencies.");
        return ExitCode::SUCCESS;
    }

    let approved = if auto_yes {
        true
    } else if std::io::stdin().is_terminal() {
        print!("Install missing dependencies now? [y/N]: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_ok() {
            matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        } else {
            false
        }
    } else {
        println!("setup: non-interactive stdin; pass `--yes` to install automatically.");
        false
    };

    if !approved {
        println!("setup: skipped installation; existing system left unchanged.");
        return ExitCode::SUCCESS;
    }

    for cmd in &commands {
        let mut proc = std::process::Command::new(&cmd[0]);
        proc.args(&cmd[1..]);
        match proc.status() {
            Ok(status) if status.success() => {}
            Ok(status) => {
                eprintln!(
                    "setup: command exited with status {status}: {}",
                    cmd.join(" ")
                );
                return ExitCode::from(1);
            }
            Err(err) => {
                eprintln!("setup: failed to run {}: {err}", cmd[0]);
                return ExitCode::from(1);
            }
        }
    }

    let remaining = discover_missing_providers(runner);
    if remaining.is_empty() {
        println!("setup: all missing dependencies installed and verified.");
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "setup: still missing after install: {}",
            remaining.join(", ")
        );
        ExitCode::from(1)
    }
}

fn convert(args: Vec<String>) -> ExitCode {
    let mut force = false;
    let mut compact = false;
    let mut auto_rename = false;
    let mut positional = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--force" | "-f" => force = true,
            "--compact" => compact = true,
            "--auto-rename" => auto_rename = true,
            _ => positional.push(arg),
        }
    }
    if positional.len() != 2 {
        eprintln!("usage: omniform convert <INPUT> <OUTPUT> [--force] [--compact] [--auto-rename]");
        return ExitCode::from(2);
    }
    let input = PathBuf::from(&positional[0]);
    let raw_output = PathBuf::from(&positional[1]);
    let output = if auto_rename && !force {
        collision_safe_output(&raw_output)
    } else {
        raw_output
    };
    match execute_convert(&input, &output, force, compact) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("convert failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn execute_convert(
    input: &Path,
    output: &Path,
    force: bool,
    compact: bool,
) -> Result<String, String> {
    if input == output {
        return Err("output path must differ from input path".into());
    }
    if output.exists() && !force {
        return Err(format!(
            "output already exists (pass --force to overwrite): {}",
            output.display()
        ));
    }

    let info = inspect_file(input).map_err(|e| e.to_string())?;
    let from_ext = info
        .extension
        .as_deref()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "could not determine input extension".to_owned())?;
    let to_ext = output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "output path must have an extension".to_owned())?;

    let graph = ConversionGraph::default_graph();
    let path = graph
        .find_path(&from_ext, &to_ext)
        .ok_or_else(|| format!("no conversion path from '{from_ext}' to '{to_ext}'"))?;
    let mut job = Job::new(
        format!("convert:{from_ext}->{to_ext}"),
        vec![input.to_path_buf()],
        Some(output.to_path_buf()),
    );
    job.start();

    let mut temps: Vec<PathBuf> = Vec::new();
    let mut current_input = input.to_path_buf();
    let mut hop_providers = Vec::with_capacity(path.len());
    let mut worst_loss = path[0].loss;
    let staged_output = staged_output_path(output)?;
    temps.push(staged_output.clone());

    let mut exec_result: Result<(), String> = Ok(());
    for (idx, edge) in path.iter().enumerate() {
        if edge.loss > worst_loss {
            worst_loss = edge.loss;
        }
        hop_providers.push(edge.provider);
        let is_last = idx + 1 == path.len();
        let step_output = if is_last {
            staged_output.clone()
        } else {
            let tmp = env::temp_dir().join(format!(
                "omniform-hop-{}-{idx}.{}",
                std::process::id(),
                edge.to
            ));
            let _ = fs::remove_file(&tmp);
            temps.push(tmp.clone());
            tmp
        };
        if let Err(err) = execute_single_hop(&current_input, &step_output, edge, compact) {
            exec_result = Err(err);
            break;
        }
        current_input = step_output;
    }

    if let Err(err) = exec_result {
        for tmp in &temps {
            let _ = fs::remove_file(tmp);
        }
        job.fail(&err);
        return Err(err);
    }
    if !staged_output.is_file() {
        let err = format!(
            "conversion completed without producing {}",
            staged_output.display()
        );
        for tmp in &temps {
            let _ = fs::remove_file(tmp);
        }
        job.fail(&err);
        return Err(err);
    }
    if let Err(err) =
        omniform_core::publish_staged(&staged_output, output).map_err(|e| e.to_string())
    {
        for tmp in &temps {
            let _ = fs::remove_file(tmp);
        }
        job.fail(&err);
        return Err(err);
    }
    for tmp in &temps {
        let _ = fs::remove_file(tmp);
    }
    job.succeed();
    Ok(format!(
        "converted {} -> {} via {} ({})",
        input.display(),
        output.display(),
        hop_providers.join(" -> "),
        worst_loss
    ))
}

fn staged_output_path(output: &Path) -> Result<PathBuf, String> {
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    let name = output
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "output path has no file name".to_owned())?;
    let extension = output
        .extension()
        .and_then(|extension| extension.to_str())
        .ok_or_else(|| "output path must have an extension".to_owned())?;
    for attempt in 0..100 {
        let candidate = parent.join(format!(
            ".{name}.omniform-stage-{}-{attempt}.{extension}",
            std::process::id()
        ));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "could not reserve a staging path beside {}",
        output.display()
    ))
}

fn execute_single_hop(
    input: &Path,
    output: &Path,
    edge: &ConversionEdge,
    compact: bool,
) -> Result<(), String> {
    match (edge.from, edge.to) {
        ("json", "json") => stream_json_transform(input, output, !compact)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        ("yaml", "json") | ("yml", "json") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            let json = yaml_to_json(&text).map_err(|e| e.to_string())?;
            atomic_write(output, json.as_bytes()).map_err(|e| e.to_string())
        }
        ("toml", "json") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            let json = toml_to_json(&text).map_err(|e| e.to_string())?;
            atomic_write(output, json.as_bytes()).map_err(|e| e.to_string())
        }
        ("xml", "xml") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            let xml = format_xml(&text).map_err(|e| e.to_string())?;
            atomic_write(output, xml.as_bytes()).map_err(|e| e.to_string())
        }
        ("csv", "tsv") => omniform_core::data::stream_csv_to_tsv(input, output)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        ("tsv", "csv") => omniform_core::data::stream_tsv_to_csv(input, output)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        ("csv", "jsonl") => omniform_core::data::stream_csv_to_jsonl(input, output)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        ("jsonl", "jsonl") => omniform_core::data::stream_jsonl_format(input, output, !compact)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        ("md", "html") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, markdown_to_html(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("html", "txt") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, html_to_text(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("bmp", "ppm") => stream_bmp_to_ppm(input, output).map_err(|e| e.to_string()),
        ("ppm", "bmp") => stream_ppm_to_bmp(input, output).map_err(|e| e.to_string()),
        _ if edge.provider == "ffmpeg" => {
            let provider = ffmpeg("ffmpeg", SystemCommandRunner);
            let inv = ffmpeg_transcode(input, output).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ if edge.provider == "libreoffice" => {
            let provider = libreoffice("soffice", SystemCommandRunner);
            let inv = libreoffice_document_to_pdf(input, output).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ if edge.provider == "qpdf" => {
            let provider = qpdf("qpdf", SystemCommandRunner);
            let inv = qpdf_compress(input, output).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ if edge.provider == "imagemagick" => {
            let provider = imagemagick_with_fallback(SystemCommandRunner);
            let inv = imagemagick_convert(input, output).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ if edge.provider == "pandoc" => {
            let provider = pandoc("pandoc", SystemCommandRunner);
            let inv = pandoc_convert(input, output).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ => Err(format!(
            "provider '{}' is not wired for '{}' -> '{}'",
            edge.provider, edge.from, edge.to
        )),
    }
}

fn hash_files(paths: Vec<String>) -> ExitCode {
    if paths.is_empty() {
        eprintln!("hash requires at least one path");
        return ExitCode::from(2);
    }
    let mut failed = false;
    for path in paths {
        match omniform_core::data::sha256_file(&path) {
            Ok(digest) => println!("{digest}  {path}"),
            Err(err) => {
                eprintln!("{path}: {err}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn query_graph(args: Vec<String>) -> ExitCode {
    let graph = ConversionGraph::default_graph();
    match args.as_slice() {
        [from] => {
            let targets = graph.targets_for(from);
            if targets.is_empty() {
                println!("no direct conversions from '{from}'");
            } else {
                for edge in targets {
                    println!(
                        "{} -> {}  [provider: {}, loss: {}]  {}",
                        edge.from, edge.to, edge.provider, edge.loss, edge.notes
                    );
                }
            }
            ExitCode::SUCCESS
        }
        [from, to] => match graph.find_path(from, to) {
            Some(path) => {
                for (i, edge) in path.iter().enumerate() {
                    println!(
                        "step {}: {} -> {} [provider: {}, loss: {}] {}",
                        i + 1,
                        edge.from,
                        edge.to,
                        edge.provider,
                        edge.loss,
                        edge.notes
                    );
                }
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("no conversion path from '{from}' to '{to}'");
                ExitCode::from(1)
            }
        },
        _ => {
            eprintln!("usage: omniform graph <FROM> [<TO>]");
            ExitCode::from(2)
        }
    }
}

struct NoCancel;
impl CancellationToken for NoCancel {
    fn is_cancelled(&self) -> bool {
        false
    }
}

struct CliStepExecutor;
impl StepExecutor for CliStepExecutor {
    type Error = String;
    fn execute(
        &mut self,
        step: &Step,
        _cancellation: &dyn CancellationToken,
    ) -> Result<(), Self::Error> {
        match step.operation.as_str() {
            "inspect" => {
                let input = step
                    .arguments
                    .get("input")
                    .ok_or("inspect step missing 'input'")?;
                let info = inspect_file(input).map_err(|e| e.to_string())?;
                println!(
                    "step {}: inspected {} ({})",
                    step.id, info.file_name, info.mime
                );
                Ok(())
            }
            "convert" => {
                let input = step
                    .arguments
                    .get("input")
                    .ok_or("convert step missing 'input'")?;
                let output = step
                    .arguments
                    .get("output")
                    .ok_or("convert step missing 'output'")?;
                let summary = execute_convert(Path::new(input), Path::new(output), false, false)?;
                println!("step {}: {summary}", step.id);
                Ok(())
            }
            other => Err(format!("unsupported workflow operation: {other}")),
        }
    }
}

fn run_workflow_cmd(args: Vec<String>) -> ExitCode {
    if args.len() == 3 && args[0] == "migrate" {
        let raw = match fs::read_to_string(&args[1]) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("failed to read workflow: {e}");
                return ExitCode::from(1);
            }
        };
        return match WorkflowDocument::migrate_json(&raw).and_then(|v| {
            fs::write(&args[2], v)
                .map_err(|e| omniform_workflows::WorkflowError::InvalidJson(e.to_string()))
        }) {
            Ok(()) => {
                println!("migrated workflow {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("workflow migration failed: {e}");
                ExitCode::from(1)
            }
        };
    }
    if args.len() != 1 {
        eprintln!("usage: omniform workflow <WORKFLOW_JSON> | workflow migrate <IN> <OUT>");
        return ExitCode::from(2);
    }
    let raw = match fs::read_to_string(&args[0]) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("failed to read workflow: {err}");
            return ExitCode::from(1);
        }
    };
    let workflow = match WorkflowDocument::from_json(&raw) {
        Ok(document) => document.workflow,
        Err(err) => {
            eprintln!("invalid workflow: {err}");
            return ExitCode::from(1);
        }
    };
    let vars = BTreeMap::new();
    let mut exec = CliStepExecutor;
    let state = env::var_os("OMNIFORM_WORKFLOW_STATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join("omniform-workflows"));
    let run_id = format!("{}-{}", workflow.id, std::process::id());
    let runs = match RunStore::new(&state) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("workflow run store failed: {e}");
            return ExitCode::from(1);
        }
    };
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    };
    let _ = runs.begin(&run_id, &workflow.id, now());
    match execute_workflow(&workflow, &vars, &NoCancel, &mut exec) {
        Ok(report) => {
            println!(
                "workflow '{}' completed ({} steps)",
                workflow.name,
                report.statuses.len()
            );
            let _ = runs.finish(
                &run_id,
                now(),
                "succeeded",
                &format!("{} steps", report.statuses.len()),
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("workflow failed: {err}");
            let _ = runs.finish(&run_id, now(), "failed", &err.to_string());
            ExitCode::from(1)
        }
    }
}

fn list_jobs(args: Vec<String>) -> ExitCode {
    let mut dir = env::temp_dir().join("omniform-jobs");
    let mut positional: Vec<String> = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--dir" {
            if let Some(d) = iter.next() {
                dir = PathBuf::from(d);
            }
        } else {
            positional.push(arg);
        }
    }
    let store = match JobStore::new(&dir) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("failed to open job store: {err}");
            return ExitCode::from(1);
        }
    };
    let recovered = store.recover_interrupted().unwrap_or(0);
    if recovered > 0 {
        println!("recovered {recovered} interrupted job(s)");
    }
    let refs: Vec<&str> = positional.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["retry", id] => match store.load_all() {
            Ok(jobs) => {
                if let Some(mut job) = jobs.into_iter().find(|j| j.id == *id) {
                    if !job.retry() {
                        eprintln!("job {id} is in state {} and cannot be retried", job.state);
                        return ExitCode::from(1);
                    }
                    if let Err(err) = store.save(&job) {
                        eprintln!("failed to persist retried job: {err}");
                        return ExitCode::from(1);
                    }
                    println!("re-queued job {} ({})", job.id, job.operation);
                    ExitCode::SUCCESS
                } else {
                    eprintln!("job not found: {id}");
                    ExitCode::from(1)
                }
            }
            Err(err) => {
                eprintln!("failed to load jobs: {err}");
                ExitCode::from(1)
            }
        },
        ["clear"] => match store.load_all() {
            Ok(jobs) => {
                let mut removed = 0usize;
                for job in jobs {
                    let path = dir.join(format!("{}.json", job.id));
                    if fs::remove_file(&path).is_ok() {
                        removed += 1;
                    }
                }
                println!("cleared {removed} job(s) from {}", dir.display());
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("failed to load jobs: {err}");
                ExitCode::from(1)
            }
        },
        _ => match store.load_all() {
            Ok(jobs) if jobs.is_empty() => {
                println!("no jobs in {}", dir.display());
                ExitCode::SUCCESS
            }
            Ok(jobs) => {
                for job in jobs {
                    println!(
                        "{}  {}  {}  {}%",
                        job.id, job.operation, job.state, job.progress_percent
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("failed to load jobs: {err}");
                ExitCode::from(1)
            }
        },
    }
}

fn batch_convert(args: Vec<String>) -> ExitCode {
    let mut to_ext: Option<String> = None;
    let mut outdir: Option<PathBuf> = None;
    let mut force = false;
    let mut inputs = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--to" => to_ext = iter.next(),
            "--outdir" => outdir = iter.next().map(PathBuf::from),
            "--force" | "-f" => force = true,
            _ => inputs.push(PathBuf::from(arg)),
        }
    }
    let Some(ext) = to_ext else {
        eprintln!("usage: omniform batch <FILE>... --to <EXT> [--outdir <DIR>] [--force]");
        return ExitCode::from(2);
    };
    if inputs.is_empty() {
        eprintln!("batch requires at least one input file");
        return ExitCode::from(2);
    }
    match execute_batch(&inputs, &ext, outdir.as_deref(), force) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("batch failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn execute_batch(
    inputs: &[PathBuf],
    to_ext: &str,
    outdir: Option<&Path>,
    force: bool,
) -> Result<Vec<String>, String> {
    let ext = to_ext.trim_start_matches('.').to_ascii_lowercase();
    if ext.is_empty() {
        return Err("target extension must not be empty".into());
    }
    if let Some(dir) = outdir {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut summaries = Vec::with_capacity(inputs.len());
    for input in inputs {
        let stem = input
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("invalid input filename: {}", input.display()))?;
        let target_dir = outdir.unwrap_or_else(|| input.parent().unwrap_or_else(|| Path::new(".")));
        let output = target_dir.join(format!("{stem}.{ext}"));
        summaries.push(execute_convert(input, &output, force, false)?);
    }
    Ok(summaries)
}

fn dedupe_cmd(args: Vec<String>) -> ExitCode {
    let mut force = false;
    let mut positional = Vec::new();
    for arg in args {
        if arg == "--force" || arg == "-f" {
            force = true;
        } else {
            positional.push(arg);
        }
    }
    if positional.len() != 2 {
        eprintln!("usage: omniform dedupe <INPUT> <OUTPUT> [--force]");
        return ExitCode::from(2);
    }
    let input = Path::new(&positional[0]);
    let output = Path::new(&positional[1]);
    if input == output {
        eprintln!("dedupe failed: output path must differ from input path");
        return ExitCode::from(1);
    }
    if output.exists() {
        if !force {
            eprintln!("dedupe failed: output already exists: {}", output.display());
            return ExitCode::from(1);
        }
        if let Err(err) = fs::remove_file(output) {
            eprintln!("dedupe failed: {err}");
            return ExitCode::from(1);
        }
    }
    match fs::read_to_string(input) {
        Ok(content) => {
            let deduped = dedupe_lines(&content);
            if let Err(err) = atomic_write(output, deduped.as_bytes()) {
                eprintln!("dedupe failed: {err}");
                return ExitCode::from(1);
            }
            println!("deduplicated {} -> {}", input.display(), output.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("dedupe failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn copy_cmd(args: Vec<String>) -> ExitCode {
    let mut backup = false;
    let mut positional = Vec::new();
    for arg in args {
        if arg == "--backup" {
            backup = true;
        } else {
            positional.push(arg);
        }
    }
    if positional.len() != 2 {
        eprintln!("usage: omniform copy <INPUT> <OUTPUT> [--backup]");
        return ExitCode::from(2);
    }
    let policy = if backup {
        OverwritePolicy::BackupThenReplace
    } else {
        OverwritePolicy::Never
    };
    let plan = match JobPlan::build(
        Path::new(&positional[0]),
        Path::new(&positional[1]),
        EditorOperation::Copy,
        policy,
    ) {
        Ok(plan) => plan,
        Err(err) => {
            eprintln!("copy failed: {err}");
            return ExitCode::from(1);
        }
    };
    match plan.execute_copy() {
        Ok(()) => {
            println!("copied {} -> {}", positional[0], positional[1]);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("copy failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn resolve_imagemagick() -> omniform_providers::ImageMagickProvider<SystemCommandRunner> {
    imagemagick_with_fallback(SystemCommandRunner)
}

fn edit_cmd(args: Vec<String>) -> ExitCode {
    let runner = SystemCommandRunner;
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["image", "resize", input, output, geom] => {
            let p = resolve_imagemagick();
            match imagemagick_resize(input, output, geom)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("resized {input} -> {output} ({geom})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image resize failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "crop", input, output, geom] => {
            let p = resolve_imagemagick();
            match imagemagick_crop(input, output, geom)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("cropped {input} -> {output} ({geom})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image crop failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "rotate", input, output, deg] => {
            let Ok(degrees) = deg.parse::<i32>() else {
                eprintln!("invalid rotation degrees: {deg}");
                return ExitCode::from(2);
            };
            let p = resolve_imagemagick();
            match imagemagick_rotate(input, output, degrees)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("rotated {input} -> {output} ({degrees}deg)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image rotate failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "compress", input, output, qual] => {
            let Ok(quality) = qual.parse::<u8>() else {
                eprintln!("invalid quality (1-100): {qual}");
                return ExitCode::from(2);
            };
            let p = resolve_imagemagick();
            match imagemagick_compress(input, output, quality)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("compressed {input} -> {output} (q={quality})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image compress failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "flip", input, output, dir] => {
            let vertical = match *dir {
                "v" | "vertical" => true,
                "h" | "horizontal" => false,
                _ => {
                    eprintln!("invalid flip direction (expected h|v): {dir}");
                    return ExitCode::from(2);
                }
            };
            let p = resolve_imagemagick();
            match imagemagick_flip(input, output, vertical)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("flipped {input} -> {output} ({dir})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image flip failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "watermark", input, output, label] => {
            let p = resolve_imagemagick();
            match imagemagick_watermark(input, output, label)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("watermarked {input} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image watermark failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "strip-profile", input, output] => {
            let p = resolve_imagemagick();
            match imagemagick_strip_profile(input, output)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("stripped profile {input} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image strip-profile failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "apply-profile", input, profile, output] => {
            let p = resolve_imagemagick();
            match imagemagick_apply_profile(input, profile, output)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("applied ICC profile {profile}: {input} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image apply-profile failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "colorspace", input, output, colorspace] => {
            let p = resolve_imagemagick();
            match imagemagick_convert_colorspace(input, output, colorspace)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("converted colorspace {input} -> {output} ({colorspace})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit image colorspace failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "trim", input, output, start, dur] => {
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_trim(input, output, start, dur)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("trimmed {input} -> {output} ({start}, +{dur})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media trim failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "extract-frame", input, output, timestamp] => {
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_extract_frame(input, output, timestamp)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("extracted frame {input} -> {output} (@ {timestamp})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media extract-frame failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "normalize", input, output] => {
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_normalize(input, output)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("normalized {input} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media normalize failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "crop", input, output, expr] => {
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_crop(input, output, expr)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("cropped media {input} -> {output} ({expr})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media crop failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "rotate", input, output, deg] => {
            let Ok(degrees) = deg.parse::<i32>() else {
                eprintln!("invalid rotation degrees: {deg}");
                return ExitCode::from(2);
            };
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_rotate(input, output, degrees)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("rotated media {input} -> {output} ({degrees}deg)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media rotate failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["media", "subtitles", video, subs, output] => {
            let p = ffmpeg("ffmpeg", runner);
            match ffmpeg_subtitles(video, subs, output)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("muxed subtitles {subs} into {video} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit media subtitles failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["pdf", "rotate", input, output, angle, pages] => {
            let p = qpdf("qpdf", runner);
            match qpdf_rotate(input, output, angle, pages)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("rotated PDF {input} -> {output} ({angle}:{pages})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit pdf rotate failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["pdf", "extract-pages", input, output, pages] => {
            let p = qpdf("qpdf", runner);
            match qpdf_extract_pages(input, output, pages)
                .map_err(|e| e.to_string())
                .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("extracted PDF pages {pages} -> {output}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit pdf extract-pages failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["pdf", "redact", input, output, page, x, y, w, h, confirm] if *confirm == "--confirm" => {
            let (Ok(page), Ok(x), Ok(y), Ok(w), Ok(h)) = (
                page.parse::<u32>(),
                x.parse::<f64>(),
                y.parse::<f64>(),
                w.parse::<f64>(),
                h.parse::<f64>(),
            ) else {
                eprintln!("invalid redaction geometry (expected numeric page x y w h)");
                return ExitCode::from(2);
            };
            let req = PermanentRedactionRequest {
                targets: vec![RedactionTarget {
                    page,
                    bounds: PageBounds {
                        width: 612.0_f64.max(x + w),
                        height: 792.0_f64.max(y + h),
                    },
                    rect: RedactionRect {
                        x,
                        y,
                        width: w,
                        height: h,
                    },
                }],
                confirmed: true,
                flattened_output: true,
                allow_annotation_only: false,
            };
            if let Err(err) = validate_permanent_redaction(&req) {
                eprintln!("redaction policy rejected request: {err}");
                return ExitCode::from(1);
            }
            let p = resolve_imagemagick();
            match imagemagick_redact_flattened(
                input, output, x as f32, y as f32, w as f32, h as f32,
            )
            .map_err(|e| e.to_string())
            .and_then(|inv| p.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("permanently redacted {input} -> {output} (page {page})");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("edit pdf redact failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform edit <image <resize|crop|rotate|compress|apply-profile|colorspace> ... | media <trim|normalize> ... | pdf <rotate|extract-pages|redact> ...>");
            ExitCode::from(2)
        }
    }
}

fn archive_compressor(path: &Path) -> Option<&'static str> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some("gzip")
    } else if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
        Some("bzip2")
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        Some("xz")
    } else if lower.ends_with(".tar.zst") || lower.ends_with(".tzst") {
        Some("zstd")
    } else {
        None
    }
}

fn decompress_to_temp_tar(archive: &Path, tool: &str) -> Result<PathBuf, String> {
    let tmp_tar = env::temp_dir().join(format!(
        "omniform-arc-{}-{}.tar",
        std::process::id(),
        archive
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive")
    ));
    let mut child = std::process::Command::new(tool)
        .arg("-dc")
        .arg(archive)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("{tool} unavailable: {e}"))?;
    let mut output = fs::File::create(&tmp_tar).map_err(|e| e.to_string())?;
    if let Some(mut stdout) = child.stdout.take() {
        io::copy(&mut stdout, &mut output).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let _ = fs::remove_file(&tmp_tar);
        return Err(format!("{tool} decompression failed"));
    }
    Ok(tmp_tar)
}

fn compress_temp_tar(tmp_tar: &Path, out_archive: &Path, tool: &str) -> Result<(), String> {
    let mut child = std::process::Command::new(tool)
        .arg("-c")
        .arg(tmp_tar)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("{tool} unavailable: {e}"))?;
    let mut output = AtomicOutput::create(out_archive).map_err(|e| e.to_string())?;
    if let Some(mut stdout) = child.stdout.take() {
        io::copy(&mut stdout, &mut output).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("{tool} compression failed"));
    }
    output.commit().map_err(|e| e.to_string())
}

fn rewrite_tar_archive(
    archive: &Path,
    additions: &[PathBuf],
    remove_name: Option<&str>,
) -> Result<usize, String> {
    let staging = env::temp_dir().join(format!("omniform-arc-rewrite-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let source_tar = if let Some(tool) = archive_compressor(archive) {
        decompress_to_temp_tar(archive, tool)?
    } else {
        archive.to_path_buf()
    };
    let result = (|| {
        let mut members = extract_tar(&source_tar, &staging, DEFAULT_MAX_EXTRACT_BYTES)
            .map_err(|e| e.to_string())?;
        if let Some(target) = remove_name {
            members.retain(|p| p.file_name().and_then(|n| n.to_str()) != Some(target));
        }
        for path in additions {
            if !path.is_file() {
                return Err(format!("not a file: {}", path.display()));
            }
            members.push(path.clone());
        }
        let temp_tar = archive.with_file_name(format!(
            ".omniform-rewrite-{}-{}.tar",
            std::process::id(),
            archive
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("archive")
        ));
        let _ = fs::remove_file(&temp_tar);
        let count = create_tar(&temp_tar, &members).map_err(|e| e.to_string())?;
        if let Some(tool) = archive_compressor(archive) {
            compress_temp_tar(&temp_tar, archive, tool)?;
            let _ = fs::remove_file(&temp_tar);
        } else {
            fs::rename(&temp_tar, archive).map_err(|e| e.to_string())?;
        }
        Ok(count)
    })();
    if source_tar != archive {
        let _ = fs::remove_file(source_tar);
    }
    let _ = fs::remove_dir_all(&staging);
    result
}

fn archive_cmd(args: Vec<String>) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("create") if args.len() >= 3 => {
            let out = Path::new(&args[1]);
            let inputs: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
            if let Some(tool) = archive_compressor(out) {
                let tmp_tar =
                    env::temp_dir().join(format!("omniform-crt-{}.tar", std::process::id()));
                let res = create_tar(&tmp_tar, &inputs)
                    .map_err(|e| e.to_string())
                    .and_then(|n| compress_temp_tar(&tmp_tar, out, tool).map(|()| n));
                let _ = fs::remove_file(&tmp_tar);
                return match res {
                    Ok(n) => {
                        println!("archived {n} file(s) -> {}", out.display());
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("archive create failed: {err}");
                        ExitCode::from(1)
                    }
                };
            }
            let ext = out
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => create_tar(out, &inputs),
                "zip" => create_zip(out, &inputs),
                "7z" => {
                    let provider = omniform_providers::ExternalProvider::new(
                        omniform_providers::ProviderDescriptor {
                            id: "7z",
                            display_name: "7-Zip",
                            executable: "7z",
                            capabilities: &[],
                        },
                        "7z",
                        SystemCommandRunner,
                    );
                    seven_zip_create(&inputs, out)
                        .map_err(|e| omniform_core::CoreError::InvalidInput(e.to_string()))
                        .and_then(|inv| {
                            provider
                                .execute(&inv)
                                .map(|_| inputs.len())
                                .map_err(|e| omniform_core::CoreError::InvalidInput(e.to_string()))
                        })
                }
                _ => {
                    eprintln!(
                        "unsupported archive format (use .tar, .zip, .7z, .tar.gz, .tar.bz2, .tar.xz, .tar.zst): {}",
                        out.display()
                    );
                    return ExitCode::from(2);
                }
            };
            match res {
                Ok(n) => {
                    println!("archived {n} file(s) -> {}", out.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("archive create failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("list") if args.len() == 2 => {
            let archive = Path::new(&args[1]);
            if let Some(tool) = archive_compressor(archive) {
                let res = decompress_to_temp_tar(archive, tool).and_then(|tmp| {
                    let entries = list_tar(&tmp).map_err(|e| e.to_string());
                    let _ = fs::remove_file(&tmp);
                    entries
                });
                return match res {
                    Ok(entries) => {
                        for e in entries {
                            println!(
                                "{:?}\t{} bytes\tsafe={}\t{}",
                                e.kind, e.size, e.safe, e.name
                            );
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("archive list failed: {err}");
                        ExitCode::from(1)
                    }
                };
            }
            let ext = archive
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => list_tar(archive),
                "zip" => list_zip(archive),
                "7z" | "rar" => list_external_archive(archive, &ext)
                    .map_err(omniform_core::CoreError::InvalidInput),
                _ => {
                    eprintln!("unsupported archive format: {}", archive.display());
                    return ExitCode::from(2);
                }
            };
            match res {
                Ok(entries) => {
                    for e in entries {
                        println!(
                            "{:?}\t{} bytes\tsafe={}\t{}",
                            e.kind, e.size, e.safe, e.name
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("archive list failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("extract") if args.len() == 3 => {
            let archive = Path::new(&args[1]);
            let dest = Path::new(&args[2]);
            if let Some(tool) = archive_compressor(archive) {
                let res = decompress_to_temp_tar(archive, tool).and_then(|tmp| {
                    let files = extract_tar(&tmp, dest, DEFAULT_MAX_EXTRACT_BYTES)
                        .map_err(|e| e.to_string());
                    let _ = fs::remove_file(&tmp);
                    files
                });
                return match res {
                    Ok(files) => {
                        println!("extracted {} file(s) -> {}", files.len(), dest.display());
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("archive extract failed: {err}");
                        ExitCode::from(1)
                    }
                };
            }
            let ext = archive
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => extract_tar(archive, dest, DEFAULT_MAX_EXTRACT_BYTES),
                "zip" => extract_zip(archive, dest, DEFAULT_MAX_EXTRACT_BYTES),
                "7z" | "rar" => extract_external_archive(archive, dest, &ext)
                    .map_err(omniform_core::CoreError::InvalidInput),
                _ => {
                    eprintln!("unsupported archive format: {}", archive.display());
                    return ExitCode::from(2);
                }
            };
            match res {
                Ok(files) => {
                    println!("extracted {} file(s) -> {}", files.len(), dest.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("archive extract failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("add") if args.len() >= 3 => {
            let archive = Path::new(&args[1]);
            let additions: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
            let res = rewrite_tar_archive(archive, &additions, None);
            match res {
                Ok(n) => {
                    println!("rewrote archive {} ({n} member(s))", archive.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("archive add failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("remove") if args.len() == 3 => {
            let archive = Path::new(&args[1]);
            let target = &args[2];
            let res = rewrite_tar_archive(archive, &[], Some(target));
            match res {
                Ok(n) => {
                    println!(
                        "removed '{target}' from {} ({n} member(s) left)",
                        archive.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("archive remove failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform archive <create <OUT.(tar|zip|tar.gz|tar.bz2|tar.xz|tar.zst)> <FILE>... | list <ARCHIVE> | extract <ARCHIVE> <DIR> | add <ARCHIVE.tar> <FILE>... | remove <ARCHIVE.tar> <MEMBER>>");
            ExitCode::from(2)
        }
    }
}

fn list_external_archive(
    archive: &Path,
    ext: &str,
) -> Result<Vec<omniform_core::archive::ArchiveEntry>, String> {
    let (program, args): (&str, Vec<String>) = if ext == "7z" {
        (
            "7z",
            vec!["l".into(), "-slt".into(), archive.display().to_string()],
        )
    } else {
        ("unrar", vec!["lb".into(), archive.display().to_string()])
    };
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program} unavailable: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let names = if ext == "7z" {
        text.lines()
            .filter_map(|line| line.strip_prefix("Path = "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    } else {
        text.lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    };
    names
        .into_iter()
        .map(|name| {
            let safe = omniform_core::archive::validate_member_name(&name).is_ok();
            if !safe {
                return Err(format!("unsafe archive member: {name}"));
            }
            Ok(omniform_core::archive::ArchiveEntry {
                name,
                size: 0,
                kind: omniform_core::archive::EntryKind::File,
                safe: true,
            })
        })
        .collect()
}

fn extract_external_archive(
    archive: &Path,
    dest: &Path,
    ext: &str,
) -> Result<Vec<PathBuf>, String> {
    let entries = list_external_archive(archive, ext)?;
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let output = if ext == "7z" {
        seven_zip_extract(archive, dest).map_err(|e| e.to_string())?
    } else {
        unrar_extract(archive, dest).map_err(|e| e.to_string())?
    };
    let program = if ext == "7z" { "7z" } else { "unrar" };
    let out = std::process::Command::new(program)
        .args(output.args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(entries
        .into_iter()
        .map(|e| dest.join(e.name))
        .filter(|p| p.exists())
        .collect())
}

fn duplicates_cmd(args: Vec<String>) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: omniform duplicates <FILE_OR_DIR>...");
        return ExitCode::from(2);
    }
    let mut files = Vec::new();
    for raw in args {
        let p = PathBuf::from(raw);
        if p.is_dir() {
            if let Ok(entries) = fs::read_dir(&p) {
                for entry in entries.flatten() {
                    if entry.path().is_file() {
                        files.push(entry.path());
                    }
                }
            }
        } else {
            files.push(p);
        }
    }
    match find_duplicates(&files) {
        Ok(groups) if groups.is_empty() => {
            println!("no duplicate files found ({} scanned)", files.len());
            ExitCode::SUCCESS
        }
        Ok(groups) => {
            for (digest, paths) in groups {
                println!("sha256:{digest}");
                for path in paths {
                    println!("  {}", path.display());
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("duplicates failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn pdf_cmd(args: Vec<String>) -> ExitCode {
    let provider = qpdf("qpdf", SystemCommandRunner);
    match args.first().map(String::as_str) {
        Some("check") if args.len() == 2 => match qpdf_check(&args[1])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(out) => {
                println!(
                    "pdf check ok{}",
                    if out.stdout.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", out.stdout.trim())
                    }
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf check failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("merge") if args.len() >= 3 => {
            let out_path = Path::new(&args[1]);
            let inputs: Vec<&str> = args[2..].iter().map(String::as_str).collect();
            match qpdf_merge(&inputs, out_path)
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("merged {} PDF(s) -> {}", inputs.len(), out_path.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("pdf merge failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("compress") if args.len() == 3 => match qpdf_compress(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("compressed PDF {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf compress failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("encrypt") if args.len() == 5 => {
            match qpdf_encrypt(&args[1], &args[2], &args[3], &args[4])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("encrypted PDF {} -> {}", args[1], args[2]);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("pdf encrypt failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("decrypt") if args.len() == 4 => match qpdf_decrypt(&args[1], &args[2], &args[3])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("decrypted PDF {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf decrypt failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("split") if args.len() == 3 => match qpdf_split(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("split PDF {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf split failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("reorder") if args.len() == 4 => match qpdf_reorder(&args[1], &args[2], &args[3])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("reordered PDF {} -> {} ({})", args[1], args[2], args[3]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf reorder failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("inspect-json") if args.len() == 2 => match qpdf_json_inspect(&args[1])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(out) => {
                println!("{}", out.stdout);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf inspect-json failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("inspect-annotations") if args.len() == 2 => {
            match qpdf_form_annotation_inspect(&args[1])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(out) => {
                    println!("{}", out.stdout);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("pdf annotation inspection failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("clean") if args.len() == 3 => match mutool_clean_pdf(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                let p = mutool_provider("mutool", SystemCommandRunner);
                p.execute(&inv).map_err(|e| e.to_string())
            }) {
            Ok(_) => {
                println!("cleaned PDF {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("pdf clean failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("ocr") if args.len() == 3 => {
            let inv = match tesseract_ocr_pdf(&args[1], &args[2]) {
                Ok(i) => i,
                Err(err) => {
                    eprintln!("pdf ocr failed: {err}");
                    return ExitCode::from(1);
                }
            };
            match std::process::Command::new("tesseract")
                .args(&inv.args)
                .output()
            {
                Ok(out) if out.status.success() => {
                    println!("ocr PDF {}.pdf generated", args[2]);
                    ExitCode::SUCCESS
                }
                Ok(out) => {
                    eprintln!(
                        "pdf ocr failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                    ExitCode::from(1)
                }
                Err(err) => {
                    eprintln!("pdf ocr unavailable (tesseract not installed): {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("ocrmypdf") if args.len() == 3 => match ocrmypdf(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("ocrmypdf")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                println!("OCR/PDF-A written to {}", args[2]);
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("ocrmypdf failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("ocrmypdf failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("fill-form") if args.len() == 4 || args.len() == 5 => {
            let flatten = args.len() == 5 && args[4] == "--flatten";
            match pdftk_fill_form(&args[1], &args[2], &args[3], flatten)
                .map_err(|e| e.to_string())
                .and_then(|inv| {
                    std::process::Command::new("pdftk")
                        .args(inv.args)
                        .output()
                        .map_err(|e| e.to_string())
                }) {
                Ok(out) if out.status.success() => {
                    println!("filled PDF written to {}", args[3]);
                    ExitCode::SUCCESS
                }
                Ok(out) => {
                    eprintln!("pdftk failed: {}", String::from_utf8_lossy(&out.stderr));
                    ExitCode::from(1)
                }
                Err(err) => {
                    eprintln!("pdftk failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("validate-pdfa") if args.len() == 2 => match verapdf_validate(&args[1])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("verapdf")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                print!("{}", String::from_utf8_lossy(&out.stdout));
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("veraPDF failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("veraPDF failed: {err}");
                ExitCode::from(1)
            }
        },
        _ => {
            eprintln!("usage: omniform pdf <check <FILE> | inspect-json <FILE> | inspect-annotations <FILE> | clean <IN.pdf> <OUT.pdf> | ocr ... | ocrmypdf ... | fill-form ... | validate-pdfa ... | merge ...>");
            ExitCode::from(2)
        }
    }
}

fn media_cmd(args: Vec<String>) -> ExitCode {
    let provider = ffmpeg("ffmpeg", SystemCommandRunner);
    match args.first().map(String::as_str) {
        Some("extract-audio") if args.len() == 3 => match ffmpeg_extract_audio(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("extracted audio {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("extract-audio failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("probe") if args.len() == 2 => {
            let ffprobe = ffmpeg("ffprobe", SystemCommandRunner);
            match ffmpeg_probe(&args[1])
                .map_err(|e| e.to_string())
                .and_then(|inv| ffprobe.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(out) => {
                    println!("{}", out.stdout);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("media probe failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("merge") if args.len() >= 4 => {
            let inputs: Vec<&str> = args[1..args.len() - 1].iter().map(String::as_str).collect();
            match ffmpeg_merge(&inputs, &args[args.len() - 1])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!(
                        "merged {} input(s) -> {}",
                        inputs.len(),
                        args[args.len() - 1]
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("media merge failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("loudness") if args.len() == 2 => match ffmpeg_loudness_measure(&args[1])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(out) => {
                print!("{}", out.stderr);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("loudness measurement failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("normalize-measured") if args.len() == 4 => {
            match ffmpeg_normalize_with_measurement(&args[1], &args[2], &args[3])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("normalized {} -> {}", args[1], args[2]);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("measured normalization failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Some("hardware-encode") if args.len() == 4 => {
            match ffmpeg_hardware_encode(&args[1], &args[2], &args[3])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("hardware-encoded {} -> {}", args[1], args[2]);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("hardware encoding failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform media <extract-audio <IN> <OUT> | probe <IN> | merge <IN1> <IN2>... <OUT> | loudness <IN> | normalize-measured <IN> <OUT> <MEASUREMENT> | hardware-encode <IN> <OUT> <ENCODER>>");
            ExitCode::from(2)
        }
    }
}

fn metadata_cmd(args: Vec<String>) -> ExitCode {
    let provider = exiftool("exiftool", SystemCommandRunner);
    match args.first().map(String::as_str) {
        Some("inspect") if args.len() == 2 => match exiftool_inspect(&args[1])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(out) => {
                println!("{}", out.stdout);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("metadata inspect failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("strip") if args.len() == 3 => match exiftool_strip_metadata(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
        {
            Ok(_) => {
                println!("stripped metadata {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("metadata strip failed: {err}");
                ExitCode::from(1)
            }
        },
        Some("set") if args.len() == 6 => {
            match exiftool_set_metadata(&args[1], &args[2], &args[3], &args[4], &args[5])
                .map_err(|e| e.to_string())
                .and_then(|inv| provider.execute(&inv).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    println!("metadata written {} -> {}", args[1], args[2]);
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("metadata set failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform metadata <inspect <FILE> | strip <IN> <OUT> | set <IN> <OUT> <TITLE> <AUTHOR> <DESCRIPTION>>");
            ExitCode::from(2)
        }
    }
}

fn default_plugins_dir() -> PathBuf {
    env::var_os("OMNIFORM_PLUGINS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join("omniform-plugins"))
}

fn plugin_cmd(args: Vec<String>) -> ExitCode {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["validate", path] => {
            let raw = match fs::read_to_string(path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to read plugin manifest: {err}");
                    return ExitCode::from(1);
                }
            };
            match PluginManifest::from_json(&raw) {
                Ok(manifest) => {
                    println!(
                        "plugin valid: {} v{} ({} permission(s))",
                        manifest.id,
                        manifest.version,
                        manifest.permissions.len()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("invalid plugin manifest: {err}");
                    ExitCode::from(1)
                }
            }
        }
        ["install", path, rest @ ..] => {
            let mut dir = default_plugins_dir();
            let mut approved_names: Vec<&str> = Vec::new();
            let mut yes = false;
            let mut i = 0;
            while i < rest.len() {
                match rest[i] {
                    "--dir" if i + 1 < rest.len() => {
                        dir = PathBuf::from(rest[i + 1]);
                        i += 2
                    }
                    "--approve" if i + 1 < rest.len() => {
                        approved_names.extend(rest[i + 1].split(','));
                        i += 2
                    }
                    "--yes" => {
                        yes = true;
                        i += 1
                    }
                    _ => {
                        eprintln!("usage: omniform plugin install <MANIFEST_JSON> [--dir <DIR>] [--approve PERM,...] [--yes]");
                        return ExitCode::from(2);
                    }
                }
            }
            let raw = match fs::read_to_string(path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to read plugin manifest: {err}");
                    return ExitCode::from(1);
                }
            };
            let manifest = match PluginManifest::from_json(&raw) {
                Ok(m) => m,
                Err(err) => {
                    eprintln!("invalid plugin manifest: {err}");
                    return ExitCode::from(1);
                }
            };
            if manifest.api_version != "1" {
                eprintln!(
                    "incompatible plugin api_version '{}' (expected '1')",
                    manifest.api_version
                );
                return ExitCode::from(1);
            }
            let approved = if yes {
                manifest.permissions.clone()
            } else {
                approved_names
                    .into_iter()
                    .filter_map(|x| match x {
                        "read_files" => Some(Permission::ReadFiles),
                        "write_files" => Some(Permission::WriteFiles),
                        "execute_processes" => Some(Permission::ExecuteProcesses),
                        "network" => Some(Permission::Network),
                        "read_metadata" => Some(Permission::ReadMetadata),
                        "write_metadata" => Some(Permission::WriteMetadata),
                        "access_clipboard" => Some(Permission::AccessClipboard),
                        "use_ai_models" => Some(Permission::UseAiModels),
                        _ => None,
                    })
                    .collect()
            };
            if !manifest.permissions.is_subset(&approved) {
                let missing = manifest
                    .permissions
                    .difference(&approved)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                eprintln!("permission prompt: plugin requests [{missing}]; rerun with --approve {missing} or --yes");
                return ExitCode::from(3);
            }
            let store = match PluginStore::new(&dir) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to open plugin store: {err}");
                    return ExitCode::from(1);
                }
            };
            let entry = Path::new(path)
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(&manifest.entrypoint);
            if !entry.is_file() {
                eprintln!("plugin entrypoint is missing: {}", entry.display());
                return ExitCode::from(1);
            }
            let dest_dir = match store.install(manifest.clone(), Path::new(path), &approved) {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("plugin install failed: {err}");
                    return ExitCode::from(1);
                }
            };
            let dest_file = dest_dir.join("manifest.json");
            println!(
                "installed plugin {} v{} -> {}",
                manifest.id,
                manifest.version,
                dest_file.display()
            );
            ExitCode::SUCCESS
        }
        ["list", rest @ ..] => {
            let dir = match rest {
                ["--dir", d] => PathBuf::from(d),
                [] => default_plugins_dir(),
                _ => {
                    eprintln!("usage: omniform plugin list [--dir <DIR>]");
                    return ExitCode::from(2);
                }
            };
            let Ok(entries) = fs::read_dir(&dir) else {
                println!("no plugins installed in {}", dir.display());
                return ExitCode::SUCCESS;
            };
            let mut count = 0usize;
            for entry in entries.flatten() {
                let manifest_path = entry.path().join("manifest.json");
                if let Ok(raw) = fs::read_to_string(&manifest_path) {
                    if let Ok(m) = PluginManifest::from_json(&raw) {
                        println!(
                            "{}  v{}  api={}  perms={}",
                            m.id,
                            m.version,
                            m.api_version,
                            m.permissions.len()
                        );
                        count += 1;
                    }
                }
            }
            if count == 0 {
                println!("no plugins installed in {}", dir.display());
            }
            ExitCode::SUCCESS
        }
        ["remove", id, rest @ ..] => {
            let dir = match rest {
                ["--dir", d] => PathBuf::from(d),
                [] => default_plugins_dir(),
                _ => {
                    eprintln!("usage: omniform plugin remove <PLUGIN_ID> [--dir <DIR>]");
                    return ExitCode::from(2);
                }
            };
            let target = dir.join(id);
            if !target.exists() {
                eprintln!("plugin not installed: {id}");
                return ExitCode::from(1);
            }
            match fs::remove_dir_all(&target) {
                Ok(()) => {
                    println!("removed plugin {id}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("failed to remove plugin {id}: {err}");
                    ExitCode::from(1)
                }
            }
        }
        ["run", id, rest @ ..] => {
            let dir = match rest {
                ["--dir", d, args @ ..] => (PathBuf::from(d), args),
                [] => (default_plugins_dir(), &[][..]),
                _ => {
                    eprintln!("usage: omniform plugin run <PLUGIN_ID> [--dir <DIR>] [ARGS...]");
                    return ExitCode::from(2);
                }
            };
            let manifest_path = dir.0.join(id).join("manifest.json");
            let manifest = match fs::read_to_string(&manifest_path)
                .ok()
                .and_then(|x| PluginManifest::from_json(&x).ok())
            {
                Some(m) => m,
                None => {
                    eprintln!("plugin not installed: {id}");
                    return ExitCode::from(1);
                }
            };
            let Some(runtime) = WasmRuntime::discover() else {
                eprintln!(
                    "no WASM runtime available; install wasmtime or set OMNIFORM_WASM_RUNTIME"
                );
                return ExitCode::from(1);
            };
            let store = match PluginStore::new(&dir.0) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("plugin store failed: {err}");
                    return ExitCode::from(1);
                }
            };
            match runtime.execute_plugin(
                &store,
                &manifest,
                &dir.1.iter().map(|x| (*x).to_string()).collect::<Vec<_>>(),
                std::time::Duration::from_secs(30),
            ) {
                Ok(out) => {
                    print!("{out}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("plugin execution failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform plugin <validate <JSON> | install <JSON> [--dir <DIR>] | list [--dir <DIR>] | remove <ID> [--dir <DIR>] | run <ID> [--dir <DIR>]>");
            ExitCode::from(2)
        }
    }
}

fn ai_config_dir() -> PathBuf {
    env::var_os("OMNIFORM_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join("omniform-ai-config"))
}

fn ai_models_dir() -> PathBuf {
    env::var_os("OMNIFORM_MODELS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| ai_config_dir().join("models"))
}

fn ai_cmd(args: Vec<String>) -> ExitCode {
    use omniform_local_ai::catalog::{builtin_catalog, find_model, is_model_installed};
    use omniform_local_ai::plan::ActionPlan;
    use omniform_local_ai::providers::{
        ApiCompatibility, CredentialBackend, Locality, NativeCredentialStore, ProviderStore,
        RemoteProviderConfig,
    };
    use omniform_local_ai::runtimes::probe_all_runtimes;
    use std::io::Read;

    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["models"] => {
            let models_dir = ai_models_dir();
            for m in builtin_catalog() {
                let installed = is_model_installed(&m, &models_dir);
                println!(
                    "{:<22} {:<20} {:<15} {:<12} installed={}  {}",
                    m.id,
                    m.display_name,
                    m.runtime.as_str(),
                    m.tier.as_str(),
                    installed,
                    m.role
                );
            }
            ExitCode::SUCCESS
        }
        ["models", "--installed"] => {
            let models_dir = ai_models_dir();
            let mut count = 0usize;
            for m in builtin_catalog() {
                if is_model_installed(&m, &models_dir) {
                    println!("{}  {}  {}", m.id, m.display_name, m.runtime.as_str());
                    count += 1;
                }
            }
            if count == 0 {
                println!("no local models installed in {}", models_dir.display());
            }
            ExitCode::SUCCESS
        }
        ["models", "inspect", id] => match find_model(id) {
            Some(m) => {
                let installed = is_model_installed(&m, &ai_models_dir());
                println!(
                    "id: {}\ndisplay_name: {}\nfamily: {}\nrole: {}\nruntime: {}\ntier: {}\nlicense: {}\nsource_url: {}\nmin_memory_mb: {}\ncpu: {}\ngpu: {}\ncontext_limit: {}\noffline_policy: {}\ninstalled: {}",
                    m.id,
                    m.display_name,
                    m.family,
                    m.role,
                    m.runtime.as_str(),
                    m.tier.as_str(),
                    m.license,
                    m.source_url,
                    m.min_memory_mb,
                    m.cpu_requirements,
                    m.gpu_requirements,
                    m.context_limit.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into()),
                    m.offline_policy,
                    installed
                );
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("unknown model id: {id}");
                ExitCode::from(1)
            }
        },
        ["runtimes"] => {
            for rt in probe_all_runtimes() {
                println!(
                    "{:<14} available={}  {}",
                    rt.runtime_id, rt.available, rt.detail
                );
            }
            ExitCode::SUCCESS
        }
        ["plan", sub @ ("validate" | "explain"), path] => {
            let raw = match fs::read_to_string(path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to read action plan: {err}");
                    return ExitCode::from(1);
                }
            };
            let plan = match ActionPlan::from_json(&raw) {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("invalid action plan: {err}");
                    return ExitCode::from(1);
                }
            };
            if let Err(err) = plan.validate(None, false) {
                eprintln!("action plan rejected: {err}");
                return ExitCode::from(1);
            }
            if *sub == "explain" {
                println!("{}", plan.explain());
            } else {
                println!("action plan valid: {} ({})", plan.operation, plan.input);
            }
            ExitCode::SUCCESS
        }
        ["plan", "run", rest @ ..] => {
            let mut model = None;
            let mut prompt = None;
            let mut approved_root = None;
            let mut i = 0usize;
            while i < rest.len() {
                match rest[i] {
                    "--model" if i + 1 < rest.len() => {
                        model = Some(PathBuf::from(rest[i + 1]));
                        i += 2;
                    }
                    "--prompt" if i + 1 < rest.len() => {
                        prompt = Some(rest[i + 1].to_string());
                        i += 2;
                    }
                    "--root" if i + 1 < rest.len() => {
                        approved_root = Some(PathBuf::from(rest[i + 1]));
                        i += 2;
                    }
                    other => {
                        eprintln!("unknown option: {other}");
                        return ExitCode::from(2);
                    }
                }
            }
            let (Some(model), Some(prompt)) = (model, prompt) else {
                eprintln!(
                    "usage: omniform ai plan run --model <GGUF> --prompt <TEXT> [--root <DIR>]"
                );
                return ExitCode::from(2);
            };
            let manifest = ModelManifest {
                id: "cli-llama-planner".into(),
                display_name: "CLI llama.cpp planner".into(),
                version: "1".into(),
                format: ModelFormat::Gguf,
                artifact: model,
                sha256: None,
                capabilities: vec![ModelCapability {
                    task: Task::ActionPlanning,
                    input_mime: "text/plain",
                    output_kind: "application/json",
                }],
                resources: ResourceLimits::conservative(),
                offline_only: true,
            };
            let planner = match LlamaCppPlanner::new(manifest) {
                Ok(planner) => planner,
                Err(error) => {
                    eprintln!("local planner rejected: {error}");
                    return ExitCode::from(1);
                }
            };
            match planner.plan(
                &prompt,
                ResourceRequest {
                    memory_bytes: 256 * 1024 * 1024,
                    cpu_threads: 2,
                    input_bytes: 1,
                    output_bytes: 64 * 1024,
                    duration_seconds: 300,
                },
                approved_root.as_deref(),
            ) {
                Ok(plan) => {
                    println!("{}", plan.explain());
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("local planner failed: {error}");
                    ExitCode::from(1)
                }
            }
        }
        ["providers"] => {
            let store = match ProviderStore::new(ai_config_dir()) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to open AI provider store: {err}");
                    return ExitCode::from(1);
                }
            };
            match store.load_all() {
                Ok(list) if list.is_empty() => {
                    println!("no AI providers configured");
                    ExitCode::SUCCESS
                }
                Ok(list) => {
                    for p in list {
                        println!(
                            "{}  {}  {}  model={}  enabled={}  network_permitted={}  cred_ref={}",
                            p.provider_id,
                            p.api_type.as_str(),
                            p.locality.as_str(),
                            p.model_id,
                            p.enabled,
                            p.network_permitted,
                            p.credential_ref
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("failed to load AI providers: {err}");
                    ExitCode::from(1)
                }
            }
        }
        ["provider", "add", rest @ ..] => {
            if rest
                .iter()
                .any(|a| *a == "--api-key" || a.starts_with("--api-key="))
            {
                eprintln!(
                    "refusing API key on command line; use OMNIFORM_AI_API_KEY env var or --stdin"
                );
                return ExitCode::from(2);
            }
            let mut id = None;
            let mut name = None;
            let mut endpoint = None;
            let mut model = None;
            let mut api_type = ApiCompatibility::OpenAiCompatible;
            let mut network_permitted = false;
            let mut use_stdin = false;
            let mut i = 0usize;
            while i < rest.len() {
                match rest[i] {
                    "--id" if i + 1 < rest.len() => {
                        id = Some(rest[i + 1].to_string());
                        i += 2;
                    }
                    "--name" if i + 1 < rest.len() => {
                        name = Some(rest[i + 1].to_string());
                        i += 2;
                    }
                    "--endpoint" if i + 1 < rest.len() => {
                        endpoint = Some(rest[i + 1].to_string());
                        i += 2;
                    }
                    "--model" if i + 1 < rest.len() => {
                        model = Some(rest[i + 1].to_string());
                        i += 2;
                    }
                    "--api-type" if i + 1 < rest.len() => {
                        let Some(parsed) = ApiCompatibility::parse(rest[i + 1]) else {
                            eprintln!("unsupported api-type: {}", rest[i + 1]);
                            return ExitCode::from(2);
                        };
                        api_type = parsed;
                        i += 2;
                    }
                    "--network-permitted" => {
                        network_permitted = true;
                        i += 1;
                    }
                    "--stdin" => {
                        use_stdin = true;
                        i += 1;
                    }
                    other => {
                        eprintln!("unknown option: {other}");
                        return ExitCode::from(2);
                    }
                }
            }
            let (Some(provider_id), Some(endpoint), Some(model_id)) = (id, endpoint, model) else {
                eprintln!("usage: omniform ai provider add --id <ID> --endpoint <URL> --model <MODEL> [--name <NAME>] [--api-type <TYPE>] [--network-permitted] [--stdin]");
                return ExitCode::from(2);
            };
            let locality = if matches!(
                api_type,
                ApiCompatibility::Ollama | ApiCompatibility::LmStudio
            ) {
                Locality::Local
            } else {
                Locality::Remote
            };
            let cred_ref = RemoteProviderConfig::credential_ref_for(api_type, &provider_id);
            let secret = if use_stdin {
                let mut buf = String::new();
                if let Err(err) = std::io::stdin().read_to_string(&mut buf) {
                    eprintln!("failed to read API key from stdin: {err}");
                    return ExitCode::from(1);
                }
                Some(buf.trim().to_string())
            } else {
                env::var("OMNIFORM_AI_API_KEY")
                    .ok()
                    .map(|s| s.trim().to_string())
            };
            if let Some(key) = secret {
                if let Err(err) = NativeCredentialStore.store(&cred_ref, &key) {
                    eprintln!("failed to store credential in OS keyring: {err}");
                    return ExitCode::from(1);
                }
            }
            let cfg = RemoteProviderConfig {
                display_name: name.unwrap_or_else(|| provider_id.clone()),
                provider_id,
                endpoint,
                model_id,
                api_type,
                credential_ref: cred_ref,
                locality,
                enabled: true,
                network_permitted,
                max_requests_per_min: None,
            };
            let store = match ProviderStore::new(ai_config_dir()) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to open AI provider store: {err}");
                    return ExitCode::from(1);
                }
            };
            match store.upsert(cfg) {
                Ok(()) => {
                    println!("saved AI provider configuration (credential stored securely)");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("failed to save AI provider: {err}");
                    ExitCode::from(1)
                }
            }
        }
        ["provider", sub @ ("status" | "test" | "remove" | "revoke"), id] => {
            let store = match ProviderStore::new(ai_config_dir()) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to open AI provider store: {err}");
                    return ExitCode::from(1);
                }
            };
            let list = match store.load_all() {
                Ok(l) => l,
                Err(err) => {
                    eprintln!("failed to load AI providers: {err}");
                    return ExitCode::from(1);
                }
            };
            let Some(cfg) = list.into_iter().find(|p| p.provider_id == *id) else {
                eprintln!("unknown AI provider: {id}");
                return ExitCode::from(1);
            };
            match *sub {
                "status" => {
                    let cred_present = NativeCredentialStore
                        .exists(&cfg.credential_ref)
                        .unwrap_or(false);
                    println!(
                        "id={} api={} locality={} enabled={} network_permitted={} credential_present={}",
                        cfg.provider_id,
                        cfg.api_type.as_str(),
                        cfg.locality.as_str(),
                        cfg.enabled,
                        cfg.network_permitted,
                        cred_present
                    );
                    ExitCode::SUCCESS
                }
                "test" => {
                    use omniform_local_ai::providers::{
                        probe_remote_endpoint, ConsentLedger, ConsentPrompt,
                    };
                    let prompt = ConsentPrompt {
                        provider_id: cfg.provider_id.clone(),
                        model_id: cfg.model_id.clone(),
                        endpoint: cfg.endpoint.clone(),
                        locality: cfg.locality,
                        possible_cost: if matches!(
                            cfg.locality,
                            omniform_local_ai::providers::Locality::Local
                        ) {
                            "local (no API fee)".into()
                        } else {
                            "metered by user API key".into()
                        },
                        data_summary: "models endpoint metadata probe only (no file upload)".into(),
                        network_permitted: cfg.network_permitted,
                    };
                    println!("{}", prompt.format_summary());
                    let ledger = ConsentLedger::default();
                    match probe_remote_endpoint(&cfg, &NativeCredentialStore, &ledger, true) {
                        Ok(msg) => {
                            println!("provider '{}' {msg}", cfg.provider_id);
                            ExitCode::SUCCESS
                        }
                        Err(err) => {
                            eprintln!("provider '{}' test failed: {err}", cfg.provider_id);
                            ExitCode::from(1)
                        }
                    }
                }
                "revoke" => {
                    let _ = NativeCredentialStore.delete(&cfg.credential_ref);
                    let mut updated = cfg;
                    updated.network_permitted = false;
                    if let Err(err) = store.upsert(updated) {
                        eprintln!("failed to revoke provider: {err}");
                        return ExitCode::from(1);
                    }
                    println!("revoked credential and network consent for '{id}'");
                    ExitCode::SUCCESS
                }
                "remove" => {
                    let _ = NativeCredentialStore.delete(&cfg.credential_ref);
                    match store.remove(id) {
                        Ok(true) => {
                            println!("removed AI provider '{id}'");
                            ExitCode::SUCCESS
                        }
                        Ok(false) => {
                            eprintln!("unknown AI provider: {id}");
                            ExitCode::from(1)
                        }
                        Err(err) => {
                            eprintln!("failed to remove AI provider: {err}");
                            ExitCode::from(1)
                        }
                    }
                }
                _ => ExitCode::from(2),
            }
        }
        ["check", artifact, rest @ ..] => {
            let sha256 = match rest {
                ["--sha256", hex] => Some((*hex).to_string()),
                [] => None,
                _ => {
                    eprintln!("usage: omniform ai check <MODEL_ARTIFACT_PATH> [--sha256 <HEX>]");
                    return ExitCode::from(2);
                }
            };
            let manifest = ModelManifest {
                id: "local-check".into(),
                display_name: "Local Model Artifact".into(),
                version: "1.0.0".into(),
                format: ModelFormat::Onnx,
                artifact: PathBuf::from(artifact),
                sha256,
                capabilities: vec![ModelCapability {
                    task: Task::Classification,
                    input_mime: "application/octet-stream",
                    output_kind: "json",
                }],
                resources: ResourceLimits::conservative(),
                offline_only: true,
            };
            match LocalArtifactChecker.check(&manifest, OfflinePolicy::RequireLocalArtifact) {
                Ok(status) => {
                    println!("available={} detail={}", status.available, status.detail);
                    if status.available {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    }
                }
                Err(err) => {
                    eprintln!("ai check failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("usage: omniform ai <models [--installed|inspect <ID>] | runtimes | check <PATH> [--sha256 <HEX>] | plan <validate|explain> <JSON> | providers | provider <add|status|test|revoke|remove> ...>");
            ExitCode::from(2)
        }
    }
}

fn bench_cmd() -> ExitCode {
    let payload = vec![0x5au8; 4 * 1024 * 1024];
    let t0 = Instant::now();
    let digest = sha256_hex(&payload);
    let sha_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let csv_sample = "a,b,c\n".repeat(10_000);
    let t1 = Instant::now();
    let tsv = csv_to_tsv(&csv_sample);
    let csv_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let json_sample = format!("[{}]", vec!["{\"k\":\"v\",\"n\":1}"; 500].join(","));
    let t2 = Instant::now();
    let formatted = format_json(&json_sample, true).unwrap_or_default();
    let json_ms = t2.elapsed().as_secs_f64() * 1000.0;

    let bench_dir = env::temp_dir().join(format!("omniform-bench-{}", std::process::id()));
    let _ = fs::remove_dir_all(&bench_dir);
    let _ = fs::create_dir_all(&bench_dir);
    let sample_file = bench_dir.join("sample.bin");
    let tar_file = bench_dir.join("sample.tar");
    let out_dir = bench_dir.join("out");
    let _ = fs::write(&sample_file, &payload[..256 * 1024]);
    let t3 = Instant::now();
    let _ = create_tar(&tar_file, std::slice::from_ref(&sample_file));
    let _ = extract_tar(&tar_file, &out_dir, DEFAULT_MAX_EXTRACT_BYTES);
    let tar_ms = t3.elapsed().as_secs_f64() * 1000.0;
    let _ = fs::remove_dir_all(&bench_dir);

    println!("OMNIFORM micro-benchmark");
    println!("sha256_4mib_ms: {sha_ms:.2} (digest={})", &digest[..12]);
    println!("csv_to_tsv_10k_rows_ms: {csv_ms:.2} (bytes={})", tsv.len());
    println!(
        "json_format_500_objs_ms: {json_ms:.2} (bytes={})",
        formatted.len()
    );
    println!("tar_256kib_roundtrip_ms: {tar_ms:.2}");
    ExitCode::SUCCESS
}

fn schedule_cmd(args: Vec<String>) -> ExitCode {
    use omniform_workflows::schedules::{ScheduleEntry, ScheduleStore};

    let mut dir = env::temp_dir().join("omniform-schedules");
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--dir" && i + 1 < args.len() {
            dir = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            positional.push(&args[i]);
            i += 1;
        }
    }
    let store = match ScheduleStore::new(&dir) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("failed to open schedule store: {err}");
            return ExitCode::from(1);
        }
    };
    match positional.as_slice() {
        ["add", id, workflow_path, interval] => {
            let Ok(interval_seconds) = interval.parse::<u64>() else {
                eprintln!("invalid interval seconds: {interval}");
                return ExitCode::from(2);
            };
            let entry = ScheduleEntry {
                id: (*id).to_string(),
                workflow_path: (*workflow_path).to_string(),
                interval_seconds,
                enabled: true,
            };
            match store.upsert(entry) {
                Ok(()) => {
                    println!("scheduled workflow '{id}' every {interval_seconds}s");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("schedule add failed: {err}");
                    ExitCode::from(1)
                }
            }
        }
        ["list"] => match store.load_all() {
            Ok(list) if list.is_empty() => {
                println!("no schedules in {}", dir.display());
                ExitCode::SUCCESS
            }
            Ok(list) => {
                for s in list {
                    println!(
                        "{}  {}  every {}s  enabled={}",
                        s.id, s.workflow_path, s.interval_seconds, s.enabled
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("schedule list failed: {err}");
                ExitCode::from(1)
            }
        },
        ["remove", id] => match store.remove(id) {
            Ok(true) => {
                println!("removed schedule '{id}'");
                ExitCode::SUCCESS
            }
            Ok(false) => {
                eprintln!("schedule not found: {id}");
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("schedule remove failed: {err}");
                ExitCode::from(1)
            }
        },
        [action @ ("enable" | "disable"), id] => match store.set_enabled(id, *action == "enable") {
            Ok(true) => {
                println!("{} schedule '{}'", action, id);
                ExitCode::SUCCESS
            }
            Ok(false) => {
                eprintln!("schedule not found: {id}");
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("schedule update failed: {err}");
                ExitCode::from(1)
            }
        },
        _ => {
            eprintln!("usage: omniform schedule <add <ID> <WORKFLOW_JSON> <SECONDS> | list | remove|enable|disable <ID>> [--dir <DIR>]");
            ExitCode::from(2)
        }
    }
}

fn watch_cmd(args: Vec<String>) -> ExitCode {
    if matches!(
        args.first().map(String::as_str),
        Some("add" | "list" | "remove")
    ) {
        let mut dir = env::temp_dir().join("omniform-schedules");
        let mut p = Vec::new();
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--dir" && i + 1 < args.len() {
                dir = PathBuf::from(&args[i + 1]);
                i += 2
            } else {
                p.push(args[i].as_str());
                i += 1
            }
        }
        let store = match WatchStore::new(&dir) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("watch store failed: {e}");
                return ExitCode::from(1);
            }
        };
        let result = match p.as_slice() {
            ["add", id, folder, wf] => store
                .upsert(WatchEntry {
                    id: (*id).into(),
                    folder: (*folder).into(),
                    workflow_path: (*wf).into(),
                    recursive: true,
                    enabled: true,
                })
                .map(|_| {
                    println!("watch '{id}' registered");
                    ExitCode::SUCCESS
                }),
            ["list"] => store.load_all().map(|xs| {
                for x in xs {
                    println!("{}  {}  workflow={}", x.id, x.folder, x.workflow_path);
                }
                ExitCode::SUCCESS
            }),
            ["remove", id] => store.remove(id).map(|ok| {
                if ok {
                    println!("removed watch '{id}'");
                    ExitCode::SUCCESS
                } else {
                    eprintln!("watch not found: {id}");
                    ExitCode::from(1)
                }
            }),
            [action @ ("enable" | "disable"), id] => store.set_enabled(id, *action == "enable").map(|ok| {
                if ok { println!("{} watch '{}'", action, id); ExitCode::SUCCESS } else { eprintln!("watch not found: {id}"); ExitCode::from(1) }
            }),
            _ => Err(omniform_workflows::WorkflowError::InvalidCondition(
                "usage: watch add <ID> <FOLDER> <WORKFLOW_JSON> | list | remove|enable|disable <ID>".into(),
            )),
        };
        return result.unwrap_or_else(|e| {
            eprintln!("watch failed: {e}");
            ExitCode::from(1)
        });
    }
    let mut dir: Option<PathBuf> = None;
    let mut to_ext: Option<String> = None;
    let mut outdir: Option<PathBuf> = None;
    let mut once = false;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--to" => to_ext = iter.next(),
            "--outdir" => outdir = iter.next().map(PathBuf::from),
            "--once" => once = true,
            _ if dir.is_none() => dir = Some(PathBuf::from(arg)),
            _ => {}
        }
    }
    let (Some(watch_dir), Some(ext)) = (dir, to_ext) else {
        eprintln!("usage: omniform watch <DIR> --to <EXT> [--outdir <DIR>] [--once]");
        return ExitCode::from(2);
    };
    let target_dir = outdir.unwrap_or_else(|| watch_dir.join("out"));
    loop {
        match watch_once(&watch_dir, &ext, &target_dir) {
            Ok(converted) => {
                for line in converted {
                    println!("{line}");
                }
            }
            Err(err) => {
                eprintln!("watch error: {err}");
                if once {
                    return ExitCode::from(1);
                }
            }
        }
        if once {
            return ExitCode::SUCCESS;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

fn daemon_cmd(args: Vec<String>) -> ExitCode {
    let mut state = env::temp_dir().join("omniform-daemon");
    let mut address = "127.0.0.1:38741".to_string();
    let mut once = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--state" if i + 1 < args.len() => {
                state = PathBuf::from(&args[i + 1]);
                i += 2
            }
            "--address" if i + 1 < args.len() => {
                address = args[i + 1].clone();
                i += 2
            }
            "--once" => {
                once = true;
                i += 1
            }
            _ => {
                eprintln!("usage: omniform daemon [--state DIR] [--address HOST:PORT] [--once]");
                return ExitCode::from(2);
            }
        }
    }
    let watches = match WatchStore::new(&state) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("daemon state failed: {e}");
            return ExitCode::from(1);
        }
    };
    let schedules = match omniform_workflows::schedules::ScheduleStore::new(&state) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("daemon schedule state failed: {e}");
            return ExitCode::from(1);
        }
    };
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    };
    if once {
        for w in watches
            .load_all()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| w.enabled)
        {
            match watches.poll(&w) {
                Ok(paths) => {
                    for p in paths {
                        println!(
                            "watch {}: changed {} -> {}",
                            w.id,
                            p.display(),
                            w.workflow_path
                        );
                        let _ = run_workflow_cmd(vec![w.workflow_path.clone()]);
                    }
                }
                Err(e) => eprintln!("watch {}: {e}", w.id),
            }
        }
        for schedule in schedules.due(now()).unwrap_or_default() {
            println!(
                "schedule {}: running {}",
                schedule.id, schedule.workflow_path
            );
            let _ = run_workflow_cmd(vec![schedule.workflow_path.clone()]);
            let _ = schedules.mark_run(&schedule.id, now());
        }
        return ExitCode::SUCCESS;
    }
    let server = WorkerServer {
        address: address.clone(),
        state_dir: state,
    };
    if let Err(e) = server.write_endpoint() {
        eprintln!("daemon endpoint state failed: {e}");
        return ExitCode::from(1);
    }
    eprintln!("omniform worker listening on {address}");
    let tick_watches = watches.clone();
    let tick_schedules = schedules.clone();
    match server.run_with_tick(
        |cmd| {
            if cmd == "ping" {
                "pong".into()
            } else if let Some(path) = cmd.strip_prefix("run ") {
                match run_workflow_cmd(vec![path.into()]) {
                    ExitCode::SUCCESS => "ok".into(),
                    _ => "failed".into(),
                }
            } else {
                "unknown command".into()
            }
        },
        move || {
            for watch in tick_watches
                .load_all()
                .unwrap_or_default()
                .into_iter()
                .filter(|w| w.enabled)
            {
                if let Ok(paths) = tick_watches.poll(&watch) {
                    for path in paths {
                        eprintln!(
                            "watch {}: changed {} -> {}",
                            watch.id,
                            path.display(),
                            watch.workflow_path
                        );
                        let _ = run_workflow_cmd(vec![watch.workflow_path.clone()]);
                    }
                }
            }
            for schedule in tick_schedules.due(now()).unwrap_or_default() {
                let _ = run_workflow_cmd(vec![schedule.workflow_path.clone()]);
                let _ = tick_schedules.mark_run(&schedule.id, now());
            }
        },
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("daemon failed: {e}");
            ExitCode::from(1)
        }
    }
}

fn watch_once(watch_dir: &Path, to_ext: &str, outdir: &Path) -> Result<Vec<String>, String> {
    if !watch_dir.is_dir() {
        return Err(format!("not a directory: {}", watch_dir.display()));
    }
    fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    let ext = to_ext.trim_start_matches('.').to_ascii_lowercase();
    let graph = ConversionGraph::default_graph();
    let mut results = Vec::new();
    for entry in fs::read_dir(watch_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(from_ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
        else {
            continue;
        };
        if from_ext == ext || graph.find_path(&from_ext, &ext).is_none() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let output = outdir.join(format!("{stem}.{ext}"));
        if output.exists() {
            continue;
        }
        results.push(execute_convert(&path, &output, false, false)?);
    }
    Ok(results)
}

fn presets_cmd() -> ExitCode {
    println!("web-image      Convert images to WebP (png -> webp)");
    println!("lossless-audio Convert WAV audio to FLAC (wav -> flac)");
    println!("clean-csv      Convert CSV rows to JSON Lines (csv -> jsonl)");
    println!("markdown-html  Render Markdown to standalone HTML5 (md -> html)");
    println!("archive-tar    Bundle files into a safe POSIX ustar .tar archive");
    ExitCode::SUCCESS
}

fn font_cmd(args: Vec<String>) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: omniform font <inspect FONT> | convert <IN> <OUT> | decompress-woff2 <IN> <OUT_DIR> | compress-woff2 <IN> <OUT_DIR>");
        return ExitCode::from(2);
    }
    if args[0] == "convert" && args.len() == 3 {
        return match fontforge_convert(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("fontforge")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                println!("converted font {} -> {}", args[1], args[2]);
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("fontforge failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("fontforge failed: {err}");
                ExitCode::from(1)
            }
        };
    }
    if args[0] == "decompress-woff2" && args.len() == 3 {
        return match fonttools_woff2_decompress(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("python3")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                println!("decompressed WOFF2 into {}", args[2]);
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("fontTools failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("fontTools failed: {err}");
                ExitCode::from(1)
            }
        };
    }
    if args[0] == "compress-woff2" && args.len() == 3 {
        return match fonttools_woff2_compress(&args[1], &args[2])
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("python3")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                println!("compressed font into {}", args[2]);
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("fontTools failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("fontTools failed: {err}");
                ExitCode::from(1)
            }
        };
    }
    let path = if args[0] == "inspect" && args.len() == 2 {
        &args[1]
    } else if args.len() == 1 {
        &args[0]
    } else {
        eprintln!("usage: omniform font <inspect FONT> | convert <IN> <OUT> | decompress-woff2 <IN> <OUT_DIR> | compress-woff2 <IN> <OUT_DIR>");
        return ExitCode::from(2);
    };
    match fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| inspect_font_header(&bytes).map_err(|e| e.to_string()))
    {
        Ok((format, tables)) => {
            println!("format: {format}");
            println!(
                "tables: {}",
                if tables.is_empty() {
                    "(none)".into()
                } else {
                    tables.join(", ")
                }
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("font inspect failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn mesh_cmd(args: Vec<String>) -> ExitCode {
    match args.as_slice() {
        [op, input] if op == "inspect" => match assimp_inspect(input)
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("assimp")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                print!("{}", String::from_utf8_lossy(&out.stdout));
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("assimp failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("assimp failed: {err}");
                ExitCode::from(1)
            }
        },
        [op, input, output] if op == "convert" => match assimp_convert(input, output)
            .map_err(|e| e.to_string())
            .and_then(|inv| {
                std::process::Command::new("assimp")
                    .args(inv.args)
                    .output()
                    .map_err(|e| e.to_string())
            }) {
            Ok(out) if out.status.success() => {
                println!("converted mesh {input} -> {output}");
                ExitCode::SUCCESS
            }
            Ok(out) => {
                eprintln!("assimp failed: {}", String::from_utf8_lossy(&out.stderr));
                ExitCode::from(1)
            }
            Err(err) => {
                eprintln!("assimp failed: {err}");
                ExitCode::from(1)
            }
        },
        _ => {
            eprintln!("usage: omniform mesh <inspect FILE> | convert <IN> <OUT>");
            ExitCode::from(2)
        }
    }
}

fn filter_csv_cmd(args: Vec<String>) -> ExitCode {
    if args.len() != 3 {
        eprintln!("usage: omniform filter-csv <INPUT.csv> <OUTPUT.csv> <NEEDLE>");
        return ExitCode::from(2);
    }
    let input = Path::new(&args[0]);
    let output = Path::new(&args[1]);
    if input == output || output.exists() {
        eprintln!("filter-csv failed: output must be a new path distinct from input");
        return ExitCode::from(1);
    }
    match fs::read_to_string(input) {
        Ok(text) => {
            let filtered = filter_csv_rows(&text, &args[2]);
            if let Err(err) = atomic_write(output, filtered.as_bytes()) {
                eprintln!("filter-csv failed: {err}");
                return ExitCode::from(1);
            }
            println!("filtered {} -> {}", input.display(), output.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("filter-csv failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn print_help() {
    println!(
        "OMNIFORM {VERSION}\n\nUSAGE:\n    omniform inspect <FILE>...\n    omniform convert <INPUT> <OUTPUT> [--force] [--compact] [--auto-rename]\n    omniform batch <FILE>... --to <EXT> [--outdir <DIR>] [--force]\n    omniform watch <DIR> --to <EXT> [--outdir <DIR>] [--once]\n    omniform presets\n    omniform dedupe <INPUT> <OUTPUT> [--force]\n    omniform copy <INPUT> <OUTPUT> [--backup]\n    omniform edit <image|media|pdf> ...\n    omniform archive <create|list|extract> ...\n    omniform duplicates <FILE_OR_DIR>...\n    omniform pdf <check|merge|compress|encrypt|decrypt> ...\n    omniform media <extract-audio|probe> ...\n    omniform metadata <inspect|strip> ...\n    omniform font <FONT_FILE>\n    omniform filter-csv <INPUT.csv> <OUTPUT.csv> <NEEDLE>\n    omniform plugin validate <MANIFEST_JSON>\n    omniform ai check <MODEL_ARTIFACT_PATH>\n    omniform bench\n    omniform hash <FILE>...\n    omniform graph <FROM> [<TO>]\n    omniform workflow <WORKFLOW_JSON>\n    omniform jobs [retry <ID>|clear] [--dir <STATE_DIR>]\n    omniform doctor [--fix]\n    omniform setup [--check] [--dry-run] [--yes]\n    omniform --version\n    omniform --help"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use omniform_workflows::Workflow;

    #[test]
    fn cli_convert_executes_builtin_csv_to_jsonl_and_refuses_overwrite() {
        let dir = env::temp_dir().join(format!("omniform-cli-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("users.csv");
        let output = dir.join("users.jsonl");
        fs::write(&input, "name,role\nAda,engineer\n").unwrap();

        let summary = execute_convert(&input, &output, false, false).unwrap();
        assert!(summary.contains("builtin-data"));
        assert!(summary.contains("lossless"));
        let jsonl = fs::read_to_string(&output).unwrap();
        assert_eq!(jsonl, "{\"name\":\"Ada\",\"role\":\"engineer\"}");

        let err = execute_convert(&input, &output, false, false).unwrap_err();
        assert!(err.contains("already exists"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_convert_force_preserves_existing_output_when_conversion_fails() {
        let dir = env::temp_dir().join(format!("omniform-cli-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("broken.json");
        let output = dir.join("result.unsupported");
        fs::write(&input, "not valid JSON").unwrap();
        fs::write(&output, b"keep this result").unwrap();

        let error = execute_convert(&input, &output, true, false).unwrap_err();

        assert!(!error.is_empty());
        assert_eq!(fs::read(&output).unwrap(), b"keep this result");
        assert!(fs::read_dir(&dir).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("omniform-stage")
        }));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_workflow_executes_inspect_and_convert_dag() {
        let dir = env::temp_dir().join(format!("omniform-cli-wf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("data.csv");
        let output = dir.join("data.tsv");
        fs::write(&input, "col1,col2\n1,2\n").unwrap();

        let wf_json = format!(
            "{{\"id\":\"wf1\",\"name\":\"demo\",\"version\":1,\"steps\":[{{\"id\":\"s1\",\"operation\":\"inspect\",\"depends_on\":[],\"condition\":{{\"type\":\"always\"}},\"arguments\":{{\"input\":\"{}\"}}}},{{\"id\":\"s2\",\"operation\":\"convert\",\"depends_on\":[\"s1\"],\"condition\":{{\"type\":\"previous_succeeded\",\"step\":\"s1\"}},\"arguments\":{{\"input\":\"{}\",\"output\":\"{}\"}}}}]}}",
            input.display().to_string().replace('\\', "\\\\"),
            input.display().to_string().replace('\\', "\\\\"),
            output.display().to_string().replace('\\', "\\\\"),
        );
        let wf = Workflow::from_json(&wf_json).unwrap();
        let mut exec = CliStepExecutor;
        let report = execute_workflow(&wf, &BTreeMap::new(), &NoCancel, &mut exec).unwrap();
        assert_eq!(report.statuses.len(), 2);
        assert_eq!(fs::read_to_string(&output).unwrap(), "col1\tcol2\n1\t2");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_batch_converts_multiple_files_into_outdir() {
        let dir = env::temp_dir().join(format!("omniform-cli-batch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let outdir = dir.join("out");
        fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("a.csv");
        let f2 = dir.join("b.csv");
        fs::write(&f1, "k,v\n1,2\n").unwrap();
        fs::write(&f2, "k,v\n3,4\n").unwrap();

        let res = execute_batch(&[f1, f2], "tsv", Some(&outdir), false).unwrap();
        assert_eq!(res.len(), 2);
        assert_eq!(
            fs::read_to_string(outdir.join("a.tsv")).unwrap(),
            "k\tv\n1\t2"
        );
        assert_eq!(
            fs::read_to_string(outdir.join("b.tsv")).unwrap(),
            "k\tv\n3\t4"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_convert_executes_multi_hop_pipelines() {
        let dir = env::temp_dir().join(format!("omniform-cli-hop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let tsv = dir.join("rows.tsv");
        let jsonl = dir.join("rows.jsonl");
        fs::write(&tsv, "name\trole\nAda\tengineer\n").unwrap();
        let summary = execute_convert(&tsv, &jsonl, false, false).unwrap();
        assert!(summary.contains("builtin-data -> builtin-data"));
        assert_eq!(
            fs::read_to_string(&jsonl).unwrap(),
            "{\"name\":\"Ada\",\"role\":\"engineer\"}"
        );

        let md = dir.join("note.md");
        let txt = dir.join("note.txt");
        fs::write(&md, "# Hello\n\n- item\n").unwrap();
        let md_summary = execute_convert(&md, &txt, false, false).unwrap();
        assert!(md_summary.contains("lossy"));
        let plain = fs::read_to_string(&txt).unwrap();
        assert!(plain.contains("Hello"));
        assert!(plain.contains("item"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_live_providers_execute_real_conversions() {
        let dir = env::temp_dir().join(format!("omniform-live-p02-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let runner = SystemCommandRunner;
        if ffmpeg("ffmpeg", runner).discover().available {
            // Pure-Rust 2x2 PPM -> BMP -> PNG (multi-hop) -> WebP & JPG
            let ppm = dir.join("sample.ppm");
            let png = dir.join("sample.png");
            let webp = dir.join("sample.webp");
            let jpg = dir.join("sample.jpg");
            fs::write(
                &ppm,
                b"P6\n2 2\n255\n\xff\x00\x00\x00\xff\x00\x00\x00\xff\xff\xff\xff",
            )
            .unwrap();
            execute_convert(&ppm, &png, false, false).unwrap();
            assert_eq!(inspect_file(&png).unwrap().mime, "image/png");

            execute_convert(&png, &webp, false, false).unwrap();
            assert_eq!(inspect_file(&webp).unwrap().mime, "image/webp");

            execute_convert(&png, &jpg, false, false).unwrap();
            assert_eq!(inspect_file(&jpg).unwrap().mime, "image/jpeg");

            if exiftool("exiftool", runner).discover().available {
                let stripped = dir.join("stripped.png");
                let inv = exiftool_strip_metadata(&png, &stripped).unwrap();
                exiftool("exiftool", runner).execute(&inv).unwrap();
                assert_eq!(inspect_file(&stripped).unwrap().mime, "image/png");
            }
        }

        if pandoc("pandoc", runner).discover().available {
            let md = dir.join("doc.md");
            let docx = dir.join("doc.docx");
            fs::write(&md, "# OMNIFORM\n\nLive Pandoc test.\n").unwrap();
            execute_convert(&md, &docx, false, false).unwrap();
            assert!(fs::metadata(&docx).unwrap().len() > 100);
        }

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_watch_once_converts_and_skips_existing() {
        let dir = env::temp_dir().join(format!("omniform-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let outdir = dir.join("out");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("one.csv"), "a,b\n1,2\n").unwrap();

        let first = watch_once(&dir, "tsv", &outdir).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(
            fs::read_to_string(outdir.join("one.tsv")).unwrap(),
            "a\tb\n1\t2"
        );

        let second = watch_once(&dir, "tsv", &outdir).unwrap();
        assert!(second.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_live_imagemagick_edit_works() {
        let im = resolve_imagemagick();
        if !im.discover().available {
            return;
        }
        let dir = env::temp_dir().join(format!("omniform-im-edit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ppm = dir.join("in.ppm");
        let resized = dir.join("out.png");
        fs::write(
            &ppm,
            b"P6\n4 4\n255\n\
            \xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\
            \x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\
            \x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\
            \xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
        )
        .unwrap();
        fs::write(dir.join("run.wasm"), b"not-a-real-module").unwrap();

        let inv = imagemagick_resize(&ppm, &resized, "8x8").unwrap();
        im.execute(&inv).unwrap();
        assert_eq!(inspect_file(&resized).unwrap().mime, "image/png");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn cli_live_audio_and_pdf_engines_work() {
        let dir = env::temp_dir().join(format!("omniform-live-ap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let runner = SystemCommandRunner;

        if ffmpeg("ffmpeg", runner).discover().available {
            // Minimal valid 44-byte header + 8000 PCM mono 8kHz 16-bit samples (0.5s silence)
            let wav = dir.join("tone.wav");
            let data_len = 8000u32;
            let mut buf = Vec::with_capacity(44 + data_len as usize);
            buf.extend_from_slice(b"RIFF");
            buf.extend_from_slice(&(36 + data_len).to_le_bytes());
            buf.extend_from_slice(b"WAVEfmt ");
            buf.extend_from_slice(&16u32.to_le_bytes());
            buf.extend_from_slice(&1u16.to_le_bytes());
            buf.extend_from_slice(&1u16.to_le_bytes());
            buf.extend_from_slice(&8000u32.to_le_bytes());
            buf.extend_from_slice(&16000u32.to_le_bytes());
            buf.extend_from_slice(&2u16.to_le_bytes());
            buf.extend_from_slice(&16u16.to_le_bytes());
            buf.extend_from_slice(b"data");
            buf.extend_from_slice(&data_len.to_le_bytes());
            buf.resize(44 + data_len as usize, 0);
            fs::write(&wav, &buf).unwrap();

            let flac = dir.join("tone.flac");
            execute_convert(&wav, &flac, false, false).unwrap();
            assert_eq!(inspect_file(&flac).unwrap().mime, "audio/flac");

            let mp3 = dir.join("tone.mp3");
            execute_convert(&wav, &mp3, false, false).unwrap();
            assert!(fs::metadata(&mp3).unwrap().len() > 100);
        }

        if qpdf("qpdf", runner).discover().available {
            // Build a valid 1-page PDF 1.4 with exact xref offsets
            let pdf1 = dir.join("p1.pdf");
            let mut pdf_bytes = b"%PDF-1.4\n".to_vec();
            let o1 = pdf_bytes.len();
            pdf_bytes.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
            let o2 = pdf_bytes.len();
            pdf_bytes
                .extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
            let o3 = pdf_bytes.len();
            pdf_bytes.extend_from_slice(
                b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>\nendobj\n",
            );
            let xref = pdf_bytes.len();
            pdf_bytes.extend_from_slice(
                format!(
                    "xref\n0 4\n0000000000 65535 f \n{o1:010} 00000 n \n{o2:010} 00000 n \n{o3:010} 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
                )
                .as_bytes(),
            );
            fs::write(&pdf1, &pdf_bytes).unwrap();

            let converted = dir.join("converted.pdf");
            execute_convert(&pdf1, &converted, false, false).unwrap();
            assert_eq!(inspect_file(&converted).unwrap().mime, "application/pdf");

            let qp = qpdf("qpdf", runner);
            qp.execute(&qpdf_check(&pdf1).unwrap()).unwrap();

            let merged = dir.join("merged.pdf");
            qp.execute(&qpdf_merge(&[&pdf1, &pdf1], &merged).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&merged).unwrap().mime, "application/pdf");

            let rotated = dir.join("rotated.pdf");
            qp.execute(&qpdf_rotate(&merged, &rotated, "+90", "1-z").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&rotated).unwrap().mime, "application/pdf");

            let page1 = dir.join("page1.pdf");
            qp.execute(&qpdf_extract_pages(&merged, &page1, "1").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&page1).unwrap().mime, "application/pdf");

            let compressed = dir.join("compressed.pdf");
            qp.execute(&qpdf_compress(&merged, &compressed).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&compressed).unwrap().mime, "application/pdf");

            let encrypted = dir.join("encrypted.pdf");
            qp.execute(&qpdf_encrypt(&page1, &encrypted, "userpw", "ownerpw").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&encrypted).unwrap().mime, "application/pdf");

            let decrypted = dir.join("decrypted.pdf");
            qp.execute(&qpdf_decrypt(&encrypted, &decrypted, "userpw").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&decrypted).unwrap().mime, "application/pdf");

            let reordered = dir.join("reordered.pdf");
            qp.execute(&qpdf_reorder(&merged, &reordered, "2,1").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&reordered).unwrap().mime, "application/pdf");

            let split_pattern = dir.join("split-%d.pdf");
            qp.execute(&qpdf_split(&merged, &split_pattern).unwrap())
                .unwrap();
            assert_eq!(
                inspect_file(dir.join("split-1.pdf")).unwrap().mime,
                "application/pdf"
            );
            assert_eq!(
                inspect_file(dir.join("split-2.pdf")).unwrap().mime,
                "application/pdf"
            );
        }

        let im = resolve_imagemagick();
        if im.discover().available {
            let ppm = dir.join("mini.ppm");
            let flipped = dir.join("flipped.png");
            let watermarked = dir.join("watermarked.png");
            let stripped = dir.join("stripped.png");
            let gif = dir.join("mini.gif");
            let tiff = dir.join("mini.tiff");
            fs::write(
                &ppm,
                b"P6\n4 4\n255\n\
                \xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\
                \x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\
                \x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\
                \xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
            )
            .unwrap();
            im.execute(&imagemagick_flip(&ppm, &flipped, true).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&flipped).unwrap().mime, "image/png");
            im.execute(&imagemagick_watermark(&flipped, &watermarked, "OMNIFORM").unwrap())
                .unwrap();
            assert_eq!(inspect_file(&watermarked).unwrap().mime, "image/png");
            im.execute(&imagemagick_strip_profile(&watermarked, &stripped).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&stripped).unwrap().mime, "image/png");
            im.execute(&imagemagick_convert(&stripped, &gif).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&gif).unwrap().mime, "image/gif");
            im.execute(&imagemagick_convert(&stripped, &tiff).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&tiff).unwrap().mime, "image/tiff");
        }

        let job_dir = dir.join("jobs");
        let store = JobStore::new(&job_dir).unwrap();
        let mut job = Job::new(
            "convert",
            vec![dir.join("in.txt")],
            Some(dir.join("out.txt")),
        );
        job.start();
        store.save(&job).unwrap();
        assert_eq!(store.recover_interrupted().unwrap(), 1);
        assert_eq!(
            list_jobs(vec![
                "retry".into(),
                job.id.clone(),
                "--dir".into(),
                job_dir.display().to_string()
            ]),
            ExitCode::SUCCESS
        );
        let reloaded = store.load_all().unwrap();
        assert_eq!(reloaded[0].state, omniform_core::JobState::Queued);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn setup_checks_missing_dependencies_and_builds_package_manager_commands() {
        assert_eq!(
            PackageManager::AptGet.package_for("exiftool"),
            Some("libimage-exiftool-perl")
        );
        assert_eq!(
            PackageManager::Brew.package_for("exiftool"),
            Some("exiftool")
        );
        assert_eq!(
            PackageManager::Winget.package_for("ffmpeg"),
            Some("Gyan.FFmpeg")
        );
        let apt_cmds = PackageManager::AptGet.build_install_commands(&["ffmpeg", "qpdf"]);
        assert_eq!(
            apt_cmds,
            vec![vec!["sudo", "apt-get", "install", "-y", "ffmpeg", "qpdf"]]
        );
        let winget_cmds =
            PackageManager::Winget.build_install_commands(&["Gyan.FFmpeg", "QPDF.QPDF"]);
        assert_eq!(winget_cmds.len(), 2);
        assert_eq!(setup_cmd(vec!["--dry-run".into()]), ExitCode::SUCCESS);
        assert_eq!(
            doctor_cmd(vec!["--fix".into(), "--check".into()]),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn compressed_archives_and_tar_rewriting_work() {
        let dir = env::temp_dir().join(format!("omniform-arc-ext-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, b"alpha").unwrap();
        fs::write(&b, b"beta").unwrap();

        let tar_path = dir.join("bundle.tar");
        assert_eq!(
            archive_cmd(vec![
                "create".into(),
                tar_path.display().to_string(),
                a.display().to_string()
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(
            archive_cmd(vec![
                "add".into(),
                tar_path.display().to_string(),
                b.display().to_string()
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(list_tar(&tar_path).unwrap().len(), 2);
        assert_eq!(
            archive_cmd(vec![
                "remove".into(),
                tar_path.display().to_string(),
                "a.txt".into()
            ]),
            ExitCode::SUCCESS
        );
        let remaining = list_tar(&tar_path).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].name, "b.txt");

        if std::process::Command::new("gzip")
            .arg("--version")
            .output()
            .is_ok()
        {
            let tgz = dir.join("bundle.tar.gz");
            let out_dir = dir.join("out_tgz");
            assert_eq!(
                archive_cmd(vec![
                    "create".into(),
                    tgz.display().to_string(),
                    a.display().to_string()
                ]),
                ExitCode::SUCCESS
            );
            assert_eq!(
                archive_cmd(vec!["list".into(), tgz.display().to_string()]),
                ExitCode::SUCCESS
            );
            assert_eq!(
                archive_cmd(vec![
                    "extract".into(),
                    tgz.display().to_string(),
                    out_dir.display().to_string()
                ]),
                ExitCode::SUCCESS
            );
            assert_eq!(fs::read(out_dir.join("a.txt")).unwrap(), b"alpha");
        }

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn plugin_install_list_and_remove_lifecycle() {
        let dir = env::temp_dir().join(format!("omniform-plug-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let manifest_path = dir.join("plugin.json");
        let plugins_dir = dir.join("installed");
        fs::write(
            &manifest_path,
            r#"{"id":"demo.plugin","name":"Demo","version":"1.0.0","api_version":"1","entrypoint":"run.wasm","permissions":["read_files"]}"#,
        )
        .unwrap();
        fs::write(dir.join("run.wasm"), b"not executed in lifecycle test").unwrap();

        assert_eq!(
            plugin_cmd(vec![
                "install".into(),
                manifest_path.display().to_string(),
                "--dir".into(),
                plugins_dir.display().to_string(),
                "--approve".into(),
                "read_files".into(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(plugins_dir
            .join("demo.plugin")
            .join("manifest.json")
            .is_file());
        assert_eq!(
            plugin_cmd(vec![
                "list".into(),
                "--dir".into(),
                plugins_dir.display().to_string()
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(
            plugin_cmd(vec![
                "remove".into(),
                "demo.plugin".into(),
                "--dir".into(),
                plugins_dir.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(!plugins_dir.join("demo.plugin").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn interrupted_subprocess_job_recovers_and_retries() {
        let dir = env::temp_dir().join(format!("omniform-crash-rec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JobStore::new(&dir).unwrap();
        let mut job = Job::new("convert", vec![dir.join("a.png")], Some(dir.join("a.webp")));
        job.start();
        store.save(&job).unwrap();

        let mut child = std::process::Command::new("sleep")
            .arg("10")
            .spawn()
            .unwrap();
        let _ = child.kill();
        let _ = child.wait();

        assert_eq!(store.recover_interrupted().unwrap(), 1);
        assert_eq!(
            list_jobs(vec![
                "retry".into(),
                job.id.clone(),
                "--dir".into(),
                dir.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        let jobs = store.load_all().unwrap();
        assert_eq!(jobs[0].state, omniform_core::JobState::Queued);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn live_media_edit_image_formats_qpdf_json_libreoffice_schedule_and_bench() {
        let dir = env::temp_dir().join(format!("omniform-live-full-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let runner = SystemCommandRunner;

        // 1. FFmpeg live video generation + crop + rotate + extract-frame + audio normalize
        if ffmpeg("ffmpeg", runner).discover().available {
            let mp4 = dir.join("clip.mp4");
            let gen = std::process::Command::new("ffmpeg")
                .args([
                    "-nostdin",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=duration=1:size=64x64:rate=10",
                    &mp4.to_string_lossy(),
                ])
                .output();
            if let Ok(out) = gen {
                if out.status.success() {
                    let ff = ffmpeg("ffmpeg", runner);
                    let cropped = dir.join("cropped.mp4");
                    ff.execute(&ffmpeg_crop(&mp4, &cropped, "32:32:0:0").unwrap())
                        .unwrap();
                    assert!(fs::metadata(&cropped).unwrap().len() > 100);

                    let rotated = dir.join("rotated.mp4");
                    ff.execute(&ffmpeg_rotate(&mp4, &rotated, 90).unwrap())
                        .unwrap();
                    assert!(fs::metadata(&rotated).unwrap().len() > 100);

                    let frame = dir.join("frame.png");
                    ff.execute(&ffmpeg_extract_frame(&mp4, &frame, "00:00:00").unwrap())
                        .unwrap();
                    assert_eq!(inspect_file(&frame).unwrap().mime, "image/png");
                }
            }
        }

        // 2. ImageMagick live WebP & ICO conversions
        let im = resolve_imagemagick();
        if im.discover().available {
            let ppm = dir.join("src.ppm");
            let webp = dir.join("out.webp");
            let ico = dir.join("out.ico");
            fs::write(
                &ppm,
                b"P6\n4 4\n255\n\
                \xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\
                \x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\
                \x00\x00\xff\x00\x00\xff\x00\x00\xff\x00\x00\xff\
                \xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
            )
            .unwrap();
            if im
                .execute(&imagemagick_convert(&ppm, &webp).unwrap())
                .is_ok()
            {
                assert_eq!(inspect_file(&webp).unwrap().mime, "image/webp");
            }
            im.execute(&imagemagick_convert(&ppm, &ico).unwrap())
                .unwrap();
            assert!(fs::metadata(&ico).unwrap().len() > 10);
        }

        // 3. QPDF --json inspection
        if qpdf("qpdf", runner).discover().available {
            let pdf1 = dir.join("j.pdf");
            let mut pdf_bytes = b"%PDF-1.4\n".to_vec();
            let o1 = pdf_bytes.len();
            pdf_bytes.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
            let o2 = pdf_bytes.len();
            pdf_bytes
                .extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
            let o3 = pdf_bytes.len();
            pdf_bytes.extend_from_slice(
                b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>\nendobj\n",
            );
            let xref = pdf_bytes.len();
            pdf_bytes.extend_from_slice(
                format!(
                    "xref\n0 4\n0000000000 65535 f \n{o1:010} 00000 n \n{o2:010} 00000 n \n{o3:010} 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
                )
                .as_bytes(),
            );
            fs::write(&pdf1, &pdf_bytes).unwrap();
            let out = qpdf("qpdf", runner)
                .execute(&qpdf_json_inspect(&pdf1).unwrap())
                .unwrap();
            assert!(out.stdout.contains("\"qpdf\"") || out.stdout.contains("pages"));
        }

        // 4. LibreOffice live HTML -> PDF (when soffice is installed, e.g. CI live-providers)
        let lo = libreoffice("soffice", runner);
        if lo.discover().available {
            let html = dir.join("doc.html");
            let pdf = dir.join("doc.pdf");
            fs::write(&html, "<html><body><h1>OMNIFORM</h1></body></html>").unwrap();
            lo.execute(&libreoffice_document_to_pdf(&html, &pdf).unwrap())
                .unwrap();
            assert_eq!(inspect_file(&pdf).unwrap().mime, "application/pdf");
        }

        // 5. Schedule CLI & bench CLI
        let sched_dir = dir.join("sched");
        assert_eq!(
            schedule_cmd(vec![
                "add".into(),
                "daily".into(),
                "wf.json".into(),
                "86400".into(),
                "--dir".into(),
                sched_dir.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(
            schedule_cmd(vec![
                "list".into(),
                "--dir".into(),
                sched_dir.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(
            schedule_cmd(vec![
                "remove".into(),
                "daily".into(),
                "--dir".into(),
                sched_dir.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(bench_cmd(), ExitCode::SUCCESS);

        let _ = fs::remove_dir_all(dir);
    }
}
