"""Check the group analysis and barrier protocol without SDL or systemd."""
from copy import deepcopy
import unittest

from cache_pressure import PROFILES, metrics, overlap, result, schedule, summarize


def group(trial, profile, level, arm):
    shapes = PROFILES[profile]
    initial = [dict(host=dict(pid=i*2, private_kib=50), producer=dict(pid=i*2+1, private_kib=100))
               for i in range(len(shapes))]
    waves = []
    for step in (1, 2, 3):
        memory = deepcopy(initial)
        cost = [(10, 30), (20, 22), (80, 82), (5, 7)][trial][arm == "on"]
        for window, shape in zip(memory, shapes, strict=True):
            window["producer"]["private_kib"] += cost if shape == "over" else 3
        stats = dict(pgsteal=0, some_us=0, full_us=0, events=dict(high=0))
        samples = [dict(shape=shape, start=10, end=1000010, via="notify", cpu_ms=1,
                        worker_ms=1, present_ms=20 if shape == "over" else 10) for shape in shapes]
        waves.append(dict(step=step, samples=samples, memory=memory, before=stats, after=stats,
                          overlap_ms=1, busy_pct=5))
    return dict(trial=trial, profile=profile, arm=arm, level=level, waves=waves, initial=initial)


class PressureTest(unittest.TestCase):
    def test_balance_both_orders_and_reject_bad_counts(self):
        for n in (0, 1, 3, 9):
            with self.assertRaises(ValueError):
                list(schedule(n))
        first, second = [[r[1:] for r in schedule(2) if r[0] == trial] for trial in range(2)]
        self.assertEqual(len(set(first)), 4 * len(PROFILES))
        self.assertEqual(first, list(reversed(second)))

    def test_all_workers_must_overlap(self):
        samples = [dict(start=1, end=9000001), dict(start=3000001, end=10000001)]
        self.assertEqual(overlap(samples), 6)
        with self.assertRaises(AssertionError):
            overlap(samples + [dict(start=9000001, end=10500000)])

    def test_only_matching_generation_and_final_result_are_timed(self):
        lines = ["query queued 3", "query queued 4", "query expedited 4", "query start 4",
                 "barrier 3 4", "span 3 4 110 200 80", "query applied 4", "page 0 100 24 0",
                 "query state 0 pixels 100 via notify"]
        row = result(lines, 3, 100, 300, 500, "over")
        self.assertEqual(row["worker_ms"], 90/1e6)
        self.assertEqual(row["present_ms"], 400/1e6)
        self.assertEqual(row["action"], "scan")
        for index, replacement in [(2, "query expedited 3"), (4, "barrier 1 4"),
                                   (5, "span 3 4 90 120 20"), (5, "span 3 4 110 310 80"),
                                   (6, "query applied 3"), (7, "page 0 99 24 0")]:
            with self.subTest(index=index), self.assertRaises(AssertionError):
                result(lines[:index] + [replacement] + lines[index+1:], 3, 100, 300, 500, "over")
        with self.assertRaises(AssertionError):
            result(lines + ["text cache limit 8388608"], 3, 100, 300, 500, "over")

    def test_group_identity_and_per_round_differences(self):
        groups = [group(*case) for case in schedule(4)]
        summary = summarize(groups, 4)
        mixed = summary["mixed_normal"]
        self.assertEqual(mixed["off"]["last_budget_present_ms"], 10)
        self.assertEqual(mixed["off"]["last_over_present_ms"], 20)
        self.assertEqual(mixed["on_minus_off"]["last_producer_kib"], 8)
        self.assertEqual(summary["eight_high"]["on_minus_off"]["first_producer_kib"], 16)
        with self.assertRaises(AssertionError):
            summarize(groups[:-1], 4)
        groups[0]["waves"][2]["memory"][1]["producer"]["pid"] = 91
        with self.assertRaises(AssertionError):
            metrics(groups[0])
