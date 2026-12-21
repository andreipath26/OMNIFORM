//! Linux capability adapter.
//!
//! Native GNOME/KDE/X11/Wayland hooks are deliberately not linked here yet.
//! The fallback is to expose the capability as `Fallback`; integrations may
//! invoke the scripts in `integrations/linux/` or use the dashboard/CLI layer.

use super::capabilities::{Capability, CapabilityEntry, CapabilityStatus, PlatformCapabilities};

const CAPABILITIES: &[CapabilityEntry] = &[
    CapabilityEntry { capability: Capability::FileManagerContextMenu, status: CapabilityStatus::Fallback },
    CapabilityEntry { capability: Capability::DragAndDrop, status: CapabilityStatus::Fallback },
    CapabilityEntry { capability: Capability::GlobalShortcut, status: CapabilityStatus::Fallback },
    CapabilityEntry { capability: Capability::Notifications, status: CapabilityStatus::Fallback },
    CapabilityEntry { capability: Capability::BackgroundService, status: CapabilityStatus::Fallback },
    CapabilityEntry { capability: Capability::SystemTray, status: CapabilityStatus::Fallback },
];

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        platform: "linux",
        native_adapter: false,
        capabilities: CAPABILITIES,
        fallback_note: "Linux native hooks are not linked yet; use integrations/linux scripts or caller-provided fallbacks.",
    }
}
