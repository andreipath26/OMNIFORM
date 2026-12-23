//! Contracts for optional, offline-only local AI capabilities.
//!
//! This crate intentionally contains no model runtime and downloads nothing.
//! It describes models, validates local availability, bounds resource requests,
//! and provides adapters that a runtime can implement later.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub mod catalog;
pub mod plan;
pub mod providers;
pub mod runtimes;

pub const API_VERSION: &str = "omniform.local-ai/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Task {
    Transcription,
    ActionPlanning,
    ImageEnhancement,
    Classification,
}

impl Task {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Transcription => "transcription",
            Self::ActionPlanning => "action-planning",
            Self::ImageEnhancement => "image-enhancement",
            Self::Classification => "classification",
        }
    }
}

impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelFormat {
    Onnx,
    Gguf,
    SafeTensors,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelCapability {
    pub task: Task,
    pub input_mime: &'static str,
    pub output_kind: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_memory_bytes: u64,
    pub max_cpu_threads: u16,
    pub max_input_bytes: u64,
    pub max_output_bytes: u64,
    pub max_duration_seconds: u32,
}

impl ResourceLimits {
    pub const fn conservative() -> Self {
        Self {
            max_memory_bytes: 512 * 1024 * 1024,
            max_cpu_threads: 2,
            max_input_bytes: 256 * 1024 * 1024,
            max_output_bytes: 64 * 1024 * 1024,
            max_duration_seconds: 300,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceRequest {
    pub memory_bytes: u64,
    pub cpu_threads: u16,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub duration_seconds: u32,
}

impl ResourceRequest {
    pub const fn zero() -> Self {
        Self {
            memory_bytes: 0,
            cpu_threads: 0,
            input_bytes: 0,
            output_bytes: 0,
            duration_seconds: 0,
        }
    }

    pub fn bounded_by(self, limits: ResourceLimits) -> Result<Self, LocalAiError> {
        if self.memory_bytes > limits.max_memory_bytes {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "memory_bytes",
                requested: self.memory_bytes,
                limit: limits.max_memory_bytes,
            });
        }
        if self.cpu_threads == 0 || self.cpu_threads > limits.max_cpu_threads {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "cpu_threads",
                requested: self.cpu_threads as u64,
                limit: limits.max_cpu_threads as u64,
            });
        }
        if self.input_bytes > limits.max_input_bytes {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "input_bytes",
                requested: self.input_bytes,
                limit: limits.max_input_bytes,
            });
        }
        if self.output_bytes > limits.max_output_bytes {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "output_bytes",
                requested: self.output_bytes,
                limit: limits.max_output_bytes,
            });
        }
        if self.duration_seconds > limits.max_duration_seconds {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "duration_seconds",
                requested: self.duration_seconds as u64,
                limit: limits.max_duration_seconds as u64,
            });
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelManifest {
    pub id: String,
    pub display_name: String,
    pub version: String,
    pub format: ModelFormat,
    pub artifact: PathBuf,
    pub sha256: Option<String>,
    pub capabilities: Vec<ModelCapability>,
    pub resources: ResourceLimits,
    pub offline_only: bool,
}

impl ModelManifest {
    pub fn supports(&self, task: Task, input_mime: &str) -> bool {
        self.capabilities.iter().any(|cap| {
            cap.task == task && (cap.input_mime == "*/*" || cap.input_mime == input_mime)
        })
    }

    pub fn validate(&self) -> Result<(), LocalAiError> {
        if self.id.trim().is_empty()
            || self.version.trim().is_empty()
            || self.artifact.as_os_str().is_empty()
        {
            return Err(LocalAiError::InvalidManifest(
                "id, version, and artifact are required",
            ));
        }
        if !self.offline_only {
            return Err(LocalAiError::OnlineModelRejected);
        }
        if self.capabilities.is_empty() {
            return Err(LocalAiError::InvalidManifest(
                "at least one capability is required",
            ));
        }
        if self.resources.max_cpu_threads == 0 || self.resources.max_memory_bytes == 0 {
            return Err(LocalAiError::InvalidManifest(
                "resource limits must be non-zero",
            ));
        }
        if let Some(hash) = &self.sha256 {
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(LocalAiError::InvalidManifest(
                    "sha256 must be 64 hexadecimal characters",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflinePolicy {
    RequireLocalArtifact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Availability {
    pub model_id: String,
    pub available: bool,
    pub artifact: PathBuf,
    pub detail: String,
}

pub trait ModelAvailability {
    fn check(
        &self,
        manifest: &ModelManifest,
        policy: OfflinePolicy,
    ) -> Result<Availability, LocalAiError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LocalArtifactChecker;

impl ModelAvailability for LocalArtifactChecker {
    fn check(
        &self,
        manifest: &ModelManifest,
        policy: OfflinePolicy,
    ) -> Result<Availability, LocalAiError> {
        manifest.validate()?;
        if !manifest.offline_only || !matches!(policy, OfflinePolicy::RequireLocalArtifact) {
            return Err(LocalAiError::OnlineModelRejected);
        }
        let artifact = &manifest.artifact;
        if artifact
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(LocalAiError::InvalidManifest(
                "model artifact path must not contain '..'",
            ));
        }
        match fs::metadata(artifact) {
            Ok(meta) if meta.is_file() && meta.len() > 0 => {
                if let Some(expected) = &manifest.sha256 {
                    let actual = omniform_core::data::sha256_file(artifact)
                        .map_err(|e| LocalAiError::Io(e.to_string()))?;
                    if !actual.eq_ignore_ascii_case(expected) {
                        return Err(LocalAiError::ChecksumMismatch {
                            expected: expected.clone(),
                            actual,
                        });
                    }
                }
                Ok(Availability {
                    model_id: manifest.id.clone(),
                    available: true,
                    artifact: artifact.clone(),
                    detail: if manifest.sha256.is_some() {
                        "local model artifact is available (sha256 verified)".into()
                    } else {
                        "local model artifact is available".into()
                    },
                })
            }
            Ok(meta) if meta.is_file() => {
                Ok(unavailable(manifest, "model artifact is an empty file"))
            }
            Ok(_) => Ok(unavailable(
                manifest,
                "model artifact is not a regular file",
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(unavailable(
                manifest,
                "local model artifact is missing; downloads are disabled",
            )),
            Err(error) => Err(LocalAiError::Io(error.to_string())),
        }
    }
}

fn unavailable(manifest: &ModelManifest, detail: &str) -> Availability {
    Availability {
        model_id: manifest.id.clone(),
        available: false,
        artifact: manifest.artifact.clone(),
        detail: detail.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptionRequest {
    pub input: PathBuf,
    pub language: Option<String>,
    pub resources: ResourceRequest,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEnhancementRequest {
    pub input: PathBuf,
    pub output: PathBuf,
    pub scale: u8,
    pub resources: ResourceRequest,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificationRequest {
    pub input: PathBuf,
    pub resources: ResourceRequest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub text: String,
    pub language: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhancedImage {
    pub output: PathBuf,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Classification {
    pub label: String,
    pub confidence: f32,
}

/// A cancellation source supplied by the owning job or workflow.
pub trait CancellationToken {
    fn is_cancelled(&self) -> bool;
}

impl CancellationToken for AtomicBool {
    fn is_cancelled(&self) -> bool {
        self.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NeverCancelled;

impl CancellationToken for NeverCancelled {
    fn is_cancelled(&self) -> bool {
        false
    }
}

pub trait Transcriber {
    fn manifest(&self) -> &ModelManifest;
    fn transcribe(&self, request: &TranscriptionRequest) -> Result<Transcript, LocalAiError>;
}
pub trait ActionPlanner {
    fn manifest(&self) -> &ModelManifest;
    fn plan(
        &self,
        prompt: &str,
        resources: ResourceRequest,
        approved_root: Option<&Path>,
    ) -> Result<plan::ActionPlan, LocalAiError>;
}
pub trait ImageEnhancer {
    fn manifest(&self) -> &ModelManifest;
    fn enhance(&self, request: &ImageEnhancementRequest) -> Result<EnhancedImage, LocalAiError>;
}
pub trait Classifier {
    fn manifest(&self) -> &ModelManifest;
    fn classify(&self, request: &ClassificationRequest) -> Result<Classification, LocalAiError>;
}

/// A concrete offline transcription pipeline backed by whisper.cpp.
///
/// Unlike `UnavailableAdapter`, this implementation performs the complete
/// model-artifact, resource-budget and runtime execution checks before
/// returning a transcript. It still fails closed when whisper.cpp or the local
/// model artifact is unavailable.
#[derive(Debug, Clone)]
pub struct WhisperCppTranscriber {
    manifest: ModelManifest,
}

impl WhisperCppTranscriber {
    pub fn new(manifest: ModelManifest) -> Result<Self, LocalAiError> {
        manifest.validate()?;
        if !manifest
            .capabilities
            .iter()
            .any(|capability| capability.task == Task::Transcription)
        {
            return Err(LocalAiError::UnsupportedCapability {
                model_id: manifest.id.clone(),
                task: Task::Transcription,
            });
        }
        Ok(Self { manifest })
    }
}

impl Transcriber for WhisperCppTranscriber {
    fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }

    fn transcribe(&self, request: &TranscriptionRequest) -> Result<Transcript, LocalAiError> {
        LocalAiTaskRunner.transcribe(&self.manifest, request, &NeverCancelled)
    }
}

/// A concrete offline action-planning pipeline backed by llama.cpp.
///
/// The model can only propose an already-validated `ActionPlan`; execution is
/// still owned by the deterministic core and never occurs inside this adapter.
#[derive(Debug, Clone)]
pub struct LlamaCppPlanner {
    manifest: ModelManifest,
}

impl LlamaCppPlanner {
    pub fn new(manifest: ModelManifest) -> Result<Self, LocalAiError> {
        manifest.validate()?;
        if !manifest
            .capabilities
            .iter()
            .any(|capability| capability.task == Task::ActionPlanning)
        {
            return Err(LocalAiError::UnsupportedCapability {
                model_id: manifest.id,
                task: Task::ActionPlanning,
            });
        }
        Ok(Self { manifest })
    }
}

impl ActionPlanner for LlamaCppPlanner {
    fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }

    fn plan(
        &self,
        prompt: &str,
        resources: ResourceRequest,
        approved_root: Option<&Path>,
    ) -> Result<plan::ActionPlan, LocalAiError> {
        ensure_request(&self.manifest, Task::ActionPlanning, resources)?;
        let availability =
            LocalArtifactChecker.check(&self.manifest, OfflinePolicy::RequireLocalArtifact)?;
        if !availability.available {
            return Err(LocalAiError::Unavailable {
                model_id: self.manifest.id.clone(),
                task: Task::ActionPlanning,
                reason: availability.detail,
            });
        }
        if prompt.trim().is_empty() {
            return Err(LocalAiError::Io(
                "action-planning prompt must not be empty".into(),
            ));
        }
        runtimes::run_llama_cpp_plan(&self.manifest.artifact, prompt, approved_root)
    }
}

#[derive(Debug, Clone)]
pub struct UnavailableAdapter {
    manifest: ModelManifest,
    reason: String,
}

impl UnavailableAdapter {
    pub fn new(manifest: ModelManifest, reason: impl Into<String>) -> Result<Self, LocalAiError> {
        manifest.validate()?;
        Ok(Self {
            manifest,
            reason: reason.into(),
        })
    }
    fn error(&self, task: Task) -> LocalAiError {
        LocalAiError::Unavailable {
            model_id: self.manifest.id.clone(),
            task,
            reason: self.reason.clone(),
        }
    }
}

impl Transcriber for UnavailableAdapter {
    fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }
    fn transcribe(&self, _: &TranscriptionRequest) -> Result<Transcript, LocalAiError> {
        Err(self.error(Task::Transcription))
    }
}
impl ImageEnhancer for UnavailableAdapter {
    fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }
    fn enhance(&self, _: &ImageEnhancementRequest) -> Result<EnhancedImage, LocalAiError> {
        Err(self.error(Task::ImageEnhancement))
    }
}
impl Classifier for UnavailableAdapter {
    fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }
    fn classify(&self, _: &ClassificationRequest) -> Result<Classification, LocalAiError> {
        Err(self.error(Task::Classification))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalAiError {
    InvalidManifest(&'static str),
    OnlineModelRejected,
    Unavailable {
        model_id: String,
        task: Task,
        reason: String,
    },
    ResourceLimitExceeded {
        resource: &'static str,
        requested: u64,
        limit: u64,
    },
    UnsupportedCapability {
        model_id: String,
        task: Task,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    RuntimeUnavailable(String),
    Cancelled,
    Io(String),
}

impl fmt::Display for LocalAiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidManifest(message) => write!(f, "invalid local-AI model manifest: {message}"),
            Self::OnlineModelRejected => f.write_str("local-AI model rejected: offline-only policy requires a local artifact"),
            Self::Unavailable { model_id, task, reason } => write!(f, "local-AI capability {task} unavailable for {model_id}: {reason}"),
            Self::ResourceLimitExceeded { resource, requested, limit } => write!(f, "local-AI resource limit exceeded for {resource}: requested {requested}, limit {limit}"),
            Self::UnsupportedCapability { model_id, task } => write!(f, "model {model_id} does not support {task}"),
            Self::ChecksumMismatch { expected, actual } => write!(f, "local-AI artifact SHA-256 mismatch: expected {expected}, got {actual}"),
            Self::RuntimeUnavailable(detail) => write!(f, "local-AI {detail}"),
            Self::Cancelled => f.write_str("local-AI task cancelled"),
            Self::Io(message) => write!(f, "local-AI availability check failed: {message}"),
        }
    }
}

/// The real task integration currently available without bundling a model or
/// pretending that an inference result exists. It performs all local checks,
/// invokes whisper.cpp, and validates the runtime's task-specific output.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalAiTaskRunner;

impl LocalAiTaskRunner {
    pub fn transcribe(
        &self,
        manifest: &ModelManifest,
        request: &TranscriptionRequest,
        cancellation: &dyn CancellationToken,
    ) -> Result<Transcript, LocalAiError> {
        manifest.validate()?;
        ensure_request(manifest, Task::Transcription, request.resources)?;
        if cancellation.is_cancelled() {
            return Err(LocalAiError::Cancelled);
        }

        let availability =
            LocalArtifactChecker.check(manifest, OfflinePolicy::RequireLocalArtifact)?;
        if !availability.available {
            return Err(LocalAiError::Unavailable {
                model_id: manifest.id.clone(),
                task: Task::Transcription,
                reason: availability.detail,
            });
        }
        let input_size = fs::metadata(&request.input)
            .map_err(|error| LocalAiError::Io(format!("audio input is not readable: {error}")))?
            .len();
        if input_size == 0 {
            return Err(LocalAiError::Io(
                "audio input must be a non-empty file".into(),
            ));
        }
        if request.resources.input_bytes > 0 && input_size > request.resources.input_bytes {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "input_bytes",
                requested: input_size,
                limit: request.resources.input_bytes,
            });
        }

        let text = runtimes::run_whisper_cpp_cancellable(
            &manifest.artifact,
            &request.input,
            cancellation,
            std::time::Duration::from_secs(request.resources.duration_seconds.into()),
        )?;
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err(LocalAiError::Io(
                "whisper.cpp produced an empty transcription".into(),
            ));
        }
        if request.resources.output_bytes > 0 && text.len() as u64 > request.resources.output_bytes
        {
            return Err(LocalAiError::ResourceLimitExceeded {
                resource: "output_bytes",
                requested: text.len() as u64,
                limit: request.resources.output_bytes,
            });
        }
        if cancellation.is_cancelled() {
            return Err(LocalAiError::Cancelled);
        }
        Ok(Transcript {
            text,
            language: request.language.clone(),
        })
    }
}

impl std::error::Error for LocalAiError {}

pub fn ensure_request(
    manifest: &ModelManifest,
    task: Task,
    request: ResourceRequest,
) -> Result<ResourceRequest, LocalAiError> {
    if !manifest.supports(task, "*/*") && manifest.capabilities.iter().all(|cap| cap.task != task) {
        return Err(LocalAiError::UnsupportedCapability {
            model_id: manifest.id.clone(),
            task,
        });
    }
    request.bounded_by(manifest.resources)
}

pub fn artifact_path(
    root: impl AsRef<Path>,
    model_id: &str,
    filename: &str,
) -> Result<PathBuf, LocalAiError> {
    if !safe_component(model_id) || !safe_component(filename) {
        return Err(LocalAiError::InvalidManifest("unsafe model artifact path"));
    }
    Ok(root.as_ref().join(model_id).join(filename))
}

fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !Path::new(value).is_absolute()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(path: PathBuf) -> ModelManifest {
        ModelManifest {
            id: "demo".into(),
            display_name: "Demo".into(),
            version: "1".into(),
            format: ModelFormat::Onnx,
            artifact: path,
            sha256: None,
            capabilities: vec![ModelCapability {
                task: Task::Transcription,
                input_mime: "audio/*",
                output_kind: "text",
            }],
            resources: ResourceLimits::conservative(),
            offline_only: true,
        }
    }

    #[test]
    fn rejects_online_manifest() {
        let mut value = manifest(PathBuf::from("model.onnx"));
        value.offline_only = false;
        assert_eq!(value.validate(), Err(LocalAiError::OnlineModelRejected));
    }
    #[test]
    fn bounds_resource_requests() {
        let value = ResourceRequest {
            memory_bytes: 1,
            cpu_threads: 8,
            input_bytes: 0,
            output_bytes: 0,
            duration_seconds: 1,
        };
        assert!(matches!(
            value.bounded_by(ResourceLimits::conservative()),
            Err(LocalAiError::ResourceLimitExceeded {
                resource: "cpu_threads",
                ..
            })
        ));
    }
    #[test]
    fn missing_artifact_is_graceful_unavailable() {
        let value = manifest(PathBuf::from("definitely-missing.omni-model"));
        let result = LocalArtifactChecker
            .check(&value, OfflinePolicy::RequireLocalArtifact)
            .unwrap();
        assert!(!result.available);
        assert!(result.detail.contains("downloads are disabled"));
    }
    #[test]
    fn unavailable_adapter_returns_structured_error() {
        let value = UnavailableAdapter::new(
            manifest(PathBuf::from("model.onnx")),
            "runtime not installed",
        )
        .unwrap();
        let error = value
            .transcribe(&TranscriptionRequest {
                input: PathBuf::from("audio.wav"),
                language: None,
                resources: ResourceRequest {
                    memory_bytes: 1,
                    cpu_threads: 1,
                    input_bytes: 1,
                    output_bytes: 1,
                    duration_seconds: 1,
                },
            })
            .unwrap_err();
        assert!(matches!(
            error,
            LocalAiError::Unavailable {
                task: Task::Transcription,
                ..
            }
        ));
    }

    #[test]
    fn whisper_transcriber_rejects_non_transcription_models() {
        let mut value = manifest(PathBuf::from("model.onnx"));
        value.capabilities[0].task = Task::Classification;
        assert!(matches!(
            WhisperCppTranscriber::new(value),
            Err(LocalAiError::UnsupportedCapability {
                task: Task::Transcription,
                ..
            })
        ));
    }

    #[test]
    fn llama_planner_rejects_non_planning_models() {
        let value = manifest(PathBuf::from("model.gguf"));
        assert!(matches!(
            LlamaCppPlanner::new(value),
            Err(LocalAiError::UnsupportedCapability {
                task: Task::ActionPlanning,
                ..
            })
        ));
    }
}
