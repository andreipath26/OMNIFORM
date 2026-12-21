"""Portable contract tests for the P08 security policy surface."""
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class SecurityContractTests(unittest.TestCase):
    def test_library_has_required_policy_modules(self):
        source = (ROOT / "crates/security/src/lib.rs").read_text(encoding="utf-8")
        for symbol in ("validate_relative_path", "validate_archive_member", "ProviderCommandPolicy", "ResourceBudget", "create_secure_temp_dir", "redact_secrets"):
            with self.subTest(symbol=symbol):
                self.assertIn(symbol, source)

    def test_benchmark_definitions_are_machine_readable(self):
        data = json.loads((ROOT / "benchmarks/security_benchmarks.json").read_text(encoding="utf-8"))
        self.assertGreaterEqual(len(data["scenarios"]), 6)
        self.assertEqual({scenario["name"] for scenario in data["scenarios"]}, {"path", "archive", "command", "budget", "temp", "redaction"})


if __name__ == "__main__":
    unittest.main()
