//! Read-only Linux desktop capability detection.
//!
//! This module deliberately does not install extensions or start services.
//! Installation is owned by `integrations/linux/omniform-linux-integration.sh`
//! and requires its explicit `--install` mode.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};
use std::env;
use std::path::Path;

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
}
