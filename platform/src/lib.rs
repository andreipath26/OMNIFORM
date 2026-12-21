//! OMNIFORM platform integration boundary.
//!
//! This crate is intentionally dependency-free.  It describes capabilities and
//! safe fallback behavior without taking ownership of the processing engine,
//! CLI, or desktop UI. Native integrations and their portable fallback scripts
//! share the same lifecycle contract.

pub mod capabilities;
pub mod integration;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub mod unsupported;

pub use capabilities::{Capability, CapabilityStatus, PlatformCapabilities};
pub use integration::{IntegrationError, IntegrationOptions, IntegrationReport};

/// Returns the capability report for the current host.
pub fn current_capabilities() -> PlatformCapabilities {
    #[cfg(target_os = "linux")]
    {
        linux::capabilities()
    }
    #[cfg(target_os = "macos")]
    {
        macos::capabilities()
    }
    #[cfg(target_os = "windows")]
    {
        windows::capabilities()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        unsupported::capabilities()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_report_is_non_empty_and_self_consistent() {
        let report = current_capabilities();
        assert!(!report.platform.is_empty());
        assert!(report
            .capabilities
            .iter()
            .all(|cap| !cap.capability.name().is_empty()));
    }
}
