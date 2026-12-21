//! macOS capability adapter.
//!
//! Finder Quick Actions, Launch Services and menu-bar APIs are intentionally
//! not linked yet.  The fallback is documented and keeps the core build free
//! of platform frameworks; see `integrations/macos/README.md`.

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
        platform: "macos",
        native_adapter: false,
        capabilities: CAPABILITIES,
        fallback_note: "macOS native hooks are not linked yet; use integrations/macos scripts or caller-provided fallbacks.",
    }
}
