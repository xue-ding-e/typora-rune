"""Exercise the offline upgrade checks with disposable copies of the real pins."""

import json
from pathlib import Path
import shutil
import tempfile
import unittest

from scripts.check_rune import ROOT, UPSTREAM, check


class RuneCheckTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        for name in ("Cargo.toml", "Cargo.lock", ".rune-pin.json", "rune.toml",
                     "THIRD_PARTY_NOTICES.md", "CHANGELOG.md", "docs/EVIDENCE.md",
                     "parity/ledger.json"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, path)
        shutil.copytree(ROOT / "src", self.root / "src")
        self.rev = json.loads((self.root / ".rune-pin.json").read_text(encoding="utf-8"))["rev"]
        self.other = "0" * 40
        check(self.root, self.rev)

    def test_platform_alias_cannot_pin_another_commit(self):
        with (self.root / "Cargo.toml").open("a", encoding="utf-8") as manifest:
            manifest.write(f"""
[target.'cfg(windows)'.dependencies]
ui = {{ package = "rune", git = "{UPSTREAM}", rev = "{self.other}" }}
""")
        with self.assertRaisesRegex(ValueError, r"target.*dependencies.ui"):
            check(self.root)

    def test_obsolete_patch_is_rejected_even_at_current_commit(self):
        with (self.root / "Cargo.toml").open("a", encoding="utf-8") as manifest:
            manifest.write(f'\n[patch.crates-io.rune-kit]\ngit = "{UPSTREAM}"\nrev = "{self.rev}"\n')
        with self.assertRaisesRegex(ValueError, r"patch.crates-io.rune-kit"):
            check(self.root)

    def test_lock_checks_resolved_commit_for_non_prefixed_packages(self):
        lock = self.root / "Cargo.lock"
        with lock.open("a", encoding="utf-8") as output:
            output.write(f"""
[[package]]
name = "extra-upstream-crate"
version = "0.1.0"
source = "git+{UPSTREAM}?rev={self.rev}#{self.other}"
""")
        with self.assertRaisesRegex(ValueError, "extra-upstream-crate"):
            check(self.root)

    def test_stale_offline_pin_is_rejected(self):
        path = self.root / ".rune-pin.json"
        path.write_text(path.read_text(encoding="utf-8").replace(self.rev, self.other), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "rune-pin.json"):
            check(self.root)
