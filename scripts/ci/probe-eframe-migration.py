#!/usr/bin/env python3
"""Isolated eframe dependency migration probe; never changes the release manifest in Git.

Use only in a disposable checkout. No authentication material, builds or
provider data are included in the output report.
"""
import argparse
import json
from pathlib import Path
import re
import tomllib

BASELINE = "0.30"
CANDIDATE = "0.38.1"
BLOCKERS = {"paste", "ttf-parser"}
TARGETS = {"cfg(windows)", "cfg(not(windows))"}
LINE = re.compile(r'(?m)^eframe = \{ version = "0\.30",')

def prepare(text):
    before = tomllib.loads(text)
    target = before["target"]
    for name in TARGETS:
        deps = target[name]["dependencies"]["eframe"]
        if deps["version"] != BASELINE or deps.get("default-features") is not False:
            raise ValueError("unexpected eframe baseline")
    updated, count = LINE.subn('eframe = { version = "='+CANDIDATE+'",', text)
    if count != len(TARGETS):
        raise ValueError("expected exactly two baseline declarations")
    after = tomllib.loads(updated)
    for name in TARGETS:
        entry=before["target"][name]["dependencies"]["eframe"]
        entry["version"]="="+CANDIDATE
    if before != after:
        raise ValueError("unexpected manifest changes")
    return updated

def inspect(lock):
    packages=tomllib.loads(lock)["package"]
    versions={}
    for p in packages:
        name,version=p["name"],p["version"]
        if name in BLOCKERS|{"eframe","egui","wgpu","skrifa","ab_glyph","owned_ttf_parser"}:
            versions.setdefault(name,set()).add(version)
    if versions.get("eframe") != {CANDIDATE}:
        raise ValueError("candidate lockfile does not resolve exact eframe")
    # Cargo.lock is cross-platform, so Windows-only dependencies also count.
    blocked=sorted(BLOCKERS & versions.keys())
    return {"schema":1,"scope":"disposable dependency resolution; not release approval",
            "candidate":CANDIDATE,"selected_versions":{k:sorted(v) for k,v in sorted(versions.items())},
            "remaining_original_blockers":blocked, "original_blockers_removed":not blocked}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command",choices=["prepare","inspect","gate"])
    parser.add_argument("--manifest",type=Path,default=Path("rust-desktop/Cargo.toml"))
    parser.add_argument("--lock",type=Path,default=Path("rust-desktop/Cargo.lock"))
    parser.add_argument("--report",type=Path,default=Path("eframe-probe-report.json"))
    args=parser.parse_args()
    if args.command=="prepare":
        original=args.manifest.read_text(encoding="utf-8")
        args.manifest.write_text(prepare(original),encoding="utf-8")
    elif args.command=="inspect":
        result=inspect(args.lock.read_text(encoding="utf-8"))
        args.report.write_text(json.dumps(result,indent=2)+"\n",encoding="utf-8")
        print(json.dumps(result,sort_keys=True))
    else:
        # Re-read the actual lock rather than trusting a generated report.
        result=inspect(args.lock.read_text(encoding="utf-8"))
        if result["remaining_original_blockers"]:
            raise SystemExit("Unresolved original desktop dependencies: "+", ".join(result["remaining_original_blockers"]))
if __name__=="__main__":
    main()
