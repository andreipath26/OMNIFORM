//! Linux desktop capability detection and managed per-user registrations.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};
use super::integration::{IntegrationError, IntegrationOptions, IntegrationReport};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopEnvironment {
    Gnome,
    Kde,
    Other,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayProtocol {
    Wayland,
    X11,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxEnvironment {
    pub desktop: DesktopEnvironment,
    pub protocol: DisplayProtocol,
    pub dbus_session: bool,
    pub nautilus: bool,
    pub dolphin: bool,
    pub xdg_config_home: String,
}

impl LinuxEnvironment {
    /// Detects the current session without writing files or invoking a shell.
    pub fn detect() -> Self {
        let desktop = detect_desktop();
        let protocol = detect_protocol();
        Self {
            desktop,
            protocol,
            dbus_session: env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some(),
            nautilus: executable_available("nautilus"),
            dolphin: executable_available("dolphin"),
            xdg_config_home: env::var_os("XDG_CONFIG_HOME")
                .map(|value| value.to_string_lossy().into_owned())
                .or_else(|| {
                    env::var_os("HOME").map(|home| format!("{}/.config", home.to_string_lossy()))
                })
                .unwrap_or_default(),
        }
    }

    pub const fn desktop_name(&self) -> &'static str {
        match self.desktop {
            DesktopEnvironment::Gnome => "gnome",
            DesktopEnvironment::Kde => "kde",
            DesktopEnvironment::Other => "other",
            DesktopEnvironment::Unknown => "unknown",
        }
    }

    pub const fn protocol_name(&self) -> &'static str {
        match self.protocol {
            DisplayProtocol::Wayland => "wayland",
            DisplayProtocol::X11 => "x11",
            DisplayProtocol::Unknown => "unknown",
        }
    }
}

fn detect_desktop() -> DesktopEnvironment {
    let values = [
        env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        env::var("XDG_SESSION_DESKTOP").unwrap_or_default(),
        env::var("DESKTOP_SESSION").unwrap_or_default(),
    ];
    let joined = values.join(":").to_ascii_lowercase();
    if joined.split(':').any(|value| value.contains("gnome"))
        || env::var_os("GNOME_DESKTOP_SESSION_ID").is_some()
    {
        DesktopEnvironment::Gnome
    } else if joined.split(':').any(|value| value.contains("kde"))
        || joined.split(':').any(|value| value.contains("plasma"))
        || env::var_os("KDE_FULL_SESSION").is_some()
        || env::var_os("KDE_SESSION_VERSION").is_some()
    {
        DesktopEnvironment::Kde
    } else if joined.trim_matches(':').is_empty() {
        DesktopEnvironment::Unknown
    } else {
        DesktopEnvironment::Other
    }
}

fn detect_protocol() -> DisplayProtocol {
    match env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "wayland" => DisplayProtocol::Wayland,
        "x11" => DisplayProtocol::X11,
        _ if env::var_os("WAYLAND_DISPLAY").is_some() => DisplayProtocol::Wayland,
        _ if env::var_os("DISPLAY").is_some() => DisplayProtocol::X11,
        _ => DisplayProtocol::Unknown,
    }
}

fn executable_available(name: &str) -> bool {
    env::var_os("PATH")
        .into_iter()
        .flat_map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .map(|directory| directory.join(name))
        .any(|candidate| candidate.is_file())
}

pub fn registration_root(config_home: &Path) -> &Path {
    config_home
}

fn write_managed(
    path: &Path,
    content: &str,
    executable: bool,
    force: bool,
) -> Result<(), IntegrationError> {
    if path.exists() && !force {
        let existing = fs::read_to_string(path).unwrap_or_default();
        if !existing.contains("X-OMNIFORM-Managed=true") {
            return Err(IntegrationError::UnsafePath(path.to_path_buf()));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temporary, content)?;
    if executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))?;
    } else {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o644))?;
    }
    fs::rename(temporary, path)?;
    Ok(())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn desktop_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn roots(options: &IntegrationOptions) -> (PathBuf, PathBuf) {
    if let Some(root) = &options.root {
        return (root.join("config"), root.join("data"));
    }
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from(".local/share"));
    (config, data)
}

pub fn install(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    let (config, data) = roots(options);
    let exe = options.executable.to_string_lossy();
    let shell_exe = shell_quote(&exe);
    let desktop_exe = desktop_quote(&exe);
    let files = vec![
        (data.join("nautilus/scripts/omniform"), format!("#!/bin/sh\n# X-OMNIFORM-Managed=true\nexec {} \"$@\"\n", shell_exe), true),
        (data.join("kservices5/omniform.desktop"), format!("[Desktop Entry]\nType=Service\nX-OMNIFORM-Managed=true\nName=Process with OMNIFORM\nServiceTypes=KonqPopupMenu/Plugin\nMimeType=all/all;\nActions=omniform;\n\n[Desktop Action omniform]\nName=Process with OMNIFORM\nExec={} %F\n", desktop_exe), false),
        (data.join("kservices6/omniform.desktop"), format!("[Desktop Entry]\nType=Service\nX-OMNIFORM-Managed=true\nName=Process with OMNIFORM\nServiceTypes=KonqPopupMenu/Plugin\nMimeType=all/all;\nActions=omniform;\n\n[Desktop Action omniform]\nName=Process with OMNIFORM\nExec={} %F\n", desktop_exe), false),
        (config.join("Thunar/uca.xml"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- X-OMNIFORM-Managed=true -->\n<actions><action><icon>system-run</icon><name>Process with OMNIFORM</name><command>{} %F</command><patterns>*</patterns><directories/></action></actions>\n", desktop_exe), false),
        (config.join("autostart/omniform-background.desktop"), format!("[Desktop Entry]\nType=Application\nX-OMNIFORM-Managed=true\nName=OMNIFORM background service\nExec={} --background\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n", desktop_exe), false),
    ];
    let mut changed = Vec::new();
    for (path, content, executable) in files {
        write_managed(&path, &content, executable, options.force)?;
        changed.push(path);
    }
    Ok(IntegrationReport {
        platform: "linux",
        supported: true,
        native: true,
        changed,
    })
}

pub fn uninstall(options: &IntegrationOptions) -> Result<IntegrationReport, IntegrationError> {
    let (config, data) = roots(options);
    let paths = [
        data.join("nautilus/scripts/omniform"),
        data.join("kservices5/omniform.desktop"),
        data.join("kservices6/omniform.desktop"),
        config.join("Thunar/uca.xml"),
        config.join("autostart/omniform-background.desktop"),
    ];
    let mut changed = Vec::new();
    for path in paths {
        if path.exists() {
            let content = fs::read_to_string(&path).unwrap_or_default();
            if !content.contains("X-OMNIFORM-Managed=true") && !options.force {
                return Err(IntegrationError::UnsafePath(path));
            }
            fs::remove_file(&path)?;
            changed.push(path);
        }
    }
    Ok(IntegrationReport {
        platform: "linux",
        supported: true,
        native: true,
        changed,
    })
}

pub fn notify(title: &str, body: &str) -> Result<(), IntegrationError> {
    let status = Command::new("notify-send")
        .arg(title)
        .arg(body)
        .status()
        .map_err(|error| IntegrationError::Native {
            operation: "notify-send".into(),
            detail: error.to_string(),
        })?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| IntegrationError::Native {
            operation: "notify-send".into(),
            detail: format!("exit status {status}"),
        })
}

pub fn capabilities() -> PlatformCapabilities {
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
            status: CapabilityStatus::Available,
        },
        CapabilityEntry {
            capability: Capability::SystemTray,
            status: CapabilityStatus::Fallback,
        },
    ];
    PlatformCapabilities {
        platform: "linux",
        native_adapter: true,
        capabilities: CAPABILITIES,
        fallback_note: "Linux desktop and display-session detection is available; registration is read-only unless --install is explicitly requested.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_report_is_native_and_complete() {
        let report = capabilities();
        assert!(report.native_adapter);
        assert_eq!(report.capabilities.len(), Capability::ALL.len());
    }

    #[test]
    fn registration_root_is_the_supplied_path() {
        let path = Path::new("/tmp/omniform-config");
        assert_eq!(registration_root(path), path);
    }

    #[test]
    fn compiled_install_and_uninstall_are_atomic_and_user_scoped() {
        let root = std::env::temp_dir().join(format!("omniform-platform-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe = root.join("omniform");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&exe, b"binary").unwrap();
        let mut options = IntegrationOptions::new(&exe);
        options.root = Some(root.join("home"));
        let report = super::install(&options).unwrap();
        assert_eq!(report.changed.len(), 5);
        assert!(report.changed.iter().all(|path| path.exists()));
        let removed = super::uninstall(&options).unwrap();
        assert_eq!(removed.changed.len(), 5);
        assert!(removed.changed.iter().all(|path| !path.exists()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uninstall_refuses_an_unmanaged_registration() {
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-linux-unmanaged-{}",
            std::process::id()
        ));
        let exe = root.join("omniform");
        std::fs::create_dir_all(root.join("home/data/nautilus/scripts")).unwrap();
        std::fs::write(&exe, b"binary").unwrap();
        let mut options = IntegrationOptions::new(&exe);
        options.root = Some(root.join("home"));
        let path = root.join("home/data/nautilus/scripts/omniform");
        std::fs::write(&path, b"#!/bin/sh\n# user content\n").unwrap();
        let error = super::uninstall(&options).unwrap_err();
        assert!(matches!(error, IntegrationError::UnsafePath(found) if found == path));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "writes an isolated XDG profile and exercises the host registration path"]
    fn native_host_install_round_trip() {
        if std::env::var_os("OMNIFORM_NATIVE_INTEGRATION_TESTS").is_none() {
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "omniform-platform-linux-native-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("omniform");
        std::fs::write(&exe, b"binary").unwrap();
        std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
        std::env::set_var("XDG_DATA_HOME", root.join("data"));
        let options = IntegrationOptions::new(&exe);
        let installed = super::install(&options).unwrap();
        assert!(installed.native);
        assert_eq!(installed.changed.len(), 5);
        let removed = super::uninstall(&options).unwrap();
        assert_eq!(removed.changed.len(), 5);
        std::env::remove_var("XDG_CONFIG_HOME");
        std::env::remove_var("XDG_DATA_HOME");
        std::fs::remove_dir_all(root).unwrap();
    }
}
