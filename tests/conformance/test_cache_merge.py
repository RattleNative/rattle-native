"""Verify the cache trace checks used in the multi-commit comparison."""
import unittest

from cache_merge import LIMIT, cache_event


class CacheMerge(unittest.TestCase):
    def test_same_binary_control_has_no_adaptive_layout_tag(self):
        built = ["text cache built 100000 3204403"]
        self.assertEqual(cache_event(built, None, 0, "chunked"), ("build", 3204403))
        with self.assertRaises(AssertionError):
            cache_event(["text adaptive chunked"] + built, None, 0, "chunked")

    def test_repeated_rows_and_block_counts(self):
        tail = ["text patch applied 100000 3204403", "text cache hit 100000"]
        tags = ["text blocks patched 32 1"] + tail
        self.assertEqual(cache_event(tags, (32, 1), 3204403), ("patch", 3204403))
        for invalid in (tags[:-1], ["text blocks patched 32 32"] + tail,
                        ["text blocks patched 31 1"] + tail, ["text patch discarded"] + tags):
            with self.assertRaises(AssertionError):
                cache_event(invalid, (32, 1), 3204403)

    def test_overflow_requires_a_fresh_block_cache(self):
        tags = ["text adaptive chunked", f"text cache built 100000 {LIMIT}"]
        self.assertEqual(cache_event(tags, None, 3204403), ("build", LIMIT))
        for invalid in (tags[1:], ["text adaptive flat", tags[1]],
                        [tags[0], f"text cache built 100000 {LIMIT + 1}"],
                        ["text blocks patched 1 1", "text patch applied 100000 3204403", "text cache hit 100000"]):
            with self.assertRaises(AssertionError):
                cache_event(invalid, None, 3204403)
