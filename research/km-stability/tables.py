"""Prints the Markdown tables of docs/research/km-stability.md from the output of measure.py.

Usage: python3 -I tables.py results.json gpu.json
"""
import json
import sys

r = json.load(open(sys.argv[1]))
g = json.load(open(sys.argv[2]))
C = ["A", "B", "C", "D", "E", "NC"]
N = r["N"]
V = r["V"]


def tot(c, key, dom=N):
    return sum(dom[b][c][key] for b in dom)


def mx(c, key, dom=N):
    return max(dom[b][c][key] for b in dom)


def table(head, rows):
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(str(x) for x in row) + " |")
    print()


print("### Criteria (domain N, exhaustive)\n")
crit = r["criteria"]
keys = list(crit["A"].keys())[:-1]
table(["Candidate"] + [k.split(" ")[0] for k in keys] + ["all"],
      [[c] + [f"{'pass' if crit[c][k][1] else 'FAIL'} ({crit[c][k][0]})" for k in keys] + ["pass" if crit[c]["all"] else "FAIL"]
       for c in C])

print("### Maximum ULP error by band of q (N)\n")
table(["band", "values"] + C, [[b, f"{N[b]['A']['n']:,}"] + [f"{N[b][c]['max_ulp']:,}" for c in C] for b in N])

print("### 50th / 99th percentile ULP error by band (N)\n")
table(["band"] + C, [[b] + [f"{N[b][c]['p50']} / {N[b][c]['p99']}" for c in C] for b in N])

print("### Totals over N\n")
n = tot("A", "n")
table(["Candidate", "max abs error", "max rel error", "negative", "zero", "NaN/inf", "monotonicity violations",
       "bitwise differences from A"],
      [[c, f"{mx(c, 'max_abs'):.3g}", f"{mx(c, 'max_rel'):.3g}", f"{tot(c, 'neg'):,}", f"{tot(c, 'zero'):,}",
        f"{tot(c, 'nan') + tot(c, 'inf'):,}", f"{tot(c, 'mono'):,}",
        f"{tot(c, 'diff_vs_A'):,} ({100 * tot(c, 'diff_vs_A') / n:.1f}%)"] for c in C])

print("### Colour over N (sRGB in [0, 1]; 8-bit code = round(255 sRGB))\n")
table(["Candidate", "max sRGB diff before clamp", "max sRGB diff after clamp", "8-bit code != oracle's",
       "max code diff", "8-bit code != A's"],
      [[c, f"{mx(c, 'srgb_unclamped'):.3g}", f"{mx(c, 'srgb_clamped'):.3g}", f"{tot(c, 'code_vs_oracle'):,}",
        mx(c, "code_max"), f"{tot(c, 'code_vs_A'):,}"] for c in C])

for name, label in (("pg_body", "pg_body, 1,000,001 random (k, s) (k in [0, 10], s log-uniform in [1e-5, 10], and the known input)"),
                    ("pg_km_r", "pg_km channel r, 100,000 random inputs (channels in [0, 4], half in [0, 1]; t in [0, 1])")):
    e = r["e2e"][name]
    print(f"### End to end: {label}\n")
    table(["Candidate", "max ULP", "p50 / p99", "max abs", "max rel", "negative", "zero", "sRGB diff before / after clamp",
           "code != oracle's (max diff)", "code != A's"],
          [[c, f"{e[c]['max_ulp']:,}", f"{e[c]['p50']} / {e[c]['p99']}", f"{e[c]['max_abs']:.3g}", f"{e[c]['max_rel']:.3g}",
            f"{e[c]['neg']:,}", f"{e[c]['zero']:,}", f"{e[c]['srgb_unclamped']:.3g} / {e[c]['srgb_clamped']:.3g}",
            f"{e[c]['code_vs_oracle']:,} ({e[c]['code_max']})", f"{e[c]['code_vs_A']:,}"] for c in C])

print("### Region V (q > 2^17, finite, exhaustive): results that are 0, negative, NaN or infinite\n")
table(["band", "values", "R(q) subnormal"] + [f"{c}: 0 / <0 / NaN,inf / max ULP" for c in C[:5]],
      [[b, f"{V[b]['A']['n']:,}", f"{r['V_subnormal_oracle'][b]:,}"] +
       [f"{V[b][c]['zero']:,} / {V[b][c]['neg']:,} / {V[b][c]['nan'] + V[b][c]['inf']:,} / {V[b][c]['max_ulp']:,}" for c in C[:5]]
       for b in V])

print("### Region X (out of the physical domain): NaN / negative / 1 / other\n")
X = r["X"]
cs = ["A", "B", "C", "D", "E", "Bs", "Cs", "Ds"]
table(["inputs", "n"] + cs, [[k, X[k]["A"]["n"]] + [f"{X[k][c]['nan']}/{X[k][c]['neg']}/{X[k][c]['one']}/{X[k][c]['other']}" for c in cs] for k in X])

print("### Lavapipe (every 64th binary32 of N, 18,874,369 values)\n")
table(["Kernel", "max ULP", "p99", "negative", "zero", "NaN", "increases between adjacent samples", "differs from Rust f32"],
      [[k, v["max_ulp"], v["p99"], v["neg"], v["zero"], v["nan"], v["mono_adjacent_samples"], f"{v['differs_from_cpu_N']:,}"]
       for k, v in g.items() if k.startswith("gpu")])
