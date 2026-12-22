//! Plugin lifecycle, permission approvals, compatibility checks and WASM execution.
use crate::{Permission, PluginManifest, WorkflowError};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const HOST_API_VERSION: &str = "1";
#[derive(Debug, Clone)]
pub struct PluginStore {
    pub root: PathBuf,
}
impl PluginStore {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, WorkflowError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        Ok(Self { root })
    }
    pub fn install(
        &self,
        manifest: PluginManifest,
        source_manifest: &Path,
        approved: &BTreeSet<Permission>,
    ) -> Result<PathBuf, WorkflowError> {
        manifest.validate()?;
        if manifest.api_version != HOST_API_VERSION {
            return Err(WorkflowError::InvalidManifest(format!(
                "api_version {} is incompatible with host {}",
                manifest.api_version, HOST_API_VERSION
            )));
        }
        let missing: Vec<_> = manifest.permissions.difference(approved).collect();
        if !missing.is_empty() {
            return Err(WorkflowError::PermissionDenied {
                permission: (*missing[0]).clone(),
                operation: "plugin installation approval".into(),
            });
        }
        let src_dir = source_manifest
            .parent()
            .ok_or_else(|| WorkflowError::InvalidManifest("manifest has no parent".into()))?;
        let relative = Path::new(&manifest.entrypoint);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(WorkflowError::InvalidManifest(
                "entrypoint must stay inside the plugin package".into(),
            ));
        }
        let entry = src_dir.join(relative);
        if !entry.is_file() {
            return Err(WorkflowError::InvalidManifest(format!(
                "entrypoint not found: {}",
                entry.display()
            )));
        }
        let dest = self.root.join(&manifest.id);
        let staging = self
            .root
            .join(format!(".{}.staging-{}", manifest.id, std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        atomic(
            &staging.join("manifest.json"),
            manifest.to_json().as_bytes(),
        )?;
        let installed_entry = staging.join(relative);
        if let Some(parent) = installed_entry.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        }
        fs::copy(&entry, installed_entry)
            .map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        atomic(
            &staging.join("permissions.approved"),
            approved
                .iter()
                .map(|p| format!("{}\n", p))
                .collect::<String>()
                .as_bytes(),
        )?;
        let _ = fs::remove_dir_all(&dest);
        fs::rename(&staging, &dest).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        Ok(dest)
    }
    pub fn discover(&self) -> Result<Vec<PluginManifest>, WorkflowError> {
        let mut out = Vec::new();
        for e in
            fs::read_dir(&self.root).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?
        {
            let p = e
                .map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?
                .path()
                .join("manifest.json");
            if p.is_file() {
                out.push(PluginManifest::from_json(
                    &fs::read_to_string(p)
                        .map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?,
                )?)
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }
    pub fn remove(&self, id: &str) -> Result<bool, WorkflowError> {
        validate_plugin_id(id)?;
        let p = self.root.join(id);
        if !p.exists() {
            return Ok(false);
        };
        fs::remove_dir_all(p).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
        Ok(true)
    }

    pub fn installed(&self, id: &str) -> Result<Option<PluginManifest>, WorkflowError> {
        validate_plugin_id(id)?;
        let path = self.root.join(id).join("manifest.json");
        if !path.is_file() {
            return Ok(None);
        }
        Ok(Some(PluginManifest::from_json(
            &fs::read_to_string(path).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?,
        )?))
    }
}

fn validate_plugin_id(id: &str) -> Result<(), WorkflowError> {
    if id.is_empty() || id == "." || id == ".." || id.contains('/') || id.contains('\\') {
        return Err(WorkflowError::InvalidManifest(
            "plugin id must be a single safe path component".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct WasmRuntime {
    pub executable: PathBuf,
}
impl WasmRuntime {
    pub fn discover() -> Option<Self> {
        std::env::var_os("OMNIFORM_WASM_RUNTIME")
            .map(PathBuf::from)
            .or_else(|| which("wasmtime"))
            .filter(|p| p.is_file())
            .map(|executable| Self { executable })
    }
    pub fn capability(&self) -> bool {
        Command::new(&self.executable)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    pub fn execute(
        &self,
        wasm: &Path,
        args: &[String],
        timeout: Duration,
    ) -> Result<String, WorkflowError> {
        if !self.capability() {
            return Err(WorkflowError::InvalidManifest(
                "configured WASM runtime is unavailable".into(),
            ));
        }
        if !wasm.is_file() {
            return Err(WorkflowError::InvalidManifest(
                "WASM module not found".into(),
            ));
        }
        let mut c = Command::new(&self.executable);
        c.arg("run")
            .arg(wasm)
            .args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| WorkflowError::StepFailed {
            step: "wasm".into(),
            error: e.to_string(),
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM runtime did not provide stdout".into(),
            })?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM runtime did not provide stderr".into(),
            })?;
        let stdout_thread = std::thread::spawn(|| read_limited(stdout));
        let stderr_thread = std::thread::spawn(|| read_limited(stderr));
        let started = std::time::Instant::now();
        let mut timed_out = false;
        while child
            .try_wait()
            .map_err(|e| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: e.to_string(),
            })?
            .is_none()
        {
            if started.elapsed() >= timeout {
                let _ = child.kill();
                timed_out = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let status = child.wait().map_err(|e| WorkflowError::StepFailed {
            step: "wasm".into(),
            error: e.to_string(),
        })?;
        let stdout = stdout_thread
            .join()
            .map_err(|_| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM stdout reader panicked".into(),
            })?
            .map_err(|e| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: e.to_string(),
            })?;
        let stderr = stderr_thread
            .join()
            .map_err(|_| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM stderr reader panicked".into(),
            })?
            .map_err(|e| WorkflowError::StepFailed {
                step: "wasm".into(),
                error: e.to_string(),
            })?;
        if timed_out {
            return Err(WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM execution timed out".into(),
            });
        }
        if stdout.1 || stderr.1 {
            return Err(WorkflowError::StepFailed {
                step: "wasm".into(),
                error: "WASM output exceeded the safety limit".into(),
            });
        }
        if !status.success() {
            return Err(WorkflowError::StepFailed {
                step: "wasm".into(),
                error: String::from_utf8_lossy(&stderr.0).into(),
            });
        }
        Ok(String::from_utf8_lossy(&stdout.0).into())
    }

    pub fn execute_plugin(
        &self,
        store: &PluginStore,
        manifest: &PluginManifest,
        args: &[String],
        timeout: Duration,
    ) -> Result<String, WorkflowError> {
        manifest.validate()?;
        manifest.authorize(Permission::ExecuteProcesses, "WASM plugin execution")?;
        let relative = Path::new(&manifest.entrypoint);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(WorkflowError::InvalidManifest(
                "entrypoint must stay inside the plugin package".into(),
            ));
        }
        let module = store.root.join(&manifest.id).join(relative);
        self.execute(&module, args, timeout)
    }
}
const MAX_WASM_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

fn read_limited(mut reader: impl std::io::Read) -> std::io::Result<(Vec<u8>, bool)> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut exceeded = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        if data.len() < MAX_WASM_OUTPUT_BYTES {
            let keep = count.min(MAX_WASM_OUTPUT_BYTES - data.len());
            data.extend_from_slice(&buffer[..keep]);
            if keep != count {
                exceeded = true;
            }
        } else {
            exceeded = true;
        }
    }
    Ok((data, exceeded))
}
fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|x| x.join(name))
            .find(|x| x.is_file())
    })
}
fn atomic(path: &Path, data: &[u8]) -> Result<(), WorkflowError> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, data).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))?;
    fs::rename(tmp, path).map_err(|e| WorkflowError::InvalidManifest(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("omniform-plugin-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn install_creates_nested_entrypoint_and_remove_rejects_path_escape() {
        let root = temp_dir("nested");
        let source = root.join("source");
        let installed = root.join("installed");
        fs::create_dir_all(source.join("bin")).unwrap();
        fs::write(source.join("bin/run.wasm"), b"not-a-real-wasm").unwrap();
        let manifest_path = source.join("manifest.json");
        let manifest = PluginManifest {
            id: "nested.plugin".into(),
            name: "Nested".into(),
            version: "1".into(),
            api_version: HOST_API_VERSION.into(),
            entrypoint: "bin/run.wasm".into(),
            permissions: BTreeSet::new(),
        };
        fs::write(&manifest_path, manifest.to_json()).unwrap();
        let store = PluginStore::new(&installed).unwrap();
        let destination = store
            .install(manifest, &manifest_path, &BTreeSet::new())
            .unwrap();
        assert!(destination.join("bin/run.wasm").is_file());
        assert!(matches!(
            store.remove("../outside"),
            Err(WorkflowError::InvalidManifest(_))
        ));
        let _ = fs::remove_dir_all(root);
    }
}
