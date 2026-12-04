#!/usr/bin/env python3
"""Fail-closed evidence contract; not a compliance certificate."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
ROOT=Path(__file__).resolve().parents[2]
MATRIX="docs/AGID_SECURITY_CONTROLS.json"
REVIEW_DIR="docs/agid-evidence/"
REQUIRED=["A-01","A-02","A-03","A-04","A-05","B-01","B-02","B-03","B-04","B-05","B-06","B-07","B-08","C-01","C-02","C-03","D-01","D-02"]
def fail(message):
    raise ValueError(message)
def tracked_digest(root):
    raw=subprocess.check_output(["git","ls-files","-z"],cwd=root)
    digest=hashlib.sha256()
    for entry in sorted(set(raw.split(b"\0"))-{b""}):
        name=entry.decode("utf-8")
        if name==MATRIX or name.startswith(REVIEW_DIR):
            continue
        path=root/name
        if path.is_symlink() or not path.is_file():
            fail("Missing or linked tracked file requires review")
        digest.update(entry+b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()
def validate(matrix,root,require_complete=False,digest=None,today=None):
    today=today or datetime.date.today()
    if matrix.get("schema")!=1 or matrix.get("required_for_publication") is not True:
        fail("Missing mandatory policy")
    controls=matrix.get("controls")
    if not isinstance(controls,list) or sorted(c.get("id","") for c in controls)!=sorted(REQUIRED):
        fail("Missing, duplicate or unexpected control")
    pending=[]
    for c in controls:
        cid=c["id"]
        if c.get("annex")!=cid[0] or c.get("status") not in {"pending_review","verified","not_applicable"}:
            fail("Invalid control "+cid)
        if not all(isinstance(c.get(k),str) and c[k].strip() for k in ("en","it")):
            fail("Missing bilingual control")
        paths=c.get("existing_evidence_candidates")
        if not isinstance(paths,list) or not paths:
            fail("Missing traceability")
        for name in paths:
            if not isinstance(name,str) or Path(name).is_absolute() or ".." in Path(name).parts or not (root/name).is_file():
                fail("Invalid evidence candidate "+cid)
        if c["status"]=="pending_review":
            if c.get("review") is not None:
                fail("Pending control cannot claim approval")
            pending.append(cid)
            continue
        r=c.get("review")
        if not isinstance(r,dict) or not all(isinstance(r.get(k),str) and r[k].strip() for k in ("reviewer","date","record","record_sha256","source_sha256","rationale")):
            fail("Incomplete independent review "+cid)
        reviewed=datetime.date.fromisoformat(r["date"])
        if reviewed>today or (today-reviewed).days>365:
            fail("Expired or future review")
        name=r["record"]
        path=root/name
        if not name.startswith(REVIEW_DIR) or ".." in Path(name).parts or not path.is_file() or path.is_symlink() or path.resolve().parent!=(root/REVIEW_DIR).resolve():
            fail("Invalid review record")
        if not re.fullmatch(r"[a-f0-9]{64}",r["record_sha256"]) or hashlib.sha256(path.read_bytes()).hexdigest()!=r["record_sha256"]:
            fail("Review evidence hash mismatch")
        if digest is None:
            digest=tracked_digest(root)
        if r["source_sha256"]!=digest:
            pending.append(cid)
    if require_complete and pending:
        fail("Publication blocked: unverified controls "+",".join(pending))
    return pending
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--require-complete",action="store_true")
    parser.add_argument("--source-digest",action="store_true")
    args=parser.parse_args()
    try:
        if args.source_digest:
            print(tracked_digest(ROOT))
            return 0
        pending=validate(json.loads((ROOT/MATRIX).read_text(encoding="utf-8")),ROOT,args.require_complete)
        print(f"AgID evidence contract: {len(REQUIRED)-len(pending)}/{len(REQUIRED)} reviewed; {len(pending)} pending (not a certification)")
        return 0
    except (ValueError,KeyError,TypeError,OSError,subprocess.SubprocessError) as exc:
        print("AgID evidence contract blocked: "+type(exc).__name__,file=sys.stderr)
        return 1
if __name__=="__main__":
    sys.exit(main())
