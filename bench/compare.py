"""Measure the same inputs in alternating order. Preserve all rounds for review."""
import csv
from collections import defaultdict
from statistics import median
import subprocess

bins = {"rust": "out/rust-diff", "rattle": "bazel-bin/bench/measure"}
samples = defaultdict(list)
with open("out/measurements.csv", "w", newline="") as output:
    writer = csv.writer(output)
    writer.writerow(["engine", "n", "case", "writes", "capacity_bytes", "ns"])
    for round_no in range(4):
        for engine in (bins if round_no % 2 == 0 else reversed(bins)):
            lines = subprocess.check_output([bins[engine]], text=True).splitlines()
            assert len(lines) == 60
            for line in lines:
                n, case, writes, capacity, ns = line.split(",")
                writer.writerow([engine, n, case, writes, capacity, ns])
                samples[n, case, writes, engine].append((int(ns), int(capacity)))
print("  nodes      case   writes   Rust ns   Rattle ns   Rust bytes   Rattle bytes")
for n, case, writes, engine in samples:
    if engine != "rust":
        continue
    rust, rattle = [samples[n, case, writes, lang] for lang in bins]
    assert len(rust) == len(rattle) == 20
    rt, rb = median(t for t, _ in rust), rust[0][1]
    at, ab = median(t for t, _ in rattle), rattle[0][1]
    print(f"{n:>7} {case:>9} {writes:>8} {rt:>9.0f} {at:>11.0f} {rb:>12} {ab:>14}")
