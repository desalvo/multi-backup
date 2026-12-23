#!/usr/bin/env python3
"""Read-only, source-bound evidence reconciliation; never promote a provider.

Run in a trusted checkout with gh authenticated to the repository (actions:read).
Candidate JSON is written OUTSIDE the repository backlog for independently
validated subsets; unresolved records retain their authoritative status.
Historical evidence is never relabeled merely because source pins changed.
"""
from __future__ import annotations
import argparse
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
from collections import Counter

ROOT=Path(__file__).resolve().parents[2]
REPO="desalvo/multi-backup"
BACKLOG="docs/PROVIDER_EXPANSION_BACKLOG.json"
MIGRATION="docs/PLUGIN_DYNAMIC_MIGRATION.json"
HISTORICAL="docs/PROVIDER_EXPANSION_HISTORICAL_R488.json"
DYNAMIC=".github/workflows/dynamic-plugins-v1.yml"
CALLER=".github/workflows/virtual-storage-r423.yml"
spec=importlib.util.spec_from_file_location("expansion_gate",ROOT/"scripts/ci/check-provider-expansion.py")
gate=importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)
COMMON=gate.COMMON_SOURCES
SQLITE_NATIVE="PASS signed SQLite online WAL snapshot, atomic transaction consistency, integrity, encrypted recovery, private RAM staging and no overwrite"
SQLITE_SERVER="PASS signed native SQLite via hardened server HTTP, session, CSRF, recovery approval, pinned request, revocation and independent readback"
SHA=re.compile(r"[0-9a-f]{40}\Z")
ANSI=re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
STAMP=re.compile(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z ")
LINUX_JOB="module-contract (ubuntu-24.04, x86_64)"
FTPS_RETIRED="rust/plugins/ftp-ftps/src/ftps_unique_helper.py"
FTPS_NATIVE="rust/plugins/ftp-ftps/src/unique.rs"

def git(*args):
    return subprocess.check_output(["git",*args],cwd=ROOT)

def tree(sha):
    if not SHA.fullmatch(sha):raise ValueError("Full source SHA required")
    result={}
    for entry in git("ls-tree","-r","-z",sha).split(b"\0"):
        if not entry:continue
        info,name=entry.split(b"\t",1)
        mode,kind,oid=info.decode("ascii").split()
        if kind=="blob" and mode in {"100644","100755"}:
            result[name.decode("utf-8")]=oid
    return result

def pins_match(pins,source):
    return bool(pins) and all(source.get(k)==v for k,v in pins.items())

def stale_source_pins(historical,required,source):
    """Newly required paths cannot be inferred from older matching files."""
    return sorted((set(required) - historical.keys()) |
                  {p for p,oid in historical.items() if p not in source or source[p] != oid})

def marker_lines(raw):
    # Preserve the Actions group prefix as proof this is a runner step header,
    # not a line of echoed shell source. Do not remove arbitrary group markers.
    return {STAMP.sub("",ANSI.sub("",line)).strip() for line in raw.splitlines()}

def has_marker(lines,marker):
    if marker.startswith("PASS "):
        return marker in lines
    if marker.startswith("Run "):
        # The runner's actual step-start line, not arbitrary shell code or
        # an echoed PASS statement. A completed successful job is also required.
        return any(s=="##[group]"+marker or s.startswith("##[group]"+marker+" ") for s in lines)
    if re.fullmatch(r"[a-z0-9_]+",marker):
        return any(re.fullmatch(r"test (?:[A-Za-z0-9_]+::)*"+re.escape(marker)+r" \.\.\. ok",s) for s in lines)
    return False

def run_identity(run,sha):
    return (run.get("head_sha")==sha and
            run.get("event") in {"push","workflow_dispatch"} and
            (run.get("head_repository") or {}).get("full_name")==REPO and
            type(run.get("id")) is int and run["id"]>0 and
            type(run.get("run_attempt")) is int and run["run_attempt"]>0)

def run_valid(run,sha):
    return (run_identity(run,sha) and run.get("status")=="completed" and
            run.get("conclusion")=="success")

def job_identity(job,run):
    return (job.get("run_id")==run["id"] and job.get("head_sha")==run["head_sha"] and
            job.get("run_attempt")==run["run_attempt"] and type(job.get("id")) is int and job["id"]>0)

def job_valid(job,run):
    return (job_identity(job,run) and job.get("status")=="completed" and
            job.get("conclusion")=="success")

CONCLUSIONS={"success","failure","cancelled","timed_out","action_required","neutral",
             "skipped","stale","startup_failure"}

def safe_conclusion(record):
    value=record.get("conclusion")
    return value if isinstance(value,str) and value in CONCLUSIONS else "unknown"

def summarize_failed_attempt(run,jobs):
    # Diagnostic only. Do not select any job from unsuccessful runs, even
    # when the requested job passed. Never expose job names or log content.
    identities={}
    for job in jobs:
        if job_identity(job,run):
            conclusion=safe_conclusion(job) if job.get("status")=="completed" else "not_completed"
            prior=identities.setdefault(job["id"],conclusion)
            if prior!=conclusion:
                identities[job["id"]]="unknown"
    return {"run_id":run["id"],"attempt":run["run_attempt"],
            "conclusion":safe_conclusion(run),
            "job_conclusions":dict(sorted(Counter(identities.values()).items()))}

def actual_path(run):
    return run.get("path","").split("@",1)[0]

def workflow_allowed(path,allowed):
    return path in allowed or (path==CALLER and DYNAMIC in allowed)

class GitHub:
    def __init__(self,shas):
        self.runs=[]
        self.searches=[]
        self.trees={sha:tree(sha) for sha in shas}
        self.jobs_cache={}
        self.log_cache={}
        for sha in shas:
            pages=self.pages(f"/repos/{REPO}/actions/runs?head_sha={sha}&per_page=100")
            self.runs.extend(r for p in pages for r in p["workflow_runs"] if run_identity(r,sha))
        self.runs.sort(key=lambda r:r["id"],reverse=True)
    @staticmethod
    def api(path,*args):
        return subprocess.check_output(["gh","api",path,*args],cwd=ROOT,stderr=subprocess.DEVNULL)
    def pages(self,path):
        return json.loads(self.api(path,"--paginate","--slurp"))
    def attempt_jobs(self,run):
        k=run["id"],run["run_attempt"]
        if k not in self.jobs_cache:
            pages=self.pages(f"/repos/{REPO}/actions/runs/{k[0]}/attempts/{k[1]}/jobs?per_page=100")
            self.jobs_cache[k]=[j for p in pages for j in p["jobs"] if job_identity(j,run)]
        return self.jobs_cache[k]
    def jobs(self,run):
        return [j for j in self.attempt_jobs(run) if job_valid(j,run)]
    def lines(self,job):
        k=job["id"]
        if k not in self.log_cache:
            # Logs stay in memory; never copy their contents into reports.
            # gh rejects terminal escape sequences unless explicitly allowed.
            # Capture only into memory, never forward raw logs to the terminal.
            raw=self.api(f"/repos/{REPO}/actions/jobs/{k}/logs","--allow-escape-sequences")
            self.log_cache[k]=marker_lines(raw.decode("utf-8",errors="replace"))
        return self.log_cache[k]
    def find(self,pins,allowed,markers=(),job_name=None):
        # Diagnostic counts never change admission. Only a successful run AND
        # exact successful job with all markers can supply a receipt.
        trace={"workflows":sorted(allowed),"job":job_name,"required_markers":len(markers),
               "workflow_runs":0,"pin_mismatch":0,"pending":0,"non_success":0,
               "successful_runs":0,"eligible_jobs":0,"missing_markers":0,
               "unavailable_evidence":0,"failed_run_attempts":[],"matched":False}
        self.searches.append(trace)
        for run in self.runs:
            if not workflow_allowed(actual_path(run),allowed):
                continue
            trace["workflow_runs"]+=1
            if not pins_match(pins,self.trees[run["head_sha"]]):
                trace["pin_mismatch"]+=1
                continue
            if run.get("status")!="completed":
                trace["pending"]+=1
                continue
            if not run_valid(run,run["head_sha"]):
                trace["non_success"]+=1
                # Explain a blocked matrix without treating its successful
                # individual jobs as an admissible evidence receipt.
                summary=summarize_failed_attempt(run,[])
                try:
                    summary=summarize_failed_attempt(run,self.attempt_jobs(run))
                except (subprocess.CalledProcessError,OSError,ValueError,KeyError,TypeError):
                    summary["job_summary_unavailable"]=True
                trace["failed_run_attempts"].append(summary)
                continue
            trace["successful_runs"]+=1
            try:
                jobs=self.jobs(run)
            except (subprocess.CalledProcessError,OSError,ValueError,KeyError,TypeError):
                trace["unavailable_evidence"]+=1
                continue
            for job in jobs:
                if job_name and job.get("name","").split(" / ")[-1]!=job_name:
                    continue
                trace["eligible_jobs"]+=1
                try:
                    if markers and not all(has_marker(self.lines(job),m) for m in markers):
                        trace["missing_markers"]+=1
                        continue
                except (subprocess.CalledProcessError,OSError,ValueError,KeyError,TypeError):
                    trace["unavailable_evidence"]+=1
                    continue
                trace["matched"]=True
                return {"run_id":run["id"],"job_id":job["id"],"conclusion":"success",
                        "evidence_head_sha":run["head_sha"],"run_attempt":run["run_attempt"],
                        "workflow":actual_path(run)}
        return None

def required_paths(item,source):
    """Retain archived pins except an explicitly reviewed implementation migration.

    The archive remains immutable. Only the current FTPS implementation may
    replace its deleted helper pin, and both old and new implementations in
    the target are refused. No generic missing-path forgiveness.
    """
    field="scoped_readiness" if item.get("scoped_readiness") else "preview_evidence"
    required=set(item[field]["source_blobs"])|COMMON
    if item["id"]=="ftp-ftps" and field=="scoped_readiness":
        if FTPS_RETIRED in source or FTPS_NATIVE not in source:
            raise ValueError("FTPS native-only implementation required")
        required.discard(FTPS_RETIRED)
        required.add(FTPS_NATIVE)
    if field=="preview_evidence" or item["id"]=="sqlite":
        required|={DYNAMIC,CALLER}
    return required

def reconcile(item,source,sha,api):
    updated=copy.deepcopy(item)
    field="scoped_readiness" if item.get("scoped_readiness") else "preview_evidence"
    old=item[field]
    new=updated[field]
    try:
        required=required_paths(item,source)
    except ValueError:
        return None,"FTPS native-only implementation required"
    allowed={p for p in required if p.startswith(".github/workflows/")}
    if not required<=source.keys():return None,"missing required source path"
    pins={p:source[p] for p in sorted(required)}
    new["source_commit"]=sha
    new["source_blobs"]=pins
    if field=="scoped_readiness":
        native=next(r for r in old["runs"] if r["kind"]=="native_provider")
        server=next(r for r in old["runs"] if r["kind"]=="hardened_server")
        nm=native.get("log_marker")
        sm=server.get("log_markers")
        if item["id"]=="sqlite":
            nm=SQLITE_NATIVE;sm=[SQLITE_SERVER]
            n=api.find(pins,{".github/workflows/sqlite-online-live.yml"},[nm])
            s=api.find(pins,{DYNAMIC},sm,job_name="server-live")
        else:
            if not nm or not sm:return None,"missing exact historical acceptance markers"
            # Original same-job evidence remains same-job; never satisfy
            # combined native/server scope using disjoint partial jobs.
            if (native["run_id"],native["job_id"])==(server["run_id"],server["job_id"]):
                n=api.find(pins,allowed,[nm,*sm]);s=n
            else:
                n=api.find(pins,allowed,[nm]);s=api.find(pins,allowed,sm)
        if not n or not s:return None,"matching native and hardened server acceptance not found"
        new["runs"]=[{**native,**n,"log_marker":nm},{**server,**s,"log_markers":sm}]
    else:
        n=api.find(pins,allowed,old["markers"])
        matrix=api.find(pins,{DYNAMIC},job_name=LINUX_JOB)
        if not n or not matrix:return None,"matching preview markers or signed matrix not found"
        new.update(n)
        new["matrix_run_id"]=matrix["run_id"]
        new["matrix_linux_job_id"]=matrix["job_id"]
        new["matrix_evidence_head_sha"]=matrix["evidence_head_sha"]
        new["matrix_run_attempt"]=matrix["run_attempt"]
        new["matrix_workflow"]=matrix["workflow"]
    return updated,None

def evidence_input(item, historical):
    """Use archived scope as a test requirement, never as current evidence."""
    result=copy.deepcopy(item)
    if result.get("scoped_readiness") or result.get("preview_evidence"):
        return result
    old=historical.get(item["id"])
    if not old or set(old["role_status"])!=set(item["roles"]):
        raise ValueError("Missing or incompatible archived evidence: "+item["id"])
    fields=[key for key in ("scoped_readiness","preview_evidence") if old.get(key)]
    if len(fields)!=1:
        raise ValueError("Ambiguous archived evidence: "+item["id"])
    # Do not silently downgrade or overwrite an already-current declaration.
    if any(v!="candidate" for v in item["role_status"].values()):
        raise ValueError("Unexpected noncandidate scope without evidence: "+item["id"])
    result["role_status"]=copy.deepcopy(old["role_status"])
    result[fields[0]]=copy.deepcopy(old[fields[0]])
    return result

def unresolved_summary(rows):
    """Report blockers and exact required suites; never admit extra evidence."""
    counts=Counter()
    scopes=[]
    for row in rows:
        if row.get("result")!="unresolved":
            continue
        reason=row["reason"]
        if reason.startswith("strict source/record validation failed:"):
            reason="strict source/record validation failed"
        counts[reason]+=row["roles"]
        scopes.append({"id":row["id"],"roles":row["roles"],"reason":reason,
                       "required_workflows":row["required_workflows"],
                       "search_diagnostics":row.get("search_diagnostics",[])})
    return {"role_counts_by_reason":dict(sorted(counts.items())),
            "providers":sorted(scopes,key=lambda row:row["id"])}

def paired_migration(migration, backlog, candidate):
    """Project validated Preview receipts into a copy of the same Git snapshot."""
    spec = importlib.util.spec_from_file_location(
        "migration_gate", ROOT / "scripts/ci/check-dynamic-migration.py")
    migration_gate = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(migration_gate)
    original = backlog["proposals"]
    proposals = candidate["proposals"]
    migration_gate.validate_preview_labels(migration["providers"], original)
    if [(p["id"], p["roles"]) for p in proposals] != [(p["id"], p["roles"]) for p in original]:
        raise ValueError("Reconciliation cannot replace a provider or change its roles")
    paired = copy.deepcopy(migration)
    by_id = {p["id"]: p for p in paired["providers"]}
    for previous, proposal in zip(original, proposals):
        for entry in (previous, proposal):
            if (set(entry["roles"]) != set(entry["role_status"])
                    or len(entry["roles"]) != len(entry["role_status"])):
                raise ValueError("Role status keys must match the declared roles")
        if previous == proposal:
            continue
        # The online pass has already checked job outcome, markers and file
        # contents. Check the identity again before deriving display metadata.
        evidence = proposal.get("preview_evidence")
        if evidence is None:
            continue
        if set(previous["role_status"].values()) not in ({"candidate"}, {"preview"}):
            raise ValueError("Cannot replace another qualification with Preview")
        gate.validate_receipt_identity(evidence, True)
        label = {key: evidence[key] for key in ("basis", "source_commit", "run_id", "job_id")}
        label.update(roles=list(evidence["roles"]), production_qualified=False)
        by_id[proposal["id"]]["experimental_preview"] = label
    migration_gate.validate_preview_labels(paired["providers"], proposals)
    return paired


def write_proposal(out, report, backlog, candidate, migration):
    """Use the report as a completion record. A partial write has no report."""
    paired = paired_migration(migration, backlog, candidate)
    suffix = "candidate" if report["candidate_complete"] else "partial-candidate"
    digests = {}
    for path, obj in ((BACKLOG, candidate), (MIGRATION, paired)):
        name = f"{Path(path).stem}.{suffix}.json"
        data = (json.dumps(obj, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
        with (out / name).open("xb") as f:
            if f.write(data) != len(data):
                raise OSError("Short proposal write")
        digests[name] = hashlib.sha256(data).hexdigest()
    report["proposal_sha256"] = digests


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence-sha",action="append",default=[],help="Explicit alternate SHA with identical required blobs")
    parser.add_argument("--out",type=Path,required=True,help="New output directory; never writes the authoritative backlog")
    parser.add_argument("--offline",action="store_true",help="Only identify historical stale source pins")
    args=parser.parse_args()
    sha=git("rev-parse","HEAD").decode().strip()
    if not SHA.fullmatch(sha) or any(not SHA.fullmatch(s) for s in args.evidence_sha):
        raise SystemExit("Full exact SHAs required")
    source=tree(sha)
    backlog=json.loads(git("show",sha+":"+BACKLOG))
    if len(backlog["proposals"])!=53:raise SystemExit("Expected 53 expansion providers")
    history=json.loads(git("show",sha+":"+HISTORICAL))["providers"]
    historical={p["id"]:p for p in history}
    if len(history)!=53 or set(historical)!={p["id"] for p in backlog["proposals"]}:raise SystemExit("Invalid archived scope inventory")
    out=args.out.resolve()
    out.mkdir(parents=True,exist_ok=False)
    api=None if args.offline else GitHub(list(dict.fromkeys([sha,*args.evidence_sha])))
    report={"schema":1,"target_sha":sha,"evidence_shas":args.evidence_sha,
            "scope":"read-only requalification proposal; no promotion or publication","providers":[]}
    candidate=copy.deepcopy(backlog)
    counts=Counter()
    for i,current in enumerate(backlog["proposals"]):
        item=evidence_input(current,historical)
        field="scoped_readiness" if item.get("scoped_readiness") else "preview_evidence"
        old=item.get(field)
        roles=len(item["roles"])
        if not old:raise SystemExit("Missing historical evidence for "+item["id"])
        try:
            required=required_paths(item,source)
        except ValueError:
            required=set(old["source_blobs"])|COMMON
        stale=stale_source_pins(old["source_blobs"],required,source)
        workflows={p for p in required if p.startswith(".github/workflows/")}
        row={"id":item["id"],"roles":roles,"historical_status":item["role_status"],
             "current_status":current["role_status"],"historical_source_commit":old["source_commit"],"stale_pins":stale,
             "required_workflows":sorted(workflows),
             "missing_required_paths":sorted(required-source.keys())}
        if api is None:
            row["result"]="stale" if stale else "historical_pins_match"
        else:
            api.searches=[]
            updated,reason=reconcile(item,source,sha,api)
            row["search_diagnostics"]=api.searches
            if updated is not None:
                # The existing strict validator must pass; verify actual
                # worktree file identity too, not just Git tree data.
                try:
                    gate.validate_current_evidence(updated,ROOT)
                except (ValueError,OSError,subprocess.CalledProcessError) as exc:
                    updated=None;reason="strict source/record validation failed: "+str(exc)
            if updated is None:
                row["result"]="unresolved";row["reason"]=reason
            else:
                row["result"]="revalidated";candidate["proposals"][i]=updated
                rec=updated[field]
                if field=="scoped_readiness":
                    references=", ".join(f"{r['kind']} {r['run_id']}/{r['job_id']} (SHA {r['evidence_head_sha']})" for r in rec["runs"])
                else:
                    references=f"Preview {rec['run_id']}/{rec['job_id']} (SHA {rec['evidence_head_sha']}), Linux matrix {rec['matrix_run_id']}/{rec['matrix_linux_job_id']} (SHA {rec['matrix_evidence_head_sha']})"
                updated["evidence"]=str(item.get("evidence") or "")+"; exact source-pin revalidation: "+references+". Existing scope only; no promotion."
                row["evidence"]=rec["runs"] if field=="scoped_readiness" else {
                    k:rec[k] for k in ("run_id","job_id","evidence_head_sha","matrix_run_id","matrix_linux_job_id","matrix_evidence_head_sha")}
        counts[row["result"]]+=roles
        report["providers"].append(row)
    report["role_counts"]=dict(counts)
    report["unresolved_summary"]=unresolved_summary(report["providers"])
    report["candidate_complete"]=counts.get("revalidated",0)==156
    # Keep unresolved records unchanged. Only a complete, validated pair
    # receives a report with byte digests. The caller creates a new out directory.
    if counts.get("revalidated", 0):
        migration = json.loads(git("show", sha + ":" + MIGRATION))
        write_proposal(out, report, backlog, candidate, migration)
    pending = out / ".report.tmp"
    pending.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    pending.rename(out / "requalification-report.json")
    print("Expansion evidence audit:",json.dumps(report["role_counts"],sort_keys=True))
    if not args.offline:
        print("Unresolved role counts by reason:",json.dumps(report["unresolved_summary"]["role_counts_by_reason"],sort_keys=True))
        for row in report["unresolved_summary"]["providers"]:
            print("Unresolved provider:",row["id"],"roles:",row["roles"],
                  "reason:",row["reason"],"workflows:",",".join(row["required_workflows"]))
            for search in row["search_diagnostics"]:
                print("Evidence search:",json.dumps(search,sort_keys=True))
    return 0 if args.offline or report["candidate_complete"] else 2

if __name__=="__main__":
    raise SystemExit(main())
