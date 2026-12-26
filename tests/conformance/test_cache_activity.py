"""Check the activity oracle and reject misleading cache traces without a compiler."""
import unittest

from cache_activity import LIMIT, POLICIES, capacity, summarize, trace


class CacheActivity(unittest.TestCase):
    def test_first_batch_and_quiet_period(self):
        rows = list(trace("sticky", "transition"))
        self.assertEqual([layout for _, layout, _, _ in rows], ["flat"] * 4 + ["blocks"] * 12)
        self.assertEqual([action for _, _, action, _ in rows],
                         ["built", "patch", "patch", "hit", "built"] +
                         ["hit"] * 8 + ["built", "patch", "patch"])
        self.assertEqual(rows[13][:2], ("paired", "blocks"))

    def test_rebuilds_exclude_cold_start(self):
        # Counts in policy order, independent of the replay implementation.
        for session, expected in [
                ("read-only", [(0, 0, 0)] * 3),
                ("occasional", [(0, 0, 3)] * 3),
                ("dense", [(0, 10, 0), (0, 0, 10), (1, 1, 9)]),
                ("transition", [(0, 4, 2), (0, 1, 5), (1, 2, 4)])]:
            for policy, counts in zip(POLICIES, expected, strict=True):
                with self.subTest(session=session, policy=policy):
                    rows = [dict(case=case, layout=layout, action=action, frame_ms=1, growth_kib=0)
                            for case, layout, action, _ in trace(policy, session)]
                    totals = summarize(rows)
                    self.assertEqual(totals["searches_ms"], 16)
                    self.assertEqual((totals["switches"], totals["rebuilds"], totals["patches"]), counts)
                    self.assertEqual(totals["post_write_ms"], sum(counts[1:]))

    def test_block_patch_requires_proof_of_reuse(self):
        tags = ["text blocks patched 32 16", "text patch applied 100000 4000000", "text cache hit 100000"]
        self.assertEqual(capacity(tags, 100000, "blocks", "patch", 32, 3900000), 4000000)
        for invalid in (tags[1:], tags[:-1], ["text blocks patched 32 1"] + tags[1:],
                        ["text patch discarded"] + tags):
            with self.assertRaises(AssertionError):
                capacity(invalid, 100000, "blocks", "patch", 32, 3900000)

    def test_promotion_requires_block_build_within_budget(self):
        built = ["text adaptive chunked", f"text cache built 100000 {LIMIT}"]
        self.assertEqual(capacity(built, 100000, "blocks", "built", 32, 1), LIMIT)
        for invalid in (built[1:], ["text adaptive flat", built[1]],
                        [built[0], f"text cache built 100000 {LIMIT + 1}"]):
            with self.assertRaises(AssertionError):
                capacity(invalid, 100000, "blocks", "built", 32, 1)
