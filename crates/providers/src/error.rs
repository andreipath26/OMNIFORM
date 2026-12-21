use std::fmt;
use std::io;
use std::path::PathBuf;

/// Errors produced while discovering or invoking an external provider.
#[derive(Debug)]
pub enum ProviderError {
    /// The configured executable could not be started.
    Io { program: PathBuf, source: io::Error },
    /// The provider process returned a non-zero exit status.
    Failed {
        provider: &'static str,
        status: Option<i32>,
        stderr: String,
    },
    /// A capability discovery command returned an unusable result.
    Discovery {
        provider: &'static str,
        message: String,
    },
    /// An operation contains an unsafe or unusable file path.
    InvalidPath {
        provider: &'static str,
        path: PathBuf,
        message: &'static str,
    },
    /// The provider process was cancelled and terminated.
    Cancelled { program: PathBuf },
    /// The provider process exceeded its timeout and was terminated.
    TimedOut {
        program: PathBuf,
        timeout: std::time::Duration,
    },
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { program, source } => {
                write!(f, "could not run {}: {source}", program.display())
            }
            Self::Failed {
                provider,
                status,
                stderr,
            } => {
                write!(f, "{provider} failed (status {status:?})")?;
                if !stderr.trim().is_empty() {
                    write!(f, ": {}", stderr.trim())?;
                }
                Ok(())
            }
            Self::Discovery { provider, message } => {
                write!(f, "{provider} discovery failed: {message}")
            }
            Self::InvalidPath {
                provider,
                path,
                message,
            } => {
                write!(f, "{provider} invalid path {}: {message}", path.display())
            }
            Self::Cancelled { program } => {
                write!(f, "{} cancelled and terminated", program.display())
            }
            Self::TimedOut { program, timeout } => {
                write!(
                    f,
                    "{} timed out after {:.1}s",
                    program.display(),
                    timeout.as_secs_f64()
                )
            }
        }
    }
}

impl std::error::Error for ProviderError {}
