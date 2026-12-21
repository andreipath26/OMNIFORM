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
    Discovery { provider: &'static str, message: String },
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { program, source } => write!(f, "could not run {}: {source}", program.display()),
            Self::Failed { provider, status, stderr } => {
                write!(f, "{provider} failed (status {status:?})")?;
                if !stderr.trim().is_empty() {
                    write!(f, ": {}", stderr.trim())?;
                }
                Ok(())
            }
            Self::Discovery { provider, message } => write!(f, "{provider} discovery failed: {message}"),
        }
    }
}

impl std::error::Error for ProviderError {}
