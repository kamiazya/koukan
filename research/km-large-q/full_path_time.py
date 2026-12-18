"""Reads the timing tables of crates/generated/tests/km_full_path_time.rs (one or more files with the
tab-separated table it prints) and applies the pre-registered rule (full-path-prereg.md, H8): a
difference of medians smaller than the larger min-max spread of the two forms' 11 runs is "not
distinguished".

  python3 -I full_path_time.py TABLE...
"""
import sys

PAIRS = [("C", "A (pg_body)"), ("CF if", "C"), ("CF select", "CF if"), ("CF if", "A (pg_body)")]


def tables(path):
    rows = [ln.rstrip("\n").split("\t") for ln in open(path) if "\t" in ln]
    head = next(r for r in rows if r[0] == "rep")
    sets = [h[: -len(" median")] for h in head[2:] if h.endswith(" median")]
    data = {}
    for r in rows:
        if r[0] == "rep":
            continue
        for i, s in enumerate(sets):
            med, lo, hi = (float(x) for x in r[2 + 3 * i: 5 + 3 * i])
            data[(r[0], r[1], s)] = (med, lo, hi)
    return sets, data


def main():
    print("| file | rep | set | comparison | difference of medians (ns) | larger spread (ns) | verdict |")
    print("|---|---|---|---|---|---|---|")
    for n, path in enumerate(sys.argv[1:], 1):
        sets, data = tables(path)
        for rep in sorted({k[0] for k in data}):
            for s in sets:
                for a, b in PAIRS:
                    ma, la, ha = data[(rep, a, s)]
                    mb, lb, hb = data[(rep, b, s)]
                    d = ma - mb
                    spread = max(ha - la, hb - lb)
                    verdict = "not distinguished" if abs(d) < spread else ("slower" if d > 0 else "faster")
                    print(f"| {n} | {rep} | {s} | {a} vs {b} | {d:+.3f} | {spread:.3f} | {verdict} |")


if __name__ == "__main__":
    main()
