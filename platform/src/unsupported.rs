//! Conservative fallback for platforms outside the P04 target set.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};

const CAPABILITIES: &[CapabilityEntry] = &[
    CapabilityEntry {
        capability: Capability::FileManagerContextMenu,
        status: CapabilityStatus::Unsupported,
    },
    CapabilityEntry {
        capability: Capability::DragAndDrop,
        status: CapabilityStatus::Unsupported,
    },
    CapabilityEntry {
        capability: Capability::GlobalShortcut,
        status: CapabilityStatus::Unsupported,
    },
    CapabilityEntry {
        capability: Capability::Notifications,
        status: CapabilityStatus::Unsupported,
    },
    CapabilityEntry {
        capability: Capability::BackgroundService,
        status: CapabilityStatus::Unsupported,
    },
    CapabilityEntry {
        capability: Capability::SystemTray,
        status: CapabilityStatus::Unsupported,
    },
];

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        platform: "unsupported",
        native_adapter: false,
        capabilities: CAPABILITIES,
        fallback_note: "No native adapter is available for this host; use the portable CLI or desktop fallback.",
    }
}
