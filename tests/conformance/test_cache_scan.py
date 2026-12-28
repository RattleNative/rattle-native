"""Validate the staged scan and paired comparisons without a compositor."""
from contextlib import closing
from pathlib import Path
import sqlite3
import unittest
from unittest.mock import patch

import cache_scan as scan
from test_cache_cold import group


class ScanTest(unittest.TestCase):
    def test_change_only_the_full_scan(self):
        src = Path(__file__).resolve().parents[2] / "runtime/rattle/paging/sqlite/short.rt"
        original = src.read_text()
        staged = scan.alternate(original)
        self.assertEqual(staged.count("NOT INDEXED"), 1)
        self.assertEqual(staged.replace(" NOT INDEXED", ""), original)
        self.assertIn('"{} ORDER BY position LIMIT {}"', staged)
        for text in (staged, original * 2):
            with self.assertRaises(ValueError):
                scan.alternate(text)

    def test_compare_all_columns_and_require_distinct_plans(self):
        with closing(sqlite3.connect(":memory:")) as db, patch.object(scan, "LARGE_ROWS", 3):
            db.executescript("""
                CREATE TABLE records(id INTEGER PRIMARY KEY, position, f0_author, f1_pages, f2_title, f3_z00);
                INSERT INTO records VALUES (100, 1, 'Ada', 1, 'B', '地'), (1, 2, 'Ada', 2, 'C', '圖'),
                                           (7, 0, 'Ada', 3, 'A', '地圖');
            """)
            with self.assertRaises(AssertionError):
                scan.compare(db)
            db.execute("CREATE UNIQUE INDEX records_position ON records(position)")
            self.assertEqual(scan.compare(db)["rows"], 3)
            with patch.object(scan, "SCAN", scan.SCAN + " DESC"), self.assertRaises(AssertionError):
                scan.compare(db)
            db.execute("DELETE FROM records WHERE id=1")
            with self.assertRaises(AssertionError):
                scan.compare(db)

    def test_pair_by_round_despite_reversal_and_separate_tracing(self):
        plan = list(scan.cases(4))
        self.assertEqual(len(plan), 64)
        self.assertEqual([case[1:] for case in plan[:16]], [case[1:] for case in reversed(plan[16:32])])
        groups = []
        for trial, profile, level, arm in plan:
            g = group(trial, profile, level, arm)
            wave, = g["waves"]
            wave["before"] = dict(wave["before"], refault_file=10)
            wave["after"] = dict(wave["after"], refault_file=12 if arm.endswith("sort") else 15)
            for sample in wave["samples"]:
                if arm.startswith("raw-"):
                    del sample["phases"]
                if arm.endswith("sort"):
                    sample["present_ms"] += trial + 1
            groups.append(g)
        results = scan.summarize(groups, 4)
        self.assertEqual(len(results), 8)
        for name, result in results.items():
            delta = result["sort_minus_index"]
            self.assertEqual(delta["first_all_ms"], 2.5)
            self.assertEqual(delta["refault_file"], -3)
            self.assertEqual("last_step_wall_ms" in delta, name.endswith("_trace"))
        with self.assertRaises(AssertionError):
            scan.summarize(groups[::-1], 4)
        with self.assertRaises(AssertionError):
            scan.summarize(groups[1:], 4)
