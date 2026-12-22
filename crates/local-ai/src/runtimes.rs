//! Capability-gated adapters for installed local inference runtimes.
//!
//! The adapters execute vendor binaries directly, never through a shell. A
//! runtime is available only after an executable responds to a capability
//! probe; missing or unusable capabilities fail closed.

use crate::{CancellationToken, LocalAiError, ModelFormat, NeverCancelled};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeStatus {
    pub runtime_id: &'static str,
    pub available: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeKind {
    OnnxRuntime,
    LlamaCpp,
    WhisperCpp,
}

pub trait RuntimeAdapter {
    fn kind(&self) -> RuntimeKind;
    fn status(&self) -> RuntimeStatus;
    fn execute(&self, args: &[String], timeout: Duration) -> Result<String, LocalAiError>;
}

#[derive(Debug, Clone)]
pub struct BinaryRuntimeAdapter {
    pub kind: RuntimeKind,
    pub binary: PathBuf,
}

impl BinaryRuntimeAdapter {
    pub fn from_env(kind: RuntimeKind) -> Result<Self, LocalAiError> {
        let candidates = match kind {
            RuntimeKind::OnnxRuntime => onnx_candidates(),
            RuntimeKind::LlamaCpp => llama_candidates(),
            RuntimeKind::WhisperCpp => whisper_candidates(),
        };
        let found = locate_runtime(&candidates).map_err(LocalAiError::RuntimeUnavailable)?;
        Ok(Self {
            kind,
            binary: found.path,
        })
    }
}

impl RuntimeAdapter for BinaryRuntimeAdapter {
    fn kind(&self) -> RuntimeKind {
        self.kind
    }
    fn status(&self) -> RuntimeStatus {
        let id = match self.kind {
            RuntimeKind::OnnxRuntime => "onnxruntime",
            RuntimeKind::LlamaCpp => "llama.cpp",
            RuntimeKind::WhisperCpp => "whisper.cpp",
        };
        RuntimeStatus {
            runtime_id: id,
            available: true,
            detail: format!("configured executable {}", self.binary.display()),
        }
    }
    fn execute(&self, args: &[String], timeout: Duration) -> Result<String, LocalAiError> {
        let binary = RuntimeBinary {
            name: self.binary.display().to_string(),
            path: self.binary.clone(),
            detail: String::new(),
        };
        let output = execute(&binary, args, timeout)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RuntimeBinary {
    name: String,
    path: PathBuf,
    detail: String,
}

pub fn probe_runtime(format: ModelFormat) -> RuntimeStatus {
    match format {
        ModelFormat::Onnx => probe_binary("onnxruntime", &onnx_candidates()),
        ModelFormat::Gguf => probe_binary("llama.cpp", &llama_candidates()),
        ModelFormat::SafeTensors => probe_binary("whisper.cpp", &whisper_candidates()),
        ModelFormat::Other => RuntimeStatus {
            runtime_id: "unsupported",
            available: false,
            detail: "no runtime adapter is defined for this model format".into(),
        },
    }
}

pub fn probe_all_runtimes() -> Vec<RuntimeStatus> {
    vec![
        probe_runtime(ModelFormat::Onnx),
        probe_runtime(ModelFormat::Gguf),
        // SafeTensors is the catalog format used for the bundled whisper.cpp
        // model descriptors. Keep the aggregate probe aligned with the actual
        // runtime adapters instead of returning an always-unavailable
        // "unsupported" placeholder.
        probe_runtime(ModelFormat::SafeTensors),
    ]
}

fn configured(env: &str) -> Vec<String> {
    std::env::var_os(env)
        .map(|value| vec![value.to_string_lossy().into_owned()])
        .unwrap_or_default()
}

fn onnx_candidates() -> Vec<String> {
    let mut values = configured("OMNIFORM_ONNXRUNTIME");
    // The upstream ONNX Runtime distribution exposes this executable for a
    // real session/performance pass. A generic name such as `onnxruntime` is
    // deliberately not accepted because it is commonly an unrelated wrapper.
    values.push("onnxruntime_perf_test".into());
    values
}
fn whisper_candidates() -> Vec<String> {
    let mut values = configured("OMNIFORM_WHISPER_CPP");
    values.extend(["whisper-cli".into(), "whisper".into()]);
    values
}
fn llama_candidates() -> Vec<String> {
    let mut values = configured("OMNIFORM_LLAMA_CPP");
    values.extend(["llama-cli".into(), "llama-server".into(), "main".into()]);
    values
}

fn probe_binary(runtime_id: &'static str, candidates: &[String]) -> RuntimeStatus {
    match locate_runtime(candidates) {
        Ok(binary) => RuntimeStatus {
            runtime_id,
            available: true,
            detail: format!("{} ({})", binary.detail, binary.path.display()),
        },
        Err(detail) => RuntimeStatus {
            runtime_id,
            available: false,
            detail: format!("runtime unavailable: {runtime_id}: {detail}"),
        },
    }
}

fn locate_runtime(candidates: &[String]) -> Result<RuntimeBinary, String> {
    let mut errors = Vec::new();
    for candidate in candidates {
        let first = Command::new(candidate)
            .arg("--version")
            .stdin(Stdio::null())
            .output();
        let output = match first {
            Ok(output) if output.status.success() => output,
            Ok(_) => match Command::new(candidate)
                .arg("--help")
                .stdin(Stdio::null())
                .output()
            {
                Ok(output) if output.status.success() => output,
                Ok(output) => {
                    errors.push(format!("{candidate}: probe exited {}", output.status));
                    continue;
                }
                Err(error) => {
                    errors.push(format!("{candidate}: {error}"));
                    continue;
                }
            },
            Err(error) => {
                errors.push(format!("{candidate}: {error}"));
                continue;
            }
        };
        let detail = first_line(&output.stdout)
            .or_else(|| first_line(&output.stderr))
            .unwrap_or_else(|| "executable responded to capability probe".into());
        return Ok(RuntimeBinary {
            name: candidate.clone(),
            path: resolve_executable(candidate),
            detail,
        });
    }
    Err(if errors.is_empty() {
        "no candidate executables configured".into()
    } else {
        errors.join("; ")
    })
}

fn resolve_executable(candidate: &str) -> PathBuf {
    let path = Path::new(candidate);
    if path.components().count() > 1 || path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(candidate))
        .find(|path| path.is_file())
        .unwrap_or_else(|| path.to_path_buf())
}

fn first_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

fn require_file(path: &Path, label: &str) -> Result<(), LocalAiError> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| LocalAiError::Io(format!("{label} is not readable: {error}")))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(LocalAiError::Io(format!(
            "{label} must be a non-empty regular file"
        )));
    }
    Ok(())
}

pub fn ensure_runtime_available(format: ModelFormat) -> Result<RuntimeStatus, LocalAiError> {
    let status = probe_runtime(format);
    if status.available {
        Ok(status)
    } else {
        Err(LocalAiError::RuntimeUnavailable(status.detail))
    }
}

fn execute(
    binary: &RuntimeBinary,
    args: &[String],
    timeout: Duration,
) -> Result<Output, LocalAiError> {
    execute_cancellable(binary, args, timeout, &NeverCancelled)
}

fn execute_cancellable(
    binary: &RuntimeBinary,
    args: &[String],
    timeout: Duration,
    cancellation: &dyn CancellationToken,
) -> Result<Output, LocalAiError> {
    let mut child = Command::new(&binary.path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| LocalAiError::Io(format!("{} could not start: {error}", binary.name)))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| LocalAiError::Io("runtime did not provide stdout".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| LocalAiError::Io("runtime did not provide stderr".into()))?;
    let stdout_thread = std::thread::spawn(|| read_limited(stdout));
    let stderr_thread = std::thread::spawn(|| read_limited(stderr));
    let started = Instant::now();
    let mut timed_out = false;
    let mut cancelled = false;
    while child
        .try_wait()
        .map_err(|error| LocalAiError::Io(error.to_string()))?
        .is_none()
    {
        if cancellation.is_cancelled() {
            let _ = child.kill();
            cancelled = true;
            break;
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            timed_out = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let status = child
        .wait()
        .map_err(|error| LocalAiError::Io(error.to_string()))?;
    let stdout = stdout_thread
        .join()
        .map_err(|_| LocalAiError::Io("stdout reader panicked".into()))?
        .map_err(|error| LocalAiError::Io(error.to_string()))?;
    let stderr = stderr_thread
        .join()
        .map_err(|_| LocalAiError::Io("stderr reader panicked".into()))?
        .map_err(|error| LocalAiError::Io(error.to_string()))?;
    if cancelled {
        return Err(LocalAiError::Cancelled);
    }
    if timed_out {
        return Err(LocalAiError::Io("local inference timed out".into()));
    }
    if stdout.1 || stderr.1 {
        return Err(LocalAiError::Io(
            "runtime output exceeded the safety limit".into(),
        ));
    }
    if !status.success() {
        let detail =
            first_line(&stderr.0).unwrap_or_else(|| format!("runtime exited with {status}"));
        return Err(LocalAiError::Io(detail));
    }
    Ok(Output {
        status,
        stdout: stdout.0,
        stderr: stderr.0,
    })
}

fn read_limited(mut reader: impl std::io::Read) -> std::io::Result<(Vec<u8>, bool)> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut exceeded = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok((data, exceeded));
        }
        if data.len() < MAX_OUTPUT_BYTES {
            let keep = count.min(MAX_OUTPUT_BYTES - data.len());
            data.extend_from_slice(&buffer[..keep]);
            if keep != count {
                exceeded = true;
            }
        } else {
            exceeded = true;
        }
    }
}

/// Performs a real ONNX Runtime session/performance pass against the model.
pub fn run_onnxruntime(model_path: &Path) -> Result<String, LocalAiError> {
    require_file(model_path, "ONNX model")?;
    let binary = locate_runtime(&onnx_candidates())
        .map_err(|detail| LocalAiError::RuntimeUnavailable(format!("onnxruntime: {detail}")))?;
    let args = vec![
        "-r".into(),
        "1".into(),
        model_path.to_string_lossy().into_owned(),
    ];
    let output = execute(&binary, &args, DEFAULT_TIMEOUT)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Executes whisper.cpp transcription and returns its stdout transcript.
pub fn run_whisper_cpp(model_path: &Path, audio_input: &Path) -> Result<String, LocalAiError> {
    run_whisper_cpp_cancellable(
        model_path,
        audio_input,
        &NeverCancelled,
        DEFAULT_TIMEOUT,
    )
}

/// Executes whisper.cpp while observing the owning task's cancellation token.
/// The child is killed and reaped before returning `Cancelled`.
pub fn run_whisper_cpp_cancellable(
    model_path: &Path,
    audio_input: &Path,
    cancellation: &dyn CancellationToken,
    timeout: Duration,
) -> Result<String, LocalAiError> {
    require_file(model_path, "whisper model")?;
    require_file(audio_input, "audio input")?;
    if cancellation.is_cancelled() {
        return Err(LocalAiError::Cancelled);
    }
    let binary = locate_runtime(&whisper_candidates())
        .map_err(|detail| LocalAiError::RuntimeUnavailable(format!("whisper.cpp: {detail}")))?;
    let args = vec![
        "-m".into(),
        model_path.to_string_lossy().into_owned(),
        "-f".into(),
        audio_input.to_string_lossy().into_owned(),
        "--no-prints".into(),
    ];
    let output = execute_cancellable(&binary, &args, timeout, cancellation)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Executes llama.cpp and validates the first JSON object emitted as an ActionPlan.
pub fn run_llama_cpp_plan(
    model_path: &Path,
    prompt: &str,
    approved_root: Option<&Path>,
) -> Result<crate::plan::ActionPlan, LocalAiError> {
    require_file(model_path, "GGUF model")?;
    if prompt.trim().is_empty() {
        return Err(LocalAiError::Io(
            "llama.cpp prompt must not be empty".into(),
        ));
    }
    let binary = locate_runtime(&llama_candidates())
        .map_err(|detail| LocalAiError::RuntimeUnavailable(format!("llama.cpp: {detail}")))?;
    let args = vec![
        "-m".into(),
        model_path.to_string_lossy().into_owned(),
        "-p".into(),
        prompt.into(),
        "-n".into(),
        "256".into(),
        "--no-display-prompt".into(),
    ];
    let output = execute(&binary, &args, DEFAULT_TIMEOUT)?;
    let raw = String::from_utf8_lossy(&output.stdout);
    let json = extract_json_object(&raw)
        .ok_or_else(|| LocalAiError::Io("llama.cpp produced no JSON action plan".into()))?;
    let plan = crate::plan::ActionPlan::from_json(json)
        .map_err(|error| LocalAiError::Io(error.to_string()))?;
    plan.validate(approved_root, false)
        .map_err(|error| LocalAiError::Io(error.to_string()))?;
    Ok(plan)
}

fn extract_json_object(value: &str) -> Option<&str> {
    let start = value.find('{')?;
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for (offset, byte) in value.as_bytes()[start..].iter().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                quoted = false;
            }
            continue;
        }
        match *byte {
            b'"' => quoted = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&value[start..=start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_nested_json_without_accepting_trailing_text() {
        assert_eq!(
            extract_json_object("log {\"a\":{\"b\":1}} trailing"),
            Some("{\"a\":{\"b\":1}}")
        );
        assert!(extract_json_object("log {\"unterminated\": true").is_none());
        assert!(extract_json_object("no object here").is_none());
    }

    #[test]
    fn runtime_kind_is_explicit_and_unknown_formats_fail_closed() {
        assert_eq!(probe_runtime(ModelFormat::Other).runtime_id, "unsupported");
        assert!(!probe_runtime(ModelFormat::Other).available);
    }

    #[cfg(unix)]
    #[test]
    fn binary_adapter_executes_without_a_shell_and_returns_bounded_stdout() {
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("omniform-runtime-adapter-{}", std::process::id()));
        std::fs::write(&path, "#!/bin/sh\nprintf '%s' adapter-ok\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        let adapter = BinaryRuntimeAdapter {
            kind: RuntimeKind::LlamaCpp,
            binary: path.clone(),
        };
        assert_eq!(
            adapter
                .execute(&["--safe".into()], Duration::from_secs(2))
                .unwrap(),
            "adapter-ok"
        );
        assert_eq!(adapter.status().runtime_id, "llama.cpp");
        let _ = std::fs::remove_file(path);
    }

    #[cfg(unix)]
    #[test]
    fn subprocess_output_is_bounded_before_collection() {
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("omniform-runtime-output-{}", std::process::id()));
        std::fs::write(&path, "#!/bin/sh\nhead -c 9000000 /dev/zero\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        let binary = RuntimeBinary {
            name: "test-runtime".into(),
            path: path.clone(),
            detail: "test".into(),
        };
        let result = execute(&binary, &[], Duration::from_secs(5));
        assert!(
            matches!(result, Err(LocalAiError::Io(message)) if message.contains("output exceeded"))
        );
        let _ = std::fs::remove_file(path);
    }

    #[cfg(unix)]
    #[test]
    fn cancellable_subprocess_is_killed_and_reaped() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let path = std::env::temp_dir().join(format!(
            "omniform-runtime-cancel-{}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        std::fs::write(&path, "#!/bin/sh\nexec sleep 5\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        let binary = RuntimeBinary {
            name: "test-runtime".into(),
            path: path.clone(),
            detail: "test".into(),
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let worker = std::thread::spawn(move || {
            execute_cancellable(
                &binary,
                &[],
                Duration::from_secs(10),
                &worker_cancelled,
            )
        });
        std::thread::sleep(Duration::from_millis(50));
        cancelled.store(true, Ordering::Relaxed);
        assert!(matches!(
            worker.join().unwrap(),
            Err(LocalAiError::Cancelled)
        ));
        let _ = std::fs::remove_file(path);
    }
}
