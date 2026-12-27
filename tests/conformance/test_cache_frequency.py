"""Verify frequency comparisons without launching a compositor."""
from collections import Counter
from itertools import permutations
import unittest
from unittest.mock import Mock

from cache_frequency import FrequencySession, MODES, WORKLOADS, schedule, summarize
from cache_window import cache_action, sample


class FrequencyTest(unittest.TestCase):
    def test_balanced_orders_and_fresh_windows(self):
        for rounds in (0, 2, 7, 54):
            with self.assertRaises(ValueError):
                list(schedule(rounds))
        plan = list(schedule(12))
        self.assertEqual(len(plan), 144)
        for name in WORKLOADS:
            orders = [tuple(mode for trial, mode, group in plan if group == name and trial == i)
                      for i in range(12)]
            self.assertEqual(Counter(orders), Counter({order: 2 for order in permutations(MODES)}))

    def test_independent_search_sequences(self):
        for name, cases in [("one", ["cold"]), ("two", ["cold", "warm"]),
                            ("three", ["cold", "warm", "third"]), ("indexed", ["fts1", "fts2", "fts3"])]:
            session = Mock(workload=name)
            FrequencySession.searches(session)
            self.assertEqual([call.args[0] for call in session.search.call_args_list], cases)
            self.assertTrue(all(call.kwargs["count"] == 100 for call in session.search.call_args_list))
            session.batch.assert_not_called()

    def test_second_scans_then_builds_then_hits(self):
        build = ["text cache built 100000 3200000"]
        hit = ["text cache hit 100000"]
        self.assertEqual(cache_action("second", "cold", []), "scan")
        self.assertEqual(cache_action("second", "warm", build), "build")
        self.assertEqual(cache_action("second", "third", hit), "hit")
        for case, tags in [("cold", build), ("warm", hit), ("warm", []), ("third", build),
                           ("warm", ["text adaptive chunked"] + build)]:
            with self.subTest(case=case, tags=tags), self.assertRaises(AssertionError):
                cache_action("second", case, tags)

    def test_fts_only_rejects_scans_and_cache_activity(self):
        trace = ["input key 100", "query queued 3", "input key 200", "query expedited 3",
                 "query start 3", "query applied 3", "page 0 100 24 1", "query state 0 pixels 123 via notify"]
        for mode in MODES:
            result = sample(mode, "fts1", trace, 300, 400, count=100)
            self.assertEqual(result["action"], "fts")
            for invalid in [trace + ["text cache hit 100000"], trace[:6] + ["page 0 100 24 0"] + trace[7:],
                            trace[:3] + trace[4:]]:
                with self.subTest(mode=mode, invalid=invalid), self.assertRaises(AssertionError):
                    sample(mode, "fts1", invalid, 300, 400, count=100)

    def test_total_before_median_and_final_memory(self):
        rows = []
        for trial, mode, name in schedule(6):
            for i, (case, _) in enumerate(WORKLOADS[name]):
                # Different slow step in each session. Every three-step sum is 120.
                ms = (100 if trial % 3 == i else 10) - MODES.index(mode)
                rows.append(dict(trial=trial, mode=mode, workload=name, case=case, present_ms=ms,
                                 producer_kib=80+i, growth_kib=i, host_kib=200))
        result = summarize(rows, 6)
        self.assertEqual(result["three"]["default"]["total_ms"], 120)
        self.assertEqual(result["three"]["second"]["paired_delta_ms"], -3)
        self.assertEqual(result["three"]["adaptive"]["faster_than_default"], 6)
        self.assertEqual(result["two"]["second"]["final"]["producer_kib"], 81)
        self.assertEqual(result["one"]["adaptive"]["final"]["growth_kib"], 0)
        with self.assertRaises(AssertionError):
            summarize(rows[:-1], 6)
        rows[0], rows[1] = rows[1], rows[0]
        with self.assertRaises(AssertionError):
            summarize(rows, 6)
