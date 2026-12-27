"""Check the staged build controls without a Rattle compiler."""
from collections import Counter
from itertools import pairwise, permutations
import unittest

from cache_layout import ARMS, PAIRS, check_code, orders
from cache_release import TERMS, summary, trim_ns


class BuildTest(unittest.TestCase):
    def test_balanced_positions_and_predecessors(self):
        schedule = orders()
        self.assertEqual(len(schedule), 10)
        for row in schedule:
            self.assertCountEqual(row, ARMS)
        for col in zip(*schedule, strict=True):
            self.assertCountEqual(col, ARMS * 2)
        counts = Counter(pair for row in schedule for pair in pairwise(row))
        self.assertEqual(counts, {p: 2 for p in permutations(ARMS, 2)})

    def test_code_sections_differ_only_in_the_switch(self):
        self.assertEqual(check_code(b"abc\x01d", b"abc\x00d"), 3)
        for on, off in [(b"", b""), (b"x", b"x"), (b"x", b"xy"),
                        (b"\0", b"\1"), (b"\1a", b"\0b"), (b"\2", b"\0")]:
            with self.subTest(on=on, off=off), self.assertRaises(ValueError):
                check_code(on, off)

    def test_uninstrumented_builds_and_paired_directions(self):
        rows = []
        for n, arm in enumerate(ARMS):
            with self.assertRaises(AssertionError):
                trim_ns(["trim 1 50"], arm, "limit")
            rows.extend(dict(arm=arm, trial=0, step=step, busy_pct=10, trim_ns=None,
                             growth_kib=n * 10, frame_ms=1, cpu_ms=1) for step in range(1, len(TERMS) + 1))
        result = summary(rows, 1, orders()[0], PAIRS)
        values = result["next"]["growth_kib"]
        self.assertEqual(values["direct_minus_control"]["median"], 10)
        self.assertEqual(values["direct_minus_dormant"]["median"], -10)
        self.assertEqual(values["on_minus_off"]["median"], -10)
