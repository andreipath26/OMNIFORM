//! macOS capability and host-detection adapter.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};

const CAPABILITIES: &[CapabilityEntry] = &[
    CapabilityEntry {
        capability: Capability::FileManagerContextMenu,
        status: CapabilityStatus::Fallback,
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
        status: CapabilityStatus::Fallback,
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
        platform: "macos",
        native_adapter: cfg!(target_os = "macos"),
        capabilities: CAPABILITIES,
        fallback_note: "Use the explicit macOS integration installer for a per-user Quick Action; diagnostics are non-mutating by default.",
    }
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
