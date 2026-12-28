"""Validate dense scheduling and bitmap evidence without a compiler or display."""
from itertools import permutations
from pathlib import Path
import unittest

from cache_bitmap import bitmap
from cache_bitmap_check import check_bitmap, instrument_bitmap
from cache_match import CASES, HOOK, UNORDERED, cases, summarize
from cache_pressure import DENSE_ARMS, SCAN_ARMS, result
from test_cache_match import sample


class BitmapTest(unittest.TestCase):
    def test_staged_reader_keeps_ordered_fallback_and_separates_probe(self):
        src = Path(__file__).resolve().parents[2] / "runtime/rattle/paging/sqlite/short.rt"
        original = src.read_text()
        staged = bitmap(original)
        self.assertEqual(staged.count(HOOK), 1)
        self.assertTrue(staged.replace(HOOK, "").startswith(original))
        self.assertNotIn("match_checkpoint", staged)
        self.assertIn("match_checkpoint();", instrument_bitmap(original))
        for invalid in ("", staged, original * 2):
            with self.assertRaises(ValueError):
                bitmap(invalid)

    def test_require_exact_bytes_tail_gap_and_bounded_page(self):
        rows = [(str(i),) for i in range(100000, 0, -1)]
        lines = ["full scan " + UNORDERED, "page 0 100000 24 0", "sqlite misses 3036 spill 0",
                 "bitmap 12500 12500 100000 1 1 24 24"]
        check_bitmap(lines, rows, 1, 100000)
        for i, bad in enumerate((12499, 25000, 99999, 100000, 2, 23, 25), 1):
            fields = lines[-1].split()
            fields[i] = str(bad)
            with self.subTest(field=i), self.assertRaises(AssertionError):
                check_bitmap(lines[:-1] + [" ".join(fields)], rows, 1, 100000)
        with self.assertRaises(AssertionError):
            check_bitmap(lines + [lines[0]], rows, 1, 100000)
        with self.assertRaises(AssertionError):
            check_bitmap(lines[:2] + ["sqlite misses 3036 spill 1"] + lines[3:], rows, 1, 100000)
        check_bitmap([lines[0], "page 0 0 0 0", lines[2], "bitmap 2 2 0 0 0 0 24"], [], 0, 9)

    def test_only_count_the_dense_page_after_application(self):
        lines = ["page 0 18432 24 0", "query queued 1", "query expedited 1", "query start 1",
                 "barrier 1 1", "span 1 1 120 210 85", "text cache limit 8388608",
                 "query applied 1", "page 0 100 24 0", "query state 0 pixels 100 via notify"]
        with self.assertRaises(AssertionError):
            result(lines, 1, 100, 300, 500, "short", 18432)
        lines[-2] = lines[0]
        self.assertEqual(result(lines, 1, 100, 300, 500, "short", 18432)["action"], "limit")
        with self.assertRaises(AssertionError):
            result(lines, 1, 100, 300, 500, "short")

    def test_three_dense_arms_share_deadlines_and_paired_rounds(self):
        plan = list(cases(6, dense=True))
        self.assertEqual(len(plan), 72)
        self.assertTrue(set(DENSE_ARMS) <= set(SCAN_ARMS))
        for profile, level in CASES:
            orders = [tuple(a for t, p, l, a in plan if (t, p, l) == (i, profile, level)) for i in range(6)]
            self.assertCountEqual(orders, permutations(("dense-index", "dense-match", "dense-bitmap")))
        groups = []
        for trial, profile, level, arm in plan:
            surrogate = {"dense-index": "raw-index", "dense-match": "raw-sort", "dense-bitmap": "raw-match"}
            groups.append(dict(sample(trial, profile, level, surrogate[arm]), arm=arm, terms=["a"]))
        summaries = summarize(groups, 6, dense=True)
        for row in summaries.values():
            self.assertEqual(row["bitmap_minus_index"]["first_all_ms"], -6.5)
            self.assertEqual(row["bitmap_minus_match"]["refault_file"], -2.5)
        groups[2]["waves"][0]["samples"][0]["present_ms"] = 5000
        limited = summarize(groups, 6, dense=True)["two_limited"]
        self.assertEqual(limited, {"missed_rounds": {"index": [], "match": [], "bitmap": [0]}})
        groups[0]["terms"] = ["地"]
        with self.assertRaises(AssertionError):
            summarize(groups, 6, dense=True)
