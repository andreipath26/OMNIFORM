//! Capability-gated local AI runtime adapters.
//!
//! Probes for real local runtimes (ONNX Runtime, whisper.cpp, llama.cpp/GGUF)
//! and returns explicit `runtime unavailable` errors when missing. Never fakes
//! inference results.

use crate::{LocalAiError, ModelFormat};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeStatus {
    pub runtime_id: &'static str,
    pub available: bool,
    pub detail: String,
}

pub fn probe_runtime(format: ModelFormat) -> RuntimeStatus {
    match format {
        ModelFormat::Onnx => probe_binary("onnxruntime", &["onnxruntime_perf_test", "onnxruntime"]),
        ModelFormat::Gguf => probe_binary("llama.cpp", &["llama-cli", "llama-server", "main"]),
        ModelFormat::SafeTensors | ModelFormat::Other => {
            probe_binary("whisper.cpp", &["whisper-cli", "whisper"])
        }
    }
}

pub fn probe_all_runtimes() -> Vec<RuntimeStatus> {
    vec![
        probe_binary("onnxruntime", &["onnxruntime_perf_test", "onnxruntime"]),
        probe_binary("whisper.cpp", &["whisper-cli", "whisper"]),
        probe_binary("llama.cpp", &["llama-cli", "llama-server"]),
    ]
}

fn probe_binary(runtime_id: &'static str, candidates: &[&str]) -> RuntimeStatus {
    for bin in candidates {
        if let Ok(out) = Command::new(bin).arg("--version").output() {
            if out.status.success() {
                let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return RuntimeStatus {
                    runtime_id,
                    available: true,
                    detail: if ver.is_empty() {
                        format!("{bin} available")
                    } else {
                        ver
                    },
                };
            }
        }
    }
    RuntimeStatus {
        runtime_id,
        available: false,
        detail: format!("runtime unavailable: {runtime_id} binary not found on PATH"),
    }
}

pub fn ensure_runtime_available(format: ModelFormat) -> Result<RuntimeStatus, LocalAiError> {
    let status = probe_runtime(format);
    if status.available {
        Ok(status)
    } else {
        Err(LocalAiError::RuntimeUnavailable(status.detail))
    }
}
