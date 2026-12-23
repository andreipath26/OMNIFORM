import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class ProductionQualificationTests(unittest.TestCase):
    def test_p01_runner_is_explicitly_qualified_in_ci(self):
        workflow = (ROOT / ".github" / "workflows" / "qualification.yml").read_text(encoding="utf-8")
        self.assertIn("p01-qualification:", workflow)
        self.assertIn("p01_job_lifecycle", workflow)
        self.assertIn("streaming_memory.py", workflow)
        self.assertIn("workflow_dispatch:", workflow)

    def test_non_strict_report_is_machine_readable(self):
        with tempfile.TemporaryDirectory() as temp:
            report = Path(temp) / "qualification.json"
            environment = dict(os.environ)
            environment["OMNIFORM_QUALIFICATION_NESTED"] = "1"
            result = subprocess.run(
                [sys.executable, "scripts/production_qualification.py", "--report", str(report)],
                cwd=ROOT, capture_output=True, text=True, check=False, env=environment,
            )
            self.assertTrue(report.is_file(), result.stderr)
            payload = json.loads(report.read_text(encoding="utf-8"))
            self.assertIn("success", payload)
            self.assertGreaterEqual(len(payload["phases"]), 7)
            self.assertIn("python-contracts", {phase["name"] for phase in payload["phases"]})


if __name__ == "__main__":
    unittest.main()

