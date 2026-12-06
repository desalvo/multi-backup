#!/usr/bin/env python3
"""Verify the exact-source PDF artifact before copying it into a release.

The collector is intentionally read-only toward the original artifact, rejects
unexpected paths, and never derives trust from an editable PDF filename.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from document_build_identity import identity as expected_build_identity, verify as verify_footer

PDF_NAMES = {
    "Multi-Backup-Server-Operations-IT.pdf",
    "Multi-Backup-Server-Operations-EN.pdf",
    "Multi-Backup-Architecture-IT.pdf",
    "Multi-Backup-Architecture-EN.pdf",
    "Multi-Backup-Manuale-Utente-IT.pdf",
    "Multi-Backup-User-Manual-EN.pdf",
}
MANIFEST = "DOCUMENTATION-MANIFEST.json"
BROCHURE_NAMES = {"Multi-Backup-Brochure-IT.pdf","Multi-Backup-Brochure-EN.pdf"}
BROCHURE_MANIFEST = "BROCHURE-MANIFEST.json"
APPROVED_REF = "cbf6cde3f00701ce5a81d068330653f3b851578a"


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def read_json(path,maximum=2**20):
    if path.is_symlink() or path.parent.is_symlink() or not path.is_file() or not 1<=path.stat().st_size<=maximum:
        raise ValueError("Invalid source-bound JSON "+str(path))
    return json.loads(path.read_text())


def verify_rendered(path,info,cover_hash=None):
    # Mandatory at actual release collection; no plaintext search in compressed PDFs.
    import fitz
    try:
        with fitz.open(path) as doc:
            if len(doc)<1:raise ValueError("Empty PDF")
            verify_footer(doc[0],info,"it" if "-IT.pdf" in path.name else "en")
            if cover_hash is not None:
                pixels=doc[0].get_pixmap(matrix=fitz.Matrix(1,1),alpha=False).samples
                if hashlib.sha256(pixels).hexdigest()!=cover_hash:
                    raise ValueError("Rendered cover fingerprint mismatch")
    except (RuntimeError,ValueError) as exc:
        raise ValueError("Invalid first-page build provenance "+path.name) from exc


def collect(source, target, sha, run_id, repository):
    if not re.fullmatch(r"[a-f0-9]{40}", sha):
        raise ValueError("Invalid source SHA")
    if not re.fullmatch(r"[1-9][0-9]*", str(run_id)):
        raise ValueError("Invalid CI run")
    source, target, repository = map(Path, (source, target, repository))
    if not source.is_dir() or source.is_symlink() or not target.is_dir() or target.is_symlink():
        raise ValueError("Invalid source or target directory")
    manifest = source / MANIFEST
    if manifest.is_symlink() or not manifest.is_file() or manifest.stat().st_size > 65536:
        raise ValueError("Invalid documentation manifest")
    m = json.loads(manifest.read_text())
    if m.get("schema") != 1 or m.get("sha") != sha or str(m.get("run_id")) != str(run_id):
        raise ValueError("Documentation belongs to a different source or CI run")
    info=m.get("build_identity")
    if not isinstance(info,dict) or info!=expected_build_identity(sha,info.get("document_date_utc"),root=repository):
        raise ValueError("Missing or stale exact build identity")
    if m.get("core")!=info["core_version"]:
        raise ValueError("Core/build version differs")
    plan=read_json(repository/"docs"/"POST_RC_EXPANSION_ROADMAP.json")
    future=plan["proposals"]
    if m.get("post_rc_roadmap_sha256")!=digest(repository/"docs"/"POST_RC_EXPANSION_ROADMAP.json"):
        raise ValueError("Future roadmap does not match checkout")
    current=m["providers"]+m["expansion_providers"]
    applicable=sum(v for k,v in m["role_counts"].items() if k!="unsupported")+sum(m["expansion_role_counts"].values())
    future_roles=sum(len(x["roles"]) for x in future)
    expected_counts={"planned_post_rc_providers":len(future),"planned_post_rc_roles":future_roles,"planned_catalogue_total":current+len(future)}
    if any(m.get(k)!=v for k,v in expected_counts.items()):
        raise ValueError("Manual roadmap counts differ")
    bm_path=source/"brochures"/BROCHURE_MANIFEST
    bm=read_json(bm_path)
    if (bm.get("schema")!=1 or bm.get("sha")!=sha or str(bm.get("run_id"))!=str(run_id) or
        bm.get("build_identity")!=info or bm.get("providers")!=current or bm.get("roles")!=applicable or
        any(bm.get(k)!=v for k,v in expected_counts.items()) or set(bm.get("pdf_sha256",{}))!=BROCHURE_NAMES):
        raise ValueError("Incomplete or inconsistent brochure manifest")
    audit=read_json(source/"LAYOUT-AUDIT.json")
    if set(audit)!=PDF_NAMES or any(x.get("cover_build_identity")!=info or
            x.get("current_catalogue_ids")!=current or x.get("planned_catalogue_ids")!=len(future)
            for x in audit.values()):
        raise ValueError("Missing matching first-page layout audit")
    if set(m.get("pdf_sha256", {})) != PDF_NAMES:
        raise ValueError("Incomplete documentation set")
    if m.get("approved_cover_ref") != APPROVED_REF or set(m.get("approved_covers", {})) != PDF_NAMES or set(m.get("visuals", {})) != PDF_NAMES:
        raise ValueError("Missing approved photographic cover evidence or visual inventory")
    for name in PDF_NAMES:
        cover=m["approved_covers"][name]
        if any(not re.fullmatch(r"[a-f0-9]{64}", str(cover.get(k,""))) for k in ("reference_pdf_sha256","bundle_sha256","render_sha256","stamped_render_sha256")):
            raise ValueError("Invalid photographic cover evidence "+name)
        visual=m["visuals"][name]
        min_screens=12 if "Server" in name else 3 if "Architecture" in name else 6
        min_diagrams=21 if "Architecture" in name else 4
        if visual.get("photographic_inserts",0)<2 or visual.get("readiness_charts")!=1 or visual.get("screenshots",0)<min_screens or visual.get("diagrams",0)<min_diagrams:
            raise ValueError("Incomplete illustrated manual "+name)
    inputs = repository / "docs" / "operations"
    expected = {p.name: digest(p) for p in sorted(inputs.glob("*.json"))}
    if not expected or m.get("inputs") != expected:
        raise ValueError("Editorial sources do not match checkout")
    if m.get("providers") != len(json.loads((inputs / "provider-workflows.json").read_text())):
        raise ValueError("Provider coverage differs")
    if m.get("diagrams") != len(json.loads((inputs / "architecture.json").read_text())):
        raise ValueError("Diagram coverage differs")
    ready = source / "readiness" / "PLUGIN_READINESS.json"
    if ready.is_symlink() or ready.parent.is_symlink() or not ready.is_file() or ready.stat().st_size > 2**20:
        raise ValueError("Missing compiled readiness evidence")
    r = json.loads(ready.read_text())
    if r.get("source_sha") != sha or str(r.get("run_id")) != str(run_id):
        raise ValueError("Readiness evidence does not belong to this CI")
    if r.get("plugin_count") != m["providers"]:
        raise ValueError("Readiness and documentation inventories differ")
    roles = ("backup_input", "backup_output", "restore_input", "restore_output")
    counts = {}
    providers = r.get("plugins", [])
    if len(providers) != m["providers"] or len({p["id"] for p in providers}) != len(providers):
        raise ValueError("Invalid compiled provider inventory")
    for p in providers:
        for role in roles:
            state = p[role]
            counts[state] = counts.get(state, 0) + 1
    if counts != m.get("role_counts"):
        raise ValueError("Role counts differ")
    # Verify everything before writing any file; never overwrite existing release assets.
    for name in sorted(PDF_NAMES|BROCHURE_NAMES):
        is_manual=name in PDF_NAMES
        p = source / name if is_manual else source/"brochures"/name
        if p.is_symlink() or p.parent.is_symlink() or not p.is_file() or not 1 <= p.stat().st_size <= 64 * 2**20:
            raise ValueError("Invalid PDF " + name)
        with p.open("rb") as f:
            if f.read(5) != b"%PDF-":
                raise ValueError("Not a PDF " + name)
        if digest(p) != (m if is_manual else bm)["pdf_sha256"][name]:
            raise ValueError("PDF hash mismatch " + name)
        verify_rendered(p,info,m["approved_covers"][name]["stamped_render_sha256"] if is_manual else None)
    names = {name: source / name for name in PDF_NAMES}
    names.update({name:source/"brochures"/name for name in BROCHURE_NAMES})
    names[MANIFEST] = manifest
    names[BROCHURE_MANIFEST] = bm_path
    names["LAYOUT-AUDIT.json"] = source/"LAYOUT-AUDIT.json"
    names["PLUGIN_READINESS.json"] = ready
    for name in names:
        if (target / name).exists() or (target / name).is_symlink():
            raise ValueError("Release asset already exists " + name)
    for name, p in sorted(names.items()):
        with (target / name).open("xb") as out, p.open("rb") as inp:
            shutil.copyfileobj(inp, out)
    print("PASS exact-source release documentation:", sha, str(run_id), len(PDF_NAMES|BROCHURE_NAMES), "PDFs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--target", type=Path, required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--repository", type=Path, default=Path("."))
    args = parser.parse_args()
    collect(args.source, args.target, args.sha, args.run_id, args.repository)


if __name__ == "__main__":
    main()
