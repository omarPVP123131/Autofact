#!/usr/bin/env python3
"""Enforce repository boundaries and budgets for the refactored entry points."""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ROOT_FILES = {"README.md", "Cargo.toml", "Cargo.lock", "LICENSE-MIT", "LICENSE-APACHE", ".gitignore", ".gitattributes"}
ROOT_DIRS = {".github", "crates", "design", "docs", "scripts", "vendor"}
SCRIPT_GROUPS = {"ci", "tests", "dev", "packaging", "assets", "windows", "web", "design"}
ENTRY_LIMITS = {
    "crates/autofact-render/src/lib.rs": 650,
    "crates/autofact-render/src/desktop/mod.rs": 650,
    "crates/autofact-core/src/world/mod.rs": 650,
    "crates/autofact-render/src/session/scene3d/mod.rs": 120,
    "crates/autofact-render/src/session/update/mod.rs": 90,
    "crates/autofact-render/src/session/scene3d/overlays/mod.rs": 60,
    "crates/autofact-core/src/world/persistence/mod.rs": 90,
}


SUBTREE_LIMITS = {
    "crates/autofact-render/src/session/update/": 300,
    "crates/autofact-render/src/session/scene3d/overlays/": 550,
    "crates/autofact-core/src/world/persistence/": 350,
}
RETIRED_MODULES = {
    "crates/autofact-render/src/session/update.rs",
    "crates/autofact-render/src/session/scene3d/overlays.rs",
    "crates/autofact-core/src/world/persistence.rs",
}


def validate(names, root=ROOT):
    problems = []
    for name in names:
        rel = Path(name)
        if name in RETIRED_MODULES:
            problems.append(f"Retired monolithic module: {name}; use its responsibility subtree")
        if len(rel.parts) == 1 and name not in ROOT_FILES:
            problems.append(f"Unexpected root file: {name}; put documentation in docs/ or design/")
        if len(rel.parts) > 1 and rel.parts[0] not in ROOT_DIRS:
            problems.append(f"Unexpected root directory: {rel.parts[0]}")
        if rel.parts[0] == "scripts" and (len(rel.parts) < 3 or rel.parts[1] not in SCRIPT_GROUPS):
            problems.append(f"Uncategorized tool: {name}")
        if name.startswith("design/") and rel.suffix in {".rs", ".py", ".cjs", ".ps1", ".log", ".csv", ".txt"}:
            problems.append(f"Code/evidence does not belong in design/: {name}")
        if rel.suffix == ".md" and name != "README.md" and rel.parts[0] not in {"docs", "design", "vendor", "crates"}:
            problems.append(f"Misplaced Markdown: {name}")
        path = root / rel
        if not path.is_file():
            continue  # Missing resources are checked by check_repository.py and Rust.
        if rel.suffix == ".rs":
            text = path.read_text(encoding="utf-8")
            limit = ENTRY_LIMITS.get(name)
            if limit is None:
                limit = next((budget for prefix, budget in SUBTREE_LIMITS.items() if name.startswith(prefix)), None)
            if limit is None and name.startswith(("crates/autofact-render/src/session/", "crates/autofact-render/src/desktop/")):
                limit = 1800
            if limit is None and name.startswith("crates/autofact-core/src/world/"):
                limit = 1300
            if limit is not None and len(text.splitlines()) > limit:
                problems.append(f"Responsibility module exceeds {limit} lines: {name}; split it, do not increase the budget")
            if re.search(r'include!\s*\(\s*"desktop_', text):
                problems.append(f"Textually included UI fragment: {name}; use a real module")
            if name == "crates/autofact-render/src/lib.rs" and "impl Session {" in text:
                problems.append("Session implementations belong in session/, not lib.rs")
        if name.startswith(".github/workflows/"):
            for ref in re.findall(r"scripts/[A-Za-z0-9_./-]+\.(?:py|ps1|sh)", path.read_text(encoding="utf-8")):
                if not (root / ref).is_file():
                    problems.append(f"Broken workflow tool path: {name}: {ref}")
    for name in ["README.md", "docs/README.md", "design/README.md"]:
        path = root / name
        if not path.is_file():
            problems.append(f"Missing navigation entry point: {name}")
    # Historical documents deliberately preserve references to retired artifacts.
    active = ["README.md", "docs/README.md", "design/README.md", "docs/CONTRIBUTING.md"]
    active += [n for n in names if n.startswith(("docs/guides/", "docs/development/", "docs/architecture/", "docs/testing/")) and n.endswith(".md")]
    for name in active:
        path = root / name
        if not path.is_file():
            continue
        for target in re.findall(r"\]\(([^)]+)\)", path.read_text(encoding="utf-8")):
            if re.match(r"^(?:https?://|mailto:|#)", target):
                continue
            if not (path.parent / target.split("#", 1)[0]).exists():
                problems.append(f"Broken active documentation link: {name}: {target}")
    return problems


def main():
    raw = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT)
    names = sorted({n.decode("utf-8") for n in raw.split(b"\0") if n})
    deleted = {n.decode("utf-8") for n in subprocess.check_output(["git", "ls-files", "--deleted", "-z"], cwd=ROOT).split(b"\0") if n}
    names = [n for n in names if n not in deleted]
    problems = validate(names)
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"PASS: {len(names)} inputs; layout, module budgets, workflow paths and active documentation links.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
