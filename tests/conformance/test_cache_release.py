"""Check the release experiment's event boundaries and matched comparisons."""
import unittest

from cache_release import ARMS, ORDERS, TERMS, retry_action, retry_field, summary, trim_ns


class ReleaseTest(unittest.TestCase):
    def test_blocks_overflow_only_at_last_row_and_flat_fits(self):
        bodies = [f"Ada Book {pos + 1:06} {retry_field(pos)}" for pos in range(16384)]
        self.assertEqual([i for i, s in enumerate(bodies) if "地圖" in s], list(range(16284, 16384)))
        self.assertTrue(all(len(retry_field(i).encode()) <= 512 for i in range(len(bodies))))
        widths = [len(s.lower().encode()) for s in bodies]
        self.assertEqual(sum(widths[:64]) * 256, 7208960)
        self.assertEqual(sum(widths), 8060864)
        self.assertEqual(sum(widths) + 16 * len(widths) + 65535, 8388608 - 65)
        for rows, growth, expected in [(256, 1024, 8388608 + 64), (16384, 65536, 8387498)]:
            reserved = 16 * len(widths) + (64 * 24 if rows == 256 else 0)
            for i, size in enumerate(widths):
                self.assertLessEqual(reserved, 8388608)
                if i % rows == 0:
                    left = 0
                if left < size:
                    reserved += max(growth, size) - left
                    left = max(growth, size)
                left -= size
            self.assertEqual(reserved, expected)

    def test_retry_requires_limit_then_flat_then_hits(self):
        limit = "text cache limit 8388608"
        defer = "text auto defer 16384 8060864"
        trim = "trim 1 500"
        done = "worker ns 1 42000"
        first = [limit, trim, defer, done]
        flat = ["text adaptive flat", "text cache built 16384 8387498"]
        hit = ["text cache hit 16384"]
        self.assertEqual(retry_action(1, first), "defer")
        self.assertEqual(trim_ns(first, "release", "defer"), 500)
        self.assertEqual(retry_action(2, flat), "flat")
        self.assertEqual(retry_action(3, hit), "hit")
        for step, lines in [(1, [limit]), (1, [defer, limit]), (2, hit), (2, []),
                            (2, first), (2, [flat[0], "text cache built 16384 8387499"]),
                            (3, flat), (10, [])]:
            with self.subTest(step=step, lines=lines), self.assertRaises(AssertionError):
                retry_action(step, lines)
        with self.assertRaises(AssertionError):
            trim_ns([limit, defer, trim, done], "release", "defer")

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
