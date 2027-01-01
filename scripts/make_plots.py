#!/usr/bin/env python3
"""Draw the four plots the assignment asks for, with error bars (mean +/- 1 std dev).

    python3 scripts/make_plots.py [--results results] [--out plots]

Inputs (written by scripts/experiments.sh; averaged here, the same way as scripts/aggregate.py):
    results/tcp.csv      TCP throughput vs buffer size
    results/chunk.csv    UDP throughput vs chunk size
    results/delay.csv    UDP loss vs inter-packet delay (blast, error management off)
    results/loss.csv     Go-Back-N goodput + retransmissions vs network loss
    results/arrival_*.txt  arrival order of sequence numbers (server --trace-order)
A plot whose input is missing is skipped with a message.
"""
import argparse
import re
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

sys.path.insert(0, str(Path(__file__).resolve().parent))
from aggregate import aggregate, read_rows, to_numeric  # noqa: E402


def is_blast(row):
    return row["mode"].startswith("blast")


def summary(results: Path, name: str, drop_failed: bool = True):
    """Aggregate results/<name>.csv (mean and std per configuration) and return the rows.

    With `drop_failed`, runs whose hash did NOT verify are left out of the averages, because
    a reliable transfer (TCP, Go-Back-N) that ends in MISMATCH is a failed run, and averaging
    its time or goodput with good runs gives meaningless numbers. Blast modes are exempt:
    for them "does not verify" is the result being measured. The number of dropped runs is
    returned so the plot can say so in its footer.
    """
    raw = results / f"{name}.csv"
    if not raw.exists():
        print(f"skip: {raw} not found")
        return None, 0
    all_rows = read_rows(raw)
    rows = [r for r in all_rows
            if not drop_failed or is_blast(r) or r["verified"].strip().lower() == "true"]
    dropped = len(all_rows) - len(rows)
    if dropped:
        print(f"{raw}: ignoring {dropped} run(s) that failed verification")
    if not rows:
        print(f"skip: {raw} has no usable runs")
        return None, dropped
    return to_numeric(aggregate(rows)), dropped


def files_in(rows):
    """File names in the rows, smallest file first (so panels read txt, pdf, bin)."""
    size = {}
    for r in rows:
        size[r["file"]] = max(size.get(r["file"], 0), r["file_bytes_mean"] or 0)
    return sorted(size, key=size.get)


def drop_note(*counts):
    n = sum(counts)
    return f"; {n} failed run(s) excluded" if n else ""


def series(rows, xkey, ykey, group=lambda r: r["label"]):
    """-> {name: (xs, means, stds, runs)} sorted by x."""
    g = defaultdict(list)
    for r in rows:
        g[group(r)].append(r)
    out = {}
    for name, rs in g.items():
        rs = sorted(rs, key=lambda r: r[xkey])
        out[name] = (
            [r[xkey] for r in rs],
            [r[ykey + "_mean"] for r in rs],
            [r[ykey + "_std"] for r in rs],
            int(min(r["runs"] for r in rs)),
        )
    return out


def errplot(ax, xs, ys, es, label, log=False, **kw):
    """Line with mean +/- std error bars. On a log axis the lower bar is clipped to 90 % of
    the mean: a bar reaching zero (or below) cannot be drawn and would run off the chart."""
    lower = [min(e, 0.9 * y) if log else e for y, e in zip(ys, es)]
    ax.errorbar(xs, ys, yerr=[lower, list(es)], marker="o", capsize=3, linewidth=1.5, label=label, **kw)


def footer(fig, text):
    fig.text(0.5, 0.005, text, ha="center", fontsize=8, color="#555")


def plot1(results, out):
    tcp, d1 = summary(results, "tcp")
    udp, d2 = summary(results, "chunk")
    if tcp is None and udp is None:
        return
    files = files_in((tcp or []) + (udp or []))
    fig, axes = plt.subplots(1, len(files), figsize=(5.2 * len(files), 4.4), sharey=True, squeeze=False)
    runs = []
    colors = {}
    for ax, fname in zip(axes[0], files):
        if tcp:
            mine = [r for r in tcp if r["file"] == fname]
            for name, (x, y, e, n) in series(mine, "chunk", "goodput_mb_s", lambda r: "TCP").items():
                errplot(ax, x, y, e, name, log=True, color="#1f4e9c")
                runs.append(n)
        if udp:
            mine = [r for r in udp if r["file"] == fname]
            for name, (x, y, e, n) in series(mine, "chunk", "goodput_mb_s",
                                             lambda r: f"UDP {r['mode']} ({r['label']})").items():
                color = colors.setdefault(name, f"C{len(colors) + 1}")
                errplot(ax, x, y, e, name, log=True, linestyle="--", color=color)
                runs.append(n)
        ax.set_xscale("log", base=2)
        ax.set_yscale("log")
        ax.set_xlabel("Buffer / chunk size (bytes)")
        ax.set_title(fname)
        ax.grid(True, which="both", alpha=0.3)
    axes[0][0].set_ylabel("Goodput (MB/s, 1 MB = 10$^6$ bytes)")
    handles, labels = {}, []
    for ax in axes[0]:
        for h, l in zip(*ax.get_legend_handles_labels()):
            handles.setdefault(l, h)
    fig.suptitle("Throughput vs chunk size: TCP and UDP")
    fig.legend(handles.values(), handles.keys(), loc="lower center", ncol=min(5, len(handles)), fontsize=7,
               bbox_to_anchor=(0.5, 0.025))
    footer(fig, f"mean $\\pm$ 1 std dev over n = {min(runs)} runs; UDP chunk size = file bytes per datagram"
           + drop_note(d1, d2))
    fig.tight_layout(rect=(0, 0.1, 1, 1))
    fig.savefig(out / "plot1_throughput_vs_chunk.png", dpi=200)
    plt.close(fig)


def plot2(results, out):
    rows, dropped = summary(results, "delay", drop_failed=False)  # blast mode: failures ARE the data
    if rows is None:
        return
    many = len(files_in(rows)) > 1
    group = (lambda r: f"{r['label']} / {r['file']}") if many else (lambda r: r["label"])
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(10, 4.2))
    n = 0
    for name, (x, y, e, runs) in series(rows, "delay_us", "loss_pct", group).items():
        errplot(a1, x, y, e, name)
        n = runs
    for name, (x, y, e, runs) in series(rows, "delay_us", "goodput_mb_s", group).items():
        errplot(a2, x, y, e, name)
    for ax, ylabel, title in ((a1, "Datagram loss (%)", "Loss vs inter-packet delay"),
                              (a2, "Goodput (MB/s)", "Goodput vs inter-packet delay")):
        ax.set_xscale("symlog", linthresh=10)
        ax.set_xlabel("Delay between datagrams ($\\mu$s; 0 shown at left)")
        ax.set_ylabel(ylabel)
        ax.set_title(title)
        ax.grid(True, which="both", alpha=0.3)
        ax.legend(fontsize=8)
    footer(fig, f"error management off (blast mode); mean $\\pm$ 1 std dev over n = {n} runs")
    fig.tight_layout(rect=(0, 0.03, 1, 1))
    fig.savefig(out / "plot2_loss_vs_delay.png", dpi=200)
    plt.close(fig)


def loss_of(r):
    m = re.search(r"loss=([\d.]+)", r["label"])
    return float(m.group(1)) if m else None


def plot3(results, out):
    rows, dropped = summary(results, "loss")
    if rows is None:
        return
    rows = [dict(r, net_loss=loss_of(r)) for r in rows if loss_of(r) is not None]
    if not rows:
        print("skip: loss.csv has no 'loss=N%' labels")
        return
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(10, 4.4))
    n = None
    # One line per test file: different files have different sizes, so their retransmission
    # counts must never be averaged into one point.
    for i, fname in enumerate(files_in(rows)):
        mine = [r for r in rows if r["file"] == fname]
        color = f"C{i}"
        for name, (x, y, e, runs) in series(mine, "net_loss", "goodput_mb_s", lambda r: fname).items():
            errplot(a1, x, y, e, name, log=True, color=color)
            n = runs if n is None else min(n, runs)
        for name, (x, y, e, runs) in series(mine, "net_loss", "retransmissions", lambda r: fname).items():
            errplot(a2, x, y, e, name, color=color)
    a1.set_ylabel("Effective goodput (MB/s)")
    a1.set_title("Goodput vs network loss")
    a2.set_ylabel("Retransmitted datagrams")
    a2.set_title("Retransmissions vs network loss")
    a1.set_yscale("log")  # goodput falls by orders of magnitude: linear would hide 5-20 %
    a1.set_title("Goodput vs network loss (log scale)")
    for ax in (a1, a2):
        ax.set_xlabel("Emulated packet loss, both directions (%)")
        ax.grid(True, which="both", alpha=0.3)
        ax.legend(fontsize=8)
    a2.set_ylim(bottom=0)
    footer(fig, f"error management on (Go-Back-N); mean $\\pm$ 1 std dev over n $\\geq$ {n} runs" + drop_note(dropped))
    fig.tight_layout(rect=(0, 0.03, 1, 1))
    fig.savefig(out / "plot3_goodput_retransmissions_vs_loss.png", dpi=200)
    plt.close(fig)


def plot4(results, out):
    """Arrival order of sequence numbers.

    With ~10 000 datagrams and a reordering distance of ~160 the plain scatter of
    sequence number vs arrival index is a thick diagonal and the reordering is invisible.
    So each column shows two views of the same data:
      top    displacement = sequence number - arrival position (0 means "arrived in order")
      bottom a zoom on a short window of the plain "sequence number vs arrival index" plot
    """
    files = sorted(results.glob("arrival_*.txt"))
    if not files:
        print(f"skip: no {results}/arrival_*.txt (run scripts/experiments.sh reorder)")
        return
    fig, axes = plt.subplots(2, len(files), figsize=(5.4 * len(files), 7.4), squeeze=False)
    for col, f in enumerate(files):
        seqs = [int(t) for t in f.read_text().split()]
        highest, ooo, dist = 0, 0, 0
        for s in seqs:
            if s < highest:
                ooo += 1
                dist = max(dist, highest - s)
            else:
                highest = s
        name = f.stem.replace("arrival_", "")
        top, bottom = axes[0][col], axes[1][col]

        disp = [s - (i + 1) for i, s in enumerate(seqs)]
        top.scatter(range(len(seqs)), disp, s=2, color="#1f4e9c", alpha=0.6)
        top.axhline(0, color="#999", linewidth=0.8, linestyle=":", label="in-order arrival")
        top.set_xlabel("Arrival index")
        top.set_ylabel("Sequence number $-$ arrival position")
        top.set_title(f"{name}: {ooo} of {len(seqs)} datagrams out of order,\nmax reordering distance {dist}")
        top.grid(True, alpha=0.3)
        top.legend(fontsize=8, loc="upper right")

        start = len(seqs) // 2
        window = range(start, min(start + 150, len(seqs)))
        bottom.plot(window, [seqs[i] for i in window], "o", markersize=3, color="#1f4e9c", label="arrival")
        bottom.plot(window, [i + 1 for i in window], ":", color="#999", linewidth=0.8, label="in-order arrival")
        bottom.set_xlabel("Arrival index (zoom: 150 arrivals from the middle of the transfer)")
        bottom.set_ylabel("Sequence number")
        bottom.set_title(f"{name}: zoom")
        bottom.grid(True, alpha=0.3)
        bottom.legend(fontsize=8, loc="upper left")
    fig.tight_layout()
    fig.savefig(out / "plot4_arrival_order.png", dpi=200)
    plt.close(fig)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--results", default="results", type=Path)
    ap.add_argument("--out", default="plots", type=Path)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    for f in (plot1, plot2, plot3, plot4):
        f(a.results, a.out)
    print(f"plots written to {a.out}/")


if __name__ == "__main__":
    main()
