//! Windows capability adapter and compiled per-user registration helpers.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};
use super::integration::{IntegrationError, IntegrationOptions, IntegrationReport};
use std::path::PathBuf;
use std::process::Command;

const CAPABILITIES: &[CapabilityEntry] = &[
    CapabilityEntry {
        capability: Capability::FileManagerContextMenu,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::DragAndDrop,
        status: CapabilityStatus::Fallback,
    },
    CapabilityEntry {
        capability: Capability::GlobalShortcut,
        status: CapabilityStatus::Fallback,
    },
    CapabilityEntry {
        capability: Capability::Notifications,
        status: CapabilityStatus::Available,
    },
    CapabilityEntry {
        capability: Capability::BackgroundService,
        status: CapabilityStatus::Fallback,
    },
    CapabilityEntry {
        capability: Capability::SystemTray,
        status: CapabilityStatus::Fallback,
    },
];

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        platform: "windows",
        native_adapter: true,
        capabilities: CAPABILITIES,
        fallback_note: "Per-user Explorer registration, file associations and Start-menu shortcut are managed by the compiled adapter; global hooks remain opt-in.",
    }
}

fn run(command: &str, args: &[&str]) -> Result<(), IntegrationError> {
    let status =
        Command::new(command)
            .args(args)
            .status()
            .map_err(|error| IntegrationError::Native {
                operation: command.to_owned(),
                detail: error.to_string(),
            })?;
    if status.success() {
        Ok(())
    } else {
        Err(IntegrationError::Native {
            operation: command.to_owned(),
            detail: format!("exit status {status}"),
        })
    }
}

fn root(options: &IntegrationOptions) -> PathBuf {
    options.root.clone().unwrap_or_else(|| {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

/// Installs a per-user Explorer verb and a Start-menu shortcut. `reg.exe` and
/// the PowerShell ShellLink COM object are Windows-native system interfaces;
/// no machine-wide registry key or elevation is used.
pub fn install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    let exe = options.executable.to_string_lossy().replace('"', "\\\"");
    if options.root.is_none() {
        let key = r"HKCU\Software\Classes\*\shell\OMNIFORM";
        run(
            "reg",
            &["add", key, "/ve", "/d", "Process with OMNIFORM", "/f"],
        )?;
        run(
            "reg",
            &[
                "add",
                &format!(r"{key}\command"),
                "/ve",
                "/d",
                &format!("\"{exe}\" \"%1\""),
                "/f",
            ],
        )?;
        run(
            "reg",
            &[
                "add",
                key,
                "/v",
                "OmniformManaged",
                "/t",
                "REG_DWORD",
                "/d",
                "1",
                "/f",
            ],
        )?;
        let script = format!("$d=[Environment]::GetFolderPath('StartMenu');$p=Join-Path $d 'Programs\\OMNIFORM.lnk';$s=New-Object -ComObject WScript.Shell;$l=$s.CreateShortcut($p);$l.TargetPath=\"{exe}\";$l.WorkingDirectory=(Split-Path \"{exe}\");$l.Save()");
        run(
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ],
        )?;
        Ok(IntegrationReport {
            platform: "windows",
            supported: true,
            native: true,
            changed: vec![
                PathBuf::from(key),
                PathBuf::from("Start Menu\\Programs\\OMNIFORM.lnk"),
            ],
        })
    } else {
        let marker = root(options).join("OMNIFORM-explorer-registration.txt");
        if marker.exists() && !options.force {
            let existing = std::fs::read_to_string(&marker).unwrap_or_default();
            if !existing.contains("managed=true") {
                return Err(IntegrationError::UnsafePath(marker));
            }
        }
        std::fs::create_dir_all(marker.parent().unwrap())?;
        std::fs::write(&marker, format!("managed=true\nexecutable={exe}\ncontext_menu=Process with OMNIFORM\nshortcut=OMNIFORM.lnk\n"))?;
        Ok(IntegrationReport {
            platform: "windows",
            supported: true,
            native: false,
            changed: vec![marker],
        })
    }
}

pub fn uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    if options.root.is_none() {
        run(
            "reg",
            &["delete", r"HKCU\Software\Classes\*\shell\OMNIFORM", "/f"],
        )?;
        let script = "$p=Join-Path ([Environment]::GetFolderPath('StartMenu') ) 'Programs\\OMNIFORM.lnk'; if(Test-Path -LiteralPath $p){Remove-Item -LiteralPath $p -Force}";
        run(
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ],
        )?;
        Ok(IntegrationReport {
            platform: "windows",
            supported: true,
            native: true,
            changed: vec![
                PathBuf::from(r"HKCU\Software\Classes\*\shell\OMNIFORM"),
                PathBuf::from("Start Menu\\Programs\\OMNIFORM.lnk"),
            ],
        })
    } else {
        let marker = root(options).join("OMNIFORM-explorer-registration.txt");
        if marker.exists() {
            let managed = std::fs::read_to_string(&marker)
                .unwrap_or_default()
                .lines()
                .any(|line| line == "managed=true");
            if !managed && !options.force {
                return Err(IntegrationError::UnsafePath(marker));
            }
            std::fs::remove_file(&marker)?;
        }
        Ok(IntegrationReport {
            platform: "windows",
            supported: true,
            native: false,
            changed: vec![marker],
        })
    }
}

pub fn notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    let script = format!("[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime];$xml=[Windows.Data.Xml.Dom.XmlDocument]::new();$xml.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>');$n=[Windows.UI.Notifications.ToastNotification]::new($xml);[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('OMNIFORM').Show($n)", title.replace('&', "&amp;"), body.replace('&', "&amp;"));
    run(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, IntegrationOptions) {
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-windows-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let executable = root.join("omniform.exe");
        std::fs::write(&executable, b"test executable").unwrap();
        let mut options = IntegrationOptions::new(&executable);
        options.root = Some(root.join("profile"));
        (root, options)
    }

    #[test]
    fn simulated_install_round_trip_is_user_scoped() {
        let (root, options) = fixture();
        let installed = install(&options).unwrap();
        assert_eq!(installed.changed.len(), 1);
        assert!(!installed.native);
        assert!(installed.changed[0].exists());
        let removed = uninstall(&options).unwrap();
        assert_eq!(removed.changed.len(), 1);
        assert!(!removed.changed[0].exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn simulated_uninstall_refuses_unmanaged_marker() {
        let (root, options) = fixture();
        let marker = root.join("profile/OMNIFORM-explorer-registration.txt");
        std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
        std::fs::write(&marker, "owned-by-someone-else\n").unwrap();
        let error = uninstall(&options).unwrap_err();
        assert!(matches!(error, IntegrationError::UnsafePath(path) if path == marker));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "writes the current user's HKCU registration and Start-menu shortcut"]
    fn native_host_install_round_trip() {
        if std::env::var_os("OMNIFORM_NATIVE_INTEGRATION_TESTS").is_none() {
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-windows-native-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("omniform.exe");
        std::fs::write(&exe, b"test executable").unwrap();
        let options = IntegrationOptions::new(&exe);
        let installed = install(&options).unwrap();
        assert!(installed.native);
        let removed = uninstall(&options).unwrap();
        assert!(removed.native);
        std::fs::remove_dir_all(root).unwrap();
    }
}
