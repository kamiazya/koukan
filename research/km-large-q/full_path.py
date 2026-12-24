"""Independent decimal check of the reference of crates/generated/tests/km_full_path.rs.

Reads the sample that the Rust sweep writes (KM_FULL_PATH_SAMPLE: lines `set kind k s E`, hex bit
patterns; kind S = sampled, X = decided exactly in Rust, P = printed in a results table) and
recomputes RN(R(k / s')) with measure.py's decimal oracle (the original form, 110 + 2
ceil(log10(max(q, 1))) digits, rounded directly to the binary32 grid). Checks every X and P line and
10^5 of the S lines chosen with seed 21; a planted one-ULP change of one checked line must be
detected.

  python3 -I full_path.py SAMPLE OUT.json
"""
import importlib.util
import json
import os
import sys

import numpy as np

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("measure", os.path.join(here, "measure.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

L = m.L1E4


def f32_of(h):
    return np.array([int(h, 16)], dtype=np.uint32).view(np.float32)[0]


def expected(k, s):
    """Decimal RN(R(k / s')) as bits, or None for an input outside the decimal oracle."""
    sp = L if s < L else s
    if k == 0 or np.isinf(sp):
        return m.fbits(np.float32(1)), "special"
    if np.isinf(k):
        return 0, "special"
    y, exact = m.decimal_rn(np.float32(k), np.float32(sp))
    return m.fbits(y), ("decided exactly" if exact else "decimal")


def main():
    sample, out = sys.argv[1], sys.argv[2]
    rows = [ln.split() for ln in open(sample)]
    s_rows = [r for r in rows if r[1] == "S"]
    other = [r for r in rows if r[1] != "S"]
    rng = np.random.default_rng(21)
    pick = rng.choice(len(s_rows), size=min(10 ** 5, len(s_rows)), replace=False)
    checked = other + [s_rows[i] for i in sorted(pick)]
    res = {"sample_lines": len(rows), "S_lines": len(s_rows), "checked": {}, "disagreements": [],
           "how": {}}
    for r in checked:
        k, s, e = f32_of(r[2]), f32_of(r[3]), int(r[4], 16)
        want, how = expected(k, s)
        res["checked"][r[1]] = res["checked"].get(r[1], 0) + 1
        res["how"][how] = res["how"].get(how, 0) + 1
        if want != e:
            res["disagreements"].append({"set": r[0], "kind": r[1], "k": r[2], "s": r[3], "rust": r[4],
                                         "decimal": f"{want:08x}"})
    # negative control: the first checked S line with its Rust value moved one ULP toward zero
    r = next(r for r in checked if r[1] == "S" and int(r[4], 16) > 1)
    want, _ = expected(f32_of(r[2]), f32_of(r[3]))
    res["planted"] = {"k": r[2], "s": r[3], "rust_moved": f"{int(r[4], 16) - 1:08x}",
                      "detected": want != int(r[4], 16) - 1}
    with open(out, "w") as fh:
        json.dump(res, fh, indent=1)
    print(json.dumps({k: v for k, v in res.items() if k != "disagreements"}),
          "disagreements:", len(res["disagreements"]))


if __name__ == "__main__":
    main()
