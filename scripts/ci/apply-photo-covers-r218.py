#!/usr/bin/env python3
"""Insert approved photographic PDF cover pages into current-Rust technical PDFs.

The approved ZIP is generated externally by the project owner. This script
does not fetch third-party stock photos, invent screenshots, or use stale UI.
"""
from __future__ import annotations
import argparse
import hashlib
from pathlib import Path
from zipfile import ZipFile
import fitz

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
            if original.page_count<3:
                raise RuntimeError(f"Unexpectedly short Rust technical PDF: {name}")
            result=fitz.open()
            result.insert_pdf(photo,from_page=0,to_page=0)
            result.insert_pdf(original)
            if original.get_toc():
                result.set_toc([[level,title,page+1] for level,title,page in original.get_toc()])
            if result.page_count != original.page_count+1:
                raise RuntimeError(f"Lost a technical page: {name}")
            target=args.output/name
            result.set_metadata({k:v for k,v in original.metadata.items()
                                 if k in {"title","author","subject","keywords","creator","producer","creationDate","modDate","trapped"}})
            for page in range(len(original)):
                if original[page].get_text()!=result[page+1].get_text():
                    raise RuntimeError(f"Technical text changed: {name} page {page+1}")
                if len(original[page].get_images())!=len(result[page+1].get_images()):
                    raise RuntimeError(f"Technical images changed: {name} page {page+1}")
            result.save(target,garbage=4,deflate=True)
            result.close();photo.close();original.close()
            print(name,target.stat().st_size,"bytes",
                  "sha256",hashlib.sha256(target.read_bytes()).hexdigest())

if __name__=="__main__":
    main()
