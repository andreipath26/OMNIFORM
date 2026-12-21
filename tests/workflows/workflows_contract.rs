//! Contract-level tests for the dependency-free P06 workflow module.
use omniform_workflows::*;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

struct Cancelled;
impl CancellationToken for Cancelled {
    fn is_cancelled(&self) -> bool {
        true
    }
}
struct Recording(Vec<String>);
impl StepExecutor for Recording {
    type Error = String;
    fn execute(&mut self, step: &Step, _: &dyn CancellationToken) -> Result<(), Self::Error> {
        self.0.push(step.id.clone());
        Ok(())
    }
}

struct CellToken<'a> {
    cancelled: &'a Cell<bool>,
}
impl CancellationToken for CellToken<'_> {
    fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }
}
struct CancelsAfterFirst<'a> {
    calls: usize,
    cancelled: &'a Cell<bool>,
}
impl StepExecutor for CancelsAfterFirst<'_> {
    type Error = String;
    fn execute(&mut self, step: &Step, _: &dyn CancellationToken) -> Result<(), Self::Error> {
        self.calls += 1;
        self.cancelled.set(true);
        assert_eq!(step.id, "one");
        Ok(())
    }
}

#[test]
fn cancellation_is_observed_before_first_step() {
    let workflow = Workflow {
        id: "cancel".into(),
        name: "Cancel".into(),
        version: 1,
        steps: vec![Step::new("one", "inspect")],
    };
    let mut executor = Recording(Vec::new());
    let report = execute(&workflow, &BTreeMap::new(), &Cancelled, &mut executor).unwrap();
    assert!(report.cancelled);
    assert_eq!(report.statuses["one"], StepStatus::Cancelled);
    assert!(executor.0.is_empty());
}

#[test]
fn plugin_permissions_are_explicit_and_deterministic() {
    let permissions = [Permission::ReadFiles, Permission::WriteFiles]
        .into_iter()
        .collect::<BTreeSet<_>>();
    let manifest = PluginManifest {
        id: "safe.plugin".into(),
        name: "Safe".into(),
        version: "1.0.0".into(),
        api_version: "1".into(),
        entrypoint: "run".into(),
        permissions,
    };
    assert!(manifest.requires(&Permission::ReadFiles));
    assert!(!manifest.requires(&Permission::Network));
    assert_eq!(
        PluginManifest::from_json(&manifest.to_json()).unwrap(),
        manifest
    );
    assert!(manifest.authorize(Permission::ReadFiles, "inspect").is_ok());
    assert!(matches!(
        manifest.authorize(Permission::Network, "fetch"),
        Err(WorkflowError::PermissionDenied { .. })
    ));
}

#[test]
fn conditional_step_must_declare_its_condition_dependency() {
    let mut step = Step::new("convert", "convert");
    step.condition = Condition::PreviousSucceeded("inspect".into());
    let workflow = Workflow {
        id: "conditional".into(),
        name: "Conditional".into(),
        version: 1,
        steps: vec![Step::new("inspect", "inspect"), step],
    };
    assert!(matches!(
        workflow.validate(),
        Err(WorkflowError::InvalidCondition(_))
    ));
}

#[test]
fn cancellation_is_rechecked_after_executor_returns() {
    let workflow = Workflow {
        id: "cancel-after".into(),
        name: "Cancel after".into(),
        version: 1,
        steps: vec![Step::new("one", "inspect"), Step::new("two", "convert")],
    };
    let cancelled = Cell::new(false);
    let token = CellToken {
        cancelled: &cancelled,
    };
    let mut executor = CancelsAfterFirst {
        calls: 0,
        cancelled: &cancelled,
    };
    let report = execute(&workflow, &BTreeMap::new(), &token, &mut executor).unwrap();
    assert!(report.cancelled);
    assert_eq!(report.statuses["one"], StepStatus::Cancelled);
    assert!(!report.statuses.contains_key("two"));
}
