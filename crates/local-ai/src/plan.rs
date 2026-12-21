//! Strict JSON AI action-plan schema, parser, validator, and explainer.
//!
//! AI models (local or remote) may only propose structured plans. The Rust core
//! validates every plan against an operation allowlist, path-containment rules,
//! resource bounds, and network/confirmation policies before anything executes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

pub const MAX_PLAN_BYTES: usize = 64 * 1024;
pub const SUPPORTED_PLAN_VERSION: u32 = 1;

pub const ALLOWED_OPERATIONS: &[&str] = &[
    "inspect",
    "convert",
    "batch_convert",
    "resize",
    "crop",
    "rotate",
    "compress",
    "extract",
    "merge",
    "split",
    "transcribe",
    "ocr",
    "metadata_inspect",
    "metadata_strip",
    "archive_create",
    "archive_extract",
    "workflow_create",
    "search",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Oversized(usize),
    MalformedJson(String),
    MissingField(&'static str),
    UnsupportedVersion(u32),
    DisallowedOperation(String),
    UnsafePath(String),
    ShellInjection(String),
    NetworkNotApproved,
    ConfirmationRequired(String),
    ResourceLimit(String),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Oversized(n) => write!(f, "action plan exceeds {MAX_PLAN_BYTES} bytes ({n})"),
            Self::MalformedJson(m) => write!(f, "malformed action plan JSON: {m}"),
            Self::MissingField(k) => write!(f, "action plan missing required field '{k}'"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported action plan version: {v}"),
            Self::DisallowedOperation(op) => write!(f, "operation '{op}' is not allowlisted"),
            Self::UnsafePath(p) => write!(f, "unsafe or out-of-scope path: '{p}'"),
            Self::ShellInjection(v) => write!(f, "rejected shell/command metacharacters in '{v}'"),
            Self::NetworkNotApproved => {
                write!(f, "plan requires network access, which is disabled")
            }
            Self::ConfirmationRequired(op) => {
                write!(f, "destructive operation '{op}' requires confirmation")
            }
            Self::ResourceLimit(m) => write!(f, "resource limit violation: {m}"),
        }
    }
}

impl std::error::Error for PlanError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionPlan {
    pub version: u32,
    pub operation: String,
    pub input: String,
    pub output: Option<String>,
    pub options: BTreeMap<String, String>,
    pub requires_confirmation: bool,
    pub network_required: bool,
}

impl ActionPlan {
    pub fn from_json(raw: &str) -> Result<Self, PlanError> {
        if raw.len() > MAX_PLAN_BYTES {
            return Err(PlanError::Oversized(raw.len()));
        }
        let trimmed = raw.trim();
        if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
            return Err(PlanError::MalformedJson(
                "expected top-level JSON object".into(),
            ));
        }
        let fields = parse_top_level_object(trimmed)?;

        let version_raw = fields
            .get("version")
            .ok_or(PlanError::MissingField("version"))?;
        let version: u32 = version_raw
            .trim()
            .parse()
            .map_err(|_| PlanError::MalformedJson("version must be an integer".into()))?;
        let operation = parse_json_string(
            fields
                .get("operation")
                .ok_or(PlanError::MissingField("operation"))?,
        )?;
        let input = parse_json_string(
            fields
                .get("input")
                .ok_or(PlanError::MissingField("input"))?,
        )?;
        let output = match fields.get("output") {
            Some(v) if v.trim() != "null" => Some(parse_json_string(v)?),
            _ => None,
        };
        let options = match fields.get("options") {
            Some(v) => parse_flat_options(v)?,
            None => BTreeMap::new(),
        };
        let requires_confirmation = match fields.get("requires_confirmation") {
            Some(v) => parse_bool(v)?,
            None => false,
        };
        let network_required = match fields.get("network_required") {
            Some(v) => parse_bool(v)?,
            None => false,
        };

        Ok(Self {
            version,
            operation,
            input,
            output,
            options,
            requires_confirmation,
            network_required,
        })
    }

    pub fn validate(
        &self,
        approved_root: Option<&Path>,
        allow_network: bool,
    ) -> Result<(), PlanError> {
        if self.version != SUPPORTED_PLAN_VERSION {
            return Err(PlanError::UnsupportedVersion(self.version));
        }
        if !ALLOWED_OPERATIONS.contains(&self.operation.as_str()) {
            return Err(PlanError::DisallowedOperation(self.operation.clone()));
        }
        if self.network_required && !allow_network {
            return Err(PlanError::NetworkNotApproved);
        }
        validate_safe_path(&self.input, approved_root)?;
        if let Some(out) = &self.output {
            validate_safe_path(out, approved_root)?;
            if out == &self.input {
                return Err(PlanError::UnsafePath(
                    "output must not overwrite input in-place".into(),
                ));
            }
        } else if matches!(
            self.operation.as_str(),
            "convert" | "resize" | "crop" | "rotate" | "compress" | "merge" | "split"
        ) {
            return Err(PlanError::MissingField("output"));
        }

        for (k, v) in &self.options {
            check_no_shell_meta(k)?;
            check_no_shell_meta(v)?;
            if k == "quality" {
                let q: u32 = v
                    .parse()
                    .map_err(|_| PlanError::ResourceLimit("quality must be 1..=100".into()))?;
                if !(1..=100).contains(&q) {
                    return Err(PlanError::ResourceLimit("quality must be 1..=100".into()));
                }
            }
        }

        let is_destructive = matches!(
            self.operation.as_str(),
            "metadata_strip" | "archive_extract"
        ) || self.options.get("overwrite").map(String::as_str) == Some("true");
        if is_destructive && !self.requires_confirmation {
            return Err(PlanError::ConfirmationRequired(self.operation.clone()));
        }

        Ok(())
    }

    pub fn explain(&self) -> String {
        let out = self.output.as_deref().unwrap_or("(none)");
        let opts = if self.options.is_empty() {
            "none".to_string()
        } else {
            self.options
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "Plan v{}: operation='{}', input='{}', output='{}', options=[{}], confirmation_required={}, network_required={}",
            self.version,
            self.operation,
            self.input,
            out,
            opts,
            self.requires_confirmation,
            self.network_required
        )
    }
}

fn check_no_shell_meta(s: &str) -> Result<(), PlanError> {
    if s.chars().any(|c| {
        matches!(
            c,
            ';' | '|' | '&' | '`' | '$' | '>' | '<' | '\n' | '\r' | '\0'
        )
    }) {
        return Err(PlanError::ShellInjection(s.to_string()));
    }
    Ok(())
}

fn validate_safe_path(raw: &str, approved_root: Option<&Path>) -> Result<(), PlanError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PlanError::UnsafePath("empty path".into()));
    }
    check_no_shell_meta(trimmed)?;
    if trimmed.contains("..") || trimmed.starts_with('~') {
        return Err(PlanError::UnsafePath(trimmed.to_string()));
    }
    let path = Path::new(trimmed);
    if path.is_absolute() || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        if let Some(root) = approved_root {
            if !path.starts_with(root) {
                return Err(PlanError::UnsafePath(trimmed.to_string()));
            }
        } else {
            return Err(PlanError::UnsafePath(trimmed.to_string()));
        }
    }
    Ok(())
}

fn parse_bool(raw: &str) -> Result<bool, PlanError> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(PlanError::MalformedJson(format!(
            "expected boolean, got '{other}'"
        ))),
    }
}

fn parse_json_string(raw: &str) -> Result<String, PlanError> {
    let t = raw.trim();
    if !t.starts_with('"') || !t.ends_with('"') || t.len() < 2 {
        return Err(PlanError::MalformedJson(format!(
            "expected string, got '{t}'"
        )));
    }
    let inner = &t[1..t.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                _ => return Err(PlanError::MalformedJson("unsupported escape".into())),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn parse_flat_options(raw: &str) -> Result<BTreeMap<String, String>, PlanError> {
    let t = raw.trim();
    if !t.starts_with('{') || !t.ends_with('}') {
        return Err(PlanError::MalformedJson(
            "options must be a JSON object".into(),
        ));
    }
    let fields = parse_top_level_object(t)?;
    let mut out = BTreeMap::new();
    for (k, v) in fields {
        let val = if v.trim().starts_with('"') {
            parse_json_string(&v)?
        } else {
            v.trim().to_string()
        };
        out.insert(k, val);
    }
    Ok(out)
}

fn parse_top_level_object(raw: &str) -> Result<BTreeMap<String, String>, PlanError> {
    let inner = raw[1..raw.len() - 1].trim();
    let mut map = BTreeMap::new();
    if inner.is_empty() {
        return Ok(map);
    }
    let bytes = inner.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] != b'"' {
            return Err(PlanError::MalformedJson("expected string key".into()));
        }
        let key_start = i;
        i += 1;
        while i < bytes.len() && bytes[i] != b'"' {
            if bytes[i] == b'\\' {
                i += 1;
            }
            i += 1;
        }
        if i >= bytes.len() {
            return Err(PlanError::MalformedJson("unterminated key".into()));
        }
        i += 1;
        let key = parse_json_string(&inner[key_start..i])?;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b':' {
            return Err(PlanError::MalformedJson("expected ':'".into()));
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val_start = i;
        let mut depth = 0i32;
        let mut in_str = false;
        while i < bytes.len() {
            let b = bytes[i];
            if in_str {
                if b == b'\\' {
                    i += 1;
                } else if b == b'"' {
                    in_str = false;
                }
            } else {
                match b {
                    b'"' => in_str = true,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => depth -= 1,
                    b',' if depth == 0 => break,
                    _ => {}
                }
            }
            i += 1;
        }
        if depth != 0 || in_str {
            return Err(PlanError::MalformedJson("unbalanced JSON value".into()));
        }
        let val = inner[val_start..i].trim().to_string();
        map.insert(key, val);
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
        }
    }
    Ok(map)
}
