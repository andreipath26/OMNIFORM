//! macOS capability and host-detection adapter.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};
use super::integration::{IntegrationError, IntegrationOptions, IntegrationReport};
use std::path::{Path, PathBuf};
use std::process::Command;

const CAPABILITIES: &[CapabilityEntry] = &[
    CapabilityEntry {
        capability: Capability::FileManagerContextMenu,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::DragAndDrop,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::GlobalShortcut,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::Notifications,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::BackgroundService,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::SystemTray,
        status: CapabilityStatus::Available,
    },
];

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        platform: "macos",
        native_adapter: cfg!(target_os = "macos"),
        capabilities: CAPABILITIES,
        fallback_note: "Use the explicit macOS integration installer for a per-user Quick Action; diagnostics are non-mutating by default.",
    }
}

fn service_root(options: &IntegrationOptions) -> PathBuf {
    options
        .root
        .clone()
        .map(|root| root.join("Library/Services/OMNIFORM.workflow"))
        .unwrap_or_else(|| {
            PathBuf::from(
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_default(),
            )
            .join("Library/Services/OMNIFORM.workflow")
        })
}

fn write(path: &Path, content: &str) -> Result<(), IntegrationError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, content)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

pub fn install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    let root = service_root(options);
    let executable = options.executable.to_string_lossy();
    if root.exists() && !options.force {
        let marker = root.join("Contents/Resources/omniform-run.sh");
        let managed = std::fs::read_to_string(marker)
            .unwrap_or_default()
            .contains("X-OMNIFORM-Managed=true");
        if !managed {
            return Err(IntegrationError::UnsafePath(root));
        }
    }
    let info = root.join("Contents/Info.plist");
    let script = root.join("Contents/Resources/omniform-run.sh");
    let workflow = root.join("Contents/document.wflow");
    write(&info, "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.omniform.quick-action</string><key>CFBundleName</key><string>OMNIFORM Quick Action</string><key>CFBundlePackageType</key><string>WWRK</string><key>X-OMNIFORM-Managed</key><true/></dict></plist>")?;
    write(
        &script,
        &format!(
            "#!/bin/sh\n# X-OMNIFORM-Managed=true\nexec {} \"$@\"\n",
            shell_quote(&executable)
        ),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
    }
    write(&workflow, "<?xml version=\"1.0\" encoding=\"UTF-8\"?><workflow><key>X-OMNIFORM-Managed</key><true/><action>com.omniform.quick-action</action><script>Contents/Resources/omniform-run.sh</script></workflow>")?;
    if options.root.is_none() {
        let _ = Command::new("/System/Library/CoreServices/pbs")
            .arg("-update")
            .status();
        if let Some(lsregister) = ["/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"].first() {
            let _ = Command::new(lsregister).arg(&root).status();
        }
    }
    Ok(IntegrationReport {
        platform: "macos",
        supported: true,
        native: true,
        changed: vec![info, script, workflow],
    })
}

pub fn uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    let root = service_root(options);
    if root.exists() {
        let marker = root.join("Contents/Resources/omniform-run.sh");
        let managed = std::fs::read_to_string(&marker)
            .unwrap_or_default()
            .lines()
            .any(|line| line == "# X-OMNIFORM-Managed=true");
        if !managed && !options.force {
            return Err(IntegrationError::UnsafePath(root));
        }
        std::fs::remove_dir_all(&root)?;
    }
    if options.root.is_none() {
        let _ = Command::new("/System/Library/CoreServices/pbs")
            .arg("-update")
            .status();
    }
    Ok(IntegrationReport {
        platform: "macos",
        supported: true,
        native: true,
        changed: vec![root],
    })
}

pub fn notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    let escape = |value: &str| {
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
            .replace('\r', " ")
    };
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        escape(body),
        escape(title)
    );
    let status = Command::new("osascript")
        .args(["-e", &script])
        .status()
        .map_err(|error| IntegrationError::Native {
            operation: "osascript".into(),
            detail: error.to_string(),
        })?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| IntegrationError::Native {
            operation: "osascript".into(),
            detail: format!("exit status {status}"),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostDetection {
    pub is_macos: bool,
    pub architecture: &'static str,
    pub supported: bool,
}

pub const fn detect_host() -> HostDetection {
    HostDetection {
        is_macos: cfg!(target_os = "macos"),
        architecture: if cfg!(target_arch = "x86_64") {
            "x86_64"
        } else if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "unknown"
        },
        supported: cfg!(target_os = "macos")
            && (cfg!(target_arch = "x86_64") || cfg!(target_arch = "aarch64")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, IntegrationOptions) {
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-macos-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let executable = root.join("omniform");
        std::fs::write(&executable, b"test executable").unwrap();
        let mut options = IntegrationOptions::new(&executable);
        options.root = Some(root.join("profile"));
        (root, options)
    }

    #[test]
    fn simulated_install_round_trip_is_user_scoped() {
        let (root, options) = fixture();
        let installed = install(&options).unwrap();
        assert_eq!(installed.changed.len(), 3);
        assert!(installed.native);
        assert!(installed.changed.iter().all(|path| path.exists()));
        let removed = uninstall(&options).unwrap();
        assert_eq!(removed.changed.len(), 1);
        assert!(!removed.changed[0].exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn simulated_uninstall_refuses_unmanaged_bundle() {
        let (root, options) = fixture();
        let bundle = root.join("profile/Library/Services/OMNIFORM.workflow");
        let marker = bundle.join("Contents/Resources/omniform-run.sh");
        std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
        std::fs::write(&marker, "owned-by-someone-else\n").unwrap();
        let error = uninstall(&options).unwrap_err();
        assert!(matches!(error, IntegrationError::UnsafePath(path) if path == bundle));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "writes an isolated HOME Services bundle and refreshes Launch Services"]
    fn native_host_install_round_trip() {
        if std::env::var_os("OMNIFORM_NATIVE_INTEGRATION_TESTS").is_none() {
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-macos-native-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("omniform");
        std::fs::write(&exe, b"test executable").unwrap();
        std::env::set_var("HOME", &root);
        let options = IntegrationOptions::new(&exe);
        let installed = install(&options).unwrap();
        assert!(installed.native);
        assert!(installed.changed.iter().all(|path| path.exists()));
        let removed = uninstall(&options).unwrap();
        assert_eq!(removed.changed.len(), 1);
        assert!(!removed.changed[0].exists());
        std::env::remove_var("HOME");
        std::fs::remove_dir_all(root).unwrap();
    }
}
