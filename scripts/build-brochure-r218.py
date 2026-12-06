#!/usr/bin/env python3
"""A4 brochure with approved artwork, actual UI and exact-source final role matrix."""
from __future__ import annotations

import argparse
import io
from html import escape
from pathlib import Path
from zipfile import ZipFile
import hashlib
import json
import re

import fitz
from PIL import Image
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas
from reportlab.platypus import Paragraph

W, H = A4
NAVY = colors.HexColor("#101D39")
DARK = colors.HexColor("#172C4E")
TEAL = colors.HexColor("#087F83")
MINT = colors.HexColor("#70E7D4")
BLUE = colors.HexColor("#245DA5")
INK = colors.HexColor("#20344C")
GRAY = colors.HexColor("#4D6479")
PALE = colors.HexColor("#EAF3F6")
WHITE = colors.white
FONT = Path("/usr/share/fonts/truetype/dejavu")
if FONT.is_dir():
    pdfmetrics.registerFont(TTFont("BrochureRegular", str(FONT/"DejaVuSans.ttf")))
    pdfmetrics.registerFont(TTFont("BrochureBold", str(FONT/"DejaVuSans-Bold.ttf")))
    REG, BOLD = "BrochureRegular", "BrochureBold"
else:
    REG, BOLD = "Helvetica", "Helvetica-Bold"

TEXT = {
    "IT": {
        "headline": ["Proteggi oggi.", "Riparti domani."],
        "tag": "Backup cifrati e ripristino verificato, dal computer al datacenter.",
        "free": "LIBERO • GRATUITO • OPEN SOURCE",
        "intro": "Multi Backup riunisce backup, archiviazione e recupero dei dati in una piattaforma per utenti, team IT e infrastrutture. Scegli le sorgenti e le destinazioni, conserva copie indipendenti e verifica che siano davvero recuperabili.",
        "features": [
            ("01", "Salva con intelligenza", "Backup completi e incrementali, deduplicazione, compressione e archivi ZIP64 portabili."),
            ("02", "Proteggi le copie", "Cifratura age, verifica d'integrità, chiavi protette e vault S3 WORM nei profili compatibili."),
            ("03", "Recupera ciò che serve", "Ripristino completo o selettivo su nuove destinazioni e riconciliazione degli store locali dopo un guasto."),
            ("04", "Gestisci da ovunque", "Console HTTPS, agenti, audit, monitoraggio, orchestrazione e limiti di carico nei flussi supportati."),
        ],
        "caption": "Interfaccia desktop effettiva, profilo dimostrativo. Immagine hero: illustrazione sintetica.",
        "page2": "Un ecosistema. Molte possibilità.",
        "sub": "Connetti i tuoi ambienti, organizza le copie e prova il ripristino.",
        "flow": ["Sorgenti", "Multi Backup", "Store cifrato", "Ripristino"],
        "flow_note": "Acquisizione → compressione e cifratura → verifica → recupero su nuova destinazione.",
        "platform_title": "Dove puoi utilizzarlo",
        "platforms": [
            ("Desktop", "Windows x64, macOS Apple Silicon / Intel, Linux"),
            ("Server", "Linux, Docker / Podman, Kubernetes, Proxmox LXC Debian 12/13; OpenShift / OKD in anteprima"),
            ("Accesso remoto", "Browser responsive, client iOS / iPadOS e Android in anteprima"),
        ],
        "connect_title": "Un catalogo per infrastrutture reali",
        "connect": [
            ("File e NAS", "POSIX, NFS, SMB, SSHFS, CephFS, Lustre, GlusterFS, GPFS"),
            ("Cloud e repository", "S3, Ceph RGW, MinIO, RustFS, GitHub, Dropbox e Cloud Drive"),
            ("Database e VM", "PostgreSQL, MySQL / MariaDB, Oracle; PVE / PBS, VMware, oVirt, RBD, iSCSI"),
            ("Supporti specializzati", "Tape Library (LTFS, multivolume manuale), Dovecot / Cyrus, manifest Kubernetes / KubeVirt"),
        ],
        "scope": "I ruoli di backup e ripristino variano per connettore. Alcuni profili sono in anteprima; consulta la matrice del manuale. I client mobili sono remoti, non eseguono backup del dispositivo.",
        "cta": "Scopri Multi Backup",
        "cta_sub": "Documentazione, codice e distribuzioni del progetto",
        "web_caption": "Console web responsive, dati dimostrativi.",
        "photo_caption": "Illustrazione fotografica sintetica"
    },
    "EN": {
        "headline": ["Protect today.", "Recover tomorrow."],
        "tag": "Encrypted backups and verified recovery, from laptop to data centre.",
        "free": "FREE • OPEN SOURCE • YOUR DATA",
        "intro": "Multi Backup brings backup, archiving and data recovery together for individuals, IT teams and infrastructure. Choose sources and destinations, retain independent copies and verify that your data can actually be recovered.",
        "features": [
            ("01", "Back up intelligently", "Full and incremental backups, deduplication, compression and portable ZIP64 archives."),
            ("02", "Protect your copies", "Age encryption, integrity checks, protected keys and S3 WORM vaults with compatible profiles."),
            ("03", "Recover what matters", "Full or selective recovery to new destinations and local store reconciliation after failure."),
            ("04", "Manage from anywhere", "HTTPS console, agents, audit, monitoring, orchestration and load controls on supported flows."),
        ],
        "caption": "Actual desktop interface, demonstration profile. Hero: synthetic illustration.",
        "page2": "One ecosystem. Many possibilities.",
        "sub": "Connect your environments, organize copies and test recovery.",
        "flow": ["Sources", "Multi Backup", "Encrypted store", "Recovery"],
        "flow_note": "Capture → compression and encryption → verification → recovery to a new target.",
        "platform_title": "Where you can use it",
        "platforms": [
            ("Desktop", "Windows x64, macOS Apple Silicon / Intel, Linux"),
            ("Server", "Linux, Docker / Podman, Kubernetes, Proxmox LXC Debian 12/13; OpenShift / OKD preview"),
            ("Remote access", "Responsive browser, iOS / iPadOS and Android clients in preview"),
        ],
        "connect_title": "A catalogue for real infrastructure",
        "connect": [
            ("Files and NAS", "POSIX, NFS, SMB, SSHFS, CephFS, Lustre, GlusterFS, GPFS"),
            ("Cloud and repositories", "S3, Ceph RGW, MinIO, RustFS, GitHub, Dropbox and Cloud Drive"),
            ("Databases and VMs", "PostgreSQL, MySQL / MariaDB, Oracle; PVE / PBS, VMware, oVirt, RBD, iSCSI"),
            ("Specialized media", "Tape Library (LTFS, manual spanning), Dovecot / Cyrus, Kubernetes / KubeVirt manifests"),
        ],
        "scope": "Backup and restore roles vary by connector. Some profiles are previews; see the handbook matrix. Mobile clients access the server, not local device backups.",
        "cta": "Discover Multi Backup",
        "cta_sub": "Project documentation, source and distributions",
        "web_caption": "Responsive web console, demonstration data.",
        "photo_caption": "Synthetic photographic illustration"
    }
}


def para(c, text, x, top, width, size=10, leading=14, color=INK, bold=False, max_h=None):
    """Fixed editorial regions; overflow is a build error, not silent clipping."""
    p = Paragraph(escape(text), ParagraphStyle("block", fontName=BOLD if bold else REG,
                  fontSize=size, leading=leading, textColor=color))
    _, h = p.wrap(width*mm, H)
    if max_h is not None and h > max_h*mm+0.1:
        raise RuntimeError(f"Brochure text overflow: {text[:70]}")
    if top*mm-h < 0:
        raise RuntimeError("Text outside page")
    p.drawOn(c,x*mm,top*mm-h)
    return top-h/mm


def rect(c,x,y,w,h,color,r=0):
    c.setFillColor(color)
    if r:
        c.roundRect(x*mm,y*mm,w*mm,h*mm,r*mm,fill=1,stroke=0)
    else:
        c.rect(x*mm,y*mm,w*mm,h*mm,fill=1,stroke=0)


def fit(c,path,x,y,w,h):
    with Image.open(path) as im:
        iw,ih=im.size
        scale=min(w*mm/iw,h*mm/ih)
        c.drawImage(ImageReader(im.convert("RGB")), x*mm+(w*mm-iw*scale)/2,
                    y*mm+(h*mm-ih*scale)/2,iw*scale,ih*scale)


def artwork(archive,lang,secondary=False):
    name=({"IT":"Multi-Backup-Manuale-Utente-IT.pdf","EN":"Multi-Backup-User-Manual-EN.pdf"}[lang]
          if secondary else f"Multi-Backup-Brochure-{lang}.pdf")
    with ZipFile(archive) as z:
        hashes=dict((n,d) for d,n in (line.split("  ",1) for line in
                    z.read("SHA256SUMS").decode("ascii").splitlines()))
        raw=z.read(name)
        if hashlib.sha256(raw).hexdigest()!=hashes.get(name):
            raise RuntimeError("Approved artwork checksum mismatch")
        with fitz.open(stream=raw,filetype="pdf") as doc:
            ref=max(doc[0].get_images(full=True),key=lambda q:q[2]*q[3])[0]
            raw=doc.extract_image(ref)["image"]
    with Image.open(io.BytesIO(raw)) as im:
        im=im.convert("RGB")
        w,h=im.size
        ratio=77/51 if secondary else 210/82
        ch=min(h,int(w/ratio))
        cw=min(w,int(ch*ratio))
        left=(w-cw)//2
        top=max(0,min(h-ch,int(h*.55-ch/2)))
        return ImageReader(im.crop((left,top,left+cw,top+ch)))


def header(c,t):
    rect(c,0,0,210,297,NAVY)
    c.drawImage(t,0,133*mm,210*mm,82*mm)
    rect(c,0,215,210,82,NAVY)
    rect(c,0,212,210,3,TEAL)


def first(c,d,art,screens):
    header(c,art)
    para(c,"MULTI BACKUP",14,285,182,12,15,MINT,True,7)
    for i,line in enumerate(d["headline"]):
        para(c,line,14,271-i*17,182,34,40,WHITE,True,16)
    para(c,d["tag"],14,234,178,11.5,15,WHITE,False,14)
    # Authentic application screenshot layered as a product window, not a mock UI.
    rect(c,99,137,103,63,NAVY,3)
    rect(c,101,139,99,59,WHITE,2)
    fit(c,screens/"desktop-dashboard.png",103,141,95,55)
    rect(c,0,0,210,133,WHITE)
    para(c,d["intro"],14,126,182,10.3,14,INK,False,22)
    for i,(num,title,body) in enumerate(d["features"]):
        x=14+(i%2)*94
        top=99-(i//2)*37
        rect(c,x,top-33,88,33,PALE,2.4)
        para(c,num,x+4,top-3,13,12,14,TEAL,True,6)
        para(c,title,x+18,top-3,66,10.8,13,INK,True,10)
        para(c,body,x+4,top-15,80,8.7,11.2,GRAY,False,16)
    para(c,d["caption"],14,24,182,7,9,GRAY,False,7)
    rect(c,0,0,210,14,NAVY)
    para(c,d["free"],14,13.3,182,8.2,9.5,MINT,True,4.7)
    c.showPage()


def second(c,d,screens,photo):
    # A second prominent photographic panel, not stock art or a fake UI.
    rect(c,0,246,210,51,NAVY)
    c.drawImage(photo,133*mm,246*mm,77*mm,51*mm)
    rect(c,131.5,246,1.5,51,TEAL)
    para(c,"MULTI BACKUP",14,285,112,10,12,MINT,True,6)
    para(c,d["page2"],14,274,112,21,24,WHITE,True,19)
    para(c,d["sub"],14,254,112,9,11,WHITE,False,8)
    rect(c,133,246,77,5,NAVY)
    para(c,d["photo_caption"],135,250,73,6.6,8,WHITE,False,4)
    # Compact original process illustration.
    for i,label in enumerate(d["flow"]):
        x=14+i*47
        rect(c,x,227,41,12,[BLUE,TEAL,DARK,TEAL][i],2)
        para(c,label,x+3,235.9,35,8.1,10,WHITE,True,9)
        if i<3:
            c.setStrokeColor(TEAL);c.setLineWidth(1.3)
            c.line((x+42)*mm,233*mm,(x+46)*mm,233*mm)
            c.line((x+46)*mm,233*mm,(x+44)*mm,235*mm)
            c.line((x+46)*mm,233*mm,(x+44)*mm,231*mm)
    para(c,d["flow_note"],14,224,182,8.1,10,GRAY,False,8)
    para(c,d["platform_title"],14,210,117,13.2,16,TEAL,True,8)
    y=200
    for i,(title,body) in enumerate(d["platforms"]):
        rect(c,14,y-15,113,15,PALE if i%2==0 else WHITE,1.3)
        para(c,title,17,y-2,28,8.5,10,INK,True,12)
        para(c,body,47,y-2,77,8,10,INK,False,13)
        y-=16
    rect(c,132,153,64,48,NAVY,2.8)
    fit(c,screens/"web-cloud-drives-fixture.png",134,155,60,44)
    para(c,d["web_caption"],132,150,64,7,9,GRAY,False,8)
    para(c,d["connect_title"],14,139,182,13.2,16,TEAL,True,8)
    for i,(title,body) in enumerate(d["connect"]):
        x=14+(i%2)*94
        y=128-(i//2)*28
        rect(c,x,y-25,88,25,PALE,2)
        para(c,title,x+4,y-3,80,10,12,INK,True,9)
        para(c,body,x+4,y-12,80,8.4,11,GRAY,False,12)
    para(c,d["scope"],14,69,182,8,10.5,GRAY,False,19)
    rect(c,0,0,210,44,NAVY)
    para(c,d["cta"],14,36,182,19,23,WHITE,True,12)
    para(c,d["cta_sub"],14,23,182,9,12,MINT,False,7)
    para(c,"github.com/desalvo/multi-backup  |  EUPL-1.2",14,11,182,9,12,WHITE,True,6)
    c.linkURL("https://github.com/desalvo/multi-backup",(14*mm,3*mm,196*mm,13*mm),relative=0)
    c.showPage()


ROLE_FIELDS=("backup_input","backup_output","restore_input","restore_output")
EXP_ROLES=("b-in","b-out","r-in","r-out")
ROLE_CODES={"ready":"R","ready_scoped":"R*","preview":"PV","experimental":"EX","lab_verified":"L","field_verified":"F",
            "candidate":"C","planned":"PL","unsupported":"—"}
ROLE_COLORS={"R":"#DCEFE1","R*":"#DCEFE1","PV":"#FFF0C7","EX":"#E7E1FB","L":"#DCE9F8","F":"#DCE9F8",
             "C":"#FFE3BD","PL":"#F2E0D7","—":"#E7EBEF"}

def matrix_rows(catalog,backlog):
    rows=[(p["id"],[ROLE_CODES[p[f]] for f in ROLE_FIELDS],"runtime") for p in catalog]
    rows.extend((p["id"],[ROLE_CODES[p["role_status"].get(r,"unsupported")] for r in EXP_ROLES],"expansion")
                for p in sorted(backlog["proposals"],key=lambda p:(p["tranche"],p["id"])))
    if len(catalog)!=37 or len(rows)!=90 or len({p[0] for p in rows})!=90:
        raise ValueError("Incomplete or duplicate provider catalogue")
    if sum(s!="—" for _,states,_ in rows for s in states)!=284:
        raise ValueError("Incomplete applicable role matrix")
    return rows

def matrix_page(c,lang,rows,source_sha):
    it=lang=="IT"
    rect(c,0,262,210,35,NAVY)
    para(c,"MULTI BACKUP",10,289,190,9,12,MINT,True,6)
    para(c,"Catalogo plugin e ruoli" if it else "Plugin and role catalogue",10,280,190,18,22,WHITE,True,10)
    para(c,"90 correnti + 70 pianificati (pagine seguenti)" if it else
         "90 current + 70 planned (next pages)",10,270,190,8,10,WHITE,False,4)
    para(c,"B-In (Backup Input) / B-Out (Backup Output) / R-In (Restore Input) / R-Out (Restore Output)",10,265,190,6.6,8,WHITE,False,3)
    # 45 rows per column; keep exact canonical IDs, with explicit provenance.
    for side in range(2):
        x=10+side*97
        y=255
        rect(c,x,y-5,93,5,DARK,1)
        para(c,"Plugin / ID",x+1,y-0.8,49,6.6,8,WHITE,True,4)
        for i,label in enumerate(("B-In","B-Out","R-In","R-Out")):
            para(c,label,x+50+i*10.4,y-0.8,10.3,6.1,7.2,WHITE,True,4)
        for i,(name,states,origin) in enumerate(rows[side*45:(side+1)*45]):
            top=y-5-i*4.65
            rect(c,x,top-4.55,93,4.55,PALE if i%2==0 else WHITE)
            # Width check keeps even long canonical names on one line.
            size=7.1
            shown=("* " if origin=="expansion" else "")+name
            while pdfmetrics.stringWidth(shown,REG,size)>48*mm and size>5.5:size-=0.2
            if pdfmetrics.stringWidth(shown,REG,size)>48*mm:raise ValueError("Plugin name overflow: "+name)
            c.setFillColor(INK);c.setFont(REG,size);c.drawString((x+1)*mm,(top-3.1)*mm,shown)
            for j,state in enumerate(states):
                sx=x+50+j*10.4
                rect(c,sx,top-4.25,10,3.8,colors.HexColor(ROLE_COLORS[state]),0.5)
                c.setFont(BOLD,6.6);c.setFillColor(INK)
                c.drawCentredString((sx+5)*mm,(top-3.0)*mm,state)
    para(c,"R = READY circoscritto; R* = READY task firmato Linux x86_64; PV = anteprima; EX = sperimentale; L/F = test lab/field; C = candidato; PL = previsto; — = N/A." if it else
         "R = scoped READY; R* = signed Linux x86_64 task READY; PV = preview; EX = experimental; L/F = lab/field test; C = candidate; PL = planned; — = N/A.",
         10,35,190,6.9,8.5,INK,False,9)
    para(c,"* Espansione: non ancora catalogo runtime firmato. R* non certifica la RC; PL non disponibile. Lab PASS non equivale a READY. B-In/B-Out: ingresso/uscita backup; R-In/R-Out: ingresso/uscita ripristino." if it else
         "* Expansion: not yet a signed runtime catalogue. R* is not RC certification; PL unavailable. Lab PASS is not READY. B-In/B-Out: backup input/output; R-In/R-Out: restore input/output.",
         10,24,190,6.9,8.5,GRAY,False,10)
    rect(c,0,0,210,9,NAVY)
    para(c,"Source: "+source_sha[:12]+"  |  github.com/desalvo/multi-backup  |  EUPL-1.2",10,7,190,6.7,8,WHITE,False,4)
    c.showPage()


def future_page(c,lang,source_sha):
    from post_rc_roadmap import load_roadmap
    plan=load_roadmap();it=lang=="IT"
    rect(c,0,254,210,43,NAVY)
    para(c,"MULTI BACKUP",10,289,190,9,12,MINT,True,6)
    para(c,"Roadmap: 160 plugin" if it else "Roadmap: 160 plugins",10,280,190,20,24,WHITE,True,10)
    para(c,"90 correnti + 70 PIANIFICATI dopo la RC" if it else "90 current + 70 PLANNED after RC",10,268,190,10,12,WHITE,True,6)
    para(c,"Non disponibili né qualificati; versioni indicative." if it else "Not available or qualified; target versions only.",10,261,190,8,10,MINT,False,5)
    for side,tranche in enumerate(plan["tranches"][:3]):
        x=10+side*64
        rect(c,x,242,62,7,DARK,1)
        para(c,tranche["target_release"]+" / "+("PIANIFICATI" if it else "PLANNED"),x+2,247,58,8,10,WHITE,True,5)
        for i,p in enumerate(p for p in plan["proposals"] if p["tranche"]==tranche["tranche"]):
            top=241-i*11.4
            rect(c,x,top-11,62,11,PALE if i%2==0 else WHITE)
            para(c,p["title"],x+1,top-0.8,60,8,9.3,INK,True,7)
            shown=p["id"]
            c.setFillColor(GRAY);c.setFont(REG,6.5)
            if pdfmetrics.stringWidth(shown,REG,6.5)>59*mm:raise ValueError("Future ID overflow: "+shown)
            c.drawString((x+1)*mm,(top-9.6)*mm,shown)
    para(c,"10 altre capacità trasversali" if it else "10 other shared capabilities",10,66,190,11,13,TEAL,True,7)
    for i,p in enumerate(plan["shared_capabilities"][:10]):
        x=10+(i%2)*97;top=57-(i//2)*7.5
        para(c,p["title"]+" — "+p["release"],x,top,94,8,10,INK,False,6)
    para(c,"Solo roadmap: nessun nuovo plugin disponibile nella RC." if it else "Roadmap only: no new plugin available in the RC.",10,15,190,7.5,9,GRAY,False,5)
    rect(c,0,0,210,9,NAVY)
    para(c,"Source: "+source_sha[:12]+"  |  github.com/desalvo/multi-backup",10,7,190,6.7,8,WHITE,False,4)
    c.showPage()


def identity_page(c,lang,source_sha):
    from post_rc_roadmap import load_roadmap
    plan=load_roadmap();it=lang=="IT"
    rect(c,0,254,210,43,NAVY)
    para(c,"MULTI BACKUP",10,289,190,9,12,MINT,True,6)
    para(c,"Identità e autenticazione" if it else "Identity and authentication",10,280,190,20,24,WHITE,True,10)
    para(c,"0.5.0 — 25 plugin PIANIFICATI" if it else "0.5.0 — 25 PLANNED plugins",10,268,190,10,12,WHITE,True,6)
    para(c,"Solo export e recupero supportati." if it else "Supported export and recovery only.",10,261,190,8,10,MINT,False,5)
    items=[p for p in plan["proposals"] if p["tranche"]==7]
    for side in range(2):
        x=10+side*97
        for i,p in enumerate(items[side*13:(side+1)*13]):
            top=249-i*11.4
            rect(c,x,top-11,93,11,PALE if i%2==0 else WHITE)
            para(c,p["title"],x+2,top-1,89,9,11,INK,True,7)
            c.setFillColor(GRAY);c.setFont(REG,7)
            c.drawString((x+2)*mm,(top-9.5)*mm,p["id"])
    rect(c,10,16,190,76,PALE,2)
    para(c,"Interactive MFA / OAuth broker",14,86,182,12,14,TEAL,True,7)
    para(c,"Requisito comune pianificato: token ufficiali quando disponibili, login e MFA interattivi in alternativa. Il job attende l'operatore, riparte dopo nuova autorizzazione, oppure scade senza dichiarare successo." if it else "Planned shared requirement: official tokens where available, interactive login and MFA otherwise. A job waits for its operator, resumes after renewed authorization, or expires without reporting success.",14,75,182,10,13,INK,False,28)
    para(c,"Non tutti gli autenticatori permettono export portabili. Nessun bypass MFA, estrazione di chiavi non esportabili o segreto nei log. Nessun nuovo plugin disponibile nella RC." if it else "Not all authenticators allow portable exports. No MFA bypass, non-exportable key extraction or secrets in logs. No new plugin available in the RC.",14,42,182,8.5,11,GRAY,False,22)
    rect(c,0,0,210,9,NAVY)
    para(c,"Source: "+source_sha[:12]+"  |  github.com/desalvo/multi-backup",10,7,190,6.7,8,WHITE,False,4)
    c.showPage()


def build(lang,out,screens,covers,catalog=None,backlog=None,source_sha=None,build_manifest=None):
    from document_build_identity import identity,stamp_file,verify
    if build_manifest is not None:
        m=json.loads(build_manifest.read_text())
        info=m["build_identity"]
        if m["sha"]!=source_sha or info!=identity(source_sha,info["document_date_utc"]):
            raise ValueError("Brochure and manual build identities differ")
    else:
        info=identity(source_sha)
    name=out/f"Multi-Backup-Brochure-{lang}.pdf"
    c=canvas.Canvas(str(name),pagesize=A4,pageCompression=1)
    c.setTitle("Multi Backup")
    c.setAuthor("Multi Backup Project")
    first(c,TEXT[lang],artwork(covers,lang),screens)
    second(c,TEXT[lang],screens,artwork(covers,lang,secondary=True))
    if catalog is not None:
        if not source_sha or not re.fullmatch(r"[a-f0-9]{40}",source_sha) or (screens/"SOURCE_SHA").read_text().strip()!=source_sha:
            raise ValueError("Exact source SHA and screenshot stamp required")
        rows=matrix_rows(catalog,backlog)
        matrix_page(c,lang,rows,source_sha)
        future_page(c,lang,source_sha)
        identity_page(c,lang,source_sha)
    c.save()
    stamp_file(name,info,lang)
    with fitz.open(name) as doc:
        verify(doc[0],info,lang)
        assert len(doc)==(5 if catalog is not None else 2) and all(len(doc[i].get_images())>=2 for i in (0,1))
        if catalog is not None:
            from post_rc_roadmap import load_roadmap
            future=" ".join(" ".join(doc[i].get_text().split()) for i in (-2,-1))
            plan=load_roadmap()
            for p in plan["proposals"]:
                assert re.search(r"(?<![\w-])"+re.escape(p["id"])+r"(?![\w-])",future),p["id"]
            assert all(p["title"] in future for p in plan["shared_capabilities"])
            assert "160" in future and ("PIANIFICATI" in future or "PLANNED" in future)
            page=doc[-3]
            def cell_text(x,top,width,height):
                box=fitz.Rect(x*mm,H-top*mm,(x+width)*mm,H-(top-height)*mm)
                return " ".join(page.get_textbox(box).split())
            for side in range(2):
                x=10+side*97
                for j,label in enumerate(("B-In","B-Out","R-In","R-Out")):
                    assert cell_text(x+50+j*10.4,255,10.4,5)==label,(side,label)
                for i,(provider,states,origin) in enumerate(rows[side*45:(side+1)*45]):
                    top=250-i*4.65
                    shown=("* " if origin=="expansion" else "")+provider
                    assert cell_text(x,top,50,4.65)==shown,(provider,"ID rendering")
                    for j,state in enumerate(states):
                        assert cell_text(x+50+j*10.4,top,10.4,4.65)==state,(provider,j,state)
        for page in doc:
            assert all(b[0]>=0 and b[1]>=0 and b[2]<=page.rect.width+1 and b[3]<=page.rect.height+1
                       for b in page.get_text("blocks"))


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("--screenshots",type=Path,required=True)
    parser.add_argument("--covers",type=Path,default=Path("docs/assets/approved-photographic-covers.zip"))
    parser.add_argument("--catalog",type=Path)
    parser.add_argument("--expansion",type=Path,default=Path("docs/PROVIDER_EXPANSION_BACKLOG.json"))
    parser.add_argument("--sha")
    parser.add_argument("--build-manifest",type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    catalog=json.loads(args.catalog.read_text()) if args.catalog else None
    backlog=json.loads(args.expansion.read_text()) if args.catalog else None
    for lang in ("IT","EN"):
        build(lang,args.out,args.screenshots,args.covers,catalog,backlog,args.sha,args.build_manifest)
