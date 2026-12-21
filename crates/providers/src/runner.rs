use crate::ProviderError;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A shell-free process specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

impl CommandSpec {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Process execution seam. Production uses [`SystemCommandRunner`]; tests can
/// provide a deterministic fake without spawning a process.
pub trait CommandRunner {
    fn run(&self, spec: &CommandSpec) -> Result<ProcessOutput, ProviderError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, spec: &CommandSpec) -> Result<ProcessOutput, ProviderError> {
        let output = Command::new(&spec.program)
            .args(&spec.args)
            .stdin(Stdio::null())
            .output()
            .map_err(|source| ProviderError::Io {
                program: spec.program.clone(),
                source,
            })?;

        Ok(ProcessOutput {
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

impl SystemCommandRunner {
    /// Execute a command with cooperative cancellation and timeout enforcement,
    /// terminating and reaping the child process if cancelled or timed out.
    pub fn run_cancellable(
        &self,
        spec: &CommandSpec,
        cancel: &std::sync::atomic::AtomicBool,
        timeout: std::time::Duration,
    ) -> Result<ProcessOutput, ProviderError> {
        use std::io::Read;
        use std::sync::atomic::Ordering;

        let mut child = Command::new(&spec.program)
            .args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| ProviderError::Io {
                program: spec.program.clone(),
                source,
            })?;

        let started = std::time::Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ProviderError::Cancelled {
                    program: spec.program.clone(),
                });
            }
            if started.elapsed() >= timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ProviderError::TimedOut {
                    program: spec.program.clone(),
                    timeout,
                });
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut stdout = String::new();
                    let mut stderr = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        let _ = out.read_to_string(&mut stdout);
                    }
                    if let Some(mut err) = child.stderr.take() {
                        let _ = err.read_to_string(&mut stderr);
                    }
                    return Ok(ProcessOutput {
                        status: status.code(),
                        stdout,
                        stderr,
                    });
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(15)),
                Err(source) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ProviderError::Io {
                        program: spec.program.clone(),
                        source,
                    });
                }
            }
        }
    }
}

pub(crate) fn build_spec(program: &Path, args: &[String]) -> CommandSpec {
    CommandSpec {
        program: program.to_path_buf(),
        args: args.iter().map(OsStr::new).map(OsString::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[cfg(unix)]
    #[test]
    fn cancellable_runner_kills_process_and_enforces_timeout() {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            flag.store(true, Ordering::Relaxed);
        });
        let spec = CommandSpec::new("sleep").arg("5");
        let err = SystemCommandRunner
            .run_cancellable(&spec, &cancel, Duration::from_secs(5))
            .unwrap_err();
        assert!(matches!(err, ProviderError::Cancelled { .. }));

        let never_cancel = AtomicBool::new(false);
        let err = SystemCommandRunner
            .run_cancellable(&spec, &never_cancel, Duration::from_millis(40))
            .unwrap_err();
        assert!(matches!(err, ProviderError::TimedOut { .. }));
    }
}
