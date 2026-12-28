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
    raw=subprocess.check_output(["git","ls-files","--stage","-z"],cwd=root)
    digest=hashlib.sha256()
    for entry in sorted(set(raw.split(b"\0"))-{b""}, key=lambda v:v.split(b"\t",1)[1]):
        info,raw_name=entry.split(b"\t",1)
        mode,_,stage=info.split()
        name=raw_name.decode("utf-8")
        if stage!=b"0" or mode not in {b"100644",b"100755"}:
            fail("Unmerged or special tracked file requires review")
        if name.startswith(REVIEW_DIR):
            if Path(name).suffix not in {".json",".md"} or Path(name).parent.as_posix()!=REVIEW_DIR.rstrip("/"):
                fail("Only flat review evidence records may be excluded")
            continue
        path=root/name
        if path.is_symlink() or not path.is_file():
            fail("Missing or linked tracked file requires review")
        if name==MATRIX:
            policy=json.loads(path.read_text(encoding="utf-8"))
            for control in policy["controls"]:
                control.pop("status",None)
                control.pop("review",None)
            data=json.dumps(policy,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode("utf-8")
            file_hash=hashlib.sha256(data).digest()
        else:
            h=hashlib.sha256()
            with path.open("rb") as stream:
                for chunk in iter(lambda:stream.read(1024*1024),b""):
                    h.update(chunk)
            file_hash=h.digest()
        digest.update(mode+b" "+raw_name+b"\0")
        digest.update(file_hash)
    return digest.hexdigest()
def unique_pairs(items):
    values = dict(items)
    if len(values) != len(items):
        fail("Duplicate review field")
    return values


def validate_decision(control, review, record, plan):
    """AI decisions cover internal controls only. Never infer a decision from tests."""
    cid = control["id"]
    reviewer = {"A": "review_a", "B": "review_b", "C": "review_c", "D": "review_c"}[cid[0]]
    if (record.get("schema") != 1 or record.get("kind") != "internal_ai_review"
            or record.get("reviewer") != reviewer or review["reviewer"] != reviewer
            or record.get("author") != "implementation" or record.get("external_attestation") is not False
            or record.get("source_sha256") != review["source_sha256"]
            or not re.fullmatch("[0-9a-f]{64}", review["source_sha256"])
            or record.get("date") != review["date"]):
        fail("Review identity mismatch " + cid)
    decision = record["decisions"][cid]
    if (decision.get("verdict") != {"verified": "APPROVE", "not_applicable": "NOT_APPLICABLE", "withheld": "WITHHOLD"}[control["status"]]
            or decision.get("rationale") != review["rationale"]
            or not isinstance(decision.get("scope"), str) or not decision["scope"].strip()
            or decision.get("sections") != plan["controls"][cid]["sections"]
            or record["references"][cid[0]] != plan["sources"][cid[0]]["sha256"]):
        fail("Review scope mismatch " + cid)
    if (control["status"] == "withheld" and
            (not isinstance(decision.get("required"), str) or not decision["required"].strip())):
        fail("Missing resolution criteria " + cid)
    paths = decision.get("evidence")
    if (not isinstance(paths, list) or not paths or len(paths) != len(set(paths))
            or not set(paths) <= set(control["existing_evidence_candidates"])):
        fail("Missing reviewed evidence " + cid)
    if cid == "A-03" and decision["verdict"] == "APPROVE":
        # Reports are in the tracked digest, outside the review-record exception.
        # An authorized reviewer still has to evaluate content and the source delta.
        specialists = plan["controls"][cid].get("specialist_reviews")
        if (type(specialists) is not dict or set(specialists) != {"review_a", "review_b", "review_c"}
                or not all(isinstance(p, str) and re.fullmatch(r"docs/reviews/[a-z0-9-]+[.]md", p)
                           and p in paths for p in specialists.values())
                or len(set(specialists.values())) != 3):
            fail("Missing specialist interface reviews " + cid)


def check_record(root, control, review, path):
    if (path.suffix != ".json" or path.parent.is_symlink() or
            path.resolve().parent != root.resolve() / REVIEW_DIR):
        fail("Expected direct JSON review record")
    subprocess.run(["git", "ls-files", "--error-unmatch", "--", review["record"]],
                   cwd=root, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    data = json.loads(path.read_bytes(), object_pairs_hook=unique_pairs)
    plan = json.loads((root / "docs/AGID_AUTOMATION.json").read_bytes(), object_pairs_hook=unique_pairs)
    validate_decision(control, review, data, plan)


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
        if c.get("annex")!=cid[0] or c.get("status") not in {"pending_review","verified","not_applicable","withheld"}:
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
            fail("Incomplete control review "+cid)
        reviewed=datetime.date.fromisoformat(r["date"])
        if reviewed>today or (today-reviewed).days>365:
            fail("Expired or future review")
        name=r["record"]
        path=root/name
        if not name.startswith(REVIEW_DIR) or ".." in Path(name).parts or not path.is_file() or path.is_symlink() or path.resolve().parent!=(root/REVIEW_DIR).resolve():
            fail("Invalid review record")
        if not re.fullmatch(r"[a-f0-9]{64}",r["record_sha256"]) or hashlib.sha256(path.read_bytes()).hexdigest()!=r["record_sha256"]:
            fail("Review evidence hash mismatch")
        check_record(root,c,r,path)
        if digest is None:
            digest=tracked_digest(root)
        if c["status"]=="withheld" or r["source_sha256"]!=digest:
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
        matrix=json.loads((ROOT/MATRIX).read_bytes(),object_pairs_hook=unique_pairs)
        digest=tracked_digest(ROOT)
        pending=validate(matrix,ROOT,digest=digest)
        current=[c for c in matrix["controls"] if (c.get("review") or {}).get("source_sha256")==digest]
        accepted=sum(c["status"]=="verified" for c in current)
        withheld=sum(c["status"]=="withheld" for c in current)
        print(f"AgID internal AI decisions {len(current)}/{len(REQUIRED)}, approved {accepted}, withheld {withheld}, unresolved {len(pending)}")
        if args.require_complete and pending:
            print("Unresolved internal controls " + ", ".join(pending),file=sys.stderr)
            return 1
        return 0
    except (AttributeError,ValueError,KeyError,TypeError,OSError,subprocess.SubprocessError) as exc:
        print("AgID evidence contract blocked: "+type(exc).__name__,file=sys.stderr)
        return 1
if __name__=="__main__":
    sys.exit(main())
