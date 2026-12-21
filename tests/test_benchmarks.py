import json
import tempfile
import unittest
from pathlib import Path

from benchmarks.validate_result import validate


class BenchmarkResultTests(unittest.TestCase):
    def write(self, payload):
        handle = tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False)
        json.dump(payload, handle)
        handle.close()
        self.addCleanup(lambda: Path(handle.name).unlink(missing_ok=True))
        return Path(handle.name)

    def base(self):
        return {
            "schema_version": 2,
            "host": {"platform": "test"},
            "command": ["omniform", "bench"],
            "exit_code": 0,
            "wall_ms": 10.5,
            "max_rss_kib": 42,
            "samples": [{"wall_ms": 10.5, "max_rss_kib": 42}],
        }

    def test_accepts_valid_result_and_thresholds(self):
        self.assertEqual(validate(self.write(self.base()), 20, 100)["wall_ms"], 10.5)

    def test_rejects_failed_or_malformed_result(self):
        failed = self.base()
        failed["exit_code"] = 1
        with self.assertRaises(ValueError):
            validate(self.write(failed))
        malformed = self.base()
        del malformed["host"]
        with self.assertRaises(ValueError):
            validate(self.write(malformed))

    def test_enforces_regression_thresholds(self):
        with self.assertRaises(ValueError):
            validate(self.write(self.base()), 1, None)
        with self.assertRaises(ValueError):
            validate(self.write(self.base()), None, 1)
