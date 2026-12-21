use crate::{ProcessOutput, ProviderError};

/// A capability exposed by a provider adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability {
    pub id: &'static str,
    pub description: &'static str,
}

/// Stable identity and metadata for an external provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderDescriptor {
    pub id: &'static str,
    pub display_name: &'static str,
    pub executable: &'static str,
    pub capabilities: &'static [Capability],
}

/// The result of probing a provider executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderStatus {
    pub descriptor: ProviderDescriptor,
    pub available: bool,
    pub version: Option<String>,
    pub detail: String,
}

/// Arguments for one provider invocation.
///
/// Values are passed directly to the process. They are never joined into a
/// shell command line or interpreted by a shell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Invocation {
    pub args: Vec<String>,
}

impl Invocation {
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            args: args.into_iter().map(Into::into).collect(),
        }
    }
}

/// Common contract implemented by all external processing providers.
pub trait Provider {
    fn descriptor(&self) -> ProviderDescriptor;
    fn discover(&self) -> ProviderStatus;
    fn execute(&self, invocation: &Invocation) -> Result<ProcessOutput, ProviderError>;
}
