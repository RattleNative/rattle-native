"""Check the fixed-allowance matrix and the two larger search fixtures."""
from collections import Counter
import unittest

from cache_limit import action, LARGE_BYTES, LARGE_ROWS, LIMIT
from cache_pressure import MIB, shapes_for
from cache_scale import CASES, large_field, schedule, summarize
from cache_sweep import measure
from test_cache_sweep import repeated


def sample(trial, profile, level, arm):
    case = repeated(trial, "eight", "12m", arm)
    count = {"two": 2, "four": 4, "eight": 8}[profile]
    case.update(profile=profile, level=level, allowance_mib=12.5,
                ceiling=160 + count * 25 * MIB // 2)
    del case["initial"][count:]
    for wave in case["waves"]:
        del wave["samples"][count:]
        del wave["memory"][count:]
        for row in wave["samples"]:
            row["shape"] = level
    return case


class ScaleTest(unittest.TestCase):
    def test_only_the_sample_placement_changes_in_the_large_fixtures(self):
        fields = {}
        for level in ("regular", "short"):
            text = [large_field(level, i) for i in range(LARGE_ROWS)]
            fields[level] = Counter(text)
            sizes = [len(f"Ada Book {i+1:06} {value}".lower().encode()) for i, value in enumerate(text)]
            self.assertEqual(sum(sizes), LARGE_BYTES)
            self.assertGreater(sum(sizes), LIMIT)
            estimated = sum(sizes[:64]) * LARGE_ROWS // 64
            chunked = estimated + LARGE_ROWS * 16 + (LARGE_ROWS // 256) * (24 + 1023)
            self.assertEqual(chunked <= LIMIT, level == "short")
            if level == "regular":
                self.assertGreater(estimated, LIMIT)
            for term in ("地", "圖", "地圖"):
                self.assertEqual([i for i, value in enumerate(text) if term in value],
                                 list(range(LARGE_ROWS - 100, LARGE_ROWS)))
        self.assertEqual(fields["regular"], fields["short"])

    def test_estimate_and_overflow_are_never_interchangeable(self):
        tags = {"short": "text cache limit 8388608", "regular": "text auto budget 18432 9131457"}
        for level, tag in tags.items():
            expected = "limit" if level == "short" else "budget"
            self.assertEqual(action(level, "adaptive", "cold", [tag]), expected)
            self.assertEqual(action(level, "adaptive", "warm", []), "scan")
            for bad in ([], list(tags.values()), [next(x for x in tags.values() if x != tag)]):
                with self.assertRaises(AssertionError):
                    action(level, "adaptive", "cold", bad)
            with self.assertRaises(AssertionError):
                action(level, "adaptive", "warm", [tag])

    def test_each_size_gets_both_orders_and_its_own_pairs(self):
        plan = list(schedule(4, CASES))
        self.assertEqual(len(plan), 72)
        self.assertEqual([x[1:] for x in plan[:18]], [x[1:] for x in reversed(plan[18:36])])
        groups = [sample(*case) for case in plan]
        summary = summarize(groups, 4, CASES)
        self.assertEqual(len(summary), 9)
        for profile, count in (("two", 2), ("four", 4), ("eight", 8)):
            for level in ("over", "short", "regular"):
                self.assertEqual(shapes_for(profile, level), (level,) * count)
                delta = summary[f"{profile}_{level}"]["on_minus_off"]
                self.assertEqual(delta["later_producer_kib"], 2 * count)
        with self.assertRaises(AssertionError):
            summarize(groups[::-1], 4, CASES)

    def test_reject_wrong_limit_missing_window_and_wrong_shape(self):
        for change in ("ceiling", "windows", "shape"):
            group = sample(0, "two", "regular", "on")
            if change == "ceiling":
                group["ceiling"] += 4096
            elif change == "windows":
                group["waves"][5]["memory"].pop()
            else:
                group["waves"][2]["samples"][1]["shape"] = "short"
            with self.subTest(change=change), self.assertRaises(AssertionError):
                measure(group)
