#!/usr/bin/env python3
"""Tests of the rules of compat.py on made-up snapshots: python3 .github/scripts/compat_test.py"""
import copy
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import compat  # noqa: E402


def package(**changes):
    p = {"workspace": "Cargo.toml", "dir": "crates/a", "publish": True, "lib": ["a"], "lib_kinds": ["rlib"],
         "features": ["default", "x", "y"], "default": ["x"]}
    p.update(changes)
    return p


BASE = {"packages": {"a": package(), "t": package(dir="crates/t", publish=False, lib=[], lib_kinds=[])},
        "public": {"a"}, "removed": {}}


def head(removed=None, public=None, **changes):
    h = copy.deepcopy(BASE)
    h["packages"]["a"].update(changes)
    h["removed"] = removed or {}
    if public is not None:
        h["public"] = public
    return h


class Rules(unittest.TestCase):
    def check(self, h, *expected):
        self.assertEqual([f.split(":")[0] for f in compat.compare_crates(BASE, h)], list(expected))

    def test_no_change(self):
        self.check(head())

    def test_member_removed_and_renamed(self):
        h = head()
        del h["packages"]["t"]
        self.check(h, "member-removed")
        h["packages"]["t2"] = BASE["packages"]["t"]
        self.assertIn("renamed to t2", compat.compare_crates(BASE, h)[0])
        h["removed"] = {"t": "why"}
        self.check(h)

    def test_publish(self):
        self.check(head(publish=False), "publish-false")
        self.check(head(publish=False, removed={"a": "why"}))

    def test_lib(self):
        self.check(head(lib=[], lib_kinds=[]), "lib-removed")
        self.check(head(lib=["b"]), "lib-renamed")
        self.check(head(lib_kinds=["cdylib"]), "lib-kind-removed")
        self.check(head(lib_kinds=["cdylib", "staticlib"]), "lib-kind-removed")
        for kinds in (["cdylib", "rlib"], ["dylib"], ["lib"], ["cdylib", "dylib"]):
            self.check(head(lib_kinds=kinds))

    def test_proc_macro_is_not_a_library_of_items(self):
        self.check(head(lib_kinds=["proc-macro"]), "lib-kind-removed")
        self.check(head(lib_kinds=["proc-macro"], removed={"a/[lib]": "why"}))
        macro = copy.deepcopy(BASE)
        macro["packages"]["a"]["lib_kinds"] = ["proc-macro"]
        for kinds, expected in ((["lib"], ["lib-kind-removed"]), (["rlib"], ["lib-kind-removed"]), (["proc-macro"], [])):
            h = head(lib_kinds=kinds)
            self.assertEqual([f.split(":")[0] for f in compat.compare_crates(macro, h)], expected, kinds)
        for lib, kinds in (([], []), (["b"], ["rlib"]), (["a"], ["cdylib"])):
            self.check(head(lib=lib, lib_kinds=kinds, removed={"a/[lib]": "why"}))

    def test_lib_waiver_is_not_a_feature_named_lib(self):
        self.check(head(lib_kinds=["cdylib"], removed={"a/lib": "the feature lib"}), "lib-kind-removed")
        lib_feature = copy.deepcopy(BASE)
        lib_feature["packages"]["a"]["features"].append("lib")
        h = head(removed={"a/[lib]": "why"})
        self.assertEqual([f.split(":")[0] for f in compat.compare_crates(lib_feature, h)], ["feature-removed"])
        h["removed"]["a/lib"] = "why"
        self.assertEqual(compat.compare_crates(lib_feature, h), [])

    def test_features(self):
        self.check(head(features=["default", "x"]), "feature-removed")
        self.check(head(features=["default", "x"], removed={"a/y": "why"}))
        self.check(head(default=[]), "default-removed")
        self.check(head(default=[], removed={"a/default/x": "why"}))
        self.check(head(default=["x", "y"]))

    def test_public_set(self):
        self.check(head(public=set()), "public-removed")
        self.check(head(public=set(), removed={"a": "why"}))
        self.check(head(public={"a", "z"}), "public-unknown")

    def test_api(self):
        with tempfile.TemporaryDirectory() as d:
            old, new = pathlib.Path(d, "old"), pathlib.Path(d, "new")
            old.write_text("pub fn a::f()\npub mod a\n")
            new.write_text("pub mod a\npub fn a::g()\n")
            self.assertEqual(compat.compare_api("a", old, new), ["api-removed: a: pub fn a::f()"])
            self.assertEqual(compat.compare_api("a", new, new), [])


@unittest.skipUnless(shutil.which("cargo") and shutil.which("git"), "needs cargo and git")
class Snapshot(unittest.TestCase):
    """snapshot() on small generated workspaces, through cargo metadata."""

    def workspace(self, root, members):
        root.mkdir(parents=True, exist_ok=True)
        (root / "Cargo.toml").write_text(
            "[workspace]\nresolver = \"2\"\nmembers = [" + ", ".join(f'"{m}"' for m in members) + "]\n")
        for name, lib in members.items():
            (root / name / "src").mkdir(parents=True)
            (root / name / "src/lib.rs").write_text("")
            (root / name / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n{lib}')

    def snapshot(self, members, other=None):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            subprocess.run(["git", "init", "-q", str(root)], check=True)
            self.workspace(root, members)
            if other:
                self.workspace(root / "other", other)
            return compat.snapshot(root)

    def test_lib_kinds(self):
        base = self.snapshot({"a": ""})
        self.assertEqual(base["packages"]["a"]["lib_kinds"], ["lib"])
        for kinds, expected in (('["rlib"]', []), ('["dylib"]', []), ('["lib", "cdylib"]', []),
                                ('["cdylib"]', ["lib-kind-removed"]), ('["staticlib"]', ["lib-kind-removed"]),
                                ('["proc-macro"]', ["lib-kind-removed"])):
            h = self.snapshot({"a": f"[lib]\ncrate-type = {kinds}\n"})
            self.assertEqual([f.split(":")[0] for f in compat.compare_crates(base, h)], expected, kinds)

    def test_same_name_in_two_workspaces(self):
        with self.assertRaisesRegex(SystemExit, "the package a is also in"):
            self.snapshot({"a": ""}, other={"a": ""})


if __name__ == "__main__":
    unittest.main()
