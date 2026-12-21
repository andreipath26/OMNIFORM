"""Contract-level checks for the P06 JSON fixtures.

The executable Rust unit tests live with the independently buildable workflow
crate; these tests keep the repository fixtures valid even on machines without
the Rust toolchain installed.
"""

import json
from pathlib import Path


ROOT = Path(__file__).parent


def load(name):
    return json.loads((ROOT / name).read_text(encoding="utf-8"))


def test_workflow_fixture_has_a_valid_dag_and_condition():
    workflow = load("workflow_cases.json")
    assert workflow["schema_version"] == 1
    steps = workflow["steps"]
    ids = {step["id"] for step in steps}
    assert len(ids) == len(steps)
    for step in steps:
        assert step["operation"]
        assert set(step.get("depends_on", ())).issubset(ids)
    assert steps[1]["condition"] == {"type": "exists", "key": "inspect"}


def test_plugin_manifest_declares_only_known_permission_shape():
    manifest = load("plugin_manifest.json")
    assert manifest["schema_version"] == 1
    assert manifest["id"] and "/" not in manifest["id"]
    assert manifest["entrypoint"]
    assert set(manifest["permissions"]).issubset(
        {"file_read", "file_write", "network", "execute_process", "system_integration"}
    )
