"""Check the 64-bit budget fixtures and reject misleading cache traces without Wayland."""
import unittest

from cache_limit import LIMIT, ROWS, SHAPES, action, hidden


def body(shape, pos):
    return f"Ada Book {pos + 1:06} {hidden(shape, pos)}"


class CacheLimitTest(unittest.TestCase):
    def test_exact_and_over_differ_by_one_normalized_byte(self):
        # Two bodies fit in each KiB allocation. Check the preconditions
        # independently of the fixture's width table and the runtime logs.
        for shape, expected in (("exact", LIMIT), ("over", LIMIT + 1)):
            required = ROWS * 16
            for start in range(0, ROWS, 256):
                widths = [len(body(shape, pos).lower().encode()) for pos in range(start, start + 256)]
                self.assertGreater(min(widths), 1024 // 3)
                self.assertLessEqual(max(widths), 512)
                required += 24 + sum(widths[:-2]) + 1024
            self.assertEqual(required, expected)
        changed = [pos for pos in range(ROWS) if hidden("exact", pos) != hidden("over", pos)]
        self.assertEqual(changed, [ROWS - 3])
        before, after = (body(shape, changed[0]) for shape in ("exact", "over"))
        self.assertEqual(len(before.encode()), len(after.encode()))
        self.assertEqual(len(before.lower().encode()) + 1, len(after.lower().encode()))

    def test_all_queries_include_the_end_of_the_scan(self):
        for shape in SHAPES:
            matches = [pos for pos in range(ROWS) if "地圖" in hidden(shape, pos)]
            self.assertEqual(matches, list(range(ROWS - 100, ROWS)))

    def test_chunked_and_flat_reservations(self):
        # 133 whole 492-byte bodies fit per flat allocation, with a final 64 KiB chunk.
        width = len(body("flat", 0).lower().encode())
        self.assertEqual(width, 492)
        self.assertEqual(len(body("budget", 0).lower().encode()), 493)
        full = (ROWS - 1) // (65536 // width)
        flat = ROWS * 16 + full * (65536 // width) * width + 65536
        for shape, layout, reserved in [("exact", "chunked", LIMIT), ("flat", "flat", flat)]:
            tags = [f"text adaptive {layout}", f"text cache built {ROWS} {reserved}"]
            self.assertEqual(action(shape, "adaptive", "cold", tags), layout)
            for case in ("warm", "survivor"):
                self.assertEqual(action(shape, "adaptive", case, ["text cache hit 16384"]), "hit")
                with self.assertRaises(AssertionError):
                    action(shape, "adaptive", case, tags)
            with self.assertRaises(AssertionError):
                action(shape, "adaptive", "cold", [tags[0], f"text cache built {ROWS} {reserved+1}"])
            with self.assertRaises(AssertionError):
                action(shape, "default", "cold", tags)

    def test_fallback_is_latched_for_the_session(self):
        for shape, reason, tag in [("over", "limit", "text cache limit 8388608"),
                                   ("budget", "budget", "text auto budget 16384 8077312")]:
            self.assertEqual(action(shape, "adaptive", "cold", [tag]), reason)
            with self.assertRaises(AssertionError):
                action(shape, "adaptive", "cold", [])
            for case in ("warm", "survivor"):
                self.assertEqual(action(shape, "adaptive", case, []), "scan")
                for invalid in (tag, "text cache hit 16384", "text cache built 16384 8388608"):
                    with self.assertRaises(AssertionError):
                        action(shape, "adaptive", case, [invalid])
