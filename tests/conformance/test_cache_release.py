"""Check the release experiment's event boundaries and matched comparisons."""
import unittest

from cache_release import ARMS, ORDERS, TERMS, summary, trim_ns


class ReleaseTest(unittest.TestCase):
    def test_only_one_call_between_overflow_and_worker_completion(self):
        limit, done = "text cache limit 8388608", "worker ns 1 42000"
        event, noop = "trim 1 1234", "trim 0 99"
        self.assertEqual(trim_ns([limit, event, done], "release", "limit"), 1234)
        self.assertEqual(trim_ns([limit, noop, done], "keep", "limit"), 99)
        self.assertIsNone(trim_ns([limit, done], "control", "limit"))
        for trace in ([limit, done], [limit, noop, done], [limit, event, event, done],
                      [event, limit, done], [limit, done, event], [limit, "trim 1 -5", done]):
            with self.subTest(trace=trace), self.assertRaises(AssertionError):
                trim_ns(trace, "release", "limit")
        for label in ("budget", "chunked", "flat", "hit", "scan"):
            with self.subTest(label=label):
                self.assertIsNone(trim_ns([done], "release", label))
                with self.assertRaises(AssertionError):
                    trim_ns([event, done], "release", label)
        with self.assertRaises(AssertionError):
            trim_ns([limit, event, done], "control", "limit")

    def test_each_arm_runs_equally_often_in_each_position(self):
        self.assertEqual(len(set(ORDERS)), 6)
        for column in zip(*ORDERS, strict=True):
            self.assertEqual(sorted(column), sorted(ARMS * 2))

    def test_pair_by_round_after_summarizing_each_process(self):
        rows = []
        for trial, (keep, release) in enumerate([(10, 30), (20, 22), (80, 82)]):
            for arm, first in zip(ARMS, (10, keep, release), strict=True):
                for step in range(1, len(TERMS) + 1):
                    elapsed = first if step == 1 else (5 if step == 2 else step)
                    rows.append(dict(arm=arm, trial=trial, step=step, frame_ms=elapsed,
                                     cpu_ms=1, growth_kib=0, busy_pct=15,
                                     trim_ns=33 if arm == "release" and step == 1 else None))
        report = summary(list(reversed(rows)), 3)
        self.assertEqual(report["first"]["frame_ms"]["release_minus_keep"]["median"], 2)
        self.assertEqual(report["next"]["frame_ms"]["keep"]["median"], 5)
        self.assertEqual(report["later"]["frame_ms"]["release"]["median"], 6.5)
        self.assertEqual(report["later"]["cpu_ms"]["control"]["n"], 3)
        self.assertEqual(report["trim_ns"]["release"]["n"], 3)
        for invalid in (rows[:-1], rows[:-1] + [rows[0]]):
            with self.assertRaises(AssertionError):
                summary(invalid, 3)
