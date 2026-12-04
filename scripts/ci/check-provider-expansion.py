#!/usr/bin/env python3
"""Check approved expansion separately from compiled 37-provider RC catalog."""
import argparse,json
from collections import Counter
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
ROLES=("b-in","b-out","r-in","r-out")
FIELDS=("backup_input","backup_output","restore_input","restore_output")
STATES={"planned","candidate","lab_verified","field_verified"}
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--catalog",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    a=parser.parse_args()
    backlog=json.loads((ROOT/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_text())
    original=json.loads(a.catalog.read_text())
    original_ids={p["id"] for p in original}
    items=backlog["proposals"]
    assert backlog["status"]=="approved_implementation_backlog"
    assert len(items)==53 and len({p["id"] for p in items})==53
    assert len(original_ids)==len(original)==37
    assert not original_ids.intersection(p["id"] for p in items)
    assert sum(len(p["roles"]) for p in items)==156
    work=json.loads((ROOT/"docs/operations/expansion-workflows.json").read_text(encoding="utf-8"))
    implemented={p["id"] for p in items if any(s!="planned" for s in p["role_status"].values())}
    if set(work)!=implemented:
        raise SystemExit("Expansion workflow coverage mismatch: "+",".join(sorted(set(work)^implemented)))
    for pid,w in work.items():
        if not w.get("commands") or any(not w.get(lang,{}).get(k,"").strip() for lang in ("it","en") for k in ("source","backup","restore","retention")):
            raise SystemExit("Incomplete bilingual expansion workflow: "+pid)
    all_counts=Counter()
    tranches={}
    for t,expected in [(1,(10,38)),(2,(12,32)),(3,(31,86))]:
        rows=[p for p in items if p["tranche"]==t]
        assert (len(rows),sum(len(p["roles"]) for p in rows))==expected
        counts=Counter()
        for p in rows:
            assert len(p["roles"])==len(set(p["roles"]))
            assert set(p["roles"])<=set(ROLES) and set(p["role_status"])==set(p["roles"])
            assert set(p["role_status"].values())<=STATES
            if any(s in {"lab_verified","field_verified"} for s in p["role_status"].values()):
                assert p.get("evidence"),f"Missing test evidence: {p['id']}"
            counts.update(p["role_status"].values())
        all_counts.update(counts)
        tranches[str(t)]={"plugins":len(rows),"applicable_roles":expected[1],"role_counts":dict(counts)}
    compiled_counts=Counter(p[f] for p in original for f in FIELDS)
    assert sum(compiled_counts.values())==148
    report={"schema":1,"scope":"Compiled legacy roles separate from approved expansion; lab_verified is not production READY",
            "legacy":{"plugins":37,"applicable_roles":148-compiled_counts["unsupported"],"role_counts":dict(compiled_counts),
                      "providers":[{"id":p["id"],"roles":dict(zip(ROLES,[p[f] for f in FIELDS]))} for p in original]},
            "expansion":{"plugins":53,"applicable_roles":156,"role_counts":dict(all_counts),"tranches":tranches,
                         "providers":[{"id":p["id"],"title":p["title"],"tranche":p["tranche"],"roles":p["role_status"],
                                       "evidence":p.get("evidence"),"scope":p.get("implementation_scope",p["qualification"])} for p in items]}}
    a.out.mkdir(parents=True,exist_ok=True)
    (a.out/"PROVIDER-STATUS-ALL.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
    lines=["# Multi Backup — role status","",
           "Legacy compiled catalog and expansion roadmap are distinct. Lab verified ≠ READY.","",
           "| Scope | Plugins | Applicable roles | Status |","|---|---:|---:|---|",
           f"| Legacy | 37 | {report['legacy']['applicable_roles']} | "+", ".join(f"{k}: {v}" for k,v in sorted(compiled_counts.items()))+" |",
           "| Expansion | 53 | 156 | "+", ".join(f"{k}: {v}" for k,v in sorted(all_counts.items()))+" |"]
    for title,rows in [("Legacy catalog",report["legacy"]["providers"])]+[(f"Expansion tranche {t}",[p for p in report["expansion"]["providers"] if p["tranche"]==t]) for t in (1,2,3)]:
        lines.extend(["",f"## {title}","","| Plugin | B-In | B-Out | R-In | R-Out |","|---|---|---|---|---|"])
        for p in rows:
            lines.append("| "+p.get("title",p["id"])+" | "+" | ".join(p["roles"].get(r,"—") for r in ROLES)+" |")
    (a.out/"PROVIDER-STATUS-ALL.md").write_text("\n".join(lines)+"\n")
    print("PASS 90 unique provider IDs, 284 applicable roles across legacy and expansion",dict(compiled_counts),dict(all_counts))
if __name__=="__main__":main()
