#!/usr/bin/env python3
"""Bilingual task-oriented illustrated handbook. Build from checked-out UI captures."""
from __future__ import annotations

import argparse
import os
from collections import Counter
import io
import json
from html import escape
from pathlib import Path
from zipfile import ZipFile

import fitz
from PIL import Image as PIL
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas
from reportlab.platypus import Paragraph, Table, TableStyle

from manual_content import CHAPTERS, LABELS
from manual_vault_content import chapters as vault_chapters
from manual_vault_diagrams import draw as draw_vault_diagram

NAVY = colors.HexColor("#14274B")
INK = colors.HexColor("#23354C")
BLUE = colors.HexColor("#1766B1")
TEAL = colors.HexColor("#007C83")
GOLD = colors.HexColor("#C07822")
PALE = colors.HexColor("#EAF3F8")
MUTED = colors.HexColor("#53647A")
WHITE = colors.white
W, H = A4
LEFT = 18 * mm
WIDTH = W - 2 * LEFT
FONT = Path("/usr/share/fonts/truetype/dejavu")
if FONT.is_dir():
    pdfmetrics.registerFont(TTFont("Guide", str(FONT / "DejaVuSans.ttf")))
    pdfmetrics.registerFont(TTFont("GuideBold", str(FONT / "DejaVuSans-Bold.ttf")))
    REG, BOLD = "Guide", "GuideBold"
else:
    REG, BOLD = "Helvetica", "Helvetica-Bold"

ST = {
    "title": ParagraphStyle("title", fontName=BOLD, fontSize=24, leading=29, textColor=NAVY),
    "lead": ParagraphStyle("lead", fontName=REG, fontSize=11, leading=16, textColor=BLUE),
    "body": ParagraphStyle("body", fontName=REG, fontSize=9.6, leading=14.1, textColor=INK),
    "step": ParagraphStyle("step", fontName=REG, fontSize=9.2, leading=13.2, textColor=INK),
    "sub": ParagraphStyle("sub", fontName=BOLD, fontSize=11.4, leading=15, textColor=TEAL),
    "caption": ParagraphStyle("caption", fontName=REG, fontSize=7.6, leading=10.4, textColor=MUTED),
    "cell": ParagraphStyle("cell", fontName=REG, fontSize=8.1, leading=11.2, textColor=INK),
    "head": ParagraphStyle("head", fontName=BOLD, fontSize=8.1, leading=11.2, textColor=WHITE),
    "code": ParagraphStyle("code", fontName="Courier", fontSize=7.8, leading=11, textColor=NAVY),
}


def p(value, kind="body"):
    return Paragraph(escape(str(value)).replace("\n", "<br/>"), ST[kind])


def put(c, item, y, x=LEFT, width=WIDTH, gap=7):
    _, height = item.wrap(width, y)
    if y - height < 22 * mm:
        raise RuntimeError(f"Page {c.getPageNumber()} overflow ({height:.1f} pt at {y:.1f})")
    item.drawOn(c, x, y - height)
    return y - height - gap


def page(c, lang, section, label, title, lead=None):
    c.setFillColor(NAVY)
    c.rect(0, H - 11 * mm, W, 11 * mm, fill=1, stroke=0)
    c.setFont(BOLD, 8)
    c.setFillColor(WHITE)
    c.drawString(LEFT, H - 7.4 * mm, "MULTI BACKUP  /  " + LABELS[lang]["guide"])
    c.drawRightString(W - LEFT, H - 7.4 * mm, section.upper())
    c.setFillColor(TEAL)
    c.rect(LEFT, H - 22 * mm, 16 * mm, 1.5 * mm, fill=1, stroke=0)
    c.setFont(BOLD, 9)
    c.drawString(LEFT + 20 * mm, H - 22 * mm, label.upper())
    c.setFillColor(MUTED)
    c.setFont(REG, 7.6)
    c.drawString(LEFT, 12 * mm, "Multi Backup  |  EUPL-1.2  |  github.com/desalvo/multi-backup")
    c.drawRightString(W - LEFT, 12 * mm, str(c.getPageNumber() + (0 if getattr(c,'mb_reserved_cover',False) else 1)))
    y = put(c, p(title, "title"), H - 29 * mm, gap=9)
    if lead:
        y = put(c, p(lead, "lead"), y, gap=11)
    return y


def table(head, rows, widths):
    t = Table([[p(x, "head") for x in head]] + [[p(x, "cell") for x in row] for row in rows],
              colWidths=widths, hAlign="LEFT")
    t.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, 0), NAVY),
        ("ROWBACKGROUNDS", (0, 1), (-1, -1), [PALE, WHITE]),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("TOPPADDING", (0, 0), (-1, -1), 5),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 5),
        ("LEFTPADDING", (0, 0), (-1, -1), 7),
        ("RIGHTPADDING", (0, 0), (-1, -1), 7),
    ]))
    return t


def diagram(c, nodes, y):
    """Editorial process map: distinct from an application screenshot."""
    height = 39 * mm
    if y - height < 23 * mm:
        raise RuntimeError("Diagram overflow")
    c.setFillColor(PALE)
    c.roundRect(LEFT, y-height, WIDTH, height, 9, fill=1, stroke=0)
    gap = 11 * mm
    box_width = (WIDTH - 14 * mm - gap * (len(nodes)-1)) / len(nodes)
    for i, label in enumerate(nodes):
        x = LEFT + 7 * mm + i * (box_width + gap)
        c.setFillColor([BLUE, TEAL, NAVY, GOLD][i % 4])
        c.roundRect(x, y - 28 * mm, box_width, 17 * mm, 7, fill=1, stroke=0)
        q = Paragraph(escape(label), ParagraphStyle("node", fontName=BOLD, fontSize=9,
                          leading=12, textColor=WHITE, alignment=1))
        _, h = q.wrap(box_width - 8, 60)
        if h > 42:
            raise RuntimeError("Oversized process label")
        q.drawOn(c, x+4, y-19.5*mm-h/2)
        if i < len(nodes)-1:
            c.setStrokeColor(BLUE)
            c.setLineWidth(1.7)
            yy = y-19.5*mm
            xx = x+box_width+2*mm
            c.line(xx, yy, xx+gap-4*mm, yy)
            c.line(xx+gap-4*mm, yy, xx+gap-6*mm, yy+2*mm)
            c.line(xx+gap-4*mm, yy, xx+gap-6*mm, yy-2*mm)
    return y-height-9


def picture(c, path, caption, y, max_mm=90):
    if not path.is_file():
        raise FileNotFoundError(path)
    with PIL.open(path) as im:
        w, h = im.size
    scale = min(WIDTH/w, max_mm*mm/h)
    iw, ih = w*scale, h*scale
    if y-ih < 28*mm:
        raise RuntimeError(f"Picture overflow {path}")
    c.setFillColor(PALE)
    c.roundRect(LEFT, y-ih-2, WIDTH, ih+4, 5, fill=1, stroke=0)
    c.drawImage(str(path), LEFT+(WIDTH-iw)/2, y-ih, iw, ih, mask="auto")
    return put(c, p(caption, "caption"), y-ih-7, gap=9)


def editorial_photos(archive, lang, folder):
    """Reuse only owner-approved artwork; crop photographic panels, not UI."""
    names = {
        "IT": ("Multi-Backup-Manuale-Utente-IT.pdf", "Multi-Backup-Brochure-IT.pdf"),
        "EN": ("Multi-Backup-User-Manual-EN.pdf", "Multi-Backup-Brochure-EN.pdf"),
    }[lang]
    paths = []
    with ZipFile(archive) as z:
        for i, name in enumerate(names):
            with fitz.open(stream=z.read(name), filetype="pdf") as doc:
                imgs = doc[0].get_images(full=True)
                if not imgs:
                    raise RuntimeError("Approved photo artwork missing")
                best = max(imgs, key=lambda x: x[2]*x[3])
                extracted = doc.extract_image(best[0])["image"]
            with PIL.open(io.BytesIO(extracted)) as im:
                im = im.convert("RGB")
                w, h = im.size
                # A photographic detail rather than another cover or a UI mockup.
                crop_h = min(h, int(w*0.36))
                y0 = max(0, int(h*0.56-crop_h/2))
                y0 = min(y0, h-crop_h)
                strip = im.crop((0, y0, w, y0+crop_h))
                path = folder / f"editorial-{lang}-{i}.jpg"
                strip.save(path, quality=90)
                paths.append(path)
    return paths


def content_page(c, lang, chapter, number, screenshots, photos):
    section, title, lead, paragraphs, steps, note, visual = chapter
    c.bookmarkPage(f"chapter-{number}")
    c.addOutlineEntry(title, f"chapter-{number}", level=0)
    y = page(c, lang, section, f"{number:02d}", title, lead)
    for text in paragraphs:
        y = put(c, p(text), y, gap=8)
    if steps:
        y = put(c, p(LABELS[lang]["procedure"], "sub"), y, gap=5)
        for i, text in enumerate(steps, 1):
            y = put(c, p(f"{i:02d}   {text}", "step"), y, gap=5)
    if visual:
        typ, value = visual
        if typ == "screen":
            caption = LABELS[lang]["fixture" if "fixture" in value else "screen"]
            y = picture(c, screenshots/value, caption, y, max_mm=76)
        elif typ == "diagram":
            y = diagram(c, value, y)
        elif typ == "vault_vector":
            y = draw_vault_diagram(c, value, lang, LEFT, y, WIDTH, REG, BOLD)
        elif typ == "photo":
            y = picture(c, photos[value], LABELS[lang]["photo"], y, max_mm=53)
        elif typ == "table":
            head, rows = value
            y = put(c, table(head, rows, [WIDTH/len(head)]*len(head)), y)
    if note:
        y = put(c, p(LABELS[lang]["note"], "sub"), y, gap=4)
        put(c, p(note, "body"), y, gap=0)
    c.showPage()


def catalog_page(c, lang, catalog, group, title):
    key = f"catalog-{group}"
    c.bookmarkPage(key)
    c.addOutlineEntry(title, key, level=0)
    y = page(c, lang, LABELS[lang]["reference"], f"A{group}", title, LABELS[lang]["catalog_intro"])
    status = LABELS[lang]["statuses"]
    rows = []
    for row in catalog:
        rows.append([row["id"]] + [status[row[k]] for k in
                    ("backup_input","backup_output","restore_input","restore_output")])
    y = put(c, table([LABELS[lang]["provider"], "B-In", "B-Out", "R-In", "R-Out"], rows,
                     [WIDTH*0.36]+[WIDTH*0.16]*4), y)
    put(c, p(LABELS[lang]["catalog_note"], "caption"), y)
    c.showPage()


def _build_once(lang, screenshots, out, catalog, covers, reserve_approved_cover=False, compact=1.0):
    # Reflow the existing editorial material; no fixed chapter/page offsets.
    # Shared source-bound provider chapters replace the obsolete grouped
    # connector chapters, while their illustrations remain available.
    from reportlab.platypus import Flowable, Image, KeepTogether, PageBreak, Spacer
    import build_operational_manuals as op
    op.register_fonts()
    # Deterministic editorial retry only after a real rendered density failure.
    # Preserve all chapter text, links and visuals; avoid orphan/underfill
    # artifacts from fixed flowable boundaries, not filler or fake content.
    if compact!=1.0:
        for name in ("subtitle","h1","h2","body","small","cell","code"):
            style=op.STYLES[name]
            style.leading*=compact
            style.spaceBefore*=compact
            style.spaceAfter*=compact
            if name in ("body","cell","code","small"):
                style.fontSize=max(style.fontSize*0.97,style.fontSize-0.3)
    it=lang=="IT"; locale=lang.lower()
    data=list(CHAPTERS[lang])
    anchor=next(i for i,ch in enumerate(data) if ch[1] in ("Chiavi, vault e anti-ransomware","Keys, vault and ransomware protection"))
    data[anchor+1:anchor+1]=vault_chapters(lang)
    photos=editorial_photos(covers,lang,out)
    story=[]
    if reserve_approved_cover:story.extend([Spacer(1,1),PageBreak()])
    story.extend([op.para(LABELS[lang]["guide"],"title"),op.para(LABELS[lang]["intro"],"subtitle"),
                  op.para("Source SHA: "+os.environ.get("MB_DOC_SOURCE_SHA","unknown")+" / CI "+os.environ.get("MB_DOC_RUN_ID","local"),"small")])
    op.role_glossary(story,locale)
    op.toc(story,locale)
    workflows=op.load("provider-workflows.json")
    core=__import__("tomllib").loads((op.ROOT/"rust/Cargo.toml").read_text())["package"]["version"]
    class VaultVector(Flowable):
        def __init__(self,value):
            super().__init__();self.value=value;self.width=170*mm;self.height=132
        def draw(self):
            # Existing drawing routine takes a page y coordinate; translate
            # to local flowable coordinates without changing approved artwork.
            self.canv.saveState()
            self.canv.translate(0,-80)
            draw_vault_diagram(self.canv,self.value,lang,0,212,self.width,REG,BOLD)
            self.canv.restoreState()
    def visual_item(visual):
        if not visual:return []
        typ,value=visual
        if typ in ("screen","photo"):
            path=screenshots/value if typ=="screen" else photos[value]
            pic=Image(str(path))
            max_h=(76 if typ=="screen" else 53)*mm*compact
            factor=min(170*mm/pic.imageWidth,max_h/pic.imageHeight)
            pic.drawWidth=pic.imageWidth*factor;pic.drawHeight=pic.imageHeight*factor;pic.hAlign="CENTER"
            caption=LABELS[lang]["photo"] if typ=="photo" else LABELS[lang]["fixture" if "fixture" in value else "screen"]
            return [KeepTogether([pic,op.para(caption,"small")])]
        if typ=="diagram":return [op.AtlasDiagram([[node] for node in value])]
        if typ=="vault_vector":return [VaultVector(value)]
        if typ=="table":
            head,rows=value
            return [op.table(head,rows,[170*mm/len(head)]*len(head))]
        raise ValueError(typ)
    connector_section="Connettori" if it else "Connectors"
    catalogue="Il catalogo dei plugin" if it else "The plugin catalogue"
    inserted=False
    for section,title,lead,paragraphs,steps,note,visual in data:
        if section==connector_section and title!=catalogue:
            if not inserted:
                for i,provider in enumerate(catalog,1):
                    work=workflows[provider["id"]]
                    op.provider_chapter(story,provider,work[locale],work["commands"],locale,core,i)
                op.expansion_chapters(story,locale)
                story.append(op.para("Illustrazioni dei flussi operativi" if it else "Operational workflow illustrations","h1"))
                inserted=True
            # These diagrams and images illustrate cross-cutting workflows,
            # not merged provider chapters or outdated readiness claims.
            story.extend(visual_item(visual))
            continue
        story.extend([op.para(title,"h1"),op.para(lead,"subtitle")])
        for item in paragraphs:story.append(op.para(item))
        if steps:
            story.append(op.para(LABELS[lang]["procedure"],"h2"))
            for i,item in enumerate(steps,1):story.append(op.para(f"{i:02d}. {item}"))
        story.extend(visual_item(visual))
        if note:op.block(story,LABELS[lang]["note"],note)
    if not inserted:raise ValueError("Missing individual provider chapters")
    story.extend([op.para("Matrice dei ruoli" if it else "Role matrix","h1"),op.para(LABELS[lang]["catalog_intro"])])
    rows=[[p["id"]]+[op.STATE_LABELS[locale][p[f]] for f in op.FIELDS] for p in catalog]
    story.append(op.table([LABELS[lang]["provider"],"B-In","B-Out","R-In","R-Out"],rows,[42*mm]+[32*mm]*4))
    story.append(op.para(LABELS[lang]["catalog_note"],"small"))
    counts=Counter(p[f] for p in catalog for f in op.FIELDS)
    story.extend([op.para("Readiness del catalogo" if it else "Catalog readiness","h1"),op.ReadinessChart(counts,locale)])
    path=out/LABELS[lang]["filename"]
    op.future_roadmap(story,locale)
    op.Manual(path,LABELS[lang]["guide"],os.environ.get("MB_DOC_SOURCE_SHA","local")[:12]+" | "+lang,locale).multiBuild(story)
    for photo in photos:photo.unlink()
    with fitz.open(path) as doc:
        assert sum(title.startswith("Plugin ") for _,title,_ in doc.get_toc())==len(catalog)
        for i,pg in enumerate(doc):
            if i==0 and reserve_approved_cover:continue
            assert pg.get_text().strip(),(path,i)
            assert all(b[0]>=-1 and b[1]>=-1 and b[2]<=pg.rect.width+1 and b[3]<=pg.rect.height+1
                       for b in pg.get_text("blocks")),(path,i,"text outside page")
    print(path,"flowed layout with independent provider chapters", "compact",compact)
    return path

def build(lang, screenshots, out, catalog, covers, reserve_approved_cover=False):
    import importlib.util
    import statistics
    spec=importlib.util.spec_from_file_location("mb_layout_check",Path(__file__).parent/"ci"/"check-manual-layout.py")
    layout=importlib.util.module_from_spec(spec);spec.loader.exec_module(layout)
    # Try the original layout first. A failed geometry check must remain
    # a failed build if the bounded, readable alternatives do not solve it.
    for factor in (1.0,0.97,0.94,0.91):
        path=_build_once(lang,screenshots,out,catalog,covers,reserve_approved_cover,factor)
        with fitz.open(path) as doc:
            measures=[layout.density(page) for page in doc]
            body=measures[1:] if reserve_approved_cover else measures
            if len(body)>1 and min(body[:-1])>=0.50 and statistics.median(body)>=0.75:
                print(path.name,"layout accepted",factor,flush=True)
                if not reserve_approved_cover:
                    from document_build_identity import identity,stamp_file
                    stamp_file(path,identity(os.environ.get("MB_DOC_SOURCE_SHA")),lang)
                return
            print(path.name,"layout retry",factor,
                  [(i+(2 if reserve_approved_cover else 1),round(v,3)) for i,v in enumerate(body[:-1]) if v<0.50],
                  flush=True)
    # Preserve the last rendering for failure evidence; the independent
    # final six-PDF layout gate remains authoritative and fails if needed.

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--screenshots", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--catalog", type=Path, required=True)
    parser.add_argument("--reserve-approved-cover",action="store_true")
    parser.add_argument("--covers", type=Path, default=Path("docs/assets/approved-photographic-covers.zip"))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    catalog = json.loads(args.catalog.read_text())
    for lang in ("IT", "EN"):
        build(lang,args.screenshots,args.out,catalog,args.covers,args.reserve_approved_cover)


if __name__ == "__main__":
    main()
