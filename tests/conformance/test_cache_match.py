"""Cover staging, the independent stride oracle and three-reader scheduling."""
from contextlib import closing
from itertools import permutations
from pathlib import Path
import sqlite3
import unittest

import cache_match as match
from cache_match_check import expected, instrument_match
from cache_pressure import SCAN_ARMS
from test_cache_cold import group


def sample(trial, profile, level, arm):
    g = group(0, profile, level, arm)
    g["trial"] = trial
    wave, = g["waves"]
    cost = {"raw-index": 9, "raw-sort": 5, "raw-match": trial}[arm]
    wave["before"] = dict(wave["before"], refault_file=5)
    wave["after"] = dict(wave["after"], peak=1024 * cost, refault_file=5 + cost)
    for s in wave["samples"]:
        del s["phases"]
        s["present_ms"] += cost
    return g


class MatchTest(unittest.TestCase):
    def test_install_once_and_keep_the_ordered_build(self):
        src = Path(__file__).resolve().parents[2] / "runtime/rattle/paging/sqlite/short.rt"
        original = src.read_text()
        candidate = match.match_only(original)
        self.assertEqual(candidate.count("self.scan_hits("), 1)
        self.assertTrue(candidate.replace(match.HOOK, "").startswith(original))
        self.assertNotIn("match_checkpoint", candidate)
        self.assertIn("match_checkpoint();", instrument_match(original))
        for text in (candidate, "", original * 2):
            with self.assertRaises(ValueError):
                match.match_only(text)

    def test_stride_includes_leading_nonmatches_and_excludes_trailing_rows(self):
        with closing(sqlite3.connect(":memory:")) as db:
            db.execute("CREATE TABLE records(position, id, f2_title, f0_author, f1_pages, f3_z00)")
            db.executemany("INSERT INTO records VALUES(?, ?, 'B', 'Ada', 3, ?)",
                           [(i, 10 - i, "地" if i in (2, 4) else "圖") for i in reversed(range(9))])
            rows, gap = expected(db, "地")
            self.assertEqual([row[0] for row in rows], ["8", "6"])
            self.assertEqual(gap, 3)
            self.assertEqual(expected(db, "乾"), ([], 0))

    def test_all_orders_per_profile_and_both_limits(self):
        for rounds in (0, 2, 4, 8):
            with self.assertRaises(ValueError):
                list(match.cases(rounds))
        plan = list(match.cases(6))
        self.assertEqual(len(plan), 72)
        for p, level in match.CASES:
            orders = [tuple(a for t, name, limit, a in plan if (t, name, limit) == (i, p, level))
                      for i in range(6)]
            self.assertCountEqual(orders, permutations(("raw-index", "raw-sort", "raw-match")))
            self.assertTrue(all(arm in SCAN_ARMS for arm in orders[0]))

    def test_keep_round_pairs_and_suppress_incomplete_comparisons(self):
        groups = [sample(*case) for case in match.cases(6)]
        results = match.summarize(groups, 6)
        self.assertEqual(len(results), 4)
        for row in results.values():
            self.assertEqual(row["match"]["peak_kib"], 2.5)
            self.assertEqual(row["match_minus_index"]["first_all_ms"], -6.5)
            self.assertEqual(row["match_minus_sort"]["refault_file"], -2.5)
        groups[2]["waves"][0]["recovery"] = {"at": 5000000123}
        results = match.summarize(groups, 6)
        self.assertEqual(results["two_limited"], {"missed_rounds": {"index": [], "sort": [], "match": [0]}})
        self.assertIn("match_minus_index", results["four_limited"])
        for bad in (groups[1:], groups[::-1], groups[:-1] + groups[:1]):
            with self.assertRaises(AssertionError):
                match.summarize(bad, 6)
