"""Exercise the debug editor from a disposable workspace, including file dialogs."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
EDITOR = TARGET / "debug" / ("typora-rune.exe" if os.name == "nt" else "typora-rune")
OUT = TARGET / "headless-e2e"


def scene_for(name):
    if name.startswith("rich-") or name == "menu-parity-list-shortcuts":
        return "rich-paragraph"
    if name.startswith(("block-", "italic-")) or name == "inline-math-e2e":
        return "block-edit-paragraph"
    if name.startswith("outline-"):
        return "guide-outline"
    if name.startswith("replace-"):
        return "replace"
    if name in ("wheel-guide", "wheel-math"):
        return name.split("-")[1]
    return "default"


def verify(name, tree):
    nodes = {e["key"]: e for e in tree["elements"] if e.get("key")}
    source = nodes.get("source-editor", {}).get("text") or ""
    if name == "rich-format-italic-source":
        assert source == "*hello 世界*", "Ctrl+I did not persist italic Markdown"
    elif name == "menu-parity-list-shortcuts":
        assert source == "1. hello 世界", "ordered-list shortcut failed"
    elif name == "block-cancel":
        assert "KEEP" in source, "Escape discarded unsaved text"
    elif name == "menu-word-count":
        assert "word-count-dialog" in nodes, "missing word count dialog"
    elif name == "sidebar-outline-find":
        assert nodes["sidebar-find-input"]["text"] == "代码", "search did not receive input"
        assert "outline-2" in nodes and "outline-0" not in nodes, "heading filter failed"
    elif name == "sidebar-outline-dismiss":
        assert "sidebar-find-input" not in nodes, "outline search still visible"
        assert all(f"outline-{i}" in nodes for i in range(4)), "outline not restored"
    elif name == "sidebar-files-find":
        assert nodes["sidebar-find-input"]["text"] == "写作", "file search did not receive input"
        assert "tab-查找" in nodes and "file-tree" in nodes, "search replaced the file list"
    elif name == "context-menu-properties":
        assert "properties-dialog" in nodes, "missing file properties"
    elif name == "context-menu-rename-open":
        assert "rename-input" in nodes, "missing rename field"
    elif name == "sidebar-files-dismiss":
        assert "sidebar-find-input" not in nodes, "document search still visible"
        assert {"tab-大纲", "file-tree", "file-1"} <= nodes.keys(), "missing file list"
    elif name == "menu-parity-6":
        labels = {e.get("label") for e in tree["elements"] if e.get("role") == "menuitem"}
        assert {"项目主页", "反馈问题", "版本与下载", "快速入门"} <= labels, "missing project links"


def run(script, work):
    name = script.stem
    scene = scene_for(name)
    events = json.loads(script.read_text(encoding="utf-8"))
    # Include the last event even in scripts longer than one second.
    end = max((e["t"] + e.get("dur", 0) for e in events), default=0)
    at = os.environ.get("HEADLESS_AT", str(max(1.0, end + 0.35)))
    size = os.environ.get("HEADLESS_WIDTH", "2115") + "x" + os.environ.get("HEADLESS_HEIGHT", "1225")
    log, snap, tree = (OUT / f"{name}.{ext}" for ext in ("log", "png", "json"))
    env = dict(os.environ, TYPORA_RUNE_HOME=str(work / "profiles" / name))
    with log.open("wb") as output:
        subprocess.run(
            [EDITOR, "--scene", scene, "--script", script, "--snap", snap, "--tree", tree,
             "--size", size, "--scale", "1", "--at", at, "--settle"],
            env=env, cwd=work, stdout=output, stderr=subprocess.STDOUT, check=True, timeout=120,
        )
    verify(name, json.loads(tree.read_text(encoding="utf-8")))
    if name == "context-menu-rename-e2e":
        assert (work / "scratch/rename/docs/index.md").is_file(), "renamed file missing"


def main():
    if not EDITOR.is_file():
        sys.exit(f"Missing {EDITOR}. Run cargo build --locked first.")
    if not __debug__:
        sys.exit("Run without -O to enable UI assertions.")
    cases = {p.stem: p for p in sorted((ROOT / "tests/headless").glob("*.json"))}
    names = sys.argv[1:] or list(cases)
    if not names or set(names) - cases.keys():
        sys.exit("Specify headless script names without the .json extension.")
    OUT.mkdir(parents=True, exist_ok=True)
    failed = 0
    with tempfile.TemporaryDirectory(prefix="work-", dir=OUT) as tmp:
        work = Path(tmp)
        shutil.copytree(ROOT / "fixtures", work / "fixtures")
        shutil.copytree(ROOT / "fixtures/workspace-demo", work / "scratch/rename")
        (work / "scratch/image").mkdir()
        (work / "scratch/image/notes.md").write_text("# Notes\n", encoding="utf-8")
        for name in names:
            try:
                run(cases[name], work)
                print(f"PASS {name}", flush=True)
            except (OSError, ValueError, KeyError, AssertionError, subprocess.SubprocessError) as exc:
                failed += 1
                print(f"FAIL {name}: {exc}", flush=True)
                log = OUT / f"{name}.log"
                if log.exists():
                    print("\n".join(log.read_text(encoding="utf-8", errors="replace").splitlines()[-6:]))
    print(f"TOTAL={len(names)} FAILED={failed}")
    return int(failed != 0)


if __name__ == "__main__":
    sys.exit(main())
