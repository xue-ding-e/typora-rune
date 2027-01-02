"""Read-only working tree and optional two-remote delivery checks."""

import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def git(root, *args):
    return subprocess.run(
        ["git", "-C", root, *args], check=True, capture_output=True, timeout=60,
    ).stdout.decode("utf-8", errors="replace").rstrip("\n")


def check(root, remotes=(), tag=None):
    head = git(root, "rev-parse", "HEAD")
    status = git(root, "status", "--porcelain=v1", "-z", "--untracked-files=all")
    if status:
        raise ValueError("uncommitted or untracked files\n" + status.rstrip("\0").replace("\0", "\n"))
    generated = git(root, "ls-files", "-ci", "-z", "--exclude-per-directory=.gitignore")
    if generated:
        raise ValueError("tracked files match repository ignore rules\n" + generated.rstrip("\0").replace("\0", "\n"))
    if remotes and git(root, "branch", "--show-current") != "main":
        raise ValueError("verify delivery from the main checkout")
    branch = "refs/heads/main"
    patterns = [branch]
    if tag:
        ref = f"refs/tags/{tag}"
        git(root, "check-ref-format", ref)
        patterns.extend([ref, ref + "^{}"])
    for remote in remotes:
        if not remote or remote.startswith("-") or remote not in git(root, "remote").splitlines():
            raise ValueError(f"unknown remote {remote!r}")
        output = git(root, "ls-remote", remote, *patterns)
        refs = {refname: sha for sha, refname in (line.split("\t", 1) for line in output.splitlines())}
        if refs.get(branch) != head:
            raise ValueError(f"{remote}/main does not point at {head}")
        if tag and refs.get(ref + "^{}", refs.get(ref)) != head:
            raise ValueError(f"{remote} tag {tag} does not point at {head}")
    return head


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--published", action="store_true", help="compare CNB and GitHub main with HEAD")
    parser.add_argument("--tag", help="also check this exact release tag on both remotes")
    args = parser.parse_args()
    remotes = ("origin", "github") if args.published or args.tag else ()
    try:
        sha = check(ROOT, remotes, args.tag)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        sys.exit(f"Delivery check failed: {error}")
    print(f"Clean working tree at {sha}")
    if remotes:
        print("Verified origin/main and github/main" + (f" and tag {args.tag}" if args.tag else ""))
