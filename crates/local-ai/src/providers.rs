//! User-owned remote AI provider configuration, native credential store,
//! secret redaction, and explicit network/data consent management.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiCompatibility {
    OpenAiCompatible,
    OpenRouter,
    Anthropic,
    GoogleGemini,
    Ollama,
    LmStudio,
    Custom,
}

impl ApiCompatibility {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAiCompatible => "openai-compatible",
            Self::OpenRouter => "openrouter",
            Self::Anthropic => "anthropic",
            Self::GoogleGemini => "google-gemini",
            Self::Ollama => "ollama",
            Self::LmStudio => "lm-studio",
            Self::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "openai-compatible" | "openai" => Some(Self::OpenAiCompatible),
            "openrouter" => Some(Self::OpenRouter),
            "anthropic" => Some(Self::Anthropic),
            "google-gemini" | "gemini" => Some(Self::GoogleGemini),
            "ollama" => Some(Self::Ollama),
            "lm-studio" | "lmstudio" => Some(Self::LmStudio),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locality {
    Local,
    Remote,
}

impl Locality {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteProviderConfig {
    pub provider_id: String,
    pub display_name: String,
    pub endpoint: String,
    pub model_id: String,
    pub api_type: ApiCompatibility,
    pub credential_ref: String,
    pub locality: Locality,
    pub enabled: bool,
    pub network_permitted: bool,
    pub max_requests_per_min: Option<u32>,
}

impl RemoteProviderConfig {
    pub fn credential_ref_for(api_type: ApiCompatibility, provider_id: &str) -> String {
        format!("omniform/provider/{}/{}", api_type.as_str(), provider_id)
    }

    pub fn validate(&self) -> Result<(), ProviderConfigError> {
        if self.provider_id.trim().is_empty()
            || !self
                .provider_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(ProviderConfigError::InvalidConfig(
                "provider_id must be non-empty alphanumeric, '-' or '_'".into(),
            ));
        }
        if self.endpoint.trim().is_empty()
            || (!self.endpoint.starts_with("https://") && !self.endpoint.starts_with("http://"))
        {
            return Err(ProviderConfigError::InvalidConfig(
                "endpoint must start with https:// or http://".into(),
            ));
        }
        if self.model_id.trim().is_empty() {
            return Err(ProviderConfigError::InvalidConfig(
                "model_id must not be empty".into(),
            ));
        }
        if self.credential_ref.contains("sk-") || self.credential_ref.contains("AIza") {
            return Err(ProviderConfigError::SecretInConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderConfigError {
    InvalidConfig(String),
    SecretInConfig,
    NotFound(String),
    CredentialUnavailable(String),
    NetworkDenied(String),
    Io(String),
}

impl fmt::Display for ProviderConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(m) => write!(f, "invalid AI provider config: {m}"),
            Self::SecretInConfig => write!(f, "refusing to store raw secret in provider config"),
            Self::NotFound(id) => write!(f, "AI provider '{id}' not found"),
            Self::CredentialUnavailable(m) => write!(f, "secure credential store unavailable: {m}"),
            Self::NetworkDenied(id) => {
                write!(f, "network access not permitted for provider '{id}'")
            }
            Self::Io(m) => write!(f, "provider store I/O error: {m}"),
        }
    }
}

impl std::error::Error for ProviderConfigError {}

/// Non-secret provider configuration store. Never stores plaintext API keys.
#[derive(Debug, Clone)]
pub struct ProviderStore {
    path: PathBuf,
}

impl ProviderStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self, ProviderConfigError> {
        let dir = dir.as_ref();
        fs::create_dir_all(dir).map_err(|e| ProviderConfigError::Io(e.to_string()))?;
        Ok(Self {
            path: dir.join("ai-providers.json"),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_all(&self) -> Result<Vec<RemoteProviderConfig>, ProviderConfigError> {
        let raw = match fs::read_to_string(&self.path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(ProviderConfigError::Io(e.to_string())),
        };
        parse_provider_list(&raw)
    }

    pub fn upsert(&self, cfg: RemoteProviderConfig) -> Result<(), ProviderConfigError> {
        cfg.validate()?;
        let mut list = self.load_all()?;
        if let Some(slot) = list.iter_mut().find(|p| p.provider_id == cfg.provider_id) {
            *slot = cfg;
        } else {
            list.push(cfg);
        }
        self.save_all(&list)
    }

    pub fn remove(&self, provider_id: &str) -> Result<bool, ProviderConfigError> {
        let mut list = self.load_all()?;
        let before = list.len();
        list.retain(|p| p.provider_id != provider_id);
        if list.len() == before {
            return Ok(false);
        }
        self.save_all(&list)?;
        Ok(true)
    }

    fn save_all(&self, list: &[RemoteProviderConfig]) -> Result<(), ProviderConfigError> {
        let mut out = String::from("[\n");
        for (idx, p) in list.iter().enumerate() {
            if idx > 0 {
                out.push_str(",\n");
            }
            let max_req = p
                .max_requests_per_min
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".to_string());
            out.push_str(&format!(
                "  {{\"provider_id\":\"{}\",\"display_name\":\"{}\",\"endpoint\":\"{}\",\"model_id\":\"{}\",\"api_type\":\"{}\",\"credential_ref\":\"{}\",\"locality\":\"{}\",\"enabled\":{},\"network_permitted\":{},\"max_requests_per_min\":{}}}",
                esc(&p.provider_id),
                esc(&p.display_name),
                esc(&p.endpoint),
                esc(&p.model_id),
                p.api_type.as_str(),
                esc(&p.credential_ref),
                p.locality.as_str(),
                p.enabled,
                p.network_permitted,
                max_req
            ));
        }
        out.push_str("\n]\n");
        fs::write(&self.path, out).map_err(|e| ProviderConfigError::Io(e.to_string()))
    }
}

pub trait CredentialBackend {
    fn store(&self, reference: &str, secret: &str) -> Result<(), ProviderConfigError>;
    fn retrieve(&self, reference: &str) -> Result<String, ProviderConfigError>;
    fn exists(&self, reference: &str) -> Result<bool, ProviderConfigError>;
    fn delete(&self, reference: &str) -> Result<(), ProviderConfigError>;
}

/// OS native credential store adapter (Linux libsecret, macOS Keychain, Windows Credential Manager).
/// Never falls back to plaintext files.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeCredentialStore;

impl CredentialBackend for NativeCredentialStore {
    fn store(&self, reference: &str, secret: &str) -> Result<(), ProviderConfigError> {
        if secret.trim().is_empty() {
            return Err(ProviderConfigError::InvalidConfig(
                "API key must not be empty".into(),
            ));
        }
        #[cfg(target_os = "linux")]
        {
            let mut child = Command::new("secret-tool")
                .args([
                    "store",
                    "--label",
                    "OMNIFORM AI Provider",
                    "omniform-ref",
                    reference,
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!(
                        "secret-tool (libsecret) unavailable: {e}"
                    ))
                })?;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(secret.as_bytes());
            }
            let out = child
                .wait_with_output()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    String::from_utf8_lossy(&out.stderr).trim().to_string(),
                ))
            }
        }
        #[cfg(target_os = "macos")]
        {
            let status = Command::new("security")
                .args([
                    "add-generic-password",
                    "-U",
                    "-a",
                    reference,
                    "-s",
                    "omniform-ai",
                    "-w",
                    secret,
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .status()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!("Keychain unavailable: {e}"))
                })?;
            if status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    "macOS Keychain add-generic-password failed".into(),
                ))
            }
        }
        #[cfg(target_os = "windows")]
        {
            let status = Command::new("cmdkey")
                .arg(format!("/generic:{reference}"))
                .arg("/user:omniform")
                .arg(format!("/pass:{secret}"))
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .status()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!(
                        "Windows Credential Manager unavailable: {e}"
                    ))
                })?;
            if status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    "cmdkey failed".into(),
                ))
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = (reference, secret);
            Err(ProviderConfigError::CredentialUnavailable(
                "unsupported OS credential store".into(),
            ))
        }
    }

    fn exists(&self, reference: &str) -> Result<bool, ProviderConfigError> {
        #[cfg(target_os = "linux")]
        {
            let out = Command::new("secret-tool")
                .args(["lookup", "omniform-ref", reference])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!(
                        "secret-tool (libsecret) unavailable: {e}"
                    ))
                })?;
            Ok(out.success())
        }
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("security")
                .args([
                    "find-generic-password",
                    "-a",
                    reference,
                    "-s",
                    "omniform-ai",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            Ok(out.success())
        }
        #[cfg(target_os = "windows")]
        {
            let out = Command::new("cmdkey")
                .arg(format!("/list:{reference}"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            Ok(out.success())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = reference;
            Ok(false)
        }
    }

    fn retrieve(&self, reference: &str) -> Result<String, ProviderConfigError> {
        #[cfg(target_os = "linux")]
        {
            let out = Command::new("secret-tool")
                .args(["lookup", "omniform-ref", reference])
                .stdin(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!(
                        "secret-tool (libsecret) unavailable: {e}"
                    ))
                })?;
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
            } else {
                Err(ProviderConfigError::NotFound(reference.to_string()))
            }
        }
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("security")
                .args([
                    "find-generic-password",
                    "-w",
                    "-a",
                    reference,
                    "-s",
                    "omniform-ai",
                ])
                .stdin(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
            } else {
                Err(ProviderConfigError::NotFound(reference.to_string()))
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = reference;
            Err(ProviderConfigError::CredentialUnavailable(
                "non-interactive secret retrieval not supported on this backend".into(),
            ))
        }
    }

    fn delete(&self, reference: &str) -> Result<(), ProviderConfigError> {
        #[cfg(target_os = "linux")]
        {
            let status = Command::new("secret-tool")
                .args(["clear", "omniform-ref", reference])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| {
                    ProviderConfigError::CredentialUnavailable(format!(
                        "secret-tool (libsecret) unavailable: {e}"
                    ))
                })?;
            if status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    "secret-tool clear failed".into(),
                ))
            }
        }
        #[cfg(target_os = "macos")]
        {
            let status = Command::new("security")
                .args([
                    "delete-generic-password",
                    "-a",
                    reference,
                    "-s",
                    "omniform-ai",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            if status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    "Keychain delete failed".into(),
                ))
            }
        }
        #[cfg(target_os = "windows")]
        {
            let status = Command::new("cmdkey")
                .arg(format!("/delete:{reference}"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| ProviderConfigError::CredentialUnavailable(e.to_string()))?;
            if status.success() {
                Ok(())
            } else {
                Err(ProviderConfigError::CredentialUnavailable(
                    "cmdkey delete failed".into(),
                ))
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = reference;
            Ok(())
        }
    }
}

/// Ephemeral in-memory credential backend for headless tests.
#[derive(Debug, Default)]
pub struct InMemoryCredentialStore {
    entries: Mutex<BTreeMap<String, String>>,
}

impl CredentialBackend for InMemoryCredentialStore {
    fn store(&self, reference: &str, secret: &str) -> Result<(), ProviderConfigError> {
        if secret.trim().is_empty() {
            return Err(ProviderConfigError::InvalidConfig(
                "API key must not be empty".into(),
            ));
        }
        self.entries
            .lock()
            .expect("lock")
            .insert(reference.to_string(), secret.to_string());
        Ok(())
    }

    fn retrieve(&self, reference: &str) -> Result<String, ProviderConfigError> {
        self.entries
            .lock()
            .expect("lock")
            .get(reference)
            .cloned()
            .ok_or_else(|| ProviderConfigError::NotFound(reference.to_string()))
    }

    fn exists(&self, reference: &str) -> Result<bool, ProviderConfigError> {
        Ok(self.entries.lock().expect("lock").contains_key(reference))
    }

    fn delete(&self, reference: &str) -> Result<(), ProviderConfigError> {
        self.entries.lock().expect("lock").remove(reference);
        Ok(())
    }
}

/// Probe a configured AI provider endpoint using `curl -K -` so auth headers
/// are passed over stdin and never appear in process arguments, disk, or logs.
pub fn probe_remote_endpoint(
    cfg: &RemoteProviderConfig,
    backend: &dyn CredentialBackend,
    ledger: &ConsentLedger,
    one_time_consent: bool,
) -> Result<String, ProviderConfigError> {
    cfg.validate()?;
    if !ledger.is_permitted(cfg, one_time_consent) {
        return Err(ProviderConfigError::NetworkDenied(cfg.provider_id.clone()));
    }
    let secret = if matches!(cfg.locality, Locality::Local) {
        backend.retrieve(&cfg.credential_ref).ok()
    } else {
        Some(backend.retrieve(&cfg.credential_ref)?)
    };
    let probe_url = match cfg.api_type {
        ApiCompatibility::Ollama => format!("{}/api/tags", cfg.endpoint.trim_end_matches('/')),
        ApiCompatibility::Anthropic => format!("{}/v1/models", cfg.endpoint.trim_end_matches('/')),
        _ => format!("{}/models", cfg.endpoint.trim_end_matches('/')),
    };

    let mut curl_cfg = format!("url = \"{}\"\n", esc(&probe_url));
    if let Some(ref key) = secret {
        match cfg.api_type {
            ApiCompatibility::Anthropic => {
                curl_cfg.push_str(&format!("header = \"x-api-key: {}\"\n", esc(key)));
            }
            _ => {
                curl_cfg.push_str(&format!(
                    "header = \"Authorization: Bearer {}\"\n",
                    esc(key)
                ));
            }
        }
    }

    let mut child = Command::new("curl")
        .args(["-sS", "--fail-with-body", "--max-time", "10", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ProviderConfigError::Io(format!("curl unavailable: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_cfg.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| ProviderConfigError::Io(e.to_string()))?;
    let secret_slice: Vec<&str> = secret.iter().map(String::as_str).collect();
    let stdout = redact_secrets(&String::from_utf8_lossy(&out.stdout), &secret_slice);
    let stderr = redact_secrets(&String::from_utf8_lossy(&out.stderr), &secret_slice);
    if out.status.success() {
        Ok(format!(
            "connected to {} ({} bytes)",
            cfg.endpoint,
            stdout.len()
        ))
    } else {
        Err(ProviderConfigError::Io(format!(
            "endpoint probe failed: {}",
            if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            }
        )))
    }
}

pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        if !secret.is_empty() {
            out = out.replace(secret, "[REDACTED]");
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentMode {
    OneTime,
    Persistent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentPrompt {
    pub provider_id: String,
    pub model_id: String,
    pub endpoint: String,
    pub locality: Locality,
    pub possible_cost: String,
    pub data_summary: String,
    pub network_permitted: bool,
}

impl ConsentPrompt {
    pub fn format_summary(&self) -> String {
        format!(
            "Provider: {} | Model: {} | Endpoint: {} | Locality: {} | Network permitted: {} | Cost: {} | Data: {}",
            self.provider_id,
            self.model_id,
            self.endpoint,
            self.locality.as_str(),
            self.network_permitted,
            self.possible_cost,
            self.data_summary
        )
    }
}

#[derive(Debug, Default)]
pub struct ConsentLedger {
    persistent_providers: BTreeSet<String>,
}

impl ConsentLedger {
    pub fn approve(&mut self, provider_id: &str, mode: ConsentMode) {
        if matches!(mode, ConsentMode::Persistent) {
            self.persistent_providers.insert(provider_id.to_string());
        }
    }

    pub fn revoke(&mut self, provider_id: &str) {
        self.persistent_providers.remove(provider_id);
    }

    pub fn is_permitted(&self, cfg: &RemoteProviderConfig, one_time_approved: bool) -> bool {
        if !cfg.enabled || !cfg.network_permitted {
            return false;
        }
        one_time_approved || self.persistent_providers.contains(&cfg.provider_id)
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn parse_provider_list(raw: &str) -> Result<Vec<RemoteProviderConfig>, ProviderConfigError> {
    let t = raw.trim();
    if t.is_empty() || t == "[]" {
        return Ok(Vec::new());
    }
    if !t.starts_with('[') || !t.ends_with(']') {
        return Err(ProviderConfigError::InvalidConfig(
            "expected JSON array".into(),
        ));
    }
    let mut out = Vec::new();
    let inner = t[1..t.len() - 1].trim();
    if inner.is_empty() {
        return Ok(out);
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = None;
    for (idx, ch) in inner.char_indices() {
        if in_str {
            if ch == '"' && !inner[..idx].ends_with('\\') {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(parse_provider_obj(&inner[s..=idx])?);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

fn extract_str(obj: &str, key: &str) -> Result<String, ProviderConfigError> {
    let pat = format!("\"{key}\":\"");
    let pos = obj
        .find(&pat)
        .ok_or_else(|| ProviderConfigError::InvalidConfig(format!("missing '{key}'")))?;
    let rest = &obj[pos + pat.len()..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else if c == '"' {
            return Ok(out);
        } else {
            out.push(c);
        }
    }
    Err(ProviderConfigError::InvalidConfig(format!(
        "unterminated '{key}'"
    )))
}

fn extract_bool(obj: &str, key: &str) -> bool {
    let pat = format!("\"{key}\":");
    obj.find(&pat)
        .map(|pos| obj[pos + pat.len()..].trim_start().starts_with("true"))
        .unwrap_or(false)
}

fn parse_provider_obj(obj: &str) -> Result<RemoteProviderConfig, ProviderConfigError> {
    let api_raw = extract_str(obj, "api_type")?;
    let api_type = ApiCompatibility::parse(&api_raw).ok_or_else(|| {
        ProviderConfigError::InvalidConfig(format!("unknown api_type '{api_raw}'"))
    })?;
    let locality = if extract_str(obj, "locality")? == "local" {
        Locality::Local
    } else {
        Locality::Remote
    };
    Ok(RemoteProviderConfig {
        provider_id: extract_str(obj, "provider_id")?,
        display_name: extract_str(obj, "display_name")?,
        endpoint: extract_str(obj, "endpoint")?,
        model_id: extract_str(obj, "model_id")?,
        api_type,
        credential_ref: extract_str(obj, "credential_ref")?,
        locality,
        enabled: extract_bool(obj, "enabled"),
        network_permitted: extract_bool(obj, "network_permitted"),
        max_requests_per_min: None,
    })
}
