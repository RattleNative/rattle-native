"""Check worker staging, release order and the comparison schedule."""
from collections import Counter
from itertools import pairwise, permutations
from pathlib import Path
import shutil
import tempfile
import unittest

from cache_worker import ARMS, ORDERS, check_trace, replace_once, stage


class WorkerTest(unittest.TestCase):
    def test_every_position_and_predecessor_once_per_four_rounds(self):
        for row in ORDERS:
            self.assertCountEqual(row, ARMS)
        for column in zip(*ORDERS, strict=True):
            self.assertCountEqual(column, ARMS)
        edges = Counter(pair for row in ORDERS for pair in pairwise(row))
        self.assertEqual(edges, Counter(permutations(ARMS, 2)))

    def test_release_belongs_to_first_successful_overflow(self):
        limit = "text cache limit 8388608"
        call, done, applied = "worker release 1", "worker ns 1 123", "query applied 1"
        check_trace([limit, call, done, applied, "worker ns 2 987", "query applied 2"], True)
        check_trace([limit, "text auto defer 16384 8060864", done, applied], False)
        for lines in ([limit, done, applied], [call, limit, done, applied],
                      [limit, done, call, applied], [limit, call, done, applied, call],
                      [limit, "worker release 2", done, applied]):
            with self.subTest(lines=lines), self.assertRaises(AssertionError):
                check_trace(lines, True)
        with self.assertRaises(AssertionError):
            check_trace([limit, call, done, applied], False)

    def test_only_terminal_branch_signals_and_worker_consumes_before_unwatch(self):
        original = Path(__file__).resolve().parents[2] / "runtime/rattle/paging"
        with tempfile.TemporaryDirectory() as tmp:
            workers = {}
            for arm in ("on", "off", "trace"):
                src = Path(tmp) / arm
                (src / "sqlite").mkdir(parents=True)
                for path in ("filter.rt", "sqlite/short.rt"):
                    shutil.copyfile(original / path, src / path)
                stage(src, arm)
                short = (src / "sqlite/short.rt").read_text()
                self.assertNotIn("release_kept", short)
                self.assertEqual(short.count("self.next_cache = CacheHint::Rejected;"), 1)
                self.assertIn("CacheHint::Rejected;\n                        TextCache::Off", short)
                self.assertIn("self.next_cache = CacheHint::Measure;\n        matches!(self.cache_policy, CachePolicy::Adaptive)", short)
                worker = workers[arm] = (src / "filter.rt").read_text()
                sequence = ["let result = prepare(", ".take_rejected_build()", "result.is_ok()",
                            "paged_cancelled(generation)", "release_kept()", "paged_unwatch(page."]
                start = 0
                for item in sequence:
                    start = worker.index(item, start) + len(item)
                self.assertEqual(worker.count("release_kept()"), 1)
            self.assertEqual(workers["on"].replace("let enabled = true;", "let enabled = false;"),
                             workers["off"])
            self.assertNotIn("worker release", workers["on"])
            self.assertIn("worker release", workers["trace"])

    def test_missing_or_duplicate_anchors_fail(self):
        for src in ("none", "target target"):
            with self.assertRaises(ValueError):
                replace_once(src, "target", "new")
