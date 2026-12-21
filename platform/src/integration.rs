//! Compiled, per-user platform registration.
//!
//! The integration API is deliberately separate from the CLI and desktop UI.
//! It only creates files/registrations owned by the current user, records the
//! exact paths it changed, and refuses to overwrite an unmanaged file unless
//! `force` is explicitly set.  Platform modules provide the small native
//! surface that is available on each OS; unsupported operations are reported,
//! never silently claimed as installed.

use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationOptions {
    pub executable: PathBuf,
    /// Test/install root. `None` means the current user's normal directories.
    pub root: Option<PathBuf>,
    pub force: bool,
}

impl IntegrationOptions {
    pub fn new(executable: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
            root: None,
            force: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationReport {
    pub platform: &'static str,
    pub supported: bool,
    pub native: bool,
    pub changed: Vec<PathBuf>,
}

#[derive(Debug)]
pub enum IntegrationError {
    Unsupported(&'static str),
    InvalidExecutable(PathBuf),
    UnsafePath(PathBuf),
    Io(std::io::Error),
    Native { operation: String, detail: String },
}

impl fmt::Display for IntegrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(platform) => {
                write!(f, "native integration unsupported on {platform}")
            }
            Self::InvalidExecutable(path) => {
                write!(f, "executable does not exist: {}", path.display())
            }
            Self::UnsafePath(path) => {
                write!(f, "refusing unsafe integration path: {}", path.display())
            }
            Self::Io(error) => error.fmt(f),
            Self::Native { operation, detail } => write!(f, "{operation} failed: {detail}"),
        }
    }
}

impl std::error::Error for IntegrationError {}
impl From<std::io::Error> for IntegrationError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

pub fn install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    validate(options)?;
    platform_install(options)
}

pub fn uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    platform_uninstall(options)
}

/// Delivers a native user notification without involving a shell. The caller
/// can treat a missing desktop notification service as a normal error.
pub fn notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    platform_notify(title, body)
}

fn validate(options: &IntegrationOptions) -> Result<(), IntegrationError> {
    if options.executable.as_os_str().is_empty()
        || (!options.executable.exists() && options.root.is_none())
    {
        return Err(IntegrationError::InvalidExecutable(
            options.executable.clone(),
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn platform_install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::linux::install(options)
}
#[cfg(target_os = "linux")]
fn platform_uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::linux::uninstall(options)
}
#[cfg(target_os = "windows")]
fn platform_install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::windows::install(options)
}
#[cfg(target_os = "windows")]
fn platform_uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::windows::uninstall(options)
}
#[cfg(target_os = "macos")]
fn platform_install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::macos::install(options)
}
#[cfg(target_os = "macos")]
fn platform_uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    crate::macos::uninstall(options)
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn platform_install(_: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    Err(IntegrationError::Unsupported("this platform"))
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn platform_uninstall(_: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    Err(IntegrationError::Unsupported("this platform"))
}

#[cfg(target_os = "linux")]
fn platform_notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    crate::linux::notify(title, body)
}
#[cfg(target_os = "windows")]
fn platform_notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    crate::windows::notify(title, body)
}
#[cfg(target_os = "macos")]
fn platform_notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    crate::macos::notify(title, body)
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn platform_notify(_: &str, _: &str) -> Result<(), IntegrationError> {
    Err(IntegrationError::Unsupported("this platform"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_executable_is_rejected() {
        let error = install(&IntegrationOptions::new("")).unwrap_err();
        assert!(matches!(error, IntegrationError::InvalidExecutable(_)));
    }
}
