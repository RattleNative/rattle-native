"""Validate paired cache traces independently of the Rattle build."""
import csv
from pathlib import Path
import tempfile
import unittest

from cache_soak import compare_buffers, sessions


class BufferComparison(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "events.csv"
        self.rows = []
        for shape in ("mixed", "16384x492"):
            for slot, name in enumerate(("baseline-1", "candidate-1", "candidate-2", "baseline-2")):
                for i in range(15):
                    cycle, phase = divmod(i - 1, 7)
                    actions = {5: "fts-patch", 6: "hit"} if shape == "mixed" else {4: "blocks", 5: "retired"}
                    action = actions.get(phase, "flat")
                    self.rows.append([shape, name, cycle + 1, i, phase, action, 1, 100,
                                      1000 * slot + i, i / 2])

    def compare(self):
        with self.path.open("w", newline="") as stream:
            writer = csv.writer(stream)
            writer.writerow("shape session cycle commits phase action matches reserved private_kib cpu_ms".split())
            writer.writerows(self.rows)
        return compare_buffers(self.path, 2)

    def test_order_and_observations(self):
        self.assertEqual([exe for _, _, exe in sessions("new", "old")], ["old", "new", "new", "old"])
        self.assertEqual([policy for _, policy, _ in sessions("new", None)], ["auto", "adaptive"])
        metrics = self.compare()
        self.assertEqual(metrics["mixed/candidate-1"], dict(block_kib=1014, block_cpu_ms=7, retired_kib=1013))
        self.assertEqual(metrics["16384x492/baseline-2"], dict(block_kib=3012, block_cpu_ms=6, retired_kib=3013))

    def test_capacity_drift_outside_summary_window(self):
        self.rows[16][7] += 1
        with self.assertRaises(AssertionError):
            self.compare()

    def test_changed_decision(self):
        self.rows[-2][5] = "flat"
        with self.assertRaises(AssertionError):
            self.compare()

    def test_missing_checkpoint(self):
        self.rows.pop()
        with self.assertRaises(AssertionError):
            self.compare()
