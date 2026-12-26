"""Pin the trial length rules independently of machine timing and allocator behavior."""
import unittest

from cache_distribution import ROWS, hidden, profile, profiles


def synthetic(shape):
    # The generator uses "Ada Book 000001 " before the hidden column.
    return profiles([16 + len(hidden(shape, i).lower().encode()) for i in range(ROWS)])


class CacheDistribution(unittest.TestCase):
    def test_equal_means_different_tails(self):
        for shape, p95, policy in [("uniform", 32, "auto"), ("interleaved", 88, "adaptive"),
                                   ("clustered", 88, "adaptive"), ("rare-wide", 24, "auto")]:
            with self.subTest(shape=shape):
                self.assertEqual(synthetic(shape)["full"],
                                 dict(mean=32, p95=p95, mean_only="auto", mean_and_p95=policy))

    def test_prefix_and_periodic_sampling_bias(self):
        for shape in ("clustered", "late-wide"):
            samples = synthetic(shape)
            self.assertEqual(samples["prefix"]["mean_and_p95"], "auto")
            self.assertEqual(samples["spread"]["mean_and_p95"], "adaptive")
            self.assertEqual(samples["full"]["mean_and_p95"], "adaptive")
        # The centered windows include the same outlier in every 32-row period.
        rare = synthetic("rare-wide")
        self.assertEqual(rare["spread"]["p95"], 280)
        self.assertEqual(rare["full"]["p95"], 24)

    def test_percentile_and_mean_cutoffs(self):
        self.assertEqual(profile([24] * 61 + [88] * 3)["p95"], 24)
        self.assertEqual(profile([24] * 60 + [88] * 4)["p95"], 88)
        # A fraction above the threshold must not round down to a flat decision.
        self.assertEqual(profile([32] * 9999 + [33])["mean_and_p95"], "adaptive")

    def test_lowercase_expansion(self):
        self.assertEqual(16 + len(hidden("lowercase", 0).encode()), 30)
        self.assertEqual(synthetic("lowercase")["full"]["mean"], 34)
