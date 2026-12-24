"""Markdown tables of docs/research/km-large-q.md from the JSON that measure.py writes.

Usage: python3 -I tables.py RESULTS_DIR > tables.md
"""
import json
import os
import sys

R = sys.argv[1]
DOMS = ["T", "N", "V1", "V2", "V3", "V4"]
BASE = ["A", "C", "D", "F", "F2", "P", "NC"]
HY = ["CF", "CF2", "CD", "CP"]
TAU = [10, 16, 20, 24, 32, 48, 60]


def load(n):
    p = os.path.join(R, n)
    return json.load(open(p)) if os.path.exists(p) else None


def g(x):
    if isinstance(x, float):
        return f"{x:.3g}"
    return str(x)


def flags(cr):
    if cr is None:
        return "-"
    bad = [k for k, v in cr.items() if k != "valid" and not v]
    return "valid" if cr["valid"] else "fails " + ",".join(bad)


a = load("assembled.json")
if a:
    print("### Per domain and base candidate (exhaustive)\n")
    for dom in DOMS:
        print(f"#### {dom}\n")
        print("| cand | n | max ULP | at q | p50 | p99 | p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg | zero | NaN | inf | mono | first q > 4 ULP or NaN | first zero | criteria |")
        print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
        for c in BASE:
            o = a["base"][c]["stats"][dom]
            cr = a["base"][c]["criteria"][dom]
            print(f"| {c} | {o['n']} | {o['max_ulp']} | {o['arg_ulp_hex']} | {o['p50']} | {o['p99']} | {o['p99.99']} | "
                  f"{','.join(map(str, o['hist0..4,>4']))} | {g(o['max_abs'])} | {g(o['max_rel'])} | {o['neg']} | {o['zero']} | "
                  f"{o['nan']} | {o['inf']} | {o['mono']} | {o['first_bad_hex']} | {o['first_zero_hex']} | {flags(cr)} |")
        print()
    print("#### Union of T, N, V1-V4: monotonicity violations\n")
    print("| cand | mono (union) | first violations at |")
    print("|---|---|---|")
    for c in BASE:
        o = a["base"][c]["stats"]["union"]
        print(f"| {c} | {o['mono']} | {', '.join(hex(x) for x in o['mono_at'])} |")
    print()
    print("### Range-switched candidates: every tau on every domain (assembled from the exhaustive base results)\n")
    print("Cell: max ULP (subnormal ULPs on V4) and the failing criteria; mono-tau = violations across tau.\n")
    for h in HY:
        print(f"#### {h}\n")
        print("| tau | " + " | ".join(DOMS) + " | mono across tau | K4 union | qualifies |")
        print("|---|" + "---|" * (len(DOMS) + 3))
        for e in TAU:
            v = a["hybrid"][f"{h}@2^{e}"]
            cells = []
            for dom in DOMS:
                o, cr = v["stats"][dom], v["criteria"][dom]
                cells.append(f"{o['max_ulp']} {'ok' if cr['valid'] else 'FAIL ' + ','.join(k for k, x in cr.items() if k != 'valid' and not x)}")
            row = next(r for r in a["selection"][h]["rows"] if r["tau"] == e)
            print(f"| 2^{e} | " + " | ".join(cells) + f" | {v['stats']['union']['mono_cross_tau']} | {v['criteria']['K4 union']} | {row['qualifies']} |")
        s = a["selection"][h]["selected"]
        print(f"\nSelected by the rule: tau = 2^{s['tau']}" + (" (FAILING: no tau qualifies)" if s["failing"] else "") + "\n")
    print("### Sweep negative controls and consistency\n")
    for dom, v in a["negative_controls_sweep"].items():
        print(f"* {dom}: " + "; ".join(f"{k}: {x}" for k, x in v.items() if k != "plants") + f"; plants {json.dumps(v['plants'])}")
    print(f"* NC fails K1 on N: {a['NC fails K1 on N']} (max ULP {a['base']['NC']['stats']['N']['max_ulp']})")
    print(f"* assembled CF@2^20 equals the directly evaluated one: {a['assembly_control']}")
    print(f"* reproduction from the sweep: {json.dumps(a['reproduction_from_sweep'])}")
    print(f"* exact oracle resolutions per domain: { {d: m['exact_resolutions'] for d, m in a['sweep_meta'].items()} }")
    print(f"* binary64 approximation not finite or not positive: { {d: m['oracle_r_not_finite_positive'] for d, m in a['sweep_meta'].items()} }")
    print(f"* sweep seconds: { {d: round(m['seconds']) for d, m in a['sweep_meta'].items()} }\n")
    print("### FTZ emulation (exhaustive on T and V4)\n")
    print("| cand | T: differs from gradual | T: max ULP / zero / NaN / mono | V4: differs | V4: max ULP / zero / NaN / mono |")
    print("|---|---|---|---|---|")
    for c in BASE:
        f = a["ftz"][c]
        t, v4 = f["stats"]["T"], f["stats"]["V4"]
        print(f"| {c} | {f['differs_from_gradual'].get('T')} | {t['max_ulp']} / {t['zero']} / {t['nan']} / {t['mono']} | "
              f"{f['differs_from_gradual'].get('V4')} | {v4['max_ulp']} / {v4['zero']} / {v4['nan']} / {v4['mono']} |")
    for h in HY:
        c = f"{h}@2^{a['selection'][h]['selected']['tau']}"
        t, v4 = a["ftz"][c]["stats"]["T"], a["ftz"][c]["stats"]["V4"]
        print(f"| {c} | - | {t['max_ulp']} / {t['zero']} / {t['nan']} / {t['mono']} | - | "
              f"{v4['max_ulp']} / {v4['zero']} / {v4['nan']} / {v4['mono']} |")
    print()

b = load("boundaries.json")
if b:
    print("### Boundaries (bisection over binary32; checked exhaustively within 2^16 ULPs and on every 256th binary32)\n")
    print("| cand | intermediate | event | q (bits) | q | log2 q | monotone +-2^16 | monotone every 256th |")
    print("|---|---|---|---|---|---|---|---|")
    for grp, ev in (("overflow", "infinite"), ("zero", "zero")):
        for c, per in b[grp].items():
            for nm, v in per.items():
                if "first_q" in v:
                    print(f"| {c} | {nm} | first {ev} | {v['first_q']} | {v['q']:.9g} | {v['log2_q']:.6f} | {v['monotone_within_2^16']} | {v['monotone_on_every_256th']} |")
                else:
                    print(f"| {c} | {nm} | {ev} up to | {v['last_q']} | {v['q']:.9g} | | | |")
    print("\n| absorption / loss | first q | from q on | note |")
    print("|---|---|---|---|")
    for nm, v in b["absorption"].items():
        print(f"| {nm} | {v.get('first_q')} | {v.get('from_q_on_in_range', '')} | {v.get('range_checked', v.get('until', ''))} |")
    print(f"\nRN(R(q)) subnormal from q = {b['oracle_subnormal_from']}\n")

s = load("special.json")
# range-switched candidates are shown at the tau the selection rule picked (all taus are in the JSON)
SEL = {f"{h}@2^{a['selection'][h]['selected']['tau']}" for h in HY} if a else set()


def shown(c):
    base = c[:-1] if c.endswith("s") and "@" in c else c
    return "@" not in base or base in SEL


if s:
    print("### Z and X (guarded forms end in s)\n")
    print("| cand | +0 | -0 | +inf | -inf | NaN payloads -> NaN | (-2,0) NaN | [-2^17,-2] NaN | K6 |")
    print("|---|---|---|---|---|---|---|---|---|")
    for c in s["Z"]:
        if not shown(c):
            continue
        x = s["X"]
        print(f"| {c} | {s['Z'][c]['+0']} | {s['Z'][c]['-0']} | {x['+inf'][c]['example']} | {x['-inf'][c]['example']} | "
              f"{x['NaN payloads'][c]['nan']}/5 | {x['(-2, 0) sample'][c]['nan']} | {x['[-2^17, -2] sample'][c]['nan']} | {s['K6'][c]} |")
    print()
    for e in ("E1", "E2"):
        v = s[e]
        print(f"### {e} (sample)\n")
        print(f"n {v['n']}, q infinite {v['q_inf']}, q zero {v['q_zero']}, q subnormal {v['q_subnormal']}, "
              f"finite q range {v['q range']}, real q max {v['real q max']:.4g}, exact resolutions {v['exact_resolutions']}; "
              f"q-step loss {v['q-step loss: ulp distance RN(R(q_f32)) vs RN(R(q_real))']}\n")
        print("| cand | end-to-end max ULP | at q | p99 | hist 0..4,>4 | neg | zero | NaN | inf | reflectance step (finite q) max ULP | hist | zero |")
        print("|---|---|---|---|---|---|---|---|---|---|---|---|")
        for c, o in v["end_to_end"].items():
            if not shown(c):
                continue
            rs = v["reflectance_step (finite q)"][c]
            ah = None if o["arg_ulp"] is None else f"0x{o['arg_ulp']:08x}"
            print(f"| {c} | {o['max_ulp']} | {ah} | {o['p99']} | {','.join(map(str, o['hist0..4,>4']))} | {o['neg']} | {o['zero']} | {o['nan']} | {o['inf']} | "
                  f"{rs['max_ulp']} | {','.join(map(str, rs['hist0..4,>4']))} | {rs['zero']} |")
        print()
        if "ftz" in v:
            print(f"FTZ on {e}:\n")
            print("| cand | differs from gradual | end-to-end max ULP | zero | NaN |")
            print("|---|---|---|---|---|")
            for c, o in v["ftz"].items():
                if not shown(c):
                    continue
                print(f"| {c} | {o['differs_from_gradual']} | {o['end_to_end']['max_ulp']} | {o['end_to_end']['zero']} | {o['end_to_end']['nan']} |")
            print()
