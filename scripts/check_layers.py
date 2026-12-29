"""Checks that every crate depends only on the crates its layer allows.

Usage: python scripts/check_layers.py

The rule table is the single source of truth and mirrors docs/architecture.md. A new crate
must be added here before it can be used; CI fails otherwise.
"""

from __future__ import annotations

import json
import subprocess
import sys

# Which workspace crates each crate may depend on. Makepad is listed as "makepad".
ALLOWED: dict[str, set[str]] = {
    "zt-core": set(),
    "zt-pine": {"zt-core"},
    "zt-studies": {"zt-core", "zt-pine"},
    "zt-quant": {"zt-core", "zt-studies"},
    "zt-protocol": {"zt-core"},
    "zt-application": {"zt-core", "zt-protocol", "zt-pine", "zt-studies", "zt-quant"},
    "zt-assistant": {"zt-core", "zt-protocol", "zt-studies", "zt-application"},
    "zt-ui": {"makepad"},
    "zt-app": {
        "zt-core",
        "zt-protocol",
        "zt-pine",
        "zt-studies",
        "zt-quant",
        "zt-application",
        "zt-assistant",
        "zt-ui",
        "makepad",
    },
    "zt-admin": {"zt-protocol", "zt-application", "zt-ui", "makepad"},
}


def main() -> int:
    raw = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        text=True,
        capture_output=True,
        check=True,
    ).stdout
    packages = json.loads(raw)["packages"]
    ours = {package["name"] for package in packages}
    errors = []
    for package in packages:
        name = package["name"]
        if name not in ALLOWED:
            errors.append(f"{name}: not in scripts/check_layers.py; give it a layer first")
            continue
        for dep in package["dependencies"]:
            target = dep["name"]
            if target.startswith("makepad"):
                target = "makepad"
            elif target not in ours:
                continue
            if target not in ALLOWED[name]:
                errors.append(f"{name} may not depend on {dep['name']}")
    for error in errors:
        print(error, file=sys.stderr)
    if not errors:
        print(f"layers ok ({len(packages)} crates)")
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
