//! Contract-level tests for the dependency-free P06 workflow module.
use omniform_workflows::plugins::{PluginStore, WasmRuntime, HOST_API_VERSION};
use omniform_workflows::schedules::{ScheduleEntry, ScheduleStore};
use omniform_workflows::service::{WorkerClient, WorkerServer};
use omniform_workflows::watches::{WatchEntry, WatchStore};
use omniform_workflows::*;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::Duration;

struct Cancelled;
impl CancellationToken for Cancelled {
    fn is_cancelled(&self) -> bool {
        true
    }
}
struct Recording(Vec<String>);
impl StepExecutor for Recording {
    type Error = String;
    fn execute(&mut self, step: &Step, _: &dyn CancellationToken) -> Result<(), Self::Error> {
        self.0.push(step.id.clone());
        Ok(())
    }
}

struct CellToken<'a> {
    cancelled: &'a Cell<bool>,
}
impl CancellationToken for CellToken<'_> {
    fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }
}
struct CancelsAfterFirst<'a> {
    calls: usize,
    cancelled: &'a Cell<bool>,
}

struct FileExecutor {
    output: std::path::PathBuf,
    calls: Vec<String>,
}
impl StepExecutor for FileExecutor {
    type Error = String;

    fn execute(
        &mut self,
        step: &Step,
        _cancellation: &dyn CancellationToken,
    ) -> Result<(), Self::Error> {
        self.calls.push(step.id.clone());
        match step.operation.as_str() {
            "write" => fs::write(
                &self.output,
                step.arguments
                    .get("contents")
                    .ok_or_else(|| "write requires contents".to_string())?
                    .as_bytes(),
            )
            .map_err(|e| e.to_string()),
            "append" => fs::OpenOptions::new()
                .append(true)
                .open(&self.output)
                .and_then(|mut file| {
                    use std::io::Write;
                    file.write_all(
                        step.arguments
                            .get("contents")
                            .ok_or_else(|| {
                                std::io::Error::new(
                                    std::io::ErrorKind::InvalidInput,
                                    "append requires contents",
                                )
                            })?
                            .as_bytes(),
                    )
                })
                .map_err(|e| e.to_string()),
            other => Err(format!("unsupported operation: {other}")),
        }
    }
}
impl StepExecutor for CancelsAfterFirst<'_> {
    type Error = String;
    fn execute(&mut self, step: &Step, _: &dyn CancellationToken) -> Result<(), Self::Error> {
        self.calls += 1;
        self.cancelled.set(true);
        assert_eq!(step.id, "one");
        Ok(())
    }
}

#[test]
fn cancellation_is_observed_before_first_step() {
    let workflow = Workflow {
        id: "cancel".into(),
        name: "Cancel".into(),
        version: 1,
        steps: vec![Step::new("one", "inspect")],
    };
    let mut executor = Recording(Vec::new());
    let report = execute(&workflow, &BTreeMap::new(), &Cancelled, &mut executor).unwrap();
    assert!(report.cancelled);
    assert_eq!(report.statuses["one"], StepStatus::Cancelled);
    assert!(executor.0.is_empty());
}

#[test]
fn plugin_permissions_are_explicit_and_deterministic() {
    let permissions = [Permission::ReadFiles, Permission::WriteFiles]
        .into_iter()
        .collect::<BTreeSet<_>>();
    let manifest = PluginManifest {
        id: "safe.plugin".into(),
        name: "Safe".into(),
        version: "1.0.0".into(),
        api_version: "1".into(),
        entrypoint: "run".into(),
        permissions,
    };
    assert!(manifest.requires(&Permission::ReadFiles));
    assert!(!manifest.requires(&Permission::Network));
    assert_eq!(
        PluginManifest::from_json(&manifest.to_json()).unwrap(),
        manifest
    );
    assert!(manifest.authorize(Permission::ReadFiles, "inspect").is_ok());
    assert!(matches!(
        manifest.authorize(Permission::Network, "fetch"),
        Err(WorkflowError::PermissionDenied { .. })
    ));
}

#[test]
fn conditional_step_must_declare_its_condition_dependency() {
    let mut step = Step::new("convert", "convert");
    step.condition = Condition::PreviousSucceeded("inspect".into());
    let workflow = Workflow {
        id: "conditional".into(),
        name: "Conditional".into(),
        version: 1,
        steps: vec![Step::new("inspect", "inspect"), step],
    };
    assert!(matches!(
        workflow.validate(),
        Err(WorkflowError::InvalidCondition(_))
    ));
}

#[test]
fn cancellation_is_rechecked_after_executor_returns() {
    let workflow = Workflow {
        id: "cancel-after".into(),
        name: "Cancel after".into(),
        version: 1,
        steps: vec![Step::new("one", "inspect"), Step::new("two", "convert")],
    };
    let cancelled = Cell::new(false);
    let token = CellToken {
        cancelled: &cancelled,
    };
    let mut executor = CancelsAfterFirst {
        calls: 0,
        cancelled: &cancelled,
    };
    let report = execute(&workflow, &BTreeMap::new(), &token, &mut executor).unwrap();
    assert!(report.cancelled);
    assert_eq!(report.statuses["one"], StepStatus::Cancelled);
    assert!(!report.statuses.contains_key("two"));
}

#[test]
fn workflow_execution_runs_real_steps_in_dependency_order_and_persists_output() {
    let root = std::env::temp_dir().join(format!(
        "omniform-workflow-execution-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let output = root.join("result.txt");
    let mut write = Step::new("write", "write");
    write.arguments.insert("contents".into(), "hello".into());
    let mut append = Step::new("append", "append");
    append.depends_on.push("write".into());
    append.arguments.insert("contents".into(), " world".into());
    let workflow = Workflow {
        id: "real-execution".into(),
        name: "Real execution".into(),
        version: 1,
        steps: vec![append, write],
    };
    let mut executor = FileExecutor {
        output: output.clone(),
        calls: Vec::new(),
    };
    let report = execute(&workflow, &BTreeMap::new(), &CancelledNever, &mut executor).unwrap();
    assert_eq!(
        executor.calls,
        vec!["write".to_string(), "append".to_string()]
    );
    assert_eq!(fs::read_to_string(output).unwrap(), "hello world");
    assert_eq!(report.statuses["write"], StepStatus::Succeeded);
    assert_eq!(report.statuses["append"], StepStatus::Succeeded);
    assert!(!report.cancelled);
    let _ = fs::remove_dir_all(root);
}

struct CancelledNever;
impl CancellationToken for CancelledNever {
    fn is_cancelled(&self) -> bool {
        false
    }
}

#[test]
fn daemon_ipc_can_restart_on_the_same_endpoint() {
    let address = format!("127.0.0.1:{}", 40000 + (std::process::id() % 1000));
    for _ in 0..2 {
        let server = WorkerServer {
            address: address.clone(),
            state_dir: std::env::temp_dir(),
        };
        let thread = std::thread::spawn(move || server.run(|command| command.to_string()).unwrap());
        let response = (0..50).find_map(|_| {
            match (WorkerClient {
                address: address.clone(),
            })
            .request("restart-check")
            {
                Ok(value) => Some(value),
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(10));
                    None
                }
            }
        });
        assert_eq!(
            response.expect("worker did not become ready"),
            "restart-check"
        );
        assert_eq!(
            WorkerClient {
                address: address.clone()
            }
            .request("shutdown")
            .unwrap(),
            "stopping"
        );
        thread.join().unwrap();
    }
}

#[test]
fn worker_executes_a_workflow_and_recovers_run_state_after_restart() {
    let root =
        std::env::temp_dir().join(format!("omniform-worker-execution-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let output = root.join("worker-result.txt");
    let address = format!("127.0.0.1:{}", 41000 + (std::process::id() % 1000));
    let thread_root = root.clone();
    let thread_output = output.clone();
    let thread = std::thread::spawn(move || {
        let server = WorkerServer {
            address,
            state_dir: thread_root.clone(),
        };
        server
            .run(|command| {
                if command != "run" {
                    return "unknown".into();
                }
                let mut step = Step::new("write", "write");
                step.arguments
                    .insert("contents".into(), "from worker".into());
                let workflow = Workflow {
                    id: "worker-workflow".into(),
                    name: "Worker workflow".into(),
                    version: 1,
                    steps: vec![step],
                };
                let mut executor = FileExecutor {
                    output: thread_output.clone(),
                    calls: Vec::new(),
                };
                let runs = omniform_workflows::service::RunStore::new(&thread_root).unwrap();
                runs.begin("run-1", &workflow.id, 1).unwrap();
                match execute(&workflow, &BTreeMap::new(), &CancelledNever, &mut executor) {
                    Ok(report) => {
                        runs.finish(
                            "run-1",
                            2,
                            "succeeded",
                            &format!("{} steps", report.statuses.len()),
                        )
                        .unwrap();
                        "ok".into()
                    }
                    Err(error) => {
                        runs.finish("run-1", 2, "failed", &error.to_string())
                            .unwrap();
                        "failed".into()
                    }
                }
            })
            .unwrap();
    });
    let response = (0..50).find_map(|_| {
        match (WorkerClient {
            address: format!("127.0.0.1:{}", 41000 + (std::process::id() % 1000)),
        })
        .request("run")
        {
            Ok(value) => Some(value),
            Err(_) => {
                std::thread::sleep(Duration::from_millis(10));
                None
            }
        }
    });
    assert_eq!(response.as_deref(), Some("ok"));
    let address = format!("127.0.0.1:{}", 41000 + (std::process::id() % 1000));
    assert_eq!(
        WorkerClient { address }.request("shutdown").unwrap(),
        "stopping"
    );
    thread.join().unwrap();
    assert_eq!(fs::read_to_string(output).unwrap(), "from worker");
    let runs = omniform_workflows::service::RunStore::new(&root).unwrap();
    let recovered = runs.load_all().unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].state, "succeeded");
    assert_eq!(recovered[0].finished_at, Some(2));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn schedule_due_marker_survives_store_reconstruction_and_disable() {
    let root =
        std::env::temp_dir().join(format!("omniform-schedule-restart-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let first = ScheduleStore::new(&root).unwrap();
    first
        .upsert(ScheduleEntry {
            id: "hourly".into(),
            workflow_path: "workflow.json".into(),
            interval_seconds: 10,
            enabled: true,
        })
        .unwrap();
    assert_eq!(first.due(10).unwrap().len(), 1);
    first.mark_run("hourly", 10).unwrap();

    let restarted = ScheduleStore::new(&root).unwrap();
    assert!(restarted.due(19).unwrap().is_empty());
    assert_eq!(restarted.due(20).unwrap().len(), 1);
    assert!(restarted.set_enabled("hourly", false).unwrap());
    let restarted_again = ScheduleStore::new(&root).unwrap();
    assert!(restarted_again.due(100).unwrap().is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn disabled_watch_stays_quiet_even_with_a_stale_enabled_entry() {
    let root = std::env::temp_dir().join(format!("omniform-watch-contract-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let input = root.join("input");
    fs::create_dir_all(&input).unwrap();
    let store = WatchStore::new(root.join("state")).unwrap();
    let entry = WatchEntry {
        id: "watch".into(),
        folder: input.display().to_string(),
        workflow_path: "workflow.json".into(),
        recursive: false,
        enabled: true,
    };
    store.upsert(entry.clone()).unwrap();
    fs::write(input.join("first"), b"one").unwrap();
    assert_eq!(store.poll(&entry).unwrap().len(), 1);
    let restarted = WatchStore::new(root.join("state")).unwrap();
    let persisted_entry = restarted.load_all().unwrap().pop().unwrap();
    fs::write(input.join("between-restarts"), b"two").unwrap();
    assert_eq!(restarted.poll(&persisted_entry).unwrap().len(), 1);
    assert!(store.set_enabled("watch", false).unwrap());
    fs::write(input.join("second"), b"three").unwrap();
    assert!(store.poll(&entry).unwrap().is_empty());
    assert!(store.set_enabled("watch", true).unwrap());
    assert_eq!(store.poll(&entry).unwrap().len(), 1);
    assert!(store.remove("watch").unwrap());
    assert!(store.poll(&entry).unwrap().is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn plugin_lifecycle_rejects_unsafe_ids_and_missing_entrypoints() {
    let root =
        std::env::temp_dir().join(format!("omniform-plugin-contract-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    let store = PluginStore::new(root.join("installed")).unwrap();
    let unsafe_manifest = PluginManifest {
        id: "..".into(),
        name: "Unsafe".into(),
        version: "1".into(),
        api_version: "1".into(),
        entrypoint: "run.wasm".into(),
        permissions: BTreeSet::new(),
    };
    assert!(matches!(
        unsafe_manifest.validate(),
        Err(WorkflowError::InvalidManifest(_))
    ));
    assert!(matches!(
        store.installed("../outside"),
        Err(WorkflowError::InvalidManifest(_))
    ));
    let missing = PluginManifest {
        id: "missing.entrypoint".into(),
        name: "Missing".into(),
        version: "1".into(),
        api_version: "1".into(),
        entrypoint: "run.wasm".into(),
        permissions: BTreeSet::new(),
    };
    let manifest_path = source.join("manifest.json");
    fs::write(&manifest_path, missing.to_json()).unwrap();
    assert!(matches!(
        store.install(missing, &manifest_path, &BTreeSet::new()),
        Err(WorkflowError::InvalidManifest(_))
    ));
    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn plugin_lifecycle_and_wasm_failures_fail_closed() {
    use std::os::unix::fs::PermissionsExt;

    let root =
        std::env::temp_dir().join(format!("omniform-plugin-lifecycle-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    let runtime_path = root.join("fake-runtime.sh");
    fs::write(
        &runtime_path,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then exit 0; fi\nif [ \"$1\" = \"run\" ]; then echo runtime-error >&2; exit 17; fi\nexit 2\n",
    )
    .unwrap();
    fs::set_permissions(&runtime_path, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(source.join("run.wasm"), b"not wasm").unwrap();
    let manifest = PluginManifest {
        id: "failing.plugin".into(),
        name: "Failing".into(),
        version: "1".into(),
        api_version: HOST_API_VERSION.into(),
        entrypoint: "run.wasm".into(),
        permissions: [Permission::ExecuteProcesses].into_iter().collect(),
    };
    let manifest_path = source.join("manifest.json");
    fs::write(&manifest_path, manifest.to_json()).unwrap();
    let store = PluginStore::new(root.join("installed")).unwrap();
    assert!(matches!(
        store.install(manifest.clone(), &manifest_path, &BTreeSet::new()),
        Err(WorkflowError::PermissionDenied { .. })
    ));
    let approved = [Permission::ExecuteProcesses].into_iter().collect();
    let installed = store
        .install(manifest.clone(), &manifest_path, &approved)
        .unwrap();
    assert_eq!(store.discover().unwrap(), vec![manifest.clone()]);
    assert!(installed.join("run.wasm").is_file());
    let runtime = WasmRuntime {
        executable: runtime_path,
    };
    assert!(matches!(
        runtime.execute_plugin(&store, &manifest, &[], Duration::from_secs(1)),
        Err(WorkflowError::StepFailed { .. })
    ));
    let escaped = PluginManifest {
        entrypoint: "../run.wasm".into(),
        ..manifest.clone()
    };
    assert!(matches!(
        runtime.execute_plugin(&store, &escaped, &[], Duration::from_secs(1)),
        Err(WorkflowError::InvalidManifest(_))
    ));
    assert!(matches!(
        runtime.execute(&root.join("missing.wasm"), &[], Duration::from_secs(1)),
        Err(WorkflowError::InvalidManifest(_))
    ));
    assert!(store.remove(&manifest.id).unwrap());
    assert!(store.installed(&manifest.id).unwrap().is_none());
    let _ = fs::remove_dir_all(root);
}
