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
DX12_WINDOWS = "0.62.2"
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

def package(packages, name, version=None):
    matches=[p for p in packages if p["name"]==name and
             (version is None or p["version"]==version)]
    if len(matches)!=1:
        raise ValueError(f"expected exactly one {name} package at {version}")
    return matches[0]

def windows_edge(packages, parent):
    edges=[dep for dep in parent.get("dependencies",[]) if dep.split()[0]=="windows"]
    if len(edges)!=1:
        raise ValueError(f"expected exactly one windows dependency of {parent['name']}")
    edge=edges[0]
    parts=edge.split()
    if len(parts)==1:
        return edge,package(packages,"windows")["version"]
    if len(parts)!=2:
        raise ValueError("unexpected Windows lock edge source")
    package(packages,"windows",parts[1])
    return edge,parts[1]

def dx12_graph(lock):
    packages=tomllib.loads(lock)["package"]
    hal=package(packages,"wgpu-hal","30.0.2")
    allocator=package(packages,"gpu-allocator","0.28.0")
    _, hal_version=windows_edge(packages,hal)
    _, allocator_version=windows_edge(packages,allocator)
    destination=package(packages,"windows",DX12_WINDOWS)
    if destination.get("source")!="registry+https://github.com/rust-lang/crates.io-index" or not re.fullmatch(r"[a-f0-9]{64}",destination.get("checksum","")):
        raise ValueError("Windows binding not a checksum-pinned registry package")
    return {"wgpu_hal_windows":hal_version,"gpu_allocator_windows":allocator_version,
            "aligned":hal_version==allocator_version==DX12_WINDOWS}

def align_dx12(lock):
    # Cargo can retain an older windows binding from the previous desktop
    # lock. The two crates share Direct3D COM types, so align just this edge
    # to the already-resolved registry package. Cargo must independently
    # accept/reconcile the resulting graph before --locked compilation.
    packages=tomllib.loads(lock)["package"]
    graph=dx12_graph(lock)
    if graph["wgpu_hal_windows"]!=DX12_WINDOWS:
        raise ValueError("unexpected wgpu-hal Windows binding")
    if graph["aligned"]:
        return lock
    allocator=package(packages,"gpu-allocator","0.28.0")
    old,previous=windows_edge(packages,allocator)
    if previous!="0.58.0":
        raise ValueError("unexpected allocator Windows binding")
    blocks=lock.split("[[package]]")
    replacements=0
    for i,block in enumerate(blocks[1:],1):
        p=tomllib.loads("[[package]]"+block)["package"][0]
        if p["name"]=="gpu-allocator" and p["version"]=="0.28.0":
            needle=f' "{old}",'
            if block.count(needle)!=1:
                raise ValueError("unexpected allocator lockfile edge syntax")
            blocks[i]=block.replace(needle,f' "windows {DX12_WINDOWS}",')
            replacements+=1
    if replacements!=1:
        raise ValueError("expected exactly one allocator edge")
    updated="[[package]]".join(blocks)
    expected=tomllib.loads(lock)
    pkg=package(expected["package"],"gpu-allocator","0.28.0")
    pkg["dependencies"]=[f"windows {DX12_WINDOWS}" if d==old else d for d in pkg["dependencies"]]
    if tomllib.loads(updated)!=expected or not dx12_graph(updated)["aligned"]:
        raise ValueError("unexpected lockfile changes")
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
    parser.add_argument("command",choices=["prepare","align-dx12","inspect","gate"])
    parser.add_argument("--manifest",type=Path,default=Path("rust-desktop/Cargo.toml"))
    parser.add_argument("--lock",type=Path,default=Path("rust-desktop/Cargo.lock"))
    parser.add_argument("--report",type=Path,default=Path("eframe-probe-report.json"))
    args=parser.parse_args()
    if args.command=="prepare":
        original=args.manifest.read_text(encoding="utf-8")
        args.manifest.write_text(prepare(original),encoding="utf-8")
    elif args.command=="align-dx12":
        args.lock.write_text(align_dx12(args.lock.read_text(encoding="utf-8")),encoding="utf-8")
    elif args.command=="inspect":
        raw=args.lock.read_text(encoding="utf-8")
        result=inspect(raw)
        result["dx12_graph"]=dx12_graph(raw)
        args.report.write_text(json.dumps(result,indent=2)+"\n",encoding="utf-8")
        print(json.dumps(result,sort_keys=True))
    else:
        # Re-read the actual lock rather than trusting a generated report.
        raw=args.lock.read_text(encoding="utf-8")
        result=inspect(raw)
        if not dx12_graph(raw)["aligned"]:
            raise SystemExit("DX12 allocator and HAL bindings do not match")
        if result["remaining_original_blockers"]:
            raise SystemExit("Unresolved original desktop dependencies: "+", ".join(result["remaining_original_blockers"]))
if __name__=="__main__":
    main()
