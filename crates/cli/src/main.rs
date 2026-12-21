use omniform_core::archive::{
    create_tar, create_zip, extract_tar, extract_zip, list_tar, list_zip, DEFAULT_MAX_EXTRACT_BYTES,
};
use omniform_core::data::{
    bmp_to_ppm, csv_to_jsonl, csv_to_tsv, dedupe_lines, filter_csv_rows, find_duplicates,
    format_json, format_xml, html_to_text, inspect_font_header, markdown_to_html, ppm_to_bmp,
    sha256_hex, toml_to_json, tsv_to_csv, yaml_to_json,
};
use omniform_core::graph::{ConversionEdge, ConversionGraph};
use omniform_core::store::JobStore;
use omniform_core::{atomic_write, collision_safe_output, inspect_file, Job, VERSION};
use omniform_editors::{
    validate_permanent_redaction, EditorOperation, JobPlan, OverwritePolicy, PageBounds,
    PermanentRedactionRequest, RedactionRect, RedactionTarget,
};
use omniform_local_ai::{
    LocalArtifactChecker, ModelAvailability, ModelCapability, ModelFormat, ModelManifest,
    OfflinePolicy, ResourceLimits, Task,
};
use omniform_providers::{
    exiftool, exiftool_inspect, exiftool_strip_metadata, ffmpeg, ffmpeg_crop, ffmpeg_extract_audio,
    ffmpeg_extract_frame, ffmpeg_normalize, ffmpeg_probe, ffmpeg_rotate, ffmpeg_subtitles,
    ffmpeg_transcode, ffmpeg_trim, imagemagick, imagemagick_compress, imagemagick_convert,
    imagemagick_crop, imagemagick_flip, imagemagick_redact_flattened, imagemagick_resize,
    imagemagick_rotate, imagemagick_strip_profile, imagemagick_watermark, libreoffice,
    libreoffice_document_to_pdf, pandoc, pandoc_convert, qpdf, qpdf_check, qpdf_compress,
    qpdf_decrypt, qpdf_encrypt, qpdf_extract_pages, qpdf_merge, qpdf_reorder, qpdf_rotate,
    qpdf_split, CommandRunner, CommandSpec, Provider, SystemCommandRunner,
};
use omniform_workflows::{
    execute as execute_workflow, CancellationToken, PluginManifest, Step, StepExecutor, Workflow,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("inspect") => inspect(args.collect()),
        Some("doctor") => doctor(),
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
        Some("watch") => watch_cmd(args.collect()),
        Some("presets") => presets_cmd(),
        Some("font") => font_cmd(args.collect()),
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
    if output.exists() {
        if !force {
            return Err(format!(
                "output already exists (pass --force to overwrite): {}",
                output.display()
            ));
        }
        fs::remove_file(output).map_err(|e| e.to_string())?;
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

    let mut exec_result: Result<(), String> = Ok(());
    for (idx, edge) in path.iter().enumerate() {
        if edge.loss > worst_loss {
            worst_loss = edge.loss;
        }
        hop_providers.push(edge.provider);
        let is_last = idx + 1 == path.len();
        let step_output = if is_last {
            output.to_path_buf()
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

    for tmp in temps {
        let _ = fs::remove_file(tmp);
    }

    if let Err(err) = exec_result {
        job.fail(&err);
        return Err(err);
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

fn execute_single_hop(
    input: &Path,
    output: &Path,
    edge: &ConversionEdge,
    compact: bool,
) -> Result<(), String> {
    match (edge.from, edge.to) {
        ("json", "json") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            let formatted = format_json(&text, !compact).map_err(|e| e.to_string())?;
            atomic_write(output, formatted.as_bytes()).map_err(|e| e.to_string())
        }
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
        ("csv", "tsv") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, csv_to_tsv(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("tsv", "csv") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, tsv_to_csv(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("csv", "jsonl") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            let jsonl = csv_to_jsonl(&text).map_err(|e| e.to_string())?;
            atomic_write(output, jsonl.as_bytes()).map_err(|e| e.to_string())
        }
        ("md", "html") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, markdown_to_html(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("html", "txt") => {
            let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
            atomic_write(output, html_to_text(&text).as_bytes()).map_err(|e| e.to_string())
        }
        ("bmp", "ppm") => {
            let bytes = fs::read(input).map_err(|e| e.to_string())?;
            let ppm = bmp_to_ppm(&bytes).map_err(|e| e.to_string())?;
            atomic_write(output, &ppm).map_err(|e| e.to_string())
        }
        ("ppm", "bmp") => {
            let bytes = fs::read(input).map_err(|e| e.to_string())?;
            let bmp = ppm_to_bmp(&bytes).map_err(|e| e.to_string())?;
            atomic_write(output, &bmp).map_err(|e| e.to_string())
        }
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
            let inv = qpdf_check(input).map_err(|e| e.to_string())?;
            provider
                .execute(&inv)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        _ if edge.provider == "imagemagick" => {
            let primary = imagemagick("magick", SystemCommandRunner);
            let provider = if primary.discover().available {
                primary
            } else {
                imagemagick("convert", SystemCommandRunner)
            };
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
    if args.len() != 1 {
        eprintln!("usage: omniform workflow <WORKFLOW_JSON>");
        return ExitCode::from(2);
    }
    let raw = match fs::read_to_string(&args[0]) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("failed to read workflow: {err}");
            return ExitCode::from(1);
        }
    };
    let workflow = match Workflow::from_json(&raw) {
        Ok(w) => w,
        Err(err) => {
            eprintln!("invalid workflow: {err}");
            return ExitCode::from(1);
        }
    };
    let vars = BTreeMap::new();
    let mut exec = CliStepExecutor;
    match execute_workflow(&workflow, &vars, &NoCancel, &mut exec) {
        Ok(report) => {
            println!(
                "workflow '{}' completed ({} steps)",
                workflow.name,
                report.statuses.len()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("workflow failed: {err}");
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
    let primary = imagemagick("magick", SystemCommandRunner);
    if primary.discover().available {
        primary
    } else {
        imagemagick("convert", SystemCommandRunner)
    }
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
            eprintln!("usage: omniform edit <image <resize|crop|rotate|compress> ... | media <trim|normalize> ... | pdf <rotate|extract-pages|redact> ...>");
            ExitCode::from(2)
        }
    }
}

fn archive_cmd(args: Vec<String>) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("create") if args.len() >= 3 => {
            let out = Path::new(&args[1]);
            let inputs: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
            let ext = out
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => create_tar(out, &inputs),
                "zip" => create_zip(out, &inputs),
                _ => {
                    eprintln!(
                        "unsupported archive format (use .tar or .zip): {}",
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
            let ext = archive
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => list_tar(archive),
                "zip" => list_zip(archive),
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
            let ext = archive
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let res = match ext.as_str() {
                "tar" => extract_tar(archive, dest, DEFAULT_MAX_EXTRACT_BYTES),
                "zip" => extract_zip(archive, dest, DEFAULT_MAX_EXTRACT_BYTES),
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
        _ => {
            eprintln!("usage: omniform archive <create <OUT.(tar|zip)> <FILE>... | list <ARCHIVE> | extract <ARCHIVE> <DIR>>");
            ExitCode::from(2)
        }
    }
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
        _ => {
            eprintln!("usage: omniform pdf <check <FILE> | merge <OUT.pdf> <IN1.pdf>... | split <IN.pdf> <OUT_%d.pdf> | reorder <IN.pdf> <OUT.pdf> <PAGES> | compress <IN> <OUT> | encrypt <IN> <OUT> <USER_PW> <OWNER_PW> | decrypt <IN> <OUT> <PW>>");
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
        _ => {
            eprintln!("usage: omniform media <extract-audio <IN> <OUT> | probe <IN>>");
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
        _ => {
            eprintln!("usage: omniform metadata <inspect <FILE> | strip <IN> <OUT>>");
            ExitCode::from(2)
        }
    }
}

fn plugin_cmd(args: Vec<String>) -> ExitCode {
    match args.as_slice() {
        [sub, path] if sub == "validate" => {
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
        _ => {
            eprintln!("usage: omniform plugin validate <MANIFEST_JSON>");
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

    println!("OMNIFORM micro-benchmark");
    println!("sha256_4mib_ms: {sha_ms:.2} (digest={})", &digest[..12]);
    println!("csv_to_tsv_10k_rows_ms: {csv_ms:.2} (bytes={})", tsv.len());
    ExitCode::SUCCESS
}

fn watch_cmd(args: Vec<String>) -> ExitCode {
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
    if args.len() != 1 {
        eprintln!("usage: omniform font <FONT_FILE>");
        return ExitCode::from(2);
    }
    match fs::read(&args[0])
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
        "OMNIFORM {VERSION}\n\nUSAGE:\n    omniform inspect <FILE>...\n    omniform convert <INPUT> <OUTPUT> [--force] [--compact] [--auto-rename]\n    omniform batch <FILE>... --to <EXT> [--outdir <DIR>] [--force]\n    omniform watch <DIR> --to <EXT> [--outdir <DIR>] [--once]\n    omniform presets\n    omniform dedupe <INPUT> <OUTPUT> [--force]\n    omniform copy <INPUT> <OUTPUT> [--backup]\n    omniform edit <image|media|pdf> ...\n    omniform archive <create|list|extract> ...\n    omniform duplicates <FILE_OR_DIR>...\n    omniform pdf <check|merge|compress|encrypt|decrypt> ...\n    omniform media <extract-audio|probe> ...\n    omniform metadata <inspect|strip> ...\n    omniform font <FONT_FILE>\n    omniform filter-csv <INPUT.csv> <OUTPUT.csv> <NEEDLE>\n    omniform plugin validate <MANIFEST_JSON>\n    omniform ai check <MODEL_ARTIFACT_PATH>\n    omniform bench\n    omniform hash <FILE>...\n    omniform graph <FROM> [<TO>]\n    omniform workflow <WORKFLOW_JSON>\n    omniform jobs [retry <ID>|clear] [--dir <STATE_DIR>]\n    omniform doctor\n    omniform --version\n    omniform --help"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
