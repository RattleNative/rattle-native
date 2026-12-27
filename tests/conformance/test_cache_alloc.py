"""Check allocation samples and paired controls without a Rattle toolchain."""
import unittest

from cache_alloc import METRICS, MODES, paired, release_effect, samples, validate


class AllocatorTest(unittest.TestCase):
    def test_records_match_step_and_release(self):
        before = "allocation 32 0 " + " ".join(["1"] * len(METRICS))
        after = before.replace("32 0", "32 1")
        self.assertEqual(samples([], 32, "control"), [])
        self.assertEqual(samples([before, after], 32, "rattle"), [dict.fromkeys(METRICS, 1)] * 2)
        for trace, step, release in [([before], 32, "rattle"), ([before, after], 32, "glibc"),
                                     ([after, before], 32, "rattle"), ([before], 31, "rattle"),
                                     ([before], 32, "control")]:
            with self.subTest(trace=trace, step=step, release=release), self.assertRaises(AssertionError):
                samples(trace, step, release)
        with self.assertRaises(ValueError):
            samples([before, after + " 42"], 32, "rattle")

    def test_late_overflow_requires_every_block_to_be_freed(self):
        row = dict(shape="over", mode="adaptive", live=100, peak=500, blocks=63, freed=63,
                   sqlite=128, reader=64)
        validate(row)
        validate(dict(row, shape="exact", blocks=64, freed=0))
        for change in [dict(freed=62), dict(blocks=64), dict(peak=90), dict(reader=0),
                       dict(shape="budget"), dict(mode="default")]:
            with self.subTest(change=change), self.assertRaises(AssertionError):
                validate(dict(row, **change))

    def test_charge_only_additional_reclamation_to_the_cache(self):
        records = {}
        for trial, delta in enumerate([644, 640]):
            for mode in MODES:
                key = ("over", "rattle", trial, mode, 32)
                before = dict(live="200", blocks="0", freed="0", sqlite="100", reader="50",
                              private_kib="9000")
                drop = 500 + (delta if mode == "adaptive" else 0)
                records[key + ("result",)] = before
                records[key + ("after",)] = dict(before, private_kib=str(9000 - drop))
        self.assertEqual(release_effect(records, "over", "rattle", 2),
                         dict(default=500, adaptive=1142, difference=642))
        records[key + ("after",)]["live"] = "50"
        with self.assertRaises(AssertionError):
            release_effect(records, "over", "rattle", 2)

    def test_incomplete_or_duplicate_sessions(self):
        row = dict(shape="over", release="control", trial=0, mode="default", step=1, phase="result")
        for rows in ([row], [row, row]):
            with self.assertRaises(AssertionError):
                paired(rows, 2)
