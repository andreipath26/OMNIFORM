"""Contract-level checks for the P06 JSON fixtures.

The executable Rust unit tests live with the independently buildable workflow
crate; these tests keep the repository fixtures valid even on machines without
the Rust toolchain installed.
"""

import json
import unittest
from pathlib import Path


ROOT = Path(__file__).parent


def load(name):
    return json.loads((ROOT / name).read_text(encoding="utf-8"))


class WorkflowFixtureTests(unittest.TestCase):
    def test_workflow_fixture_has_a_valid_dag_and_condition(self):
        workflow = load("workflow_cases.json")
        self.assertEqual(workflow["schema_version"], 1)
        steps = workflow["steps"]
        ids = {step["id"] for step in steps}
        self.assertEqual(len(ids), len(steps))
        for step in steps:
            self.assertTrue(step["operation"])
            self.assertTrue(set(step.get("depends_on", ())).issubset(ids))
        self.assertEqual(steps[1]["condition"], {"type": "exists", "key": "inspect"})

    def test_plugin_manifest_declares_only_known_permission_shape(self):
        manifest = load("plugin_manifest.json")
        self.assertEqual(manifest["schema_version"], 1)
        self.assertTrue(manifest["id"] and "/" not in manifest["id"])
        self.assertTrue(manifest["entrypoint"])
        self.assertTrue(
            set(manifest["permissions"]).issubset(
                {"file_read", "file_write", "network", "execute_process", "system_integration"}
            )
        )


if __name__ == "__main__":
    unittest.main()
