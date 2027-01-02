"""Check the editor's Rune pins and build identity offline (Python 3.11+)."""

import argparse
import json
from pathlib import Path
import re
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
UPSTREAM = "https://github.com/anomalyco/rune"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def upstream_package(name, url):
    return (name == "rune" or name.startswith("rune-")
            or url.rstrip("/").removesuffix(".git") == UPSTREAM)


def check_dependencies(manifest, rev, required_patches):
    def check_table(section, table):
        for alias, spec in table.items():
            spec = spec if isinstance(spec, dict) else {}
            name = spec.get("package", alias)
            if not upstream_package(name, spec.get("git", "")):
                continue
            if section == "patch.crates-io":
                require(name in required_patches, f"remove obsolete {section}.{alias}")
            require(spec.get("git") == UPSTREAM and spec.get("rev") == rev,
                    f"{section}.{alias} must pin {UPSTREAM} at {rev}")

    scopes = [("", manifest), ("workspace.", manifest.get("workspace", {}))]
    scopes.extend((f"target.{target}.", tables) for target, tables in manifest.get("target", {}).items())
    for prefix, tables in scopes:
        for section in ("dependencies", "dev-dependencies", "build-dependencies"):
            check_table(prefix + section, tables.get(section, {}))
    for registry, table in manifest.get("patch", {}).items():
        check_table(f"patch.{registry}", table)
    patches = manifest.get("patch", {}).get("crates-io", {})
    for name in required_patches:
        patch = patches.get(name, {})
        require(patch.get("git") == UPSTREAM and patch.get("rev") == rev,
                f"missing or outdated Rune patch for {name}")


def check(root, expected=None):
    def read(name):
        return (root / name).read_text(encoding="utf-8")

    manifest = tomllib.loads(read("Cargo.toml"))
    packages = tomllib.loads(read("Cargo.lock"))["package"]
    deps = manifest["dependencies"]
    rev = deps["rune"]["rev"]
    require(re.fullmatch("[0-9a-f]{40}", rev), "Cargo.toml needs a full Rune Git SHA")
    require(expected is None or rev == expected, f"expected Rune {expected}, found {rev}")
    pin = json.loads(read(".rune-pin.json"))
    require(pin["repo"] == UPSTREAM and pin["rev"] == rev, "stale .rune-pin.json")
    check_dependencies(manifest, rev, pin["required_patches"])

    required = {
        ("dependencies", "rune"): {"native-file-dialog"},
        ("dependencies", "rune-kit"): {"syntax", "markdown", "mermaid", "math", "menu"},
        ("dependencies", "rune-markdown"): set(),
        ("dependencies", "rune-mermaid"): set(),
        ("dev-dependencies", "rune"): {"test-support"},
    }
    for (section, name), features in required.items():
        spec = manifest[section][name]
        missing = features.difference(spec.get("features", []))
        require(not missing, f"{section}.{name} missing features {sorted(missing)}")
    require(deps["rune-kit"].get("default-features") is False, "check rune-kit default features")
    require("rune/hot" in manifest["features"]["hot"], "hot must enable rune/hot")

    # procwatch also comes from this repository. Never filter by crate name alone.
    source = f"git+{UPSTREAM}?rev={rev}#{rev}"
    names = set()
    for package in packages:
        name = package["name"]
        origin = package.get("source", "")
        url = origin.removeprefix("git+").partition("?")[0].partition("#")[0]
        if upstream_package(name, url):
            require(origin == source, f"Cargo.lock has a different source or revision for {name}")
            names.add(name)
    for _, name in required:
        require(name in names, f"Cargo.lock missing {name}")
    require(f"]({UPSTREAM}/tree/{rev})" in read("THIRD_PARTY_NOTICES.md"),
            "THIRD_PARTY_NOTICES.md must link the pinned Rune tree")

    app = manifest["package"]
    version = app["version"]
    label = "v" + version.split(".")[1]
    locked = [p["version"] for p in packages if p["name"] == app["name"]]
    require(locked == [version], f"Cargo.lock must contain {app['name']} {version}")
    main = read("src/main.rs")
    for key, value in (("BUILD_LABEL", label), ("WINDOW_TITLE", f"Typora Rune {label}")):
        require(f'pub const {key}: &str = "{value}";' in main.splitlines(),
                f"src/main.rs {key} must match {value}")
    require(json.loads(read("parity/ledger.json"))["baseline_build"] == label,
            f"parity/ledger.json baseline_build must be {label}")
    require(read("CHANGELOG.md").partition("\n## ")[2].startswith(f"[{label}]"),
            f"CHANGELOG.md must start with [{label}] for CNB release notes")
    evidence = read("docs/EVIDENCE.md").partition("\n## ")[2].partition("\n## ")[0]
    require(evidence.split()[:1] == [label] and rev in evidence,
            f"document {label} and the current Rune SHA in the latest docs/EVIDENCE.md entry")
    dev = tomllib.loads(read("rune.toml"))["dev"]
    require(dev["bin"] == app["name"], "rune.toml dev.bin must match the editor")
    require(dev["patch"], "rune.toml dev.patch must cover the UI")
    for pattern in dev["patch"]:
        require(any(root.glob(pattern)), f"rune.toml patch pattern matches nothing: {pattern}")
    return f"{app['name']} {version} ({label}) / Rune {rev} / {len(names)} locked upstream packages"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expect", metavar="SHA", help="also require this exact upstream commit")
    try:
        print(check(ROOT, parser.parse_args().expect))
    except (OSError, KeyError, IndexError, TypeError, ValueError) as error:
        sys.exit(f"Rune check failed: {error}")
