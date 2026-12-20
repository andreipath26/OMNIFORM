//! Shared platform-independent foundation.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(test)]
mod tests {
    #[test]
    fn version_is_present() {
        assert!(!super::VERSION.is_empty());
    }
}
