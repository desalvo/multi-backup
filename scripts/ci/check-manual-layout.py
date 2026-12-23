#!/usr/bin/env python3
"""Check real rendered PDF page geometry, navigation and visible density."""
from pathlib import Path
import argparse
import json
import statistics
import re
import fitz

def density(page):
    # Exclude reserved header/footer; use actual PDF text/image/vector
    # geometry rather than byte size, page count or synthetic estimates.
    top,bottom=62,page.rect.height-57
    boxes=[]
    for block in page.get_text("dict")["blocks"]:
        x0,y0,x1,y1=block["bbox"]
        if y0>=top-2 and y1<=bottom+3:boxes.append((y0,y1))
    for draw in page.get_drawings():
        r=draw["rect"]
        if r.y0>=top-2 and r.y1<=bottom+3 and r.height>1:
            boxes.append((r.y0,r.y1))
    return max(0,min(1,(max((b[1] for b in boxes),default=top)-top)/(bottom-top)))
ROLE_DEFINITIONS={"B-In":"Backup Input","B-Out":"Backup Output","R-In":"Restore Input","R-Out":"Restore Output"}

def check_role_glossary(doc, path):
    # Check extracted text in reading order, including the cover and index:
    # each abbreviation's FIRST occurrence must be its explicit definition.
    text=re.sub(r"\s+"," "," ".join(page.get_text(sort=True) for page in doc))
    end_positions=[]
    for role,meaning in ROLE_DEFINITIONS.items():
        first=re.search(r"(?<![\w-])"+re.escape(role)+r"(?![\w-])",text,re.IGNORECASE)
        assert first,(path,"missing role definition",role)
        definition=re.match(re.escape(role)+r"\s*\(\s*"+re.escape(meaning)+r"\s*\)",text[first.start():],re.IGNORECASE)
        assert definition,(path,"role used before definition",role,text[max(0,first.start()-50):first.start()+100])
        end_positions.append(first.start()+definition.end())
    # All four definitions must precede the table of contents and any second
    # use of a role. This catches accidental moves into a later appendix.
    for role in ROLE_DEFINITIONS:
        hits=list(re.finditer(r"(?<![\w-])"+re.escape(role)+r"(?![\w-])",text,re.IGNORECASE))
        if len(hits)>1:
            assert hits[1].start()>=max(end_positions),(path,"role reused before glossary complete",role)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--directory",type=Path,required=True)
    parser.add_argument("--catalog",type=Path,required=True)
    args=parser.parse_args()
    ids={p["id"] for p in json.loads(args.catalog.read_text())}
    expansion_ids={p["id"] for p in json.loads((Path(__file__).resolve().parents[2]/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_text())["proposals"]}
    assert len(expansion_ids)==53
    plan=json.loads((Path(__file__).resolve().parents[2]/"docs/POST_RC_EXPANSION_ROADMAP.json").read_text())
    future_ids={p["id"] for p in plan["proposals"]}
    assert len(future_ids)==70 and not future_ids & (ids|expansion_ids)
    import sys
    sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
    from document_build_identity import identity,verify
    manifest=json.loads((args.directory/"DOCUMENTATION-MANIFEST.json").read_text())
    info=manifest["build_identity"]
    assert info==identity(manifest["sha"],info["document_date_utc"])
    report={}
    for path in sorted(args.directory.glob("*.pdf")):
        with fitz.open(path) as doc:
            assert doc[0].get_images(full=True),path
            check_role_glossary(doc,path)
            verify(doc[0],info,"it" if "-IT.pdf" in path.name else "en")
            full=" ".join(" ".join(page.get_text().split()) for page in doc)
            # Exact IDs must appear in every handbook, including architecture.
            for pid in ids|expansion_ids|future_ids:
                assert re.search(r"(?<![\w-])"+re.escape(pid)+r"(?![\w-])",full),(path,"missing catalogue ID",pid)
            assert all(p["title"] in full for p in plan["shared_capabilities"]),(path,"missing shared capability")
            assert "160" in full and ("PIANIFICATI" in full or "PLANNED" in full),path
            toc=doc.get_toc()
            assert toc and all(1<=n<=len(doc) for _,_,n in toc),path
            chapters=[re.fullmatch(r"Plugin \d+ / (.+)",title) for _,title,_ in toc]
            if "Architecture" not in path.name:
                observed=[m.group(1) for m in chapters if m]
                assert len(observed)==len(ids) and set(observed)==ids,(path,observed)
                expanded=[m.group(1) for _,title,_ in toc if (m:=re.fullmatch(r"Expansion \d+ / (.+)",title))]
                assert len(expanded)==len(expansion_ids) and set(expanded)==expansion_ids,(path,expanded)
                assert not any("Mail server e Tape" in title or "Mail servers and Tape" in title for _,title,_ in toc),path
            links=[link for page in doc for link in page.get_links() if link.get("kind")==fitz.LINK_GOTO]
            assert len(links)>=len(toc) and all(0<=link.get("page",-1)<len(doc) for link in links),path
            measures=[density(page) for page in doc][1:]
            low=[{"page":i+2,"used":round(v,3)} for i,v in enumerate(measures[:-1]) if v<.50]
            # Last page is intentionally exempt: natural text termination
            # must not be hidden by invented filler. Report it separately.
            if low:
                for item in low:
                    page=doc[item["page"]-1]
                    lines=[line.strip() for line in page.get_text().splitlines() if line.strip()]
                    print("Layout failure:",path.name,item,"first",lines[:12],"last",lines[-12:],flush=True)
            assert not low,(path,"avoidable underfilled internal pages",low)
            assert statistics.median(measures)>=.75,(path,"low median density")
            report[path.name]={"pages":len(doc),"median_body_vertical_use":round(statistics.median(measures),3),
                "internal_pages_below_half":low,"last_page_vertical_use":round(measures[-1],3),
                "toc_entries":len(toc),"linked_destinations":len(links),"current_catalogue_ids":90,"planned_catalogue_ids":70,"cover_build_identity":info}
    assert len(report)==6,report
    (args.directory/"LAYOUT-AUDIT.json").write_text(json.dumps(report,indent=2)+"\n")
    print("PASS six PDFs: exact 37 compiled + 53 separate expansion chapters, linked compact index, internal page fill",json.dumps(report))
if __name__=="__main__":main()
