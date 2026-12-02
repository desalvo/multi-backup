#!/usr/bin/env python3
"""Insert approved photographic PDF cover pages into current-Rust technical PDFs.

The approved ZIP is generated externally by the project owner. This script
does not fetch third-party stock photos, invent screenshots, or use stale UI.
"""
from __future__ import annotations
import argparse
import hashlib
import io
from pathlib import Path
from zipfile import ZipFile
import fitz
from PIL import Image
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.units import mm
from reportlab.lib.utils import ImageReader
from reportlab.pdfgen import canvas

def handbook_cover(photo, name):
    """New editorial cover from approved photographic artwork, without legacy cover text."""
    images = photo[0].get_images(full=True)
    ref = max(images, key=lambda x:x[2]*x[3])[0]
    with Image.open(io.BytesIO(photo.extract_image(ref)["image"])) as image:
        im = image.convert("RGB")
        w, h = im.size
        target_ratio = 210/119
        crop_h = min(h, int(w/target_ratio))
        crop_w = min(w, int(crop_h*target_ratio))
        top = max(0, min(h-crop_h, int(h*0.56-crop_h/2)))
        left = (w-crop_w)//2
        panel = im.crop((left,top,left+crop_w,top+crop_h))
        stream = io.BytesIO()
        c = canvas.Canvas(stream,pagesize=A4,pageCompression=1)
        width,height = A4
        navy = colors.HexColor("#14274B")
        teal = colors.HexColor("#007C83")
        c.setFillColor(navy);c.rect(0,0,width,height,fill=1,stroke=0)
        c.drawImage(ImageReader(panel),0,58*mm,width,119*mm,mask="auto")
        c.setFillColor(teal);c.rect(0,177*mm,width,3*mm,fill=1,stroke=0)
        c.setFillColor(colors.white);c.setFont("Helvetica-Bold",13)
        c.drawString(19*mm,267*mm,"MULTI BACKUP")
        c.setFont("Helvetica-Bold",32)
        it = name.endswith("-IT.pdf")
        for i,line in enumerate(("Manuale d'uso","e amministrazione") if it else ("User and","administrator guide")):
            c.drawString(19*mm,(245-i*14)*mm,line)
        c.setFont("Helvetica",13)
        c.drawString(19*mm,202*mm,"Backup. Verifica. Ripristina." if it else "Back up. Verify. Recover.")
        c.setFont("Helvetica-Bold",13)
        c.drawString(19*mm,37*mm,"Software libero e gratuito" if it else "Free and open-source software")
        c.setFont("Helvetica",10)
        c.drawString(19*mm,27*mm,"EUPL-1.2   |   github.com/desalvo/multi-backup")
        c.showPage();c.save()
    return fitz.open(stream=stream.getvalue(),filetype="pdf")

FILES = (
    "Multi-Backup-Brochure-IT.pdf",
    "Multi-Backup-Brochure-EN.pdf",
    "Multi-Backup-Manuale-Utente-IT.pdf",
    "Multi-Backup-User-Manual-EN.pdf",
)

def main() -> None:
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--approved-covers-zip",type=Path,required=True,
                   help="Owner-approved ZIP with four photographic PDF cover pages")
    p.add_argument("--technical-pdfs",type=Path,required=True,
                   help="Current-Rust CI-generated original PDF directory")
    p.add_argument("--output",type=Path,required=True,
                   help="Output folder for merged editions; do not overwrite originals")
    args=p.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    if args.output.resolve()==args.technical_pdfs.resolve():
        p.error("Output must be separate from technical input")
    with ZipFile(args.approved_covers_zip) as z:
        names=set(z.namelist())
        if not set(FILES).issubset(names) or "SHA256SUMS" not in names:
            p.error("Photo ZIP must contain each of the four approved PDF editions")
        hashes=dict((name,digest) for digest,name in
                    (line.split("  ",1) for line in z.read("SHA256SUMS").decode("ascii").splitlines()))
        for name in FILES:
            if hashlib.sha256(z.read(name)).hexdigest()!=hashes.get(name):
                raise RuntimeError(f"Approved cover bundle checksum mismatch: {name}")
            source=args.technical_pdfs/name
            if not source.is_file():
                p.error("Missing current-Rust original PDF: "+str(source))
            # The ZIP's photographic PDF supplies ONLY its cover. The
            # authenticated Rust CI original supplies ALL technical pages.
            photo=fitz.open(stream=z.read(name),filetype="pdf")
            original=fitz.open(source)
            if photo.page_count<2 or not photo[0].get_images():
                raise RuntimeError(f"Missing photographic cover: {name}")
            manual = "Manual" in name
            if (manual and original.page_count<3) or (not manual and original.page_count!=2):
                raise RuntimeError(f"Unexpectedly short Rust technical PDF: {name}")
            result=fitz.open()
            offset = int(manual)
            if manual:
                with handbook_cover(photo,name) as cover:
                    result.insert_pdf(cover)
            result.insert_pdf(original)
            if original.get_toc():
                result.set_toc([[level,title,page+offset] for level,title,page in original.get_toc()])
            if result.page_count != original.page_count+offset:
                raise RuntimeError(f"Lost a technical page: {name}")
            target=args.output/name
            result.set_metadata({k:v for k,v in original.metadata.items()
                                 if k in {"title","author","subject","keywords","creator","producer","creationDate","modDate","trapped"}})
            for page in range(len(original)):
                if original[page].get_text()!=result[page+offset].get_text():
                    raise RuntimeError(f"Technical text changed: {name} page {page+1}")
                if len(original[page].get_images())!=len(result[page+offset].get_images()):
                    raise RuntimeError(f"Technical images changed: {name} page {page+1}")
            result.save(target,garbage=4,deflate=True)
            result.close();photo.close();original.close()
            print(name,target.stat().st_size,"bytes",
                  "sha256",hashlib.sha256(target.read_bytes()).hexdigest())

if __name__=="__main__":
    main()
