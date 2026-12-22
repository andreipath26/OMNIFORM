use omniform_security::{
    contained_path, create_secure_temp_dir, redact_secrets, validate_archive_member,
    validate_relative_path, ArchiveMemberKind, PolicyError, ProviderCommandPolicy, ResourceBudget,
};
use std::time::Duration;

#[test]
fn path_policy_covers_portable_escape_forms() {
    for value in [
        "../outside",
        "..\\outside",
        "/outside",
        "\\outside",
        "C:\\outside",
        "a/../../outside",
    ] {
        assert!(
            validate_relative_path(value).is_err(),
            "accepted unsafe path: {value}"
        );
    }
    assert!(validate_relative_path("reports/2026/result.pdf").is_ok());
}

#[test]
fn archive_policy_rejects_links_before_io() {
    assert_eq!(
        validate_archive_member("safe/file", ArchiveMemberKind::Symlink),
        Err(PolicyError::SymlinkMember)
    );
    assert_eq!(
        validate_archive_member("safe/file", ArchiveMemberKind::Hardlink),
        Err(PolicyError::HardlinkMember)
    );
    assert!(validate_archive_member("safe/file", ArchiveMemberKind::File).is_ok());
}

#[test]
fn command_policy_is_exact_and_shell_free() {
    let policy = ProviderCommandPolicy::new(["ffmpeg", "qpdf"]);
    let command = policy
        .validate("ffmpeg", ["-i", "file with spaces", "out.mp4"])
        .unwrap();
    assert_eq!(
        command.args,
        vec![
            "-i".to_owned(),
            "file with spaces".to_owned(),
            "out.mp4".to_owned()
        ]
    );
    assert_eq!(
        policy.validate("sh", ["-c", "echo unsafe"]),
        Err(PolicyError::UnsupportedCommand)
    );
    assert_eq!(
        policy.validate("ffmpeg", ["bad\0arg"]),
        Err(PolicyError::InvalidArgument)
    );
}

#[test]
fn resource_budgets_are_nonzero_and_ordered() {
    assert!(ResourceBudget::new(
        2,
        Duration::from_secs(5),
        64 * 1024 * 1024,
        Duration::from_secs(10)
    )
    .is_ok());
    assert!(ResourceBudget::new(0, Duration::from_secs(1), 1, Duration::from_secs(2)).is_err());
    assert!(ResourceBudget::new(1, Duration::from_secs(11), 1, Duration::from_secs(10)).is_err());
}

#[test]
fn temp_directory_is_private_and_job_id_is_not_a_path() {
    let base = std::env::temp_dir().join(format!(
        "omniform-security-integration-{}",
        std::process::id()
    ));
    let path = create_secure_temp_dir(&base, "job-1").unwrap();
    assert!(path.is_dir());
    assert!(create_secure_temp_dir(&base, "../escape").is_err());
    assert_eq!(
        create_secure_temp_dir(&base, "job-\u{202e}1"),
        Err(PolicyError::FormatControl)
    );
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn redaction_removes_secret_values_but_keeps_context() {
    let output = redact_secrets("Authorization: Bearer top-secret\njob=42\napi_key=hidden");
    assert!(!output.contains("top-secret"));
    assert!(!output.contains("hidden"));
    assert!(output.contains("job=42"));
}

#[test]
fn containment_handles_new_paths_below_existing_root() {
    let base = std::env::temp_dir().join(format!(
        "omniform-security-containment-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&base).unwrap();
    assert_eq!(
        contained_path(&base, "new/output.bin").unwrap(),
        base.canonicalize().unwrap().join("new").join("output.bin")
    );
    let _ = std::fs::remove_dir_all(base);
}
