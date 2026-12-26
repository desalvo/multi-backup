"""Exact-source document provenance and first-page footer (current native docs)."""
from datetime import datetime, timezone, date
import hashlib
from pathlib import Path
import re
import subprocess
import tomllib

ROOT=Path(__file__).resolve().parents[1]
BAND=8*72/25.4
NAVY=(20/255,45/255,66/255)

def git(*args,root=ROOT):
    return subprocess.check_output(["git",*args],cwd=root,text=True).strip()

def development_revision(status):
    """Read the highest numbered build heading in the committed development log."""
    heading = re.compile(r"^## (r[0-9]+)\b", re.MULTILINE)
    if not heading.match(status):
        raise ValueError("Missing canonical development build revision")
    # Older checkpoints were prepended, while r613 through r619 were appended.
    # Sorting strings would also put r99 ahead of r100.
    return max(heading.findall(status), key=lambda revision: int(revision[1:]))

def identity(sha=None,document_date=None,*,root=ROOT):
    head=git("rev-parse","HEAD",root=root)
    sha=sha or head
    if not re.fullmatch(r"[a-f0-9]{40}",sha) or sha!=head:
        raise ValueError("Documentation source must equal the checked-out full Git SHA")
    status=git("show",sha+":docs/DEVELOPMENT_STATUS.md",root=root)
    revision=development_revision(status)
    core=tomllib.loads(git("show",sha+":rust/Cargo.toml",root=root))["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+",core):
        raise ValueError("Unexpected core version")
    source_date=datetime.fromtimestamp(int(git("show","-s","--format=%ct",sha,root=root)),timezone.utc).date().isoformat()
    generated=document_date or datetime.now(timezone.utc).date().isoformat()
    if date.fromisoformat(generated).isoformat()!=generated or generated<source_date:
        raise ValueError("Invalid document date")
    return {"core_version":core,"revision":revision,"build":core+"-"+revision,
            "source_sha":sha,"build_source_date_utc":source_date,"document_date_utc":generated,
            "scope":"native development source, not a release certification"}

def lines(info,lang):
    it=lang.lower()=="it"
    return (
        ("Data documento: " if it else "Document date: ")+info["document_date_utc"]+" UTC  |  "+
        ("Build applicazione: " if it else "Application build: ")+info["build"],
        ("Data sorgente build: " if it else "Build source date: ")+info["build_source_date_utc"]+
        " UTC  |  Git: "+info["source_sha"][:12],
    )

def band_rect(page):
    import pymupdf as fitz
    return fitz.Rect(0,page.rect.height-BAND,page.rect.width,page.rect.height)

def upper_render(page):
    import pymupdf as fitz
    # Stay a point away from the border to avoid antialias rounding.
    r=fitz.Rect(0,0,page.rect.width,page.rect.height-BAND-1)
    return hashlib.sha256(page.get_pixmap(clip=r,alpha=False).samples).hexdigest()

def verify(page,info,lang):
    rect=band_rect(page)
    text=" ".join(page.get_textbox(rect).split())
    expected=" ".join(" ".join(lines(info,lang)).split())
    if text!=expected:
        raise ValueError("Missing, incorrect or obscured cover build/date footer: "+repr(text))
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines",[]):
            for span in line.get("spans",[]):
                if span["text"].strip() and span["bbox"][1]>=rect.y0:
                    x0,y0,x1,y1=span["bbox"]
                    if x0<0 or x1>page.rect.width or y1>page.rect.height:
                        raise ValueError("Footer text outside page")
    return expected

def add(page,info,lang):
    import pymupdf as fitz
    band=band_rect(page)
    if page.get_textbox(band).strip():
        raise ValueError("Cover footer reservation overlaps existing text")
    before=upper_render(page)
    page.draw_rect(band,color=None,fill=NAVY,overlay=True)
    for i,line in enumerate(lines(info,lang)):
        size=8.2
        width=fitz.get_text_length(line,fontname="helv",fontsize=size)
        if width>page.rect.width-24:
            raise ValueError("Footer text too wide")
        page.insert_text(fitz.Point((page.rect.width-width)/2,band.y0+9+i*9.5),
                         line,fontsize=size,fontname="helv",color=(1,1,1),overlay=True)
    verify(page,info,lang)
    if upper_render(page)!=before:
        raise ValueError("Cover changed outside reserved footer band")

def stamp_file(path,info,lang):
    import pymupdf as fitz
    path=Path(path);tmp=path.with_suffix(".stamped.pdf")
    with fitz.open(path) as doc:
        add(doc[0],info,lang)
        doc.save(tmp,garbage=4,deflate=True)
    with fitz.open(tmp) as doc:
        verify(doc[0],info,lang)
    tmp.replace(path)
