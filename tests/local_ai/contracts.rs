use omniform_local_ai::*;
use std::fs;
use std::sync::atomic::AtomicBool;

fn manifest(path: std::path::PathBuf) -> ModelManifest {
    ModelManifest {
        id: "transcriber-base".into(),
        display_name: "Offline Transcriber".into(),
        version: "1.0.0".into(),
        format: ModelFormat::Onnx,
        artifact: path,
        sha256: Some("f16d05ec6b29248d2c61adb1e9263f78e4f7bace1b955014a2d17872cfe4064d".into()),
        capabilities: vec![ModelCapability {
            task: Task::Transcription,
            input_mime: "audio/wav",
            output_kind: "text",
        }],
        resources: ResourceLimits::conservative(),
        offline_only: true,
    }
}

#[test]
fn local_artifact_checker_reports_present_and_missing_without_downloads() {
    let root = std::env::temp_dir().join(format!("omniform-local-ai-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let present = root.join("model.onnx");
    fs::write(&present, b"fixture").unwrap();

    let available = LocalArtifactChecker
        .check(
            &manifest(present.clone()),
            OfflinePolicy::RequireLocalArtifact,
        )
        .unwrap();
    assert!(available.available);
    assert_eq!(available.artifact, present);

    let missing = LocalArtifactChecker
        .check(
            &manifest(root.join("missing.onnx")),
            OfflinePolicy::RequireLocalArtifact,
        )
        .unwrap();
    assert!(!missing.available);
    assert!(missing.detail.contains("downloads are disabled"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_artifact_checker_does_not_advertise_empty_models_as_available() {
    let root = std::env::temp_dir().join(format!("omniform-local-ai-empty-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let empty = root.join("empty.onnx");
    fs::write(&empty, []).unwrap();

    let availability = LocalArtifactChecker
        .check(&manifest(empty), OfflinePolicy::RequireLocalArtifact)
        .unwrap();

    assert!(!availability.available);
    assert!(availability.detail.contains("empty file"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn capability_and_resource_contracts_are_enforced() {
    let value = manifest("model.onnx".into());
    assert!(value.supports(Task::Transcription, "audio/wav"));
    assert!(!value.supports(Task::Classification, "application/octet-stream"));
    let request = ResourceRequest {
        memory_bytes: value.resources.max_memory_bytes + 1,
        cpu_threads: 1,
        input_bytes: 1,
        output_bytes: 1,
        duration_seconds: 1,
    };
    assert!(matches!(
        ensure_request(&value, Task::Transcription, request),
        Err(LocalAiError::ResourceLimitExceeded {
            resource: "memory_bytes",
            ..
        })
    ));
    assert!(matches!(
        ensure_request(
            &value,
            Task::Classification,
            ResourceRequest {
                memory_bytes: 1,
                cpu_threads: 1,
                input_bytes: 1,
                output_bytes: 1,
                duration_seconds: 1
            }
        ),
        Err(LocalAiError::UnsupportedCapability {
            task: Task::Classification,
            ..
        })
    ));
}

#[test]
fn adapters_fail_gracefully_and_do_not_fake_results() {
    let adapter =
        UnavailableAdapter::new(manifest("model.onnx".into()), "no runtime configured").unwrap();
    let request = TranscriptionRequest {
        input: "audio.wav".into(),
        language: Some("en".into()),
        resources: ResourceRequest {
            memory_bytes: 1,
            cpu_threads: 1,
            input_bytes: 1,
            output_bytes: 1,
            duration_seconds: 1,
        },
    };
    let result = adapter.transcribe(&request);
    assert!(matches!(
        result,
        Err(LocalAiError::Unavailable {
            task: Task::Transcription,
            ..
        })
    ));
}

#[test]
fn task_runner_stays_offline_and_reports_missing_artifacts() {
    let runner = LocalAiTaskRunner;
    let request = TranscriptionRequest {
        input: "audio.wav".into(),
        language: None,
        resources: ResourceRequest {
            memory_bytes: 1,
            cpu_threads: 1,
            input_bytes: 1,
            output_bytes: 1,
            duration_seconds: 1,
        },
    };
    let error = runner
        .transcribe(
            &manifest("missing-model.onnx".into()),
            &request,
            &NeverCancelled,
        )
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
fn task_runner_rejects_resource_overcommit_before_runtime_start() {
    let runner = LocalAiTaskRunner;
    let mut model = manifest("model.onnx".into());
    model.resources = ResourceLimits {
        max_memory_bytes: 4,
        ..ResourceLimits::conservative()
    };
    let request = TranscriptionRequest {
        input: "audio.wav".into(),
        language: None,
        resources: ResourceRequest {
            memory_bytes: 5,
            cpu_threads: 1,
            input_bytes: 1,
            output_bytes: 1,
            duration_seconds: 1,
        },
    };
    assert!(matches!(
        runner.transcribe(&model, &request, &NeverCancelled),
        Err(LocalAiError::ResourceLimitExceeded {
            resource: "memory_bytes",
            ..
        })
    ));
}

#[test]
fn task_runner_observes_cancellation_before_model_or_runtime_access() {
    let cancelled = AtomicBool::new(true);
    let request = TranscriptionRequest {
        input: "missing-audio.wav".into(),
        language: None,
        resources: ResourceRequest {
            memory_bytes: 1,
            cpu_threads: 1,
            input_bytes: 1,
            output_bytes: 1,
            duration_seconds: 1,
        },
    };
    assert_eq!(
        LocalAiTaskRunner.transcribe(&manifest("missing-model.onnx".into()), &request, &cancelled,),
        Err(LocalAiError::Cancelled)
    );
}

#[test]
fn public_whisper_adapter_reuses_fail_closed_task_contract() {
    let adapter = WhisperCppTranscriber::new(manifest("missing-whisper-model.bin".into()))
        .expect("transcription-capable manifest should construct");
    let request = TranscriptionRequest {
        input: "missing-audio.wav".into(),
        language: Some("en".into()),
        resources: ResourceRequest {
            memory_bytes: 1,
            cpu_threads: 1,
            input_bytes: 1,
            output_bytes: 1,
            duration_seconds: 1,
        },
    };
    assert!(matches!(
        adapter.transcribe(&request),
        Err(LocalAiError::Unavailable {
            task: Task::Transcription,
            ..
        })
    ));
}

#[test]
fn llama_planner_fails_closed_before_runtime_access() {
    let mut model = manifest("missing-planner-model.gguf".into());
    model.capabilities[0] = ModelCapability {
        task: Task::ActionPlanning,
        input_mime: "text/plain",
        output_kind: "application/json",
    };
    let planner = LlamaCppPlanner::new(model).expect("planning-capable manifest should construct");
    assert!(matches!(
        planner.plan(
            "convert this file",
            ResourceRequest {
                memory_bytes: 1,
                cpu_threads: 1,
                input_bytes: 1,
                output_bytes: 1,
                duration_seconds: 1,
            },
            None,
        ),
        Err(LocalAiError::Unavailable {
            task: Task::ActionPlanning,
            ..
        })
    ));
}

#[test]
fn artifact_paths_cannot_escape_model_directory() {
    assert!(artifact_path("models", "demo", "model.onnx").is_ok());
    assert!(artifact_path("models", "demo", "../escape.onnx").is_err());
    assert!(artifact_path("models", "demo", "nested/model.onnx").is_err());
    assert!(artifact_path("models", "../escape", "model.onnx").is_err());
}
