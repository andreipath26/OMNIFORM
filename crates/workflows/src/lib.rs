//! Workflow DAG and plugin contracts for OMNIFORM P06.
//!
//! This module is deliberately dependency-free. The host application can wrap these
//! contracts with its preferred executor and JSON library without coupling workflow
//! definitions to a particular provider or UI implementation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

pub mod plugins;
pub mod schedules;
pub mod service;
pub mod watches;

/// Version of the persisted workflow document format.  Version 1 was the
/// original fixture format (inputs/config fields); version 2 is the canonical
/// `Workflow` representation used by the executor.
pub const WORKFLOW_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowError {
    EmptyId(&'static str),
    DuplicateId(String),
    MissingDependency {
        step: String,
        dependency: String,
    },
    Cycle(Vec<String>),
    InvalidCondition(String),
    InvalidJson(String),
    InvalidManifest(String),
    PermissionDenied {
        permission: Permission,
        operation: String,
    },
    UnknownStep(String),
    StepFailed {
        step: String,
        error: String,
    },
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId(kind) => write!(f, "{kind} id must not be empty"),
            Self::DuplicateId(id) => write!(f, "duplicate id: {id}"),
            Self::MissingDependency { step, dependency } => {
                write!(f, "step {step} depends on missing step {dependency}")
            }
            Self::Cycle(nodes) => write!(f, "workflow contains a cycle: {}", nodes.join(" -> ")),
            Self::InvalidCondition(msg) => write!(f, "invalid condition: {msg}"),
            Self::InvalidJson(msg) => write!(f, "invalid JSON: {msg}"),
            Self::InvalidManifest(msg) => write!(f, "invalid plugin manifest: {msg}"),
            Self::PermissionDenied {
                permission,
                operation,
            } => write!(f, "permission {permission} required for {operation}"),
            Self::UnknownStep(id) => write!(f, "unknown workflow step: {id}"),
            Self::StepFailed { step, error } => write!(f, "step {step} failed: {error}"),
        }
    }
}
impl std::error::Error for WorkflowError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    ReadFiles,
    WriteFiles,
    ExecuteProcesses,
    Network,
    ReadMetadata,
    WriteMetadata,
    AccessClipboard,
    UseAiModels,
}

impl Permission {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ReadFiles => "read_files",
            Self::WriteFiles => "write_files",
            Self::ExecuteProcesses => "execute_processes",
            Self::Network => "network",
            Self::ReadMetadata => "read_metadata",
            Self::WriteMetadata => "write_metadata",
            Self::AccessClipboard => "access_clipboard",
            Self::UseAiModels => "use_ai_models",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "read_files" | "file_read" => Self::ReadFiles,
            "write_files" | "file_write" => Self::WriteFiles,
            "execute_processes" | "execute_process" => Self::ExecuteProcesses,
            "network" => Self::Network,
            "read_metadata" => Self::ReadMetadata,
            "write_metadata" => Self::WriteMetadata,
            "access_clipboard" | "system_integration" => Self::AccessClipboard,
            "use_ai_models" => Self::UseAiModels,
            _ => return None,
        })
    }
}
impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub entrypoint: String,
    pub permissions: BTreeSet<Permission>,
}

impl PluginManifest {
    pub fn validate(&self) -> Result<(), WorkflowError> {
        for (value, label) in [
            (&self.id, "id"),
            (&self.name, "name"),
            (&self.version, "version"),
            (&self.api_version, "api_version"),
            (&self.entrypoint, "entrypoint"),
        ] {
            if value.trim().is_empty() {
                return Err(WorkflowError::InvalidManifest(format!(
                    "{label} must not be empty"
                )));
            }
        }
        if self
            .id
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        {
            return Err(WorkflowError::InvalidManifest(
                "id contains unsupported characters".into(),
            ));
        }
        if matches!(self.id.as_str(), "." | "..") {
            return Err(WorkflowError::InvalidManifest(
                "id must not be a path navigation component".into(),
            ));
        }
        Ok(())
    }
    pub fn requires(&self, permission: &Permission) -> bool {
        self.permissions.contains(permission)
    }
    pub fn authorize(
        &self,
        permission: Permission,
        operation: impl Into<String>,
    ) -> Result<(), WorkflowError> {
        if self.requires(&permission) {
            Ok(())
        } else {
            Err(WorkflowError::PermissionDenied {
                permission,
                operation: operation.into(),
            })
        }
    }
    pub fn to_json(&self) -> String {
        let permissions = self
            .permissions
            .iter()
            .map(|p| format!("\"{}\"", p))
            .collect::<Vec<_>>()
            .join(",");
        format!("{{\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"api_version\":\"{}\",\"entrypoint\":\"{}\",\"permissions\":[{}]}}", esc(&self.id), esc(&self.name), esc(&self.version), esc(&self.api_version), esc(&self.entrypoint), permissions)
    }
    pub fn from_json(input: &str) -> Result<Self, WorkflowError> {
        let object = parse_object(input)?;
        let permissions = object
            .get("permissions")
            .ok_or_else(|| WorkflowError::InvalidManifest("missing permissions".into()))?;
        let mut set = BTreeSet::new();
        for permission in parse_string_array(permissions)? {
            set.insert(Permission::parse(&permission).ok_or_else(|| {
                WorkflowError::InvalidManifest(format!("unknown permission: {permission}"))
            })?);
        }
        let manifest = Self {
            id: required(&object, "id")?,
            name: required(&object, "name")?,
            version: required(&object, "version")?,
            api_version: required(&object, "api_version")?,
            entrypoint: required(&object, "entrypoint")?,
            permissions: set,
        };
        manifest.validate()?;
        Ok(manifest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    Always,
    VarEquals { key: String, value: String },
    VarExists { key: String },
    PreviousSucceeded(String),
    Not(Box<Condition>),
}
impl Condition {
    pub fn evaluate(
        &self,
        vars: &BTreeMap<String, String>,
        completed: &BTreeMap<String, StepStatus>,
    ) -> bool {
        match self {
            Self::Always => true,
            Self::VarEquals { key, value } => vars.get(key) == Some(value),
            Self::VarExists { key } => vars.contains_key(key),
            Self::PreviousSucceeded(id) => completed.get(id) == Some(&StepStatus::Succeeded),
            Self::Not(c) => !c.evaluate(vars, completed),
        }
    }
    fn referenced_step(&self) -> Option<&str> {
        match self {
            Self::PreviousSucceeded(id) => Some(id),
            Self::Not(inner) => inner.referenced_step(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub operation: String,
    pub depends_on: Vec<String>,
    pub condition: Condition,
    pub arguments: BTreeMap<String, String>,
    pub max_retries: u32,
}
impl Step {
    pub fn new(id: impl Into<String>, operation: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            operation: operation.into(),
            depends_on: Vec::new(),
            condition: Condition::Always,
            arguments: BTreeMap::new(),
            max_retries: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowDocument {
    pub schema_version: u32,
    pub description: Option<String>,
    pub workflow: Workflow,
}

impl WorkflowDocument {
    pub fn new(workflow: Workflow) -> Self {
        Self {
            schema_version: WORKFLOW_SCHEMA_VERSION,
            description: None,
            workflow,
        }
    }

    pub fn to_json(&self) -> String {
        let description = self
            .description
            .as_ref()
            .map(|v| format!(",\"description\":\"{}\"", esc(v)))
            .unwrap_or_default();
        format!("{{\"schema_version\":{},\"id\":\"{}\",\"name\":\"{}\",\"version\":{},\"steps\":[{}]{} }}",
            WORKFLOW_SCHEMA_VERSION, esc(&self.workflow.id), esc(&self.workflow.name),
            self.workflow.version, self.workflow.steps_json(), description)
    }

    /// Reads both the canonical v2 document and the original v1 fixture shape.
    /// v1 is migrated in memory: `inputs[0]` becomes `arguments.input`, and
    /// `config` entries become step arguments. No legacy document is silently
    /// executed without validation.
    pub fn from_json(input: &str) -> Result<Self, WorkflowError> {
        let object = parse_object(input)?;
        let schema = object
            .get("schema_version")
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| {
                if object
                    .get("steps")
                    .map(|v| v.contains("\"arguments\""))
                    .unwrap_or(false)
                {
                    WORKFLOW_SCHEMA_VERSION
                } else {
                    1
                }
            });
        if schema > WORKFLOW_SCHEMA_VERSION {
            return Err(WorkflowError::InvalidJson(format!(
                "workflow schema {schema} is newer than supported schema {WORKFLOW_SCHEMA_VERSION}"
            )));
        }
        let description = object.get("description").map(|v| unquote(v)).transpose()?;
        if schema >= WORKFLOW_SCHEMA_VERSION {
            let workflow = Workflow::from_json(input)?;
            return Ok(Self {
                schema_version: WORKFLOW_SCHEMA_VERSION,
                description,
                workflow,
            });
        }
        let steps_raw = object
            .get("steps")
            .ok_or_else(|| WorkflowError::InvalidJson("missing steps".into()))?;
        let mut steps = Vec::new();
        for raw in split_array_objects(steps_raw)? {
            let step = parse_object(raw)?;
            let mut arguments = BTreeMap::new();
            if let Some(inputs) = step.get("inputs") {
                for (index, value) in parse_string_array(inputs)?.into_iter().enumerate() {
                    arguments.insert(
                        if index == 0 {
                            "input".into()
                        } else {
                            format!("input{index}")
                        },
                        value,
                    );
                }
            }
            if let Some(config) = step.get("config") {
                arguments.extend(parse_string_map(config)?);
            }
            let depends_on = step
                .get("depends_on")
                .map(|v| parse_string_array(v))
                .transpose()?
                .unwrap_or_default();
            let condition = step
                .get("condition")
                .map(|v| parse_condition(v))
                .transpose()?
                .unwrap_or(Condition::Always);
            steps.push(Step {
                id: required(&step, "id")?,
                operation: required(&step, "operation")?,
                depends_on,
                condition,
                arguments,
                max_retries: step
                    .get("max_retries")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            });
        }
        let workflow = Workflow {
            id: required(&object, "id")?,
            name: required(&object, "name")?,
            version: object
                .get("version")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            steps,
        };
        workflow.validate()?;
        Ok(Self {
            schema_version: WORKFLOW_SCHEMA_VERSION,
            description,
            workflow,
        })
    }

    pub fn migrate_json(input: &str) -> Result<String, WorkflowError> {
        Ok(Self::from_json(input)?.to_json())
    }
}

impl Workflow {
    pub fn validate(&self) -> Result<(), WorkflowError> {
        if self.id.trim().is_empty() {
            return Err(WorkflowError::EmptyId("workflow"));
        }
        let mut ids = BTreeSet::new();
        for step in &self.steps {
            if step.id.trim().is_empty() {
                return Err(WorkflowError::EmptyId("step"));
            }
            if !ids.insert(step.id.clone()) {
                return Err(WorkflowError::DuplicateId(step.id.clone()));
            }
            if step.operation.trim().is_empty() {
                return Err(WorkflowError::InvalidCondition(format!(
                    "step {} has empty operation",
                    step.id
                )));
            }
            if let Some(referenced) = step.condition.referenced_step() {
                if !ids.contains(referenced)
                    && !self
                        .steps
                        .iter()
                        .any(|candidate| candidate.id == referenced)
                {
                    return Err(WorkflowError::MissingDependency {
                        step: step.id.clone(),
                        dependency: referenced.to_string(),
                    });
                }
                if referenced != step.id
                    && !step
                        .depends_on
                        .iter()
                        .any(|dependency| dependency == referenced)
                {
                    return Err(WorkflowError::InvalidCondition(format!(
                        "step {} must depend on condition step {}",
                        step.id, referenced
                    )));
                }
            }
        }
        for step in &self.steps {
            for dep in &step.depends_on {
                if !ids.contains(dep) {
                    return Err(WorkflowError::MissingDependency {
                        step: step.id.clone(),
                        dependency: dep.clone(),
                    });
                }
            }
        }
        self.execution_order().map(|_| ())
    }
    pub fn execution_order(&self) -> Result<Vec<String>, WorkflowError> {
        let ids: BTreeSet<_> = self.steps.iter().map(|s| s.id.clone()).collect();
        let mut indegree = self
            .steps
            .iter()
            .map(|s| (s.id.clone(), s.depends_on.len()))
            .collect::<BTreeMap<_, _>>();
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for step in &self.steps {
            for dep in &step.depends_on {
                if !ids.contains(dep) {
                    return Err(WorkflowError::MissingDependency {
                        step: step.id.clone(),
                        dependency: dep.clone(),
                    });
                }
                children
                    .entry(dep.clone())
                    .or_default()
                    .push(step.id.clone());
            }
        }
        let mut ready = self
            .steps
            .iter()
            .filter(|s| indegree[&s.id] == 0)
            .map(|s| s.id.clone())
            .collect::<VecDeque<_>>();
        let mut order = Vec::with_capacity(self.steps.len());
        while let Some(id) = ready.pop_front() {
            order.push(id.clone());
            if let Some(next) = children.get(&id) {
                for child in next {
                    let value = indegree.get_mut(child).expect("child exists");
                    *value -= 1;
                    if *value == 0 {
                        ready.push_back(child.clone());
                    }
                }
            }
        }
        if order.len() != self.steps.len() {
            let left = self
                .steps
                .iter()
                .filter(|s| !order.contains(&s.id))
                .map(|s| s.id.clone())
                .collect();
            return Err(WorkflowError::Cycle(left));
        }
        Ok(order)
    }
    fn steps_json(&self) -> String {
        self.steps.iter().map(|s| { let deps = s.depends_on.iter().map(|d| format!("\"{}\"", esc(d))).collect::<Vec<_>>().join(","); let args = s.arguments.iter().map(|(k,v)| format!("\"{}\":\"{}\"", esc(k), esc(v))).collect::<Vec<_>>().join(","); format!("{{\"id\":\"{}\",\"operation\":\"{}\",\"depends_on\":[{}],\"condition\":{},\"arguments\":{{{}}},\"max_retries\":{}}}", esc(&s.id), esc(&s.operation), deps, condition_json(&s.condition), args, s.max_retries) }).collect::<Vec<_>>().join(",")
    }
    pub fn to_json(&self) -> String {
        let steps = self.steps_json();
        format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"version\":{},\"steps\":[{}]}}",
            esc(&self.id),
            esc(&self.name),
            self.version,
            steps
        )
    }
    pub fn from_json(input: &str) -> Result<Self, WorkflowError> {
        let object = parse_object(input)?;
        let steps_raw = object
            .get("steps")
            .ok_or_else(|| WorkflowError::InvalidJson("missing steps".into()))?;
        let mut steps = Vec::new();
        for raw in split_array_objects(steps_raw)? {
            let o = parse_object(raw)?;
            let deps =
                parse_string_array(o.get("depends_on").ok_or_else(|| {
                    WorkflowError::InvalidJson("step missing depends_on".into())
                })?)?;
            let args = parse_string_map(
                o.get("arguments")
                    .ok_or_else(|| WorkflowError::InvalidJson("step missing arguments".into()))?,
            )?;
            steps.push(Step {
                id: required(&o, "id")?,
                operation: required(&o, "operation")?,
                depends_on: deps,
                condition: parse_condition(
                    o.get("condition").ok_or_else(|| {
                        WorkflowError::InvalidJson("step missing condition".into())
                    })?,
                )?,
                arguments: args,
                max_retries: o
                    .get("max_retries")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            });
        }
        let workflow = Self {
            id: required(&object, "id")?,
            name: required(&object, "name")?,
            version: object
                .get("version")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            steps,
        };
        workflow.validate()?;
        Ok(workflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    Running,
    Succeeded,
    Skipped,
    Failed,
    Cancelled,
}
pub trait CancellationToken {
    fn is_cancelled(&self) -> bool;
}
pub trait StepExecutor {
    type Error: fmt::Display;
    fn execute(
        &mut self,
        step: &Step,
        cancellation: &dyn CancellationToken,
    ) -> Result<(), Self::Error>;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    pub statuses: BTreeMap<String, StepStatus>,
    pub cancelled: bool,
}

pub fn execute<E: StepExecutor>(
    workflow: &Workflow,
    vars: &BTreeMap<String, String>,
    cancellation: &dyn CancellationToken,
    executor: &mut E,
) -> Result<ExecutionReport, WorkflowError> {
    workflow.validate()?;
    let mut statuses = BTreeMap::new();
    let mut completed = BTreeMap::new();
    for id in workflow.execution_order()? {
        let step = workflow
            .steps
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| WorkflowError::UnknownStep(id.clone()))?;
        if cancellation.is_cancelled() {
            statuses.insert(id, StepStatus::Cancelled);
            return Ok(ExecutionReport {
                statuses,
                cancelled: true,
            });
        }
        if !step.condition.evaluate(vars, &completed) {
            statuses.insert(id.clone(), StepStatus::Skipped);
            completed.insert(id, StepStatus::Skipped);
            continue;
        }
        statuses.insert(id.clone(), StepStatus::Running);
        let mut attempt = 0u32;
        loop {
            if cancellation.is_cancelled() {
                statuses.insert(id, StepStatus::Cancelled);
                return Ok(ExecutionReport {
                    statuses,
                    cancelled: true,
                });
            }
            match executor.execute(step, cancellation) {
                Ok(()) if cancellation.is_cancelled() => {
                    statuses.insert(id, StepStatus::Cancelled);
                    return Ok(ExecutionReport {
                        statuses,
                        cancelled: true,
                    });
                }
                Ok(()) => {
                    statuses.insert(id.clone(), StepStatus::Succeeded);
                    completed.insert(id, StepStatus::Succeeded);
                    break;
                }
                Err(error) => {
                    if attempt < step.max_retries {
                        attempt += 1;
                        continue;
                    }
                    statuses.insert(id.clone(), StepStatus::Failed);
                    return Err(WorkflowError::StepFailed {
                        step: id,
                        error: error.to_string(),
                    });
                }
            }
        }
    }
    Ok(ExecutionReport {
        statuses,
        cancelled: false,
    })
}

fn condition_json(c: &Condition) -> String {
    match c {
        Condition::Always => "{\"type\":\"always\"}".into(),
        Condition::VarEquals { key, value } => format!(
            "{{\"type\":\"var_equals\",\"key\":\"{}\",\"value\":\"{}\"}}",
            esc(key),
            esc(value)
        ),
        Condition::VarExists { key } => format!("{{\"type\":\"exists\",\"key\":\"{}\"}}", esc(key)),
        Condition::PreviousSucceeded(id) => format!(
            "{{\"type\":\"previous_succeeded\",\"step\":\"{}\"}}",
            esc(id)
        ),
        Condition::Not(inner) => format!(
            "{{\"type\":\"not\",\"condition\":{}}}",
            condition_json(inner)
        ),
    }
}
fn parse_condition(raw: &str) -> Result<Condition, WorkflowError> {
    let o = parse_object(raw)?;
    match required(&o, "type")?.as_str() {
        "always" => Ok(Condition::Always),
        "var_equals" => Ok(Condition::VarEquals {
            key: required(&o, "key")?,
            value: required(&o, "value")?,
        }),
        "var_exists" | "exists" => Ok(Condition::VarExists {
            key: required(&o, "key")?,
        }),
        "previous_succeeded" => Ok(Condition::PreviousSucceeded(required(&o, "step")?)),
        "not" => Ok(Condition::Not(Box::new(parse_condition(
            o.get("condition")
                .ok_or_else(|| WorkflowError::InvalidCondition("not missing condition".into()))?,
        )?))),
        other => Err(WorkflowError::InvalidCondition(format!(
            "unknown type {other}"
        ))),
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
fn required(o: &BTreeMap<String, String>, k: &str) -> Result<String, WorkflowError> {
    let v = o
        .get(k)
        .ok_or_else(|| WorkflowError::InvalidJson(format!("missing {k}")))?;
    unquote(v)
}
fn parse_object(input: &str) -> Result<BTreeMap<String, String>, WorkflowError> {
    let s = input.trim();
    if !s.starts_with('{') || !s.ends_with('}') {
        return Err(WorkflowError::InvalidJson("expected object".into()));
    }
    let body = &s[1..s.len() - 1];
    let mut out = BTreeMap::new();
    for item in split_top(body, ',') {
        if item.trim().is_empty() {
            continue;
        }
        let parts = split_top(item, ':');
        if parts.len() != 2 {
            return Err(WorkflowError::InvalidJson("expected key/value".into()));
        }
        let k = unquote(parts[0].trim())?;
        out.insert(k, parts[1].trim().to_string());
    }
    Ok(out)
}
fn parse_string_array(raw: &str) -> Result<Vec<String>, WorkflowError> {
    let s = raw.trim();
    if !s.starts_with('[') || !s.ends_with(']') {
        return Err(WorkflowError::InvalidJson("expected array".into()));
    }
    split_top(&s[1..s.len() - 1], ',')
        .into_iter()
        .filter(|x| !x.trim().is_empty())
        .map(|x| unquote(x.trim()))
        .collect()
}
fn parse_string_map(raw: &str) -> Result<BTreeMap<String, String>, WorkflowError> {
    let mut out = BTreeMap::new();
    for (k, v) in parse_object(raw)? {
        out.insert(k, unquote(v.trim())?);
    }
    Ok(out)
}
fn split_array_objects(raw: &str) -> Result<Vec<&str>, WorkflowError> {
    let s = raw.trim();
    if !s.starts_with('[') || !s.ends_with(']') {
        return Err(WorkflowError::InvalidJson("expected array".into()));
    }
    let body = &s[1..s.len() - 1];
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0;
    let mut quote = false;
    for (i, c) in body.char_indices() {
        if c == '"' && (i == 0 || body.as_bytes()[i - 1] != b'\\') {
            quote = !quote;
        }
        if quote {
            continue;
        }
        if c == '{' {
            if depth == 0 {
                start = Some(i)
            }
            depth += 1
        }
        if c == '}' {
            depth -= 1;
            if depth == 0 {
                out.push(&body[start.take().unwrap()..=i]);
            }
        }
    }
    if depth != 0 {
        return Err(WorkflowError::InvalidJson("unclosed object array".into()));
    }
    Ok(out)
}
fn split_top(s: &str, delimiter: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    let mut quote = false;
    for (i, c) in s.char_indices() {
        if c == '"' && (i == 0 || s.as_bytes()[i - 1] != b'\\') {
            quote = !quote;
        }
        if quote {
            continue;
        }
        match c {
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            _ => {
                if c == delimiter && depth == 0 {
                    out.push(&s[start..i]);
                    start = i + c.len_utf8();
                }
            }
        }
    }
    out.push(&s[start..]);
    out
}
fn unquote(s: &str) -> Result<String, WorkflowError> {
    let s = s.trim();
    if s.len() < 2 || !s.starts_with('"') || !s.ends_with('"') {
        return Err(WorkflowError::InvalidJson("expected string".into()));
    }
    let mut out = String::new();
    let mut chars = s[1..s.len() - 1].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                _ => return Err(WorkflowError::InvalidJson("unsupported escape".into())),
            }
        } else {
            out.push(c)
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Never;
    impl CancellationToken for Never {
        fn is_cancelled(&self) -> bool {
            false
        }
    }
    struct E(Vec<String>);
    impl StepExecutor for E {
        type Error = String;
        fn execute(&mut self, s: &Step, _: &dyn CancellationToken) -> Result<(), String> {
            self.0.push(s.id.clone());
            Ok(())
        }
    }
    #[test]
    fn orders_dag_and_round_trips() {
        let mut b = Step::new("b", "compress");
        b.depends_on = vec!["a".into()];
        let w = Workflow {
            id: "w".into(),
            name: "demo".into(),
            version: 1,
            steps: vec![b, Step::new("a", "inspect")],
        };
        assert_eq!(w.execution_order().unwrap(), vec!["a", "b"]);
        assert_eq!(Workflow::from_json(&w.to_json()).unwrap(), w)
    }

    #[test]
    fn migrates_v1_fixture_and_preserves_canonical_workflow() {
        let legacy = r#"{"schema_version":1,"id":"demo","name":"Demo","steps":[{"id":"inspect","operation":"inspect","inputs":["input.pdf"]},{"id":"convert","operation":"convert","depends_on":["inspect"],"condition":{"type":"exists","key":"ready"},"config":{"output":"out.png"}}]}"#;
        let document = WorkflowDocument::from_json(legacy).unwrap();
        assert_eq!(document.schema_version, WORKFLOW_SCHEMA_VERSION);
        assert_eq!(document.workflow.steps[0].arguments["input"], "input.pdf");
        assert_eq!(document.workflow.steps[1].arguments["output"], "out.png");
        let round_trip = WorkflowDocument::from_json(&document.to_json()).unwrap();
        assert_eq!(round_trip.workflow, document.workflow);
        assert!(document.to_json().contains("\"schema_version\":2"));
    }
    #[test]
    fn rejects_cycle() {
        let mut a = Step::new("a", "x");
        a.depends_on = vec!["b".into()];
        let mut b = Step::new("b", "x");
        b.depends_on = vec!["a".into()];
        assert!(matches!(
            (Workflow {
                id: "w".into(),
                name: "w".into(),
                version: 1,
                steps: vec![a, b]
            })
            .validate(),
            Err(WorkflowError::Cycle(_))
        ))
    }
    #[test]
    fn conditions_and_execution() {
        let mut s = Step::new("s", "x");
        s.condition = Condition::VarEquals {
            key: "mode".into(),
            value: "fast".into(),
        };
        let w = Workflow {
            id: "w".into(),
            name: "w".into(),
            version: 1,
            steps: vec![s],
        };
        let mut vars = BTreeMap::new();
        vars.insert("mode".into(), "slow".into());
        let mut e = E(Vec::new());
        let r = execute(&w, &vars, &Never, &mut e).unwrap();
        assert_eq!(r.statuses["s"], StepStatus::Skipped);
        assert!(e.0.is_empty())
    }
    #[test]
    fn manifest_round_trip_and_validation() {
        let mut p = BTreeSet::new();
        p.insert(Permission::ReadFiles);
        let m = PluginManifest {
            id: "x.plugin".into(),
            name: "X".into(),
            version: "1".into(),
            api_version: "1".into(),
            entrypoint: "x".into(),
            permissions: p,
        };
        assert_eq!(PluginManifest::from_json(&m.to_json()).unwrap(), m)
    }

    #[test]
    fn retry_policy_recovers_transient_failure() {
        struct Flaky(u32);
        impl StepExecutor for Flaky {
            type Error = &'static str;
            fn execute(
                &mut self,
                _step: &Step,
                _cancellation: &dyn CancellationToken,
            ) -> Result<(), Self::Error> {
                self.0 += 1;
                if self.0 < 3 {
                    Err("transient")
                } else {
                    Ok(())
                }
            }
        }
        let mut s = Step::new("s", "convert");
        s.max_retries = 2;
        let w = Workflow {
            id: "w".into(),
            name: "w".into(),
            version: 1,
            steps: vec![s],
        };
        let mut exec = Flaky(0);
        let report = execute(&w, &BTreeMap::new(), &Never, &mut exec).unwrap();
        assert_eq!(report.statuses["s"], StepStatus::Succeeded);
        assert_eq!(exec.0, 3);
    }
}
