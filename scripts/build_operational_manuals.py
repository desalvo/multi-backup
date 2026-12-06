#!/usr/bin/env python3
"""Build source-bound operational PDF manuals and architecture atlas.

The provider catalog is obtained from the native binary built in this job.
Editorial workflows are validated against that catalog and actual CLI usage.
No deployment credentials, screenshots with real user data, or keys are read.
"""
from __future__ import annotations
import argparse
from collections import Counter
import hashlib
import html
import io
import tempfile
from zipfile import ZipFile
import fitz
from PIL import Image as PILImage
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

from reportlab.lib import colors
from reportlab.lib.enums import TA_CENTER
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle, getSampleStyleSheet
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (
    BaseDocTemplate, Frame, PageTemplate, Paragraph, Spacer, PageBreak,
    Table, TableStyle, KeepTogether, Flowable, Image,
)
from reportlab.platypus.tableofcontents import TableOfContents

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "docs" / "operations"
FIELDS = ("backup_input", "backup_output", "restore_input", "restore_output")
STATES = {"ready", "preview", "planned", "unsupported", "experimental"}
STATE_LABELS = {
    "it": {"ready": "READY*", "preview": "Anteprima", "planned": "Previsto",
           "unsupported": "Non supportato", "experimental": "Sperimentale"},
    "en": {"ready": "READY*", "preview": "Preview", "planned": "Planned",
           "unsupported": "Unsupported", "experimental": "Experimental"},
}
SCOPE_LABELS = {
    "it": {"personal": "Personale: proprietario account/risorsa; admin solo nel proprio contesto o con delega.",
           "administrative": "Amministrativo: amministratore o operatore con delega esplicita sul profilo.",
           "hybrid": "Ibrido: utente o amministratore con risorsa propria, oppure delega esplicita."},
    "en": {"personal": "Personal: account/resource owner; admin only in own context or with explicit delegation.",
           "administrative": "Administrative: administrator or explicitly delegated resource operator.",
           "hybrid": "Hybrid: user or administrator with own resource or explicit delegation."},
}
NAVY = colors.HexColor("#142d42")
TEAL = colors.HexColor("#006d77")
LIGHT = colors.HexColor("#eaf3f3")
MUTED = colors.HexColor("#4d6574")
PALE = colors.HexColor("#f1f5f8")
STAGE_COLORS = {"ready":"#dcefe1","preview":"#fff0c7","planned":"#f2e0d7",
                "unsupported":"#e7ebef","experimental":"#e7e1fb"}
STYLES = None
APPROVED_REF = "cbf6cde3f00701ce5a81d068330653f3b851578a"
APPROVED_ZIP = "docs/assets/approved-photographic-covers.zip"
COVER_NAMES = {"it":"Multi-Backup-Manuale-Utente-IT.pdf", "en":"Multi-Backup-User-Manual-EN.pdf"}



def load(name):
    return json.loads((DATA / name).read_text(encoding="utf-8"))


def register_fonts():
    global STYLES
    family = Path(os.environ.get("MB_DOC_FONT_DIR", "/usr/share/fonts/truetype/dejavu"))
    for name, file in (("MB", "DejaVuSans.ttf"), ("MB-Bold", "DejaVuSans-Bold.ttf"),
                       ("MB-Mono", "DejaVuSansMono.ttf")):
        pdfmetrics.registerFont(TTFont(name, str(family / file)))
    pdfmetrics.registerFontFamily("MB", normal="MB", bold="MB-Bold", italic="MB", boldItalic="MB-Bold")
    STYLES = {
        "title": ParagraphStyle("MBTitle", fontName="MB-Bold", fontSize=28, leading=34, textColor=NAVY, spaceAfter=12),
        "subtitle": ParagraphStyle("MBSubtitle", fontName="MB", fontSize=13, leading=19, textColor=MUTED, spaceAfter=12),
        "h1": ParagraphStyle("MBHeading", fontName="MB-Bold", fontSize=15, leading=19, textColor=NAVY, spaceBefore=12, spaceAfter=5, keepWithNext=True),
        "h2": ParagraphStyle("MBSection", fontName="MB-Bold", fontSize=10.6, leading=14, textColor=TEAL, spaceBefore=6, spaceAfter=2, keepWithNext=True),
        "body": ParagraphStyle("MBBody", fontName="MB", fontSize=10, leading=13.8, textColor=NAVY, spaceAfter=5),
        "small": ParagraphStyle("MBSmall", fontName="MB", fontSize=8.3, leading=12, textColor=MUTED, spaceAfter=5),
        "code": ParagraphStyle("MBCode", fontName="MB-Mono", fontSize=8.1, leading=10.4, textColor=NAVY, backColor=PALE, borderPadding=3, spaceAfter=3, splitLongWords=True),
        "cell": ParagraphStyle("MBCell", fontName="MB", fontSize=8.4, leading=12, textColor=NAVY, alignment=TA_CENTER),
    }


def para(text, style="body"):
    return Paragraph(html.escape(str(text)).replace("\n", "<br/>"), STYLES[style])


def block(story, title, content):
    story.extend([para(title,"h2"), para(content)])


def table(headers, rows, widths, fills=None):
    data = [[para(x,"cell") for x in headers]]
    data.extend([[para(x,"cell") for x in row] for row in rows])
    t = Table(data, colWidths=widths, repeatRows=1, hAlign="LEFT")
    commands=[("BACKGROUND",(0,0),(-1,0),LIGHT),("VALIGN",(0,0),(-1,-1),"MIDDLE"),
              ("GRID",(0,0),(-1,-1),0.35,colors.HexColor("#cfdce1")),
              ("TOPPADDING",(0,0),(-1,-1),4),("BOTTOMPADDING",(0,0),(-1,-1),4)]
    for i,fill in enumerate(fills or []):
        commands.append(("BACKGROUND",(i,1),(i,1),colors.HexColor(fill)))
    t.setStyle(TableStyle(commands))
    return t


class AtlasDiagram(Flowable):
    """Layered conceptual diagram. Layout arrows show order/dependency, not network wiring."""
    def __init__(self, levels):
        super().__init__()
        self.levels=levels
        self.width=170*mm
        self.height=len(levels)*16*mm-3*mm
    def draw(self):
        c=self.canv
        h=12*mm; gap=4*mm
        prev=None
        for i, row in enumerate(self.levels):
            y=self.height-i*(h+gap)-h
            n=len(row); w=(self.width-(n-1)*3*mm)/n
            coords=[]
            for j,label in enumerate(row):
                x=j*(w+3*mm); coords.append(x+w/2)
                c.setFillColor(LIGHT if i%2==0 else PALE)
                c.setStrokeColor(TEAL if i%2==0 else colors.HexColor("#9aadb8"))
                c.roundRect(x,y,w,h,4,fill=1,stroke=1)
                style=ParagraphStyle("diagram",fontName="MB-Bold",fontSize=9.0,leading=11,
                                     textColor=NAVY,alignment=TA_CENTER)
                p=Paragraph(html.escape(label),style)
                _,ph=p.wrap(w-8,h)
                p.drawOn(c,x+4,y+(h-ph)/2)
            if prev is not None:
                mid=y+h+gap/2
                c.setStrokeColor(MUTED); c.setLineWidth(0.65)
                for x in prev:
                    c.line(x,y+h+gap,x,mid)
                c.line(min(prev+coords),mid,max(prev+coords),mid)
                for x in coords:
                    c.line(x,mid,x,y+h)
                    c.line(x,y+h,x-2.2,y+h+3.2);c.line(x,y+h,x+2.2,y+h+3.2)
            prev=coords


def approved_media(directory, lang):
    """Use the exact published approved first page, and artwork from approved ZIP."""
    name=COVER_NAMES[lang]
    raw=subprocess.check_output(["git","show",APPROVED_REF+":docs/manuals/"+name],cwd=ROOT)
    bundle=subprocess.check_output(["git","show",APPROVED_REF+":"+APPROVED_ZIP],cwd=ROOT)
    with fitz.open(stream=raw,filetype="pdf") as source:
        if source.page_count<2 or not source[0].get_images(full=True):
            raise ValueError("Approved photographic cover missing")
        cover_path=directory/("cover-"+lang+".pdf")
        with fitz.open() as cover:
            cover.insert_pdf(source,from_page=0,to_page=0)
            cover.save(cover_path)
    photos=[]
    with ZipFile(io.BytesIO(bundle)) as z:
        hashes=dict((name,digest) for digest,name in
                    (line.split("  ",1) for line in z.read("SHA256SUMS").decode("ascii").splitlines()))
        for i, member in enumerate((name,"Multi-Backup-Brochure-"+lang.upper()+".pdf")):
            data=z.read(member)
            if hashlib.sha256(data).hexdigest()!=hashes.get(member):
                raise ValueError("Approved artwork checksum mismatch")
            with fitz.open(stream=data,filetype="pdf") as source:
                image_ref=max(source[0].get_images(full=True),key=lambda x:x[2]*x[3])[0]
                with PILImage.open(io.BytesIO(source.extract_image(image_ref)["image"])) as img:
                    img=img.convert("RGB");w,h=img.size
                    ch=min(h,int(w*.36));top=max(0,min(h-ch,int(h*.56-ch/2)))
                    path=directory/f"editorial-{lang}-{i}.jpg"
                    img.crop((0,top,w,top+ch)).save(path,quality=92)
                    photos.append(path)
    return cover_path,photos,hashlib.sha256(raw).hexdigest(),hashlib.sha256(bundle).hexdigest()


def cover_fingerprint(page):
    pix=page.get_pixmap(matrix=fitz.Matrix(1,1),alpha=False)
    return hashlib.sha256(pix.samples).hexdigest()


def apply_approved_cover(path,approved,build_info,lang):
    """Fill the reserved first page, preserving internal links and TOC page numbers."""
    tmp=path.with_suffix(".covered.pdf")
    with fitz.open(path) as doc, fitz.open(approved) as source:
        if doc[0].get_text().strip() or doc[0].get_images():
            raise ValueError("Cover reservation is not blank")
        if abs(doc[0].rect.width-source[0].rect.width)>1 or abs(doc[0].rect.height-source[0].rect.height)>1:
            raise ValueError("Approved cover has unexpected page size")
        original=cover_fingerprint(source[0])
        doc[0].show_pdf_page(doc[0].rect,source,0,keep_proportion=False)
        doc.save(tmp,garbage=4,deflate=True)
    with fitz.open(tmp) as doc:
        actual=cover_fingerprint(doc[0])
        if actual!=original:
            # Tiny PDF page-box rounding can differ; require strict visual similarity.
            with fitz.open(approved) as source:
                a=source[0].get_pixmap(matrix=fitz.Matrix(1,1),alpha=False)
                b=doc[0].get_pixmap(matrix=fitz.Matrix(1,1),alpha=False)
                if (a.width,a.height)!=(b.width,b.height):
                    raise ValueError("Cover dimensions changed")
                from PIL import ImageChops, ImageStat
                ia=PILImage.frombytes("RGB",(a.width,a.height),a.samples)
                ib=PILImage.frombytes("RGB",(b.width,b.height),b.samples)
                if max(ImageStat.Stat(ImageChops.difference(ia,ib)).mean)>0.25:
                    raise ValueError("Approved cover visually changed")
        if not doc[0].get_images(full=True) or not doc.get_toc():
            raise ValueError("Missing cover photography or document navigation")
    # First verify the original full-size artwork exactly as before. Then
    # reserve an 8 mm band, fit the approved artwork proportionally above
    # it (no crop, no distortion) and apply the shared provenance footer.
    from document_build_identity import add,band_rect,verify
    tmp.unlink()
    with fitz.open(path) as doc, fitz.open(approved) as source:
        target=fitz.Rect(0,0,doc[0].rect.width,band_rect(doc[0]).y0)
        doc[0].show_pdf_page(target,source,0,keep_proportion=True)
        add(doc[0],build_info,lang)
        doc.save(tmp,garbage=4,deflate=True)
    with fitz.open(tmp) as doc:
        verify(doc[0],build_info,lang)
        if not doc[0].get_images(full=True) or not doc.get_toc():
            raise ValueError("Stamped cover lost illustrations or navigation")
        stamped=cover_fingerprint(doc[0])
    tmp.replace(path)
    return actual,stamped


def photo_panel(story, path, lang):
    pic=Image(str(path))
    factor=min(170*mm/pic.imageWidth,52*mm/pic.imageHeight)
    pic.drawWidth=pic.imageWidth*factor;pic.drawHeight=pic.imageHeight*factor
    pic.hAlign="CENTER"
    story.extend([Spacer(1,4*mm),pic,para("Inserto fotografico: materiale grafico approvato, non screenshot." if lang=="it" else
                  "Photographic insert: approved artwork, not a screenshot.","small")])


class ReadinessChart(Flowable):
    def __init__(self, counts, lang):
        super().__init__();self.counts=counts;self.lang=lang
        self.width=170*mm;self.height=43*mm
    def draw(self):
        c=self.canv;total=sum(self.counts.values())
        for i,key in enumerate(k for k in ("ready","preview","planned","unsupported","experimental") if self.counts.get(k)):
            y=self.height-12-i*21
            label=STATE_LABELS[self.lang][key]
            c.setFont("MB",9);c.setFillColor(NAVY);c.drawString(0,y,label)
            x=118;w=(self.width-x-38)*self.counts[key]/total
            c.setFillColor(colors.HexColor(STAGE_COLORS[key]));c.setStrokeColor(MUTED)
            c.rect(x,y-3,w,12,fill=1,stroke=1)
            c.setFillColor(NAVY);c.drawString(x+w+5,y,str(self.counts[key]))


class Manual(BaseDocTemplate):
    def __init__(self, path, title, revision, lang):
        super().__init__(str(path),pagesize=A4,leftMargin=20*mm,rightMargin=20*mm,
                         topMargin=22*mm,bottomMargin=20*mm,title=title,author="Multi Backup project")
        self.title_text=title;self.rev=revision;self.lang=lang
        self.addPageTemplates(PageTemplate(id="body",frames=[Frame(self.leftMargin,self.bottomMargin,
             self.width,self.height,leftPadding=0,rightPadding=0,topPadding=0,bottomPadding=0)],onPage=self.decorate))
    def decorate(self,c,doc):
        if doc.page==1:
            return
        w,h=A4
        c.setStrokeColor(TEAL);c.setLineWidth(1)
        c.line(20*mm,h-15*mm,w-20*mm,h-15*mm)
        c.setFont("MB",8);c.setFillColor(MUTED)
        c.drawString(20*mm,h-11*mm,"MULTI BACKUP  /  "+self.title_text)
        c.drawString(20*mm,12*mm,self.rev)
        c.drawRightString(w-20*mm,12*mm,str(doc.page))
    def afterFlowable(self,flowable):
        if isinstance(flowable,Paragraph) and flowable.style.name=="MBHeading":
            title=flowable.getPlainText()
            key=hashlib.sha256(title.encode()).hexdigest()[:16]
            self.canv.bookmarkHorizontalAbsolute(key, self.frame._y + flowable.height)
            self.canv.addOutlineEntry(title,key,level=0)
            self.notify("TOCEntry",(0,title,self.page,key))


class CompactContents(TableOfContents):
    """Two-column linked index with actual page numbers from multiBuild.

    The left column reads top-to-bottom, followed by the right column.
    Each title and page number link to the exact chapter heading.
    """
    def wrap(self, availWidth, availHeight):
        entries=self._lastEntries or [(0,"Contents",0,None)]
        mid=(len(entries)+1)//2
        style=ParagraphStyle("compact-toc",fontName="MB",fontSize=8.5,leading=10.4,
                             textColor=NAVY,spaceAfter=0,splitLongWords=True)
        number=ParagraphStyle("compact-page",parent=style,alignment=2,fontName="MB-Bold")
        def pair(entry):
            if entry is None:return ["",""]
            level,title,page,key=entry
            text=html.escape(title);num=str(page)
            if key:
                text=f'<a href="#{key}">{text}</a>'
                num=f'<a href="#{key}">{num}</a>'
            return [Paragraph(text,style),Paragraph(num,number)]
        rows=[]
        for i in range(mid):
            rows.append(pair(entries[i])+[""]+pair(entries[mid+i] if mid+i<len(entries) else None))
        half=(availWidth-12)/2
        self._table=Table(rows,colWidths=[half-21,21,12,half-21,21],
                          style=TableStyle([("VALIGN",(0,0),(-1,-1),"TOP"),
                            ("TOPPADDING",(0,0),(-1,-1),1),("BOTTOMPADDING",(0,0),(-1,-1),1),
                            ("LEFTPADDING",(0,0),(-1,-1),0),("RIGHTPADDING",(0,0),(-1,-1),2)]))
        self.width,self.height=self._table.wrapOn(self.canv,availWidth,availHeight)
        return self.width,self.height

def toc(story, lang):
    story.append(para("Indice" if lang=="it" else "Contents","title"))
    t=CompactContents()
    story.extend([t,Spacer(1,5*mm)])


def role_glossary(story, lang):
    """Keep definitions before the index, diagrams, tables and CLI examples."""
    if lang=="it":
        title="I quattro ruoli dei plugin"
        definitions=[
            "B-In (Backup Input) — acquisizione dei dati dalla sorgente (file, database, servizio o dispositivo).",
            "B-Out (Backup Output) — scrittura dell'archivio di backup cifrato nel deposito di destinazione.",
            "R-In (Restore Input) — lettura e verifica dell'archivio dal deposito durante il ripristino.",
            "R-Out (Restore Output) — restituzione dei dati recuperati alla destinazione autorizzata.",
        ]
        note="Flussi: sorgente → Multi Backup → deposito (backup); deposito → Multi Backup → destinazione (ripristino). I ruoli indicano la direzione rispetto a Multi Backup, non il tipo di dispositivo. Un plugin può supportarne solo alcuni. La disponibilità dipende dal perimetro qualificato."
    else:
        title="The four plugin roles"
        definitions=[
            "B-In (Backup Input) — acquire data from the source (file, database, service or device).",
            "B-Out (Backup Output) — write the encrypted backup archive to its destination repository.",
            "R-In (Restore Input) — read and verify the archive from its repository during recovery.",
            "R-Out (Restore Output) — deliver recovered data to the authorized destination.",
        ]
        note="Flows: source → Multi Backup → repository (backup); repository → Multi Backup → destination (restore). Roles describe direction relative to Multi Backup, not the device type. A plugin may support only some roles. Availability depends on qualified scope."
    story.append(KeepTogether([para(title,"h2"),*[para(t) for t in definitions],para(note,"small")]))


def cover(story, title, sub, lang, metadata, counts):
    story.extend([Spacer(1,1),PageBreak(),para(title,"title"),para(sub,"subtitle")])
    text = (
        "Edizione di sviluppo - non certifica la RC. READY indica soltanto il perimetro documentato. "
        "Le configurazioni e gli esempi non contengono segreti. Verificare sempre la versione del proprio binario."
        if lang=="it" else
        "Development edition - not RC certification. READY means documented bounded scope only. "
        "Configuration and examples contain no secrets. Always verify your own binary version."
    )
    story.extend([para(text),Spacer(1,5*mm),
       table(["Core","Source SHA","CI"],[[metadata["core"],metadata["sha"][:12],metadata["run_id"]]],
             [37*mm,77*mm,56*mm]),Spacer(1,5*mm),
       para(("Catalogo: " if lang=="it" else "Catalog: ")+str(metadata["providers"])+" provider; "+
            ", ".join(f"{STATE_LABELS[lang][k]} {v}" for k,v in sorted(counts.items())),"small"),
       para("https://github.com/desalvo/multi-backup","small"),Spacer(1,4*mm)])
    role_glossary(story,lang)
    toc(story,lang)


def expand_braces(line):
    m=re.search(r"\{([^{}]+)\}",line)
    if not m:
        yield line
        return
    for part in m.group(1).split(","):
        yield from expand_braces(line[:m.start()]+part+line[m.end():])


def cli_usages():
    source=(ROOT/"rust/src/bin/multi-backup-native.rs").read_text(encoding="utf-8")
    start=source.index("fn usage()")
    end=source.index("\nfn options(",start)
    raw=source[start:end]
    out={}
    for line in raw.splitlines():
        if "multi-backup-native " not in line:
            continue
        line=line.strip().split(r"\n")[0].rstrip("\\").strip()
        for expanded in expand_braces(line):
            words=expanded.split()
            if len(words)<3 or words[0]!="multi-backup-native":
                continue
            # Expand pipe-delimited alternatives in the command token only.
            for cmd in words[2].split("|"):
                key=words[1]+" "+cmd
                syntax=" ".join([words[0],words[1],cmd]+words[3:])
                out.setdefault(key,syntax)
    return out


def command_key(name):
    return name if name.startswith(("plugins ","storage ","archive ","vault-worm ","s3-vault ","dropbox ","github ","restore ")) else "plugins "+name


def verify_inputs(catalog, workflows, architecture, general, usages):
    ids=[p["id"] for p in catalog]
    if len(ids)!=len(set(ids)) or set(ids)!=set(workflows):
        raise SystemExit("Provider workflows must cover exactly the compiled catalog: "+
                         str(set(ids)^set(workflows)))
    for p in catalog:
        if p["access_scope"] not in SCOPE_LABELS["en"] or not all(p[f] in STATES for f in FIELDS):
            raise SystemExit("Unknown provider role or scope: "+p["id"])
        if ("ready" in [p[f] for f in FIELDS])!=bool(p.get("ready_scope")):
            raise SystemExit("READY scope missing/misleading: "+p["id"])
        w=workflows[p["id"]]
        for lang in ("it","en"):
            for k in ("source","backup","restore","retention"):
                if not w[lang][k].strip():
                    raise SystemExit("Missing localized procedure: "+p["id"]+"/"+lang+"/"+k)
        for command in w["commands"]:
            if command_key(command) not in usages:
                raise SystemExit("Unknown CLI operation in documentation: "+p["id"]+"/"+command)
    if len({s["id"] for s in architecture})!=len(architecture) or len(architecture)<21:
        raise SystemExit("Architecture diagram inventory incomplete")
    for item in architecture:
        if len(item["levels"])<2 or not all(item["levels"]) or any(len(row)>4 for row in item["levels"]):
            raise SystemExit("Invalid architecture diagram "+item["id"])
        for lang in ("it","en"):
            if not item["title"][lang] or not item["text"][lang]:
                raise SystemExit("Missing diagram localization")
    if len({s["id"] for s in general})!=len(general):
        raise SystemExit("Duplicate guide section")


SCREENSHOTS = {
    "web-archives-fixture.png": ("Archivi logici", "Logical archives"),
    "web-cloud-drives-fixture.png": ("Cloud Drive", "Cloud Drive"),
    "web-cluster-fixture.png": ("Cluster e agenti", "Cluster and agents"),
    "web-monitoring-fixture.png": ("Monitoraggio", "Monitoring"),
    "web-smtp-fixture.png": ("Notifiche SMTP", "SMTP notifications"),
    "desktop-backup.png": ("Desktop: backup", "Desktop: backup"),
    "desktop-storage.png": ("Desktop: storage", "Desktop: storage"),
    "desktop-restore.png": ("Desktop: restore", "Desktop: restore"),
    "desktop-plugins.png": ("Desktop: plugin", "Desktop: plugins"),
    "desktop-vault.png": ("Desktop: vault", "Desktop: vault"),
    "desktop-updates.png": ("Desktop: aggiornamenti", "Desktop: updates"),
    "mobile-cloud-drive-fixture.png": ("Client mobile: Cloud Drive", "Mobile client: Cloud Drive"),
}


def add_screenshots(story, screenshots, lang, selected=None):
    if screenshots is None:
        return
    it=lang=="it"
    for filename, labels in SCREENSHOTS.items():
        if selected is not None and filename not in selected:continue
        title=labels[0 if it else 1]
        p=screenshots/filename
        if not p.is_file() or p.is_symlink() or p.stat().st_size<12000:
            raise ValueError("Missing or invalid exact-source screenshot "+filename)
        pic=Image(str(p))
        factor=min(170*mm/pic.imageWidth,96*mm/pic.imageHeight)
        pic.drawWidth=pic.imageWidth*factor
        pic.drawHeight=pic.imageHeight*factor
        pic.hAlign="CENTER"
        if "fixture" in filename:
            caption=("Interfaccia reale del build; dati API dimostrativi, non operazioni effettive."
                     if it else "Actual frontend from this build; synthetic API fixture, not real operations.")
        else:
            caption=("Schermata della vera applicazione Rust con profilo temporaneo isolato."
                     if it else "Actual Rust application screenshot with an isolated temporary profile.")
        story.append(KeepTogether([para(title,"h1"),para(caption,"small"),pic,
                      para(("Le funzionalità disponibili dipendono dai ruoli qualificati; consulta le schede."
                            if it else "Available operations depend on qualified roles; refer to provider sheets."),"small")]))


def diagnostic_intro(story,lang):
    it=lang=="it"
    story.append(para("Diagnostica dei plugin (candidata r321)" if it else "Diagnostics for providers (r321 candidate)","h1"))
    story.append(para("Disattivata per default; attivare solo per riprodurre un'anomalia. CLI Unix con directory privata, ID locale su stderr, esportazione esplicita dopo successo, errore o riavvio. Tempi relativi arrotondati a 100 ms, dimensioni per classi; niente ID locale, date assolute, credenziali o payload nell'export. GUI, ACL Windows, quote e cifratura del pacchetto non ancora qualificate." if it else
                      "Disabled by default; enable only to reproduce an anomaly. Unix CLI with private directory, local ID on stderr and explicit export after success, failure or restart. Relative time rounded to 100 ms, bucketed sizes; no local ID, absolute timestamps, credentials or payload in export. GUI, Windows ACLs, quotas and bundle encryption not yet qualified."))
    for cmd in ('mkdir -m 700 "$HOME/.multi-backup-diagnostics"',
                'multi-backup-native diagnostics run --directory PRIVATE_DIR -- plugins COMMAND ...',
                'multi-backup-native diagnostics export --directory PRIVATE_DIR --session ID --output NEW_PRIVATE_FILE'):
        story.append(para(cmd,"code"))
    story.append(para("Verificare il contenuto e proteggere l'archivio prima di condividerlo. Un evento iniziato senza esito segnala una raccolta interrotta, non dimostra un crash." if it else
                      "Review and protect the archive before sharing. An unmatched started event indicates an interrupted observation, not proof of a crash."))


def diagnostic_provider_note(story,lang,planned=False):
    it=lang=="it"
    if planned:
        value="Nessuna diagnostica operativa prima dell'implementazione." if it else "No operational capture until implementation."
    else:
        value="CLI Unix: wrapper diagnostico r321; copertura interna variabile per adapter. GUI e download server non ancora disponibili." if it else "Unix CLI: r321 diagnostic wrapper; internal coverage varies by adapter. GUI and server download not yet available."
    story.append(para(("Diagnostica: " if it else "Diagnostics: ")+value,"small"))


def provider_chapter(story, p, localized, commands, lang, core, number, usages=None):
    it=lang=="it"
    if number==1:diagnostic_intro(story,lang)
    story.extend([para(f"Plugin {number:02d} / {p['id']}","h1"),
                  para(p["title"],"subtitle"),
                  para(("Versione del core: " if it else "Core version: ")+core+
                       ("; adapter integrato, stesso build." if it else "; built-in adapter, matching build."),"small"),
                  para(SCOPE_LABELS[lang][p["access_scope"]]),
                  table(["B-In","B-Out","R-In","R-Out"],[[STATE_LABELS[lang][p[f]] for f in FIELDS]],[42.5*mm]*4,
                        [STAGE_COLORS[p[f]] for f in FIELDS])])
    for key, a,b in (("source","Sorgente e prerequisiti","Source and prerequisites"),
                     ("backup","Backup","Backup"),("restore","Ripristino","Restore"),
                     ("retention","Retention e purge","Retention and purge")):
        block(story,a if it else b,localized[key])
    block(story,"Gestione e aggiornamento" if it else "Management and updates",
          "Adapter integrato: aggiornare con il core; abilitare e revocare profili e grant. Non rimuovere file del binario." if it else
          "Built-in adapter: update with core; enable or revoke profiles and grants. Do not remove binary files.")
    block(story,"Comandi dedicati" if it else "Dedicated commands","; ".join(command_key(n) for n in commands))
    diagnostic_provider_note(story,lang)
    story.append(para(p["notes"],"small"))


EXP_ROLES=("b-in","b-out","r-in","r-out")
EXP_LABELS={"it":{"ready_scoped":"READY*","preview":"Anteprima","lab_verified":"Lab PASS","field_verified":"Field PASS","candidate":"Candidato","planned":"Previsto","unsupported":"N/A"},
            "en":{"ready_scoped":"READY*","preview":"Preview","lab_verified":"Lab PASS","field_verified":"Field PASS","candidate":"Candidate","planned":"Planned","unsupported":"N/A"}}
EXP_COLORS={"ready_scoped":"#dcefe1","preview":"#dce9f8","lab_verified":"#dce9f8","field_verified":"#dce9f8","candidate":"#fff0c7","planned":"#f2e0d7","unsupported":"#e7ebef"}
def expansion_data():
    raw=json.loads((ROOT/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_text(encoding="utf-8"))
    rows=raw["proposals"];work=load("expansion-workflows.json")
    assert len(rows)==53 and len({p["id"] for p in rows})==53
    assert sum(len(p["roles"]) for p in rows)==156
    implemented={p["id"] for p in rows if any(v!="planned" for v in p["role_status"].values())}
    assert set(work)==implemented,(set(work),implemented)
    usage=cli_usages()
    for pid,w in work.items():
        assert w["access"] in SCOPE_LABELS["en"]
        for cmd in w["commands"]:
            assert command_key(cmd) in usage,(pid,cmd)
        for lang in ("it","en"):
            assert all(w[lang][k].strip() for k in ("source","backup","restore","retention"))
    return rows,work,usage

def expansion_chapters(story,lang,include_commands=False):
    it=lang=="it"
    rows,work,usage=expansion_data()
    migration=json.loads((ROOT/"docs/PLUGIN_DYNAMIC_MIGRATION.json").read_text(encoding="utf-8"))
    dynamic_ids={p["id"] for p in migration["providers"] if p["origin"]=="expansion" and p["migration"] in {"dynamic_candidate","dynamic_qualified"}}
    story.extend([para("Espansione approvata: perimetro di sviluppo" if it else "Approved expansion: development scope","h1"),
                  para("53 plugin aggiuntivi, separati dal catalogo compilato. Anteprima: sperimentale, con evidenze circoscritte; il servizio reale può non essere collaudato. Lab PASS non equivale a READY. READY* indica esclusivamente il perimetro del task amministrativo locale firmato su Linux x86_64; non certifica la RC, la distribuzione o lo scheduler. Non installare moduli non firmati." if it else
                       "53 additional providers, separate from the compiled catalogue. Preview is experimental with bounded evidence; the real service may be untested. Lab PASS is not READY. READY* covers only the signed Linux x86_64 local administrator task; not RC, distribution or scheduler certification. Never install unsigned modules.")])
    for n,p in enumerate(sorted(rows,key=lambda x:(x["tranche"],x["id"])),1):
        states=[p["role_status"].get(r,"unsupported") for r in EXP_ROLES]
        story.extend([para(f"Expansion {n:02d} / {p['id']}","h1"),
                      para(p["title"]+"  |  Tranche "+str(p["tranche"]),"subtitle"),
                      para(("Modulo dinamico indipendente, candidato; nessun fallback statico." if it else "Independent dynamic module candidate; no static fallback.") if p["id"] in dynamic_ids else
                           ("Adapter in sviluppo, nessun bundle indipendente rilasciato." if it else "Development adapter, no independent bundle released."),"small"),
                      table(["B-In","B-Out","R-In","R-Out"],[[EXP_LABELS[lang][v] for v in states]],[42.5*mm]*4,
                            [EXP_COLORS[v] for v in states])])
        if p["id"] in work:
            w=work[p["id"]];localized=w[lang]
            story.append(para(SCOPE_LABELS[lang][w["access"]],"small"))
            for k,il,el in [("source","Sorgente e prerequisiti","Source and prerequisites"),
                           ("backup","Come eseguire il backup","How to back up"),
                           ("restore","Come eseguire il restore","How to restore"),
                           ("retention","Retention e gestione","Retention and management")]:
                block(story,il if it else el,localized[k])
            if p["id"] in dynamic_ids:
                block(story,"Gestione del plugin" if it else "Manage plugin",
                      "Modulo candidato: manifest firmato, digest, versione e ruoli approvati nella policy locale; esecuzione esclusivamente tramite dynamic-execute. Distribuzione, GUI e routing cluster non ancora qualificati." if it else
                      "Candidate module: signed manifest, locally approved digest, version and roles; dynamic-execute is the only execution route. Distribution, GUI and cluster routing are not qualified.")
            else:
                block(story,"Gestione del plugin" if it else "Manage plugin",
                      "Candidato nel core; migrazione dinamica firmata e GUI da completare." if it else
                      "Core candidate; signed dynamic migration and GUI remain pending.")
            story.append(para(("Comandi: " if it else "Commands: ")+"; ".join(command_key(cmd) for cmd in w["commands"]),"small"))
            if p.get("scoped_readiness"):
                block(story,"READY* — perimetro operativo" if it else "READY* — operational scope",p["scoped_readiness"]["scope_"+lang])
            if p.get("evidence"):
                story.append(para(("Evidenza CI: " if it else "CI evidence: ")+p["evidence"],"small"))
            if include_commands:
                for cmd in w["commands"]:
                    story.append(para(usage[command_key(cmd)],"code"))
        else:
            story.append(para("Non ancora implementato: non eseguire backup, restore, purge o installazione. Requisiti canonici (EN) da soddisfare prima della disponibilità." if it else
                              "Not implemented: no backup, restore, purge or installation operation available. Qualification required before availability.","small"))
            story.append(para(p["qualification"]))
        diagnostic_provider_note(story,lang,planned=p["id"] not in work)
    matrix_rows=[[p["id"]]+[EXP_LABELS[lang][p["role_status"].get(r,"unsupported")] for r in EXP_ROLES]
                 for p in sorted(rows,key=lambda x:(x["tranche"],x["id"]))]
    # A keepWithNext heading followed by the entire 53-row table makes
    # ReportLab move the whole group to a fresh page. Anchor only four rows
    # to the title; the remainder is a normal splittable table.
    headers=["ID","B-In","B-Out","R-In","R-Out"]
    widths=[50*mm]+[30*mm]*4
    story.extend([para("Matrice dell'espansione" if it else "Expansion role matrix","h1"),
                  table(headers,matrix_rows[:4],widths),
                  table(headers,matrix_rows[4:],widths)])


def future_roadmap(story,lang,catalog=None):
    from post_rc_roadmap import load_roadmap
    plan=load_roadmap();it=lang=="it"
    if catalog is not None:
        existing,_,_=expansion_data()
        rows=[[p["id"],"Catalogo compilato" if it else "Compiled catalogue"] for p in catalog]
        rows.extend([p["id"],"Espansione corrente" if it else "Current expansion"] for p in existing)
        story.extend([para("Panoramica dei 90 plugin correnti" if it else "Overview of 90 current plugins","h1"),
                      table(["ID","Catalogo" if it else "Catalogue"],rows[:4],[75*mm,95*mm]),
                      table(["ID","Catalogo" if it else "Catalogue"],rows[4:],[75*mm,95*mm])])
    story.extend([para("Roadmap: 160 plugin previsti" if it else "Roadmap: 160 planned total plugins","h1"),
                  para("90 plugin nel perimetro RC corrente + 70 PIANIFICATI dopo la RC; non disponibili, non installabili e non qualificati. Le versioni sono obiettivi, non date." if it else "90 plugins in the current RC scope + 70 PLANNED after RC; unavailable, not installable and unqualified. Versions are targets, not dates.")])
    for tranche in plan["tranches"]:
        rows=[[p["title"]+" / "+p["id"],p["scope_"+lang],", ".join(r.upper() for r in p["roles"])] for p in plan["proposals"] if p["tranche"]==tranche["tranche"]]
        headers=["Plugin / ID","Perimetro previsto" if it else "Proposed scope","Ruoli previsti" if it else "Proposed roles"]
        story.extend([para(tranche["target_release"]+" — "+("PIANIFICATI" if it else "PLANNED")+" ("+str(tranche["providers"])+")","h2"),
                      table(headers,rows[:3],[68*mm,68*mm,34*mm]),table(headers,rows[3:],[68*mm,68*mm,34*mm])])
    rows=[[p["title"],p["release"],p["scope"]] for p in plan["shared_capabilities"]]
    headers=["Capacità comuni pianificate" if it else "Planned shared capabilities","Target","Scope (EN)"]
    story.extend([para("11 capacità trasversali — non sono plugin" if it else "11 shared capabilities — not plugins","h2"),
                  table(headers,rows[:3],[62*mm,22*mm,86*mm]),table(headers,rows[3:],[62*mm,22*mm,86*mm])])
    story.extend([para("Autenticazione dei provider e MFA — requisito pianificato" if it else "Provider authentication and MFA — planned requirement","h2"),
                  para("Preferire token ufficiali a privilegi minimi. Se serve MFA, il job attende l'operatore autorizzato; login nel browser ufficiale con PKCE o flusso device, quando supportati. Codici OTP, conferme push, passkey e chiavi hardware seguono il provider. Nessun bypass, nessun segreto nei log. I job schedulati attendono o scadono senza dichiarare successo. Ripresa vincolata al job, all'account e alla scadenza, con nuova verifica dell'autorizzazione. Non ancora qualificato." if it else "Prefer official least-privilege tokens. If MFA is required, the job waits for an authorized operator; use the official browser with PKCE or device flow where supported. OTP, push approvals, passkeys and hardware keys follow provider requirements. No bypass or secrets in logs. Scheduled jobs wait or expire without reporting success. Resume is bound to the job, account and expiry with renewed authorization. Not yet qualified.")])


def build_server(path, lang, metadata, catalog, workflows, general, usages, counts, screenshots, architecture, photos):
    it=lang=="it"
    title="Manuale operativo server" if it else "Server operations handbook"
    story=[]
    cover(story,title,f"Utenti e amministratori / {len(catalog)} schede operative" if it else f"Users and administrators / {len(catalog)} provider workflows",lang,metadata,counts)
    for section in general:
        story.append(para(section["title"][lang],"h1"))
        for b in section["blocks"]:
            block(story,b["title"][lang],b["text"][lang])
    # Separate visual pages avoid shrinking practical instructions.
    for j,key in enumerate(("roles","chain","identity","release")):
        d=next(x for x in architecture if x["id"]==key)
        story.extend([para(d["title"][lang],"h1"),AtlasDiagram(d["levels"]),Spacer(1,4*mm),para(d["text"][lang])])
        if j<2:photo_panel(story,photos[j],lang)
    add_screenshots(story,screenshots,lang)
    story.extend([para("Matrice dei ruoli" if it else "Role matrix","h1"),
                  para("* READY circoscritto; consultare la scheda. Non implica disponibilità in ogni GUI o coppia." if it else "* Scoped READY; see individual sheet. Does not imply all GUIs/pairs are supported.")])
    story.extend([ReadinessChart(counts,lang),para("Conteggi dal catalogo compilato, non misure di performance." if it else "Compiled catalog counts, not performance measurements.","small")])
    rows=[[p["id"],p["access_scope"]]+[STATE_LABELS[lang][p[f]] for f in FIELDS] for p in catalog]
    story.append(table(["ID","Scope","B-In","B-Out","R-In","R-Out"],rows,[35*mm,27*mm,27*mm,27*mm,27*mm,27*mm]))
    diagnostic_intro(story,lang)
    command_index={}
    for i,p in enumerate(catalog,1):
        pid=p["id"];w=workflows[pid];localized=w[lang]
        story.extend([para(f"Plugin {i:02d} / {pid}","h1"),
                      para(p["title"],"subtitle"),
                      para(("Modulo dinamico firmato candidato 0.1.0; pacchetto indipendente non ancora pubblicato." if it else "Signed dynamic module candidate 0.1.0; no independently published package yet.") if pid in {"mail-server","tape-library","postgresql","mysql","oracle"} else
                           ("Versione: adapter compilato, core " if it else "Version: compiled adapter, core ")+metadata["core"]+
                           ("; stesso build. Nessuna versione autonoma pubblicata." if it else "; matching build. No independent published version."),"small"),
                      para(SCOPE_LABELS[lang][p["access_scope"]]),
                      table(["B-In","B-Out","R-In","R-Out"],[[STATE_LABELS[lang][p[f]] for f in FIELDS]],[42.5*mm]*4,
                            [STAGE_COLORS[p[f]] for f in FIELDS]),Spacer(1,3*mm)])
        for k,it_name,en_name in [("source","Sorgente e prerequisiti","Source and prerequisites"),
                                ("backup","Come eseguire il backup","How to back up"),
                                ("retention","Gestione, retention e purge","Management, retention and purge"),
                                ("restore","Come eseguire il restore","How to restore")]:
            block(story,it_name if it else en_name,localized[k])
        block(story,"Gestione del plugin" if it else "Manage plugin",
              ("Modulo dinamico candidato: firma, policy, ruoli e versione approvati; nessun fallback statico. Qualificazione esatta, GUI e distribuzione ancora aperte." if it else
               "Dynamic module candidate: signed policy, approved roles and version, no static fallback. Exact qualification, GUI and distribution remain open.") if pid in {"mail-server","tape-library","postgresql","mysql","oracle"} else
              ("Adapter compilato: aggiornare con il core; abilitazione/disabilitazione tramite uso dei profili e grant, non disinstallazione del binario. Per moduli esterni vedere il capitolo Gestione e aggiornamento dei plugin (candidato, non operativo per questo adapter)." if it else
              "Compiled adapter: update with core; enable/disable use through profiles/grants, not binary removal. For external modules see Plugin management and updates (candidate, not operational for this adapter)."))
        story.append(para(("Comandi verificati (sintassi in appendice): " if it else "Verified CLI names (syntax in appendix): ")+
                          "; ".join(command_key(n) for n in w["commands"]),"small"))
        diagnostic_provider_note(story,lang)
        # Preserve the source's exact boundary; localization above explains operational implications.
        story.append(para(("Perimetro tecnico canonico del catalogo (EN): " if it else "Canonical catalog scope: ")+p["notes"],"small"))
        for n in w["commands"]:
            key=command_key(n)
            command_index.setdefault(key,[]).append(pid)
    expansion_chapters(story,lang,include_commands=True)
    story.extend([para("Appendice - sintassi CLI" if it else "Appendix - CLI syntax","h1"),
                  para("Sintassi estratta dal sorgente CLI di questo build. Sostituire tutti i segnaposto; non copiare comandi distruttivi senza verifica della destinazione. I profili JSON devono seguire lo schema del relativo adapter. Le operazioni Preview richiedono laboratorio isolato." if it else
                       "Syntax from this build's CLI source. Replace all placeholders; never copy destructive commands without target verification. JSON profiles must follow the relevant adapter schema. Preview operations require isolated lab.")])
    for key,pids in sorted(command_index.items()):
        story.extend([para(", ".join(pids)+" / "+key,"h2"),para(usages[key],"code")])
    future_roadmap(story,lang)
    Manual(path,"Server guide",metadata["sha"][:12]+"  |  "+lang.upper(),lang).multiBuild(story)


def build_architecture(path,lang,metadata,architecture,counts,screenshots,photos,catalog):
    it=lang=="it";title="Architettura di Multi Backup" if it else "Multi Backup architecture"
    story=[]
    cover(story,title,("Atlante tecnico / "+str(len(architecture))+" diagrammi ricostruiti") if it else
          ("Technical atlas / "+str(len(architecture))+" reconstructed diagrams"),lang,metadata,counts)
    for i,s in enumerate(architecture,1):
        story.extend([para(f"{i:02d} / {s['title'][lang]}","h1"),
                      para(("Qualificazione: " if it else "Qualification: ")+s["status"],"small"),
                      AtlasDiagram(s["levels"]),Spacer(1,5*mm),
                      para(s["text"][lang]),
                      para("Schema logico: frecce di dipendenza/ordine, non cablaggio o topologia fisica." if it else
                           "Logical diagram: arrows indicate dependency/order, not physical wiring or topology.","small")])
    story.extend([para("Qualificazione dei ruoli" if it else "Role qualification","h1"),
                  ReadinessChart(counts,lang),para("Conteggi effettivi del catalogo, non benchmark." if it else "Actual catalog counts, not benchmarks.","small")])
    expansion_rows,_,_=expansion_data()
    exp_counts=Counter(v for p in expansion_rows for v in p["role_status"].values())
    story.extend([para("Qualificazione dell'espansione" if it else "Expansion qualification","h1"),
                  para("90 provider approvati: 37 nel catalogo compilato e 53 nell'espansione. Le qualificazioni restano distinte." if it else "90 approved providers: 37 compiled and 53 expansion. Qualification remains separate."),
                  AtlasDiagram([["53 expansion providers"],["Planned","Candidate","Lab / field verified"],["Native + hardened server evidence","Scoped READY*"],["Production grants + GUI + release gate"]]),
                  table(["State","Roles"],[[EXP_LABELS[lang][k],v] for k,v in sorted(exp_counts.items())],[115*mm,55*mm])])
    for photo in photos:photo_panel(story,photo,lang)
    # Architecture UI references use the exact same source captures as the handbook.
    add_screenshots(story,screenshots,lang,("web-cluster-fixture.png","desktop-plugins.png","desktop-vault.png"))
    future_roadmap(story,lang,catalog)
    Manual(path,"Architecture",metadata["sha"][:12]+"  |  "+lang.upper(),lang).multiBuild(story)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog",type=Path,required=True,help="JSON from this build's plugins list --json")
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("--sha",required=True)
    parser.add_argument("--run-id",default="local")
    parser.add_argument("--validate-only",action="store_true")
    parser.add_argument("--screenshots",type=Path,help="Exact-source CI capture directory with SOURCE_SHA")
    args=parser.parse_args()
    if not re.fullmatch(r"[0-9a-f]{40}",args.sha):
        raise SystemExit("Full source SHA required")
    core=tomllib.loads((ROOT/"rust/Cargo.toml").read_text())["package"]["version"]
    catalog=json.loads(args.catalog.read_text())
    workflows=load("provider-workflows.json");architecture=load("architecture.json");general=load("general-guide.json")
    usages=cli_usages()
    verify_inputs(catalog,workflows,architecture,general,usages)
    counts=Counter(p[f] for p in catalog for f in FIELDS)
    expansion_rows,_,_=expansion_data()
    from document_build_identity import identity
    build_info=identity(args.sha)
    metadata={"schema":1,"sha":args.sha,"core":core,"run_id":args.run_id,"build_identity":build_info,
              "providers":len(catalog),"expansion_providers":len(expansion_rows),
              "planned_post_rc_providers":70,"planned_post_rc_roles":154,"planned_catalogue_total":160,
              "post_rc_roadmap_sha256":hashlib.sha256((ROOT/"docs/POST_RC_EXPANSION_ROADMAP.json").read_bytes()).hexdigest(),
              "expansion_role_counts":dict(Counter(v for p in expansion_rows for v in p["role_status"].values())),
              "expansion_backlog_sha256":hashlib.sha256((ROOT/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_bytes()).hexdigest(),"ready_providers":sum(any(p[f]=="ready" for f in FIELDS) for p in catalog),
              "role_counts":dict(counts),"diagrams":len(architecture),
              "inputs":{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(DATA.glob("*.json"))},
              "catalog_sha256":hashlib.sha256(args.catalog.read_bytes()).hexdigest(),
              "qualification":"scoped candidate; source-bound documentation, not release authorization"}
    if args.screenshots is not None:
        stamp=args.screenshots/"SOURCE_SHA"
        if not stamp.is_file() or stamp.read_text().strip()!=args.sha:
            raise SystemExit("Screenshots must belong to this exact source")
        metadata["screenshots_sha256"]={name:hashlib.sha256((args.screenshots/name).read_bytes()).hexdigest()
                                        for name in sorted(SCREENSHOTS)}
    print("Validated catalog and operational workflows",json.dumps(metadata,sort_keys=True))
    if args.validate_only:
        return
    register_fonts()
    args.out.mkdir(parents=True,exist_ok=True)
    if args.screenshots is None:
        raise SystemExit("Exact-source screenshots required for publication")
    metadata["approved_cover_ref"]=APPROVED_REF
    metadata["approved_covers"]={}
    metadata["visuals"]={}
    from manual_content import CHAPTERS
    from manual_vault_content import chapters as vault_chapters
    with tempfile.TemporaryDirectory(prefix="mb-approved-artwork-") as temp:
        bundle_path=Path(temp)/"approved-covers.zip"
        bundle_path.write_bytes(subprocess.check_output(["git","show",APPROVED_REF+":"+APPROVED_ZIP],cwd=ROOT))
        subprocess.run([os.sys.executable,str(ROOT/"scripts/build-current-manual-r218.py"),
            "--screenshots",str(args.screenshots.resolve()),"--out",str(args.out.resolve()),
            "--catalog",str(args.catalog.resolve()),"--covers",str(bundle_path),
            "--reserve-approved-cover"],check=True,cwd=ROOT,
            env={**os.environ,"MB_DOC_SOURCE_SHA":args.sha,"MB_DOC_RUN_ID":args.run_id})
        for lang in ("it","en"):
            suffix=lang.upper()
            approved,photos,source_hash,bundle_hash=approved_media(Path(temp),lang)
            server=args.out/("Multi-Backup-Server-Operations-"+suffix+".pdf")
            atlas=args.out/("Multi-Backup-Architecture-"+suffix+".pdf")
            build_server(server,lang,metadata,catalog,workflows,general,usages,counts,args.screenshots,architecture,photos)
            build_architecture(atlas,lang,metadata,architecture,counts,args.screenshots,photos,catalog)
            legacy=args.out/COVER_NAMES[lang]
            visuals=Counter(ch[-1][0] for ch in [*CHAPTERS[suffix],*vault_chapters(suffix)] if ch[-1])
            if visuals["screen"]<6 or visuals["photo"]<2 or visuals["diagram"]+visuals["vault_vector"]<4:
                raise ValueError("Insufficient illustrated user guide content")
            for path,screen_count,diagram_count,photo_count in ((server,12,4,2),(atlas,3,len(architecture),2),(legacy,visuals["screen"],visuals["diagram"]+visuals["vault_vector"],visuals["photo"])):
                rendered,stamped=apply_approved_cover(path,approved,build_info,lang)
                with fitz.open(path) as doc:
                    if sum(bool(page.get_images(full=True)) for page in doc)<screen_count+photo_count+1:
                        # Architecture has two inserts on one page, so count image occurrences.
                        if sum(len(page.get_images(full=True)) for page in doc)<screen_count+photo_count+1:
                            raise ValueError("Missing illustrations or screenshots")
                    metadata["visuals"][path.name]={"pages":len(doc),"screenshots":screen_count,
                        "diagrams":diagram_count,"photographic_inserts":photo_count,"readiness_charts":1}
                metadata["approved_covers"][path.name]={"reference_pdf_sha256":source_hash,
                    "bundle_sha256":bundle_hash,"render_sha256":rendered,"stamped_render_sha256":stamped}

    metadata["pdf_sha256"]={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(args.out.glob("*.pdf"))}
    (args.out/"DOCUMENTATION-MANIFEST.json").write_text(json.dumps(metadata,indent=2)+"\n")
    print("Built six source-bound PDFs")


if __name__=="__main__":
    main()
