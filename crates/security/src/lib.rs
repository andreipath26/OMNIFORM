//! Dependency-free security and resource policy primitives for OMNIFORM.
//!
//! These types are deliberately policy-only: callers still perform the actual
//! extraction, process spawning, and temporary-file work. The APIs make unsafe
//! decisions explicit and provide deterministic validation before side effects.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyError {
    EmptyPath,
    NulByte,
    AbsolutePath,
    ParentTraversal,
    FormatControl,
    OutsideRoot,
    SymlinkMember,
    HardlinkMember,
    UnsupportedCommand,
    EmptyCommand,
    InvalidArgument,
    ZeroBudget(&'static str),
    InvalidBudget(&'static str),
    InsecureTempDirectory,
    Io(String),
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use PolicyError::*;
        let text = match self {
            EmptyPath => "path is empty",
            NulByte => "path contains a NUL byte",
            AbsolutePath => "absolute paths are not permitted",
            ParentTraversal => "parent traversal is not permitted",
            FormatControl => "Unicode format controls are not permitted",
            OutsideRoot => "path escapes its root",
            SymlinkMember => "symbolic-link archive members are not permitted",
            HardlinkMember => "hard-link archive members are not permitted",
            UnsupportedCommand => "provider command is not allowlisted",
            EmptyCommand => "provider command is empty",
            InvalidArgument => "invalid provider argument",
            ZeroBudget(name) => return write!(f, "{name} budget must be greater than zero"),
            InvalidBudget(name) => return write!(f, "invalid {name} budget"),
            InsecureTempDirectory => "temporary directory is not private",
            Io(message) => return f.write_str(message),
        };
        f.write_str(text)
    }
}
impl std::error::Error for PolicyError {}

fn has_format_control(value: &str) -> bool {
    value
        .chars()
        .any(|c| matches!(c as u32, 0x202A..=0x202E | 0x2066..=0x2069))
}

/// Validates a portable relative path, checking both POSIX and Windows syntax.
pub fn validate_relative_path(value: &str) -> Result<(), PolicyError> {
    if value.is_empty() {
        return Err(PolicyError::EmptyPath);
    }
    if value.contains('\0') {
        return Err(PolicyError::NulByte);
    }
    if has_format_control(value) {
        return Err(PolicyError::FormatControl);
    }
    let path = Path::new(value);
    if path.is_absolute()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains(':')
    {
        return Err(PolicyError::AbsolutePath);
    }
    let mut depth = 0usize;
    for component in value.replace('\\', "/").split('/') {
        match component {
            "" | "." => {}
            ".." if depth == 0 => return Err(PolicyError::ParentTraversal),
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    Ok(())
}

/// Resolves a validated relative path and proves the result remains below root.
pub fn contained_path(root: impl AsRef<Path>, relative: &str) -> Result<PathBuf, PolicyError> {
    validate_relative_path(relative)?;
    let root = root
        .as_ref()
        .canonicalize()
        .map_err(|e| PolicyError::Io(e.to_string()))?;
    let mut current = root.clone();
    for component in relative.replace('\\', "/").split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        let next = current.join(component);
        if next.exists() {
            let resolved = next
                .canonicalize()
                .map_err(|e| PolicyError::Io(e.to_string()))?;
            if !resolved.starts_with(&root) {
                return Err(PolicyError::OutsideRoot);
            }
            current = resolved;
        } else {
            current.push(component);
        }
    }
    if !current.starts_with(&root) {
        return Err(PolicyError::OutsideRoot);
    }
    Ok(current)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveMemberKind {
    File,
    Directory,
    Symlink,
    Hardlink,
}

/// Archive member policy: traversal, links, absolute names and control characters are rejected.
pub fn validate_archive_member(name: &str, kind: ArchiveMemberKind) -> Result<(), PolicyError> {
    match kind {
        ArchiveMemberKind::Symlink => Err(PolicyError::SymlinkMember),
        ArchiveMemberKind::Hardlink => Err(PolicyError::HardlinkMember),
        _ => validate_relative_path(name),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCommandPolicy {
    allowed: BTreeSet<String>,
}
impl ProviderCommandPolicy {
    pub fn new<I, S>(commands: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            allowed: commands.into_iter().map(Into::into).collect(),
        }
    }
    pub fn is_allowed(&self, executable: &str) -> bool {
        self.allowed.contains(executable)
    }
    pub fn validate<'a, I>(
        &self,
        executable: &str,
        args: I,
    ) -> Result<ValidatedCommand, PolicyError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        if executable.is_empty() {
            return Err(PolicyError::EmptyCommand);
        }
        if !self.is_allowed(executable) {
            return Err(PolicyError::UnsupportedCommand);
        }
        let args: Vec<String> = args.into_iter().map(str::to_owned).collect();
        if args.iter().any(|arg| arg.contains('\0')) {
            return Err(PolicyError::InvalidArgument);
        }
        Ok(ValidatedCommand {
            executable: executable.to_owned(),
            args,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCommand {
    pub executable: String,
    pub args: Vec<String>,
}

/// Probes an allowlisted executable before a provider is started. A command
/// that is merely named in policy is not considered capable until it responds
/// successfully to `--version` or `--help`.
pub fn require_executable(
    policy: &ProviderCommandPolicy,
    executable: &str,
) -> Result<PathBuf, PolicyError> {
    policy.validate(executable, std::iter::empty::<&str>())?;
    let output = Command::new(executable)
        .arg("--version")
        .output()
        .or_else(|_| Command::new(executable).arg("--help").output())
        .map_err(|error| PolicyError::Io(format!("capability probe failed: {error}")))?;
    if !output.status.success() {
        return Err(PolicyError::UnsupportedCommand);
    }
    Ok(PathBuf::from(executable))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceBudget {
    pub cpu: CpuBudget,
    pub memory: MemoryBudget,
    pub wall_time: Duration,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuBudget {
    pub max_processes: u32,
    pub max_cpu_time: Duration,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryBudget {
    pub max_bytes: u64,
}
impl ResourceBudget {
    pub fn new(
        max_processes: u32,
        max_cpu_time: Duration,
        max_memory_bytes: u64,
        wall_time: Duration,
    ) -> Result<Self, PolicyError> {
        if max_processes == 0 {
            return Err(PolicyError::ZeroBudget("process"));
        }
        if max_cpu_time.is_zero() {
            return Err(PolicyError::ZeroBudget("CPU time"));
        }
        if max_memory_bytes == 0 {
            return Err(PolicyError::ZeroBudget("memory"));
        }
        if wall_time.is_zero() {
            return Err(PolicyError::ZeroBudget("wall-time"));
        }
        if max_cpu_time > wall_time {
            return Err(PolicyError::InvalidBudget("CPU time"));
        }
        Ok(Self {
            cpu: CpuBudget {
                max_processes,
                max_cpu_time,
            },
            memory: MemoryBudget {
                max_bytes: max_memory_bytes,
            },
            wall_time,
        })
    }
}

/// Creates a per-job directory with restrictive permissions where supported.
pub fn create_secure_temp_dir(
    parent: impl AsRef<Path>,
    job_id: &str,
) -> Result<PathBuf, PolicyError> {
    if job_id.is_empty() || job_id.chars().any(|c| matches!(c, '/' | '\\' | '\0')) {
        return Err(PolicyError::InvalidArgument);
    }
    if has_format_control(job_id) {
        return Err(PolicyError::FormatControl);
    }
    let parent = parent.as_ref();
    fs::create_dir_all(parent).map_err(|e| PolicyError::Io(e.to_string()))?;
    let path = parent.join(format!("omniform-{job_id}"));
    fs::create_dir(&path).map_err(|e| PolicyError::Io(e.to_string()))?;
    let metadata = fs::metadata(&path).map_err(|e| PolicyError::Io(e.to_string()))?;
    if !metadata.is_dir() {
        return Err(PolicyError::InsecureTempDirectory);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|e| PolicyError::Io(e.to_string()))?;
    }
    Ok(path)
}

/// Redacts common credential-bearing values without exposing the original value.
pub fn redact_secrets(input: &str) -> String {
    let keys = [
        "authorization",
        "proxy-authorization",
        "cookie",
        "set-cookie",
        "password",
        "passwd",
        "token",
        "api_key",
        "apikey",
        "secret",
    ];
    let mut output = String::with_capacity(input.len());
    for line in input.lines() {
        let lower = line.to_ascii_lowercase();
        if keys.iter().any(|key| {
            lower.trim_start().starts_with(&format!("{key}:"))
                || lower.trim_start().starts_with(&format!("{key}="))
        }) {
            let separator = if line.contains(':') { ':' } else { '=' };
            if let Some(index) = line.find(separator) {
                output.push_str(&line[..=index]);
                output.push_str(" [REDACTED]");
            } else {
                output.push_str("[REDACTED]");
            }
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    if !input.ends_with('\n') {
        output.pop();
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_cross_platform_traversal() {
        for path in ["../x", "..\\x", "/tmp/x", "C:\\x", "a/../../x"] {
            assert!(validate_relative_path(path).is_err(), "{path}");
        }
    }
    #[test]
    fn accepts_nested_relative_path() {
        assert!(validate_relative_path("nested/file.txt").is_ok());
    }
    #[test]
    fn containment_allows_new_leaf_but_rejects_symlink_escape() {
        let base = std::env::temp_dir().join(format!("omniform-security-{}", std::process::id()));
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(
            contained_path(&root, "new/nested.txt").unwrap(),
            root.canonicalize().unwrap().join("new").join("nested.txt")
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/tmp", root.join("escape")).unwrap();
            assert_eq!(
                contained_path(&root, "escape/file.txt"),
                Err(PolicyError::OutsideRoot)
            );
        }
        let _ = std::fs::remove_dir_all(base);
    }
    #[test]
    fn rejects_archive_links() {
        assert_eq!(
            validate_archive_member("x", ArchiveMemberKind::Symlink),
            Err(PolicyError::SymlinkMember)
        );
    }
    #[test]
    fn allowlist_preserves_arguments() {
        let policy = ProviderCommandPolicy::new(["ffmpeg"]);
        let command = policy
            .validate("ffmpeg", ["-i", "file with spaces"])
            .unwrap();
        assert_eq!(command.args[1], "file with spaces");
        assert!(policy.validate("sh", []).is_err());
    }
    #[test]
    fn executable_capability_probe_fails_closed_for_missing_binary() {
        let policy = ProviderCommandPolicy::new(["definitely-not-an-omniform-binary"]);
        assert!(require_executable(&policy, "definitely-not-an-omniform-binary").is_err());
    }
    #[test]
    fn validates_budgets() {
        assert!(
            ResourceBudget::new(1, Duration::from_secs(1), 1024, Duration::from_secs(2)).is_ok()
        );
        assert!(
            ResourceBudget::new(0, Duration::from_secs(1), 1024, Duration::from_secs(2)).is_err()
        );
    }
    #[test]
    fn redacts_secret_headers() {
        let value = redact_secrets("Authorization: Bearer abc\nnormal: value");
        assert!(!value.contains("abc"));
        assert!(value.contains("[REDACTED]"));
    }
}
