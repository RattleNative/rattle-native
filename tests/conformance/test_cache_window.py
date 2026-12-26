"""Check the window benchmark with synthetic traces and no compositor."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

from cache_window import CASES, LIMIT, cache_action, check_edit, sample, summarize
from latency_driver import wait_for_page


class WindowTrace(unittest.TestCase):
    def test_inline_feedback_ignores_loading_and_prior_page(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "trace"
            prior = b"query applied 1\nsubmitted 1 100\nquery state 0 pixels 2 via notify\n"
            log.write_bytes(prior + b"submitted 2 120\nquery applied 2\npresented 2 130 0\n"
                            b"presented 3 140 0\nsubmitted 3 150\nquery state 0 pixels 2 via notify\n")
            lines, submit, present = wait_for_page(log, None, len(prior), "query applied ")
            self.assertNotIn("query applied 1", lines)
            self.assertEqual((submit, present), (150, 140))

    def test_undo_waits_for_its_own_frame_before_opening_sqlite(self):
        with tempfile.TemporaryDirectory() as directory, patch("cache_window.sqlite3.connect") as connect:
            log = Path(directory) / "trace"
            db = Path(directory) / "session.sqlite3"
            log.write_text("input key 10\npage 0 100000 24 0\nsubmitted 4 30\n"
                           "key state 0 pixels 24\npresented 3 31 0\n")

            def deliver():
                connect.assert_not_called()
                with log.open("a") as trace:
                    trace.write("presented 4 40 0\n")

            proc = Mock()
            proc.poll.side_effect = deliver
            check_edit(db, [], False, log, proc, 0)
            proc.poll.assert_called_once()
            connect.assert_called_once_with(db.as_uri() + "?mode=ro", uri=True)
            with self.assertRaises(AssertionError):
                check_edit(db, [], True, log, proc, 0)
            connect.assert_called_once()

    def test_burst_times_last_key_and_only_runs_final_draft(self):
        keys = [line for i in range(1, 5) for line in (f"input key {i * 35000000}", f"query queued {i}")]
        result = ["query start 4", "text cache hit 100000", "query applied 4",
                  "page 0 100000 24 0", "query state 0 pixels 123 via notify"]

        def burst(lines):
            return sample("adaptive", "burst", lines, 280000000, 284000000)

        self.assertEqual(burst(keys + result)["present_ms"], 144)
        for extra in ("query start 3", "query expedited 4", "query applied 3"):
            with self.subTest(extra=extra), self.assertRaises(AssertionError):
                burst(keys + [extra] + result)

    def test_indexed_result_requires_current_generation_and_fts(self):
        lines = ["input key 100", "query queued 9", "input key 200", "query expedited 9",
                 "query start 9", "query applied 9", "page 0 32 24 1", "query state 0 pixels 123 via notify"]
        self.assertEqual(sample("adaptive", "fts", lines, 300, 400)["action"], "fts")
        for index, replacement in [(3, "query expedited 8"), (5, "query applied 8"), (6, "page 0 32 24 0")]:
            with self.subTest(replacement=replacement), self.assertRaises(AssertionError):
                sample("adaptive", "fts", lines[:index] + [replacement] + lines[index + 1:], 300, 400)

    def test_cache_policy_budget_and_patch(self):
        build = ["text adaptive chunked", f"text cache built 100000 {LIMIT}"]
        patch = ["text blocks patched 32 1", "text patch applied 100000 3100000", "text cache hit 100000"]
        self.assertEqual(cache_action("adaptive", "cold", build), "build")
        self.assertEqual(cache_action("adaptive", "edited", patch), "patch")
        for mode, case, unexpected in [
            ("default", "cold", build), ("adaptive", "cold", []),
            ("adaptive", "cold", [build[0], f"text cache built 100000 {LIMIT + 1}"]),
            ("adaptive", "edited", build), ("adaptive", "edited", patch + build),
            ("adaptive", "fts", patch),
        ]:
            with self.subTest(mode=mode, case=case, trace=unexpected), self.assertRaises(AssertionError):
                cache_action(mode, case, unexpected)

    def test_pairing_and_incomplete_sessions(self):
        rows = []
        for trial, mode, ms in [(0, "default", 50), (0, "adaptive", 30),
                                (1, "adaptive", 55), (1, "default", 50)]:
            for case in CASES:
                rows.append(dict(mode=mode, trial=trial, case=case, present_ms=ms, submit_ms=ms - 1,
                                 growth_kib=4, producer_kib=12, host_kib=20, busy_pct=5))
        result = summarize(rows, 2)["warm"]
        self.assertEqual(result["paired_delta_ms"], -7.5)
        self.assertEqual(result["adaptive_faster"], 1)
        self.assertEqual(result["adaptive"]["present_p95_ms"], 55)
        with self.assertRaises(AssertionError):
            summarize(rows[:-1], 2)
        rows[-1], rows[-2] = rows[-2], rows[-1]
        with self.assertRaises(AssertionError):
            summarize(rows, 2)
