"""Check cold-search phase accounting and A/A ordering without a compositor."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import cache_cold as cold
from test_cache_scale import sample


def records():
    calls = [2, 1, 18433, 18432, 18432, 1, 18432, 1, 1]
    return [f"cold phase {i} {n} 100000 50000 {10 + i * 100000} 100" for i, n in enumerate(calls)]


def group(trial, profile, level, arm):
    g = sample(trial, profile, "short", arm)
    g.update(level=level, terms=["地"], waves=g["waves"][:1])
    if level == "open":
        g.update(at_limit=None, allowance_mib=None, ceiling=None)
    wave, = g["waves"]
    wave["gate"] = 0
    for i, s in enumerate(wave["samples"]):
        s["present_ms"] = 10 + i + (trial + 1 if arm == "on" else 0)
        if level in ("open", "timed"):
            s["phases"] = cold.phases(records(), s)
    return g


class ColdTest(unittest.TestCase):
    def test_trace_requires_all_rows_and_one_discard_and_release_interval(self):
        item = dict(start=10, end=1000010, cpu_ms=1)
        self.assertEqual(tuple(cold.phases(records(), item)), cold.PHASES)
        for i, line in [(2, "cold phase 2 18432 100000 50000 10 100"),
                        (5, "cold phase 5 2 100000 50000 10 100"),
                        (8, "cold phase 8 1 100000 50000 1000000 100"),
                        (8, "cold phase 8 1 200001 50000 10 100")]:
            bad = records()
            bad[i] = line
            with self.subTest(line=line), self.assertRaises(AssertionError):
                cold.phases(bad, item)
        with self.assertRaises(ValueError):
            cold.phases(records()[:-1], item)
        with self.assertRaises(AssertionError):
            cold.phases(records(), dict(item, cpu_ms=0.4))

    def test_reverse_the_slot_order_only_for_identical_executables(self):
        groups = [group(*case) for case in cold.schedule(4, cold.CASES)]
        summary = cold.summarize(groups, 4)
        for key in ("two_sameon", "four_sameoff"):
            self.assertEqual(summary[key]["second_minus_first_ms"], [1, -2, 3, -4])
            self.assertEqual(summary[key]["median_abs_ms"], 2.5)
        self.assertEqual(summary["two_timed"]["on_minus_off"]["first_all_ms"], 2.5)
        self.assertEqual(summary["four_open"]["on"]["last_release_wall_ms"], 0.1)
        with self.assertRaises(AssertionError):
            cold.summarize(groups[:-1], 4)

    def test_validate_limit_and_last_presentation(self):
        g = group(0, "two", "timed", "on")
        g["waves"][0]["samples"][1]["worker_ms"] = 1.25
        self.assertEqual(cold.measure(g)["last_worker_ms"], 1.25)
        for field, value in (("terms", ["圖"]), ("ceiling", None), ("allowance_mib", 13)):
            with self.subTest(field=field), self.assertRaises(AssertionError):
                cold.measure(dict(g, **{field: value}))

    def test_original_readers_are_reused_in_both_aa_slots(self):
        with TemporaryDirectory() as tmp:
            source, run = Path(tmp)/"scale", Path(tmp)/"cold"
            for arm in ("on", "off"):
                raw = source/arm/"short"
                raw.mkdir(parents=True)
                (raw/"book-software").write_text(arm)
                (run/arm).mkdir(parents=True)
                (run/arm/"desktop").write_text("timed " + arm)
            with patch.object(cold, "inputs", return_value={}), patch.object(cold, "build", return_value=1):
                cold.stage(source, run)
            for arm in ("on", "off"):
                binary = source/arm/"short/book-software"
                for slot in ("on", "off"):
                    self.assertTrue((run/("same"+arm)/slot/"short/book-software").samefile(binary))
                self.assertFalse((run/arm/"short/book-software").samefile(binary))
