# Workflow contract fixtures

These fixtures exercise the P06 JSON contracts without coupling them to a UI or
provider implementation. `workflow_cases.json` covers DAG dependencies and a
conditional step; `plugin_manifest.json` covers the manifest permission model.

The Rust crate tests additionally cover cycle detection, JSON round trips,
cancellation before execution, conditional skipping, and permission queries.
They also cover restart-safe folder-watch snapshots, schedule persistence and
due tracking, plugin entrypoint containment, and the worker IPC contract.
Actual WASM execution is capability-gated: install `wasmtime` on the target
machine to run modules; missing runtimes fail closed.
