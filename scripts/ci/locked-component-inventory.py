#!/usr/bin/env python3
"""Deterministic inventory of locked Rust packages, not a complete runtime SBOM."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib

ROOT=Path(__file__).resolve().parents[2]
COMPONENTS=("rust","rust-server","rust-desktop")

def inventory(root):
    result=[]
    for component in COMPONENTS:
        path=root/component/"Cargo.lock"
        if path.is_symlink() or not path.is_file():
            raise ValueError("Missing tracked lockfile")
        raw=path.read_bytes()
        lock=tomllib.loads(raw.decode("utf-8"))
        packages=lock.get("package")
        if not isinstance(packages,list) or not packages:
            raise ValueError("Missing package inventory")
        records=[]
        for p in packages:
            name,version=p["name"],p["version"]
            if not isinstance(name,str) or not re.fullmatch(r"[A-Za-z0-9_-]+",name) or not isinstance(version,str) or not re.fullmatch(r"[A-Za-z0-9.+-]+",version):
                raise ValueError("Invalid locked package")
            source=p.get("source","")
            if source.startswith("registry+"):
                kind="registry"
                checksum=p.get("checksum","")
                if not re.fullmatch(r"[a-f0-9]{64}",checksum):
                    raise ValueError("Missing registry checksum")
            elif source.startswith("git+"):
                kind="git"
                checksum=source.rsplit("#",1)[-1]
                if not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}",checksum):
                    raise ValueError("Unpinned git package")
            elif not source:
                kind="workspace-or-path"
                checksum=None
            else:
                raise ValueError("Unrecognized dependency source")
            # Deliberately omit registry URLs and Git origins; no credential paths.
            records.append({"name":name,"version":version,"source_kind":kind,"checksum_or_commit":checksum})
        result.append({"component":component,"lock_sha256":hashlib.sha256(raw).hexdigest(),
                       "packages":sorted(records,key=lambda x:(x["name"],x["version"],x["source_kind"],x["checksum_or_commit"] or ""))})
    return {"schema":1,"scope":"Rust lockfile packages, all target configurations; not a runtime SBOM",
            "coverage_limitations":["Python resolved transitive dependencies","OS packages and container layers","native binary build provenance","licenses and runtime target filtering"],"components":result}
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--out",type=Path,required=True)
    args=parser.parse_args()
    try:
        result=inventory(ROOT)
        args.out.write_text(json.dumps(result,sort_keys=True,indent=2)+"\n",encoding="utf-8")
        print("Locked Rust component inventory: "+str(sum(len(c["packages"]) for c in result["components"]))+" package records; complete runtime SBOM still pending")
        return 0
    except (ValueError,TypeError,KeyError,OSError) as exc:
        print("Locked component inventory failed: "+type(exc).__name__,file=sys.stderr)
        return 1
if __name__=="__main__":
    sys.exit(main())
