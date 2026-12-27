"""Validate the multi-window memory and timing report without Wayland."""
from pathlib import Path
import unittest
from unittest.mock import Mock, patch

from cache_windows import memory, schedule, snapshot, summarize, totals


def group(trial=0, size=4, mode="default"):
    def sample(pid, value):
        return dict(pid=pid, private_kib=value, pss_kib=value + 10)

    def phase(count, growth):
        return [dict(host=sample(2*i, 100), producer=sample(2*i+1, i + growth)) for i in range(count)]

    cost = 12 if mode == "adaptive" else 4
    return dict(trial=trial, size=size, mode=mode, ready=phase(size, 0), warm=phase(size, cost),
                remaining=phase(max(1, size // 2), cost), closed=[])


class MultiWindowTest(unittest.TestCase):
    def test_private_and_proportional_memory(self):
        rollup = ("1000-2000 ---p 00000000 00:00 0 [rollup]\nRss: 800 kB\n"
                  "Private_Clean: 30 kB\nPrivate_Dirty: 60 kB\nPss: 130 kB\nPss_Anon: 77 kB\n")
        with patch.object(Path, "read_text", return_value=rollup):
            self.assertEqual(memory(10), dict(pid=10, private_kib=90, pss_kib=130))

    def test_growth_uses_only_the_survivors_own_baseline(self):
        stats = totals(group())
        self.assertEqual(stats["growth_kib"], 16)
        self.assertEqual(stats["remaining_growth_kib"], 8)
        self.assertEqual(stats["remaining_producer_pss_kib"], 29)
        self.assertEqual(stats["warm_host_private_kib"], 400)
        self.assertEqual(totals(group(size=1))["remaining_growth_kib"], 4)

    def test_wrong_survivor_duplicate_process_and_incomplete_close(self):
        for phase in ("remaining", "ready", "closed"):
            data = group()
            if phase == "remaining":
                data[phase][0] = data["warm"][-1]
            elif phase == "ready":
                data[phase][1] = data[phase][0]
            else:
                data[phase].append(data["warm"][0])
            with self.subTest(phase=phase), self.assertRaises(AssertionError):
                totals(data)

    def test_closed_snapshot_checks_both_processes(self):
        window = Mock(child=12)
        window.proc.pid, window.proc.returncode = 11, 0
        with patch.object(Path, "exists", side_effect=[False, True]), self.assertRaises(AssertionError):
            snapshot([window], 0)

    def test_pairing_and_missing_search(self):
        for n in (0, 1, 3, 10):
            with self.assertRaises(ValueError):
                list(schedule(n))
        plan = list(schedule(2))
        self.assertEqual(plan[:2], [(0, 1, "default"), (0, 1, "adaptive")])
        self.assertEqual(plan[8:10], [(1, 16, "adaptive"), (1, 16, "default")])
        groups, rows = [], []
        for trial, size, mode in plan:
            groups.append(group(trial, size, mode))
            for case, count in [("cold", size), ("warm", size), ("survivor", max(1, size // 2))]:
                for slot in range(count):
                    ms = (30 if mode == "default" else 10) + slot + trial
                    rows.append(dict(trial=trial, mode=mode, case=case, workload=f"{size}w-{slot}",
                                     present_ms=ms))
        report = summarize(groups, rows, 2)[16]
        self.assertEqual(report["default"]["warm_ms"], 38)
        self.assertEqual(report["adaptive"]["survivor_ms"], 14)
        self.assertEqual(report["paired_delta"]["growth_kib"], 128)
        self.assertEqual(report["paired_delta"]["warm_ms"], -20)
        with self.assertRaises(AssertionError):
            summarize(groups, rows[:-1], 2)
        with self.assertRaises(AssertionError):
            summarize(groups[::-1], rows, 2)
