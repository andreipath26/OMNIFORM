//! Platform-neutral capability types.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    FileManagerContextMenu,
    DragAndDrop,
    GlobalShortcut,
    Notifications,
    BackgroundService,
    SystemTray,
}

impl Capability {
    pub const ALL: [Self; 6] = [
        Self::FileManagerContextMenu,
        Self::DragAndDrop,
        Self::GlobalShortcut,
        Self::Notifications,
        Self::BackgroundService,
        Self::SystemTray,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::FileManagerContextMenu => "file_manager_context_menu",
            Self::DragAndDrop => "drag_and_drop",
            Self::GlobalShortcut => "global_shortcut",
            Self::Notifications => "notifications",
            Self::BackgroundService => "background_service",
            Self::SystemTray => "system_tray",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityStatus {
    /// The platform adapter has a real native implementation.
    Available,
    /// The operation is safe to request but is currently handled by a caller
    /// fallback (for example, opening a documented integration command).
    Fallback,
    /// The host cannot provide this capability.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityEntry {
    pub capability: Capability,
    pub status: CapabilityStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub platform: &'static str,
    pub native_adapter: bool,
    pub capabilities: &'static [CapabilityEntry],
    pub fallback_note: &'static str,
}

impl PlatformCapabilities {
    pub const fn status(&self, capability: Capability) -> CapabilityStatus {
        let mut index = 0;
        while index < self.capabilities.len() {
            let entry = self.capabilities[index];
            if entry.capability as u8 == capability as u8 {
                return entry.status;
            }
            index += 1;
        }
        CapabilityStatus::Unsupported
    }
}
