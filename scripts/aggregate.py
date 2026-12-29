#!/usr/bin/env python3
"""Aggregate repeated runs: mean and sample standard deviation per configuration.

    python3 scripts/aggregate.py results/chunk.csv [results/delay.csv ...]

Writes <name>_summary.csv next to every input. A configuration is one unique
combination of (label, file, protocol, mode, chunk, delay_us, window); the `rep`
column is what gets averaged over. Standard deviation is the sample one (n - 1),
and is 0 when there is only one run.
"""
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path

KEYS = ["label", "file", "protocol", "mode", "chunk", "delay_us", "window"]
METRICS = [
    "file_bytes", "data_datagrams", "retransmissions", "loss_pct", "send_mb_s", "goodput_mb_s",
    "out_of_order", "max_distance", "duplicates", "corrupt", "injected_corrupt", "send_secs", "total_secs",
]


def num(text):
    try:
        return float(text)
    except (TypeError, ValueError):
        return None


def mean_std(values):
    n = len(values)
    if n == 0:
        return None, None
    m = sum(values) / n
    sd = math.sqrt(sum((v - m) ** 2 for v in values) / (n - 1)) if n > 1 else 0.0
    return m, sd


def read_rows(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def aggregate(rows):
    groups = defaultdict(list)
    for r in rows:
        groups[tuple(r[k] for k in KEYS)].append(r)
    out = []
    for key, runs in groups.items():
        row = dict(zip(KEYS, key))
        row["runs"] = len(runs)
        row["verified_runs"] = sum(1 for r in runs if r["verified"].strip().lower() == "true")
        for m in METRICS:
            vals = [v for v in (num(r.get(m)) for r in runs) if v is not None]
            mean, sd = mean_std(vals)
            row[m + "_mean"] = "" if mean is None else f"{mean:.6g}"
            row[m + "_std"] = "" if sd is None else f"{sd:.6g}"
        out.append(row)
    return out


def to_numeric(rows):
    """Convert the number-like fields of aggregated rows to floats (used by make_plots.py)."""
    for r in rows:
        for k, v in list(r.items()):
            if k not in ("label", "file", "protocol", "mode"):
                r[k] = num(v) if num(v) is not None else v
    return rows


def load_summary(path):
    """Read a *_summary.csv back with numbers converted."""
    return to_numeric(read_rows(path))


def main(paths):
    if not paths:
        print(__doc__)
        return 2
    for p in map(Path, paths):
        rows = read_rows(p)
        if not rows:
            print(f"{p}: empty, skipped")
            continue
        summary = aggregate(rows)
        out = p.with_name(p.stem + "_summary.csv")
        with open(out, "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(summary[0].keys()))
            w.writeheader()
            w.writerows(summary)
        bad = [s for s in summary if s["verified_runs"] != s["runs"]]
        print(f"{p}: {len(rows)} runs -> {len(summary)} configurations -> {out}"
              f" ({len(bad)} configuration(s) with failed verification)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
