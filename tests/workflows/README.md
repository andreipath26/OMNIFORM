# Workflow contract fixtures

These fixtures exercise the P06 JSON contracts without coupling them to a UI or
provider implementation. `workflow_cases.json` covers DAG dependencies and a
conditional step; `plugin_manifest.json` covers the manifest permission model.

The Rust crate tests additionally cover cycle detection, JSON round trips,
cancellation before execution, conditional skipping, and permission queries.
