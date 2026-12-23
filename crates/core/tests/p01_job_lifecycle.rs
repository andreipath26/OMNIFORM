use omniform_core::store::JobStore;
use omniform_core::{AtomicOutput, Job, JobState};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock is after Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "omniform-p01-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path).expect("create isolated test directory");
    path
}

fn remove_test_dir(path: &Path) {
    fs::remove_dir_all(path).expect("remove isolated test directory");
}

#[test]
fn cancellation_is_terminal_until_retry_then_can_restart() {
    let mut queued = Job::new("convert", vec![PathBuf::from("input.csv")], None);

    queued.cancel();
    assert_eq!(queued.state, JobState::Cancelled);
    assert!(queued.finished_at.is_some());
    assert!(queued.retry(), "a cancelled job must be retryable");
    assert_eq!(queued.state, JobState::Queued);
    assert_eq!(queued.progress_percent, 0);
    assert!(queued.finished_at.is_none());

    queued.start();
    queued.set_progress(42);
    queued.cancel();
    assert_eq!(queued.state, JobState::Cancelled);
    assert_eq!(queued.progress_percent, 42);
    assert!(queued.retry());
    assert_eq!(queued.state, JobState::Queued);
}

#[test]
fn jobs_created_in_one_process_have_distinct_ids() {
    let first = Job::new("convert", vec![], None);
    let second = Job::new("convert", vec![], None);
    assert_ne!(first.id, second.id);
}

#[test]
fn persisted_running_job_recovers_to_failed_and_is_retryable() {
    let dir = temp_dir("recovery");
    let store = JobStore::new(&dir).expect("create job store");
    let output = dir.join("result.jsonl");
    let stale = output
        .parent()
        .unwrap()
        .join(".result.jsonl.omniform-stale.0.tmp");
    fs::write(&stale, b"partial output").expect("create stale temporary output");
    let mut job = Job::new(
        "convert",
        vec![PathBuf::from("input.csv")],
        Some(output.clone()),
    );
    job.start();
    job.set_progress(37);
    store.save(&job).expect("persist running job");

    assert_eq!(store.recover_interrupted().expect("recover jobs"), 1);
    let recovered = store.load_all().expect("load recovered jobs");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].state, JobState::Failed);
    assert_eq!(recovered[0].progress_percent, 37);
    assert_eq!(recovered[0].output.as_deref(), Some(output.as_path()));
    assert!(recovered[0]
        .error
        .as_deref()
        .is_some_and(|error| error.contains("interrupted")));
    assert!(
        !stale.exists(),
        "recovery must remove stale temporary output"
    );

    let mut retry = recovered[0].clone();
    assert!(retry.retry());
    assert_eq!(retry.state, JobState::Queued);
    assert_eq!(retry.progress_percent, 0);
    assert!(retry.error.is_none());
    store.save(&retry).expect("persist retryable job");
    assert_eq!(
        store.load_all().expect("reload retry")[0].state,
        JobState::Queued
    );

    remove_test_dir(&dir);
}

#[test]
fn atomic_output_publishes_only_on_commit_and_preserves_existing_output_on_failure() {
    let dir = temp_dir("atomic");
    let output = dir.join("result.bin");

    {
        let mut staged = AtomicOutput::create(&output).expect("create staged output");
        staged
            .write_all(b"complete result")
            .expect("write staged output");
        assert!(!output.exists(), "uncommitted data must not be visible");
    }
    assert!(
        !output.exists(),
        "dropping an uncommitted output rolls it back"
    );
    assert_eq!(
        fs::read_dir(&dir).expect("read output directory").count(),
        0
    );

    {
        let mut staged = AtomicOutput::create(&output).expect("create committed output");
        staged
            .write_all(b"complete result")
            .expect("write committed output");
        staged.commit().expect("publish output");
    }
    assert_eq!(
        fs::read(&output).expect("read committed output"),
        b"complete result"
    );

    let mut replacement = AtomicOutput::create(&output).expect("stage replacement output");
    replacement
        .write_all(b"partial replacement")
        .expect("write replacement output");
    assert!(
        replacement.commit().is_err(),
        "existing output must not be replaced"
    );
    assert_eq!(
        fs::read(&output).expect("read preserved output"),
        b"complete result"
    );
    assert_eq!(
        fs::read_dir(&dir).expect("read output directory").count(),
        1
    );

    remove_test_dir(&dir);
}
