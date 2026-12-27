"""Check pressure levels, late scans and reuse of the prior binaries."""
from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import cache_sweep as sweep
from table_paging import digest
from test_cache_pressure import group


def repeated(trial, profile, level, arm):
    case = group(trial, profile, level, arm)
    size = sweep.SWEEP[level]
    usage = dict(anon=100, kernel=50, shmem=10) if size else None
    case.update(allowance_mib=size, at_limit=usage, terms=list(sweep.TERMS * 3),
                ceiling=160 + 8 * size * sweep.MIB if size else None)
    for i in range(4, 10):
        wave = deepcopy(case["waves"][0])
        wave["step"] = i
        wave["samples"][0]["present_ms"] = 100 + i
        wave["after"] = dict(wave["before"], events=dict(high=int(size == 12 and i > 4)))
        case["waves"].append(wave)
    return case


class SweepTest(unittest.TestCase):
    def test_reverse_order_and_pair_within_each_trial(self):
        cases = list(sweep.schedule(4))
        self.assertEqual([c[1:] for c in cases[:8]], [c[1:] for c in reversed(cases[8:16])])
        self.assertEqual({c[2] for c in cases}, {"12m", "13m", "14m", "uncapped"})
        groups = [repeated(*c) for c in cases]
        result = sweep.summarize(groups, 4)
        self.assertEqual(result["13m"]["on_minus_off"]["later_producer_kib"], 16)
        self.assertEqual(result["12m"]["off"]["later_active"], 5)
        self.assertEqual(result["14m"]["off"]["later_active"], 0)
        self.assertEqual(result["uncapped"]["off"]["later_all_ms"], 106.5)
        with self.assertRaises(AssertionError):
            sweep.summarize(groups[:-1], 4)
        with self.assertRaises(ValueError):
            list(sweep.schedule(3))

    def test_reject_changed_sequence_limit_or_incomplete_waves(self):
        for key, bad in (("terms", ["地"] * 9), ("allowance_mib", 12), ("ceiling", 1),
                         ("waves", []), ("profile", "four")):
            with self.subTest(key=key), self.assertRaises(AssertionError):
                sweep.measure(dict(repeated(0, "eight", "14m", "off"), **{key: bad}))

    @patch("cache_sweep.time.sleep")
    @patch("cache_sweep.cpu")
    def test_wait_for_two_consecutive_quiet_samples(self, cpu, sleep):
        cpu.side_effect = [(0, 0), (100, 90), (100, 90), (200, 160),
                           (200, 160), (300, 250), (300, 250), (400, 340)]
        self.assertEqual([round(x) for x in sweep.quiet()], [10, 30, 10, 10])
        self.assertEqual(sleep.call_count, 4)
        cpu.side_effect = [(0, 0), (100, 10)] * 60
        with self.assertRaises(TimeoutError):
            sweep.quiet()

    def test_reuse_rejects_changed_host_worker_database_or_alias(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            db = root / "over/viewer/table/books.sqlite3"
            db.parent.mkdir(parents=True)
            db.write_bytes(b"test")
            host = root / "rattle-window"
            host.write_bytes(b"host")
            for item in ("book-demo", "book-grid.rshb", "index-format.txt", "rattle-frame"):
                (root / "over" / item).touch()
            lines = []
            for arm in ("on", "off"):
                folder = root / arm / "over"
                folder.mkdir(parents=True)
                worker = folder.parent / "desktop"
                worker.write_text(arm)
                lines.append(f"{digest(worker)}  /original/{arm}/desktop")
                (folder / "book-software").symlink_to(worker)
                for item in (root / "over").iterdir():
                    (folder / item.name).symlink_to(item)
            (root / "versions.txt").write_text("\n".join(lines))
            (root / "summary.json").write_text(json.dumps(dict(
                profiles={"eight_high": {}}, host=digest(host), inputs={"over": digest(db)})))
            self.assertEqual(sweep.inputs(root)["rattle-window"], digest(host))
            for path in (host, worker, db):
                old = path.read_bytes()
                path.write_bytes(b"changed")
                with self.assertRaises(ValueError):
                    sweep.inputs(root)
                path.write_bytes(old)
            alias = root / "off/over/book-software"
            alias.unlink()
            alias.symlink_to(root / "on/desktop")
            with self.assertRaises(AssertionError):
                sweep.inputs(root)
