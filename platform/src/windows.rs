//! Windows capability adapter.
//!
//! Explorer, Shell notification and Windows shortcut APIs are intentionally
//! not linked yet.  Every operation reports a safe fallback until a native
//! adapter is added; see `integrations/windows/README.md`.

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
        platform: "windows",
        native_adapter: false,
        capabilities: CAPABILITIES,
        fallback_note: "Windows native hooks are not linked yet; use integrations/windows scripts or caller-provided fallbacks.",
    }
}
