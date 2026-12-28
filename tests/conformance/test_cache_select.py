"""Exercise the staged selector and its evidence checks without a Rattle build."""
from contextlib import closing
from pathlib import Path
import sqlite3
import unittest

from cache_select import PREDICTION, SELECT, instrument_select, select_scan
from cache_select_check import ORDERED, UNORDERED, evidence, ranges, samples


class SelectTest(unittest.TestCase):
    def test_selection_only_replaces_the_prediction(self):
        src = Path(__file__).resolve().parents[2] / "runtime/rattle/paging/sqlite/short.rt"
        original = src.read_text()
        staged = select_scan(original)
        self.assertTrue(staged.replace(SELECT, PREDICTION).startswith(original))
        self.assertNotIn("select_checkpoint", staged)
        self.assertIn("select_checkpoint();", instrument_select(original))
        self.assertIn("plan.map(Storage::new)", staged)
        self.assertIn("bytes <= LIMIT || pending.is_some()", staged)
        for invalid in ("", staged, original * 2):
            with self.assertRaises(ValueError):
                select_scan(invalid)

    def test_three_disjoint_ranges_include_both_ends(self):
        for n in (0, 64, 191):
            self.assertEqual(ranges(n), ())
        for n, center in ((192, 64), (193, 64), (18432, 9184), (100000, 49968)):
            self.assertEqual(ranges(n), (0, center, n - 64))
            positions = {i for start in ranges(n) for i in range(start, start + 64)}
            self.assertEqual(len(positions), 192)
            self.assertEqual((min(positions), max(positions)), (0, n - 1))

    def test_sample_bytes_follow_position_and_include_hidden_lowercase_utf8(self):
        with closing(sqlite3.connect(":memory:")) as db:
            db.execute("CREATE TABLE records(position INTEGER UNIQUE, f0_author, f2_title, f3_z00)")
            db.executemany("INSERT INTO records VALUES(?, 'A', '地', 'İ')", [(i,) for i in reversed(range(1000))])
            # A space, a three-byte title, another space and i + combining dot follow the author.
            expected = ["sample 0 576", "sample 468 1152", "sample 936 1728", "estimate 1000 9000"]
            self.assertEqual(samples(db), expected)
            db.execute("UPDATE records SET f3_z00='long unsampled value' WHERE position=467")
            self.assertEqual(samples(db), expected)
            db.execute("UPDATE records SET f3_z00='' WHERE position=468")
            self.assertEqual(samples(db), ["sample 0 576", "sample 468 1149", "sample 936 1725",
                                           "estimate 1000 8984"])

    def test_reject_incomplete_or_inconsistent_fallback(self):
        oracle = ["sample 0 24576", "sample 9184 56188", "sample 18368 88057", "estimate 18432 8453472"]
        lines = oracle + ["full scan " + UNORDERED, "full scan " + ORDERED, "text cache built 18432 1249685",
                          "sqlite misses 21242 spill 0"]
        self.assertEqual(evidence(lines, "over", "select", oracle)["scans"], 2)
        for i in range(7):
            with self.subTest(missing=i), self.assertRaises(AssertionError):
                evidence(lines[:i] + lines[i+1:], "over", "select", oracle)
        with self.assertRaises(AssertionError):
            evidence(lines[:-1] + ["sqlite misses 21242 spill 1"], "over", "select", oracle)
        with self.assertRaises(AssertionError):
            evidence(lines, "fits", "select", oracle)
        with self.assertRaises(AssertionError):
            evidence(lines, "over", "bitmap", oracle)
