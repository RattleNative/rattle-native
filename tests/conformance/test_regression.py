"""Exercise the receipt report gate without building a Rattle image."""
import json
from pathlib import Path
import tempfile
import unittest

from regression import report


class RegressionReport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.run_dir = Path(temp.name)
        faults = ["after", "before", "veto"]
        for suite, field, values, cases in [
            ("retry", "action", ["redo", "paste", "undo"], faults),
            ("retention", "rule", ["age", "count"], ["hold", *faults]),
            ("segment", "size", ["64", "32"], faults),
        ]:
            rows = [f"{value},{case}" for value in values for case in cases]
            self.write(suite, [field + ",fault", *rows])
        self.write("schedule", ["fault", "none", *faults])
        self.write("adaptive-retention", ["fault", *faults])
        self.summary = self.run_dir / "regression.json"

    def write(self, suite, lines):
        path = self.run_dir / suite / "recovery.csv"
        path.parent.mkdir(exist_ok=True)
        path.write_text("\n".join(lines) + "\n")

    def test_complete_unordered_reports(self):
        report(self.run_dir)
        summary = json.loads(self.summary.read_text())
        self.assertEqual(summary["recovery_cases"], {
            "retry": 9, "retention": 8, "schedule": 4, "segment": 6, "adaptive-retention": 3,
        })
        self.assertEqual(summary["controls"], ["no-receipts", "inline", "whole192"])

    def check_rejected(self):
        with self.assertRaises(AssertionError):
            report(self.run_dir)
        self.assertFalse(self.summary.exists())

    def test_missing_suite(self):
        (self.run_dir / "retry/recovery.csv").unlink()
        self.check_rejected()

    def test_missing_case(self):
        self.write("schedule", ["fault", "before", "after", "veto"])
        self.check_rejected()

    def test_duplicate_replacing_an_expected_case(self):
        self.write("adaptive-retention", ["fault", "before", "after", "after"])
        self.check_rejected()

    def test_benchmark_output(self):
        (self.run_dir / "segment/timing.csv").touch()
        self.check_rejected()
