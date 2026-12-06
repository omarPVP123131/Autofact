#!/usr/bin/env python3
"""Check Git publication inputs, license metadata, obvious credentials and include_bytes inputs.
Heuristic hygiene check only, not a complete secret or legal audit.
"""
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RETIRED_ASSET_COPIES = {
    "crates/autofact-web/static/sprites/atlas3d_albedo.png",
    "crates/autofact-web/static/sprites/atlas3d_normal.png",
}


def main():
    raw = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT
    )
    names = sorted(set(x.decode("utf-8") for x in raw.split(b"\0") if x))
    deleted = {n.decode("utf-8") for n in subprocess.check_output(["git", "ls-files", "--deleted", "-z"], cwd=ROOT).split(b"\0") if n}
    names = [n for n in names if n not in deleted]
    problems = []
    forbidden_parts = {"target", ".cache", "node_modules", "__pycache__", ".venv", ".ssh"}
    forbidden_suffixes = {".zip", ".exe", ".dll", ".pdb", ".wasm", ".bundle", ".pem", ".key"}
    # No matched value is printed, only its path and category.
    patterns = [
        re.compile(rb"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----"),
        re.compile(rb"gh[pousr]_" + rb"[A-Za-z0-9]{30,}"),
        re.compile(rb"github_pat_" + rb"[A-Za-z0-9_]{40,}"),
        re.compile(rb"AKIA" + rb"[0-9A-Z]{16}"),
        re.compile(rb"xox[baprs]-" + rb"[A-Za-z0-9-]{20,}"),
    ]
    for name in names:
        rel = Path(name)
        path = ROOT / rel
        if not path.is_file():
            problems.append(f"Missing file: {name}")
            continue
        if (name in RETIRED_ASSET_COPIES or forbidden_parts & set(rel.parts) or rel.name in {"id_rsa", "id_ed25519", ".netrc", ".npmrc", ".pypirc"} or path.suffix.lower() in forbidden_suffixes
                or rel.name == ".env" or rel.name.startswith(".env.") and rel.name != ".env.example"):
            problems.append(f"Unwanted publication input: {name}")
        if path.stat().st_size > 10 * 1024 * 1024:
            problems.append(f"Large Git input (>10 MiB): {name}")
        data = path.read_bytes()
        if any(pattern.search(data) for pattern in patterns):
            problems.append(f"Possible credential: {name}")
        if path.suffix == ".rs":
            for target in re.findall(rb'include_(?:bytes|str)!\s*\(\s*"([^"\n]+)"\s*\)', data):
                dependency = (path.parent / target.decode("utf-8")).resolve()
                if not dependency.is_file():
                    problems.append(f"Missing compile-time resource: {name} -> {target.decode('utf-8')}")
    for name in ["LICENSE-MIT", "LICENSE-APACHE", "docs/legal/THIRD_PARTY_NOTICES.md", "Cargo.lock",
                 "vendor/minifb/LICENSE", "crates/autofact-render/ui-assets/FONT-LICENSE.txt"]:
        if name not in names:
            problems.append(f"Required publication input absent: {name}")
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    if manifest["workspace"]["package"]["license"] != "MIT OR Apache-2.0":
        problems.append("Incorrect workspace license")
    for name in manifest["workspace"]["members"]:
        package = tomllib.loads((ROOT / name / "Cargo.toml").read_text(encoding="utf-8"))["package"]
        if package.get("license") != {"workspace": True}:
            problems.append(f"Package does not inherit dual license: {name}")
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"PASS: {len(names)} publication inputs; licenses, literal includes and heuristic hygiene.")
    print("No claim of exhaustive secret detection or legal clearance.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
