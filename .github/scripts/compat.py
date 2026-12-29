#!/usr/bin/env python3
"""Checks that a change keeps what the users of the crates rely on, by comparing two checkouts.

  python3 .github/scripts/compat.py crates <base-dir> <head-dir>
  python3 .github/scripts/compat.py api <crate> <base-items> <head-items>

Each finding is one line; the exit code is 1 if there is any.

`crates` reads `cargo metadata --no-deps --offline` of every workspace in both checkouts (a
Cargo.toml with a [workspace] table) and the list public-crates.txt, and finds:

  member-removed   a package of a workspace is gone. A rename is a removal for the users.
  publish-false    a package that could be published to crates.io no longer can (`publish = false`,
                   or a list of registries without crates-io).
  lib-removed      a package no longer has a library target, it has another name (the name in
  lib-renamed      `use`), or it lost what Rust crates use of it: the ordinary items (it had a
  lib-kind-removed lib, rlib or dylib type and has none), or the macros (it was a proc-macro and
                   is not). So `lib` to `proc-macro`, or back, is a removal; so is a library left
                   with only cdylib or staticlib.
  public-removed   a crate left the public set: the `public` lines of public-crates.txt,
                   and every package whose `publish` is not false.
  public-unknown   public-crates.txt names a crate that is not a package of a workspace.
  feature-removed  a feature of a public crate is gone.
  default-removed  a feature left the default features of a public crate.

A deliberate removal is declared in public-crates.txt of the head with a line that stays there
for good, so that the reason can still be found later:

  removed <crate> <why, and where it went>
  removed <crate>/[lib] <why>               (the library target: removed, renamed or not for Rust)
  removed <crate>/<feature> <why>
  removed <crate>/default/<feature> <why>

A package name must be unique across the workspaces of a checkout, so that a package that moves
from one workspace to another is not read as removed.

`api` compares two lists of public items, as `cargo public-api -sss` prints them, of the base and
of the head built with the same features. Run with --no-default-features on both sides, an item
of the base that the head lacks was removed, changed, or moved behind a feature: for a user who
turns on no feature, each is a breaking change.
"""
import json
import pathlib
import re
import subprocess
import sys

LIB_KINDS = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}
# The crate types through which another Rust crate uses a library, in two groups that cannot
# stand in for each other: ordinary items, and procedural macros.
RUST_KINDS = ({"lib", "rlib", "dylib"}, {"proc-macro"})
# A feature name cannot contain `[`, so this key cannot be read as the feature `lib`.
LIB_WAIVER = "{}/[lib]"


def read_list(root):
    public, removed = set(), {}
    path = root / "public-crates.txt"
    if path.exists():
        for line in path.read_text().splitlines():
            words = line.split(maxsplit=2)
            if len(words) >= 2 and words[0] == "public":
                public.add(words[1])
            elif len(words) == 3 and words[0] == "removed":
                removed[words[1]] = words[2]
            elif words and not words[0].startswith("#"):
                sys.exit(f"public-crates.txt: cannot read {line!r}")
    # Before public-crates.txt, the public crates were the `CRATES:` of the api-diff workflow.
    # Read it too, so that a base from that time has the same public set.
    workflow = root / ".github/workflows/api-diff.yml"
    if workflow.exists():
        m = re.search(r"^\s*CRATES:\s*(.+)$", workflow.read_text(), re.M)
        if m:
            public |= set(m.group(1).split())
    return public, removed


def snapshot(root):
    root = pathlib.Path(root).resolve()
    files = subprocess.run(["git", "-C", str(root), "ls-files", "--cached", "--others", "--exclude-standard",
                            "Cargo.toml", "**/Cargo.toml"], capture_output=True, text=True, check=True).stdout
    packages = {}
    for rel in sorted(set(files.split())):
        manifest = root / rel
        if not manifest.exists() or not re.search(r"^\[workspace\]", manifest.read_text(), re.M):
            continue
        r = subprocess.run(["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1",
                            "--manifest-path", str(manifest)], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"cargo metadata failed for {rel}:\n{r.stderr}")
        for p in json.loads(r.stdout)["packages"]:
            if p["name"] in packages:
                sys.exit(f"{rel}: the package {p['name']} is also in {packages[p['name']]['workspace']}")
            features = p["features"]
            libs = [t for t in p["targets"] if set(t["kind"]) & LIB_KINDS]
            packages[p["name"]] = {
                "workspace": rel,
                "dir": str(pathlib.Path(p["manifest_path"]).parent.relative_to(root)),
                # `publish` is null (any registry), or the list of registries allowed.
                "publish": p["publish"] is None or "crates-io" in p["publish"],
                "lib": sorted(t["name"] for t in libs),
                "lib_kinds": sorted({k for t in libs for k in t["kind"]}),
                "features": sorted(features),
                "default": sorted(f for f in features.get("default", []) if not f.startswith("dep:")),
            }
    public, removed = read_list(root)
    public |= {n for n, p in packages.items() if p["publish"]}
    return {"packages": packages, "public": public, "removed": removed}


def compare_crates(base, head):
    out = []
    bp, hp, declared = base["packages"], head["packages"], head["removed"]
    gone, new = sorted(set(bp) - set(hp)), sorted(set(hp) - set(bp))
    for n in gone:
        if n in declared:
            continue
        twin = [a for a in new if hp[a]["dir"] == bp[n]["dir"] or set(hp[a]["lib"]) & set(bp[n]["lib"])]
        hint = f" (renamed to {twin[0]}?)" if twin else ""
        out.append(f"member-removed: {n} ({bp[n]['dir']}){hint}")
    for n in sorted(set(bp) & set(hp)):
        b, h = bp[n], hp[n]
        if b["publish"] and not h["publish"] and n not in declared:
            out.append(f"publish-false: {n}")
        if LIB_WAIVER.format(n) not in declared:
            if b["lib"] and not h["lib"]:
                out.append(f"lib-removed: {n}")
            elif b["lib"] != h["lib"]:
                out.append(f"lib-renamed: {n}: {b['lib']} -> {h['lib']}")
            elif any(g & set(b["lib_kinds"]) and not g & set(h["lib_kinds"]) for g in RUST_KINDS):
                out.append(f"lib-kind-removed: {n}: {', '.join(b['lib_kinds'])} -> {', '.join(h['lib_kinds'])}")
        if n not in base["public"]:
            continue
        for f in sorted(set(b["features"]) - set(h["features"])):
            if f"{n}/{f}" not in declared:
                out.append(f"feature-removed: {n}/{f}")
        for f in sorted(set(b["default"]) - set(h["default"])):
            if f"{n}/default/{f}" not in declared:
                out.append(f"default-removed: {n}/default/{f}")
    for n in sorted(base["public"] - head["public"]):
        if n not in declared and n not in gone:
            out.append(f"public-removed: {n}")
    for n in sorted(head["public"] - set(hp)):
        out.append(f"public-unknown: {n} is not a package of a workspace")
    return out


def compare_api(crate, base_items, head_items):
    def items(path):
        return {line for line in pathlib.Path(path).read_text().splitlines() if line.strip()}
    return [f"api-removed: {crate}: {item}" for item in sorted(items(base_items) - items(head_items))]


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "crates":
        findings = compare_crates(snapshot(sys.argv[2]), snapshot(sys.argv[3]))
    elif len(sys.argv) == 5 and sys.argv[1] == "api":
        findings = compare_api(*sys.argv[2:5])
    else:
        sys.exit(__doc__)
    print("\n".join(findings) or "nothing that users rely on was removed")
    sys.exit(1 if findings else 0)
