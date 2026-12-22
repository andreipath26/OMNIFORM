use omniform_core::data::sha256_hex;
use omniform_local_ai::catalog::{builtin_catalog, find_model, is_model_installed};
use omniform_local_ai::plan::{ActionPlan, PlanError, MAX_PLAN_BYTES};
use omniform_local_ai::providers::{
    redact_secrets, ApiCompatibility, ConsentLedger, ConsentMode, ConsentPrompt, CredentialBackend,
    InMemoryCredentialStore, Locality, ProviderConfigError, ProviderStore, RemoteProviderConfig,
};
use omniform_local_ai::runtimes::{ensure_runtime_available, probe_all_runtimes};
use omniform_local_ai::{
    LocalAiError, LocalArtifactChecker, ModelAvailability, ModelCapability, ModelFormat,
    ModelManifest, OfflinePolicy, ResourceLimits, Task,
};
use std::fs;

#[test]
fn catalog_includes_all_required_model_families_and_install_check() {
    let models = builtin_catalog();
    for expected_id in [
        "qwen3-0.6b",
        "qwen3-1.7b",
        "functiongemma-270m",
        "pp-ocrv5-mobile",
        "whisper-tiny",
        "whisper-base",
        "multilingual-e5-small",
        "mobileclip-s0",
        "florence-2-base",
    ] {
        assert!(
            find_model(expected_id).is_some(),
            "missing catalog model {expected_id}"
        );
    }
    assert!(models.len() >= 9);

    let dir = std::env::temp_dir().join(format!("omniform-ai-cat-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let profile = find_model("whisper-tiny").unwrap();
    assert!(!is_model_installed(&profile, &dir));
    fs::write(dir.join(profile.default_filename), b"ggml").unwrap();
    assert!(is_model_installed(&profile, &dir));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn artifact_checker_verifies_sha256_and_rejects_mismatch_and_traversal() {
    let dir = std::env::temp_dir().join(format!("omniform-ai-sha-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let model_path = dir.join("model.onnx");
    let payload = b"onnx-test-payload";
    fs::write(&model_path, payload).unwrap();
    let good_hash = sha256_hex(payload);
    let bad_hash = "0".repeat(64);

    let mut manifest = ModelManifest {
        id: "demo".into(),
        display_name: "Demo".into(),
        version: "1.0.0".into(),
        format: ModelFormat::Onnx,
        artifact: model_path.clone(),
        sha256: Some(good_hash),
        capabilities: vec![ModelCapability {
            task: Task::Classification,
            input_mime: "image/png",
            output_kind: "json",
        }],
        resources: ResourceLimits::conservative(),
        offline_only: true,
    };

    let ok = LocalArtifactChecker
        .check(&manifest, OfflinePolicy::RequireLocalArtifact)
        .unwrap();
    assert!(ok.available);
    assert!(ok.detail.contains("sha256 verified"));

    manifest.sha256 = Some(bad_hash);
    let err = LocalArtifactChecker
        .check(&manifest, OfflinePolicy::RequireLocalArtifact)
        .unwrap_err();
    assert!(matches!(err, LocalAiError::ChecksumMismatch { .. }));

    manifest.sha256 = None;
    manifest.artifact = dir.join("..").join("escape.onnx");
    let err = LocalArtifactChecker
        .check(&manifest, OfflinePolicy::RequireLocalArtifact)
        .unwrap_err();
    assert!(matches!(err, LocalAiError::InvalidManifest(_)));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn action_plan_validator_accepts_valid_and_rejects_malicious_or_oversized() {
    let valid = r#"{
        "version": 1,
        "operation": "convert",
        "input": "photo.png",
        "output": "photo.webp",
        "options": { "quality": 85 },
        "requires_confirmation": false,
        "network_required": false
    }"#;
    let plan = ActionPlan::from_json(valid).unwrap();
    plan.validate(None, false).unwrap();
    assert!(plan.explain().contains("convert"));

    // Unknown / shell operation
    let bad_op = r#"{"version":1,"operation":"bash","input":"a.txt","output":"b.txt"}"#;
    assert!(matches!(
        ActionPlan::from_json(bad_op).unwrap().validate(None, false),
        Err(PlanError::DisallowedOperation(_))
    ));

    // Path traversal
    let traversal =
        r#"{"version":1,"operation":"convert","input":"../../etc/passwd","output":"out.txt"}"#;
    assert!(matches!(
        ActionPlan::from_json(traversal)
            .unwrap()
            .validate(None, false),
        Err(PlanError::UnsafePath(_))
    ));

    // Shell injection in options
    let injection = r#"{"version":1,"operation":"convert","input":"a.png","output":"b.webp","options":{"profile":"srgb; rm -rf /"}}"#;
    assert!(matches!(
        ActionPlan::from_json(injection)
            .unwrap()
            .validate(None, false),
        Err(PlanError::ShellInjection(_))
    ));

    // Unapproved network
    let net = r#"{"version":1,"operation":"inspect","input":"a.png","network_required":true}"#;
    assert!(matches!(
        ActionPlan::from_json(net).unwrap().validate(None, false),
        Err(PlanError::NetworkNotApproved)
    ));

    // Destructive without confirmation
    let destructive = r#"{"version":1,"operation":"metadata_strip","input":"a.jpg","requires_confirmation":false}"#;
    assert!(matches!(
        ActionPlan::from_json(destructive)
            .unwrap()
            .validate(None, false),
        Err(PlanError::ConfirmationRequired(_))
    ));

    // Oversized
    let oversized = format!(
        "{{\"version\":1,\"operation\":\"inspect\",\"input\":\"{}\"}}",
        "a".repeat(MAX_PLAN_BYTES + 10)
    );
    assert!(matches!(
        ActionPlan::from_json(&oversized),
        Err(PlanError::Oversized(_))
    ));
}

#[test]
fn remote_provider_store_never_persists_secrets_and_enforces_consent() {
    let dir = std::env::temp_dir().join(format!("omniform-ai-prov-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let store = ProviderStore::new(&dir).unwrap();
    let creds = InMemoryCredentialStore::default();
    let secret = "sk-test-super-secret-value-12345";
    let cred_ref =
        RemoteProviderConfig::credential_ref_for(ApiCompatibility::OpenAiCompatible, "my-openai");

    creds.store(&cred_ref, secret).unwrap();
    assert!(creds.exists(&cred_ref).unwrap());

    let cfg = RemoteProviderConfig {
        provider_id: "my-openai".into(),
        display_name: "My OpenAI".into(),
        endpoint: "https://api.openai.com/v1".into(),
        model_id: "gpt-4o-mini".into(),
        api_type: ApiCompatibility::OpenAiCompatible,
        credential_ref: cred_ref.clone(),
        locality: Locality::Remote,
        enabled: true,
        network_permitted: false,
        max_requests_per_min: Some(30),
    };
    store.upsert(cfg.clone()).unwrap();

    // Verify raw secret never appears in config file on disk
    let on_disk = fs::read_to_string(store.path()).unwrap();
    assert!(!on_disk.contains(secret));
    assert!(on_disk.contains(&cred_ref));

    // Verify secret redaction
    let log = format!("calling {} with key {}", cfg.endpoint, secret);
    let redacted = redact_secrets(&log, &[secret]);
    assert!(!redacted.contains(secret));
    assert!(redacted.contains("[REDACTED]"));

    // Verify rejecting raw secret in credential_ref
    let mut bad_cfg = cfg.clone();
    bad_cfg.credential_ref = secret.into();
    assert_eq!(
        store.upsert(bad_cfg).unwrap_err(),
        ProviderConfigError::SecretInConfig
    );

    // Verify explicit consent + revocation
    let mut ledger = ConsentLedger::default();
    assert!(!ledger.is_permitted(&cfg, false));
    let mut net_cfg = cfg;
    net_cfg.network_permitted = true;
    assert!(!ledger.is_permitted(&net_cfg, false));
    assert!(ledger.is_permitted(&net_cfg, true)); // one-time
    ledger.approve(&net_cfg.provider_id, ConsentMode::Persistent);
    assert!(ledger.is_permitted(&net_cfg, false));
    ledger.revoke(&net_cfg.provider_id);
    assert!(!ledger.is_permitted(&net_cfg, false));

    let prompt = ConsentPrompt {
        provider_id: net_cfg.provider_id.clone(),
        model_id: net_cfg.model_id.clone(),
        endpoint: net_cfg.endpoint.clone(),
        locality: Locality::Remote,
        possible_cost: "metered by user API key".into(),
        data_summary: "1 short prompt (no file upload)".into(),
        network_permitted: true,
    };
    assert!(prompt.format_summary().contains("remote"));

    let err = omniform_local_ai::providers::probe_remote_endpoint(&net_cfg, &creds, &ledger, false)
        .unwrap_err();
    assert_eq!(err, ProviderConfigError::NetworkDenied("my-openai".into()));

    creds.delete(&cred_ref).unwrap();
    assert!(!creds.exists(&cred_ref).unwrap());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn runtime_probes_report_honest_availability_without_mock_inference() {
    let all = probe_all_runtimes();
    assert_eq!(all.len(), 3);
    assert!(all.iter().any(|status| status.runtime_id == "whisper.cpp"));
    // If onnxruntime is not installed in the test environment, ensure_runtime_available
    // returns RuntimeUnavailable rather than faking success.
    if !all[0].available {
        assert!(matches!(
            ensure_runtime_available(ModelFormat::Onnx),
            Err(LocalAiError::RuntimeUnavailable(_))
        ));
    }
}

#[test]
fn inference_adapters_reject_empty_artifacts_before_starting_a_runtime() {
    let dir = std::env::temp_dir().join(format!("omniform-ai-runtime-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let model = dir.join("empty.onnx");
    let audio = dir.join("empty.wav");
    fs::write(&model, []).unwrap();
    fs::write(&audio, []).unwrap();
    assert!(matches!(
        omniform_local_ai::runtimes::run_onnxruntime(&model),
        Err(LocalAiError::Io(_))
    ));
    assert!(matches!(
        omniform_local_ai::runtimes::run_whisper_cpp(&model, &audio),
        Err(LocalAiError::Io(_))
    ));
    let _ = fs::remove_dir_all(dir);
}
