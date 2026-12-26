"""Fetches the Makepad SDK at the pinned revision and applies ZoneTrading's patches.

Usage: python scripts/setup_sdk.py [--check]

The SDK goes to third_party/makepad/sdk (ignored by git). Patches are applied in the order
third_party/makepad/sdk.json lists them. With --check nothing is changed: every patch must
already be applied (it reverse-applies cleanly), which is what CI verifies.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAKEPAD = ROOT / "third_party" / "makepad"
SDK = MAKEPAD / "sdk"


def git(*args: str, cwd: Path = SDK, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["git", *args], cwd=cwd, text=True, capture_output=True, check=check)


def applied(patch: Path) -> bool:
    return git("apply", "--check", "--reverse", str(patch), check=False).returncode == 0


def main() -> int:
    manifest = json.loads((MAKEPAD / "sdk.json").read_text(encoding="utf-8"))
    patches = [MAKEPAD / "patches" / name for name in manifest["patches"]]
    check_only = "--check" in sys.argv[1:]

    if not SDK.exists():
        if check_only:
            print("SDK missing: run python scripts/setup_sdk.py", file=sys.stderr)
            return 1
        git("init", "-q", str(SDK), cwd=MAKEPAD)
        git("remote", "add", "origin", manifest["repository"])
    if git("rev-parse", "HEAD", check=False).stdout.strip() != manifest["revision"]:
        if check_only:
            print("SDK is not at the pinned revision", file=sys.stderr)
            return 1
        git("fetch", "-q", "--depth", "1", "origin", manifest["revision"])
        git("checkout", "-q", "--force", "FETCH_HEAD")

    missing = [patch for patch in patches if not applied(patch)]
    if check_only:
        for patch in missing:
            print(f"not applied: {patch.name}", file=sys.stderr)
        return 1 if missing else 0
    for patch in missing:
        result = git("apply", "--whitespace=nowarn", str(patch), check=False)
        if result.returncode != 0:
            print(f"{patch.name} does not apply:\n{result.stderr}", file=sys.stderr)
            return 1
        print(f"applied {patch.name}")
    print(f"Makepad SDK ready at {manifest['revision'][:12]} with {len(patches)} patches")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
