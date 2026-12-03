"""Original vector diagrams for the public handbook; no network or private data."""
from reportlab.lib import colors
from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import Paragraph
from xml.sax.saxutils import escape

BLUE=colors.HexColor("#1766B1")
TEAL=colors.HexColor("#007C83")
NAVY=colors.HexColor("#14274B")
GRAY=colors.HexColor("#53647A")
PALE=colors.HexColor("#EAF3F8")
GOLD=colors.HexColor("#C07822")
RED=colors.HexColor("#B93D49")
WHITE=colors.white

def draw(c, kind, lang, x, y, w, font, bold):
    it=lang=="IT"
    def tr(a,b): return a if it else b
    h=132
    if y-h<70: raise RuntimeError("Vault diagram overflow")
    c.setFillColor(PALE)
    c.roundRect(x,y-h,w,h,7,fill=1,stroke=0)
    def label(s,xx,yy,ww,hh,fg=NAVY,size=8.5,strong=False):
        q=Paragraph(escape(s),ParagraphStyle("vault_vector",fontName=bold if strong else font,
             fontSize=size,leading=size*1.25,alignment=1,textColor=fg))
        _,height=q.wrap(ww-6,hh)
        if height>hh-2: raise RuntimeError("Vault diagram label overflow: "+s)
        q.drawOn(c,xx+3,yy+(hh-height)/2)
    def box(s,xx,yy,ww,hh,col=BLUE,fg=WHITE):
        c.setFillColor(col);c.roundRect(xx,yy,ww,hh,4,fill=1,stroke=0)
        label(s,xx,yy,ww,hh,fg,strong=True)
    def arrow(x1,y1,x2,y2):
        c.setStrokeColor(GRAY);c.setLineWidth(1.2);c.line(x1,y1,x2,y2)
        if x1==x2:
            c.line(x2,y2,x2-3,y2+4);c.line(x2,y2,x2+3,y2+4)
        else:
            c.line(x2,y2,x2-4,y2+3);c.line(x2,y2,x2-4,y2-3)
    def slots(n,k,xx,yy,ww,lost=()):
        gap=3;d=(ww-(n-1)*gap)/n
        for i in range(n):
            col=GRAY if i in lost else BLUE if i<k else TEAL
            box("X" if i in lost else ("D"+str(i+1) if i<k else "P"+str(i-k+1)),xx+i*(d+gap),yy,d,23,col)
    def flow(names):
        gap=16;bw=(w-24-(len(names)-1)*gap)/len(names)
        for i,s in enumerate(names):
            xx=x+12+i*(bw+gap)
            box(s,xx,y-84,bw,48,[BLUE,TEAL,NAVY,GOLD][i%4])
            if i<len(names)-1: arrow(xx+bw+2,y-60,xx+bw+gap-2,y-60)
    if kind=="membership":
        gap=7;bw=(w-24-3*gap)/4
        label(tr("Cluster applicativo: 4 server","Application cluster: 4 servers"),x+8,y-25,w-16,20,strong=True)
        for i,s in enumerate([tr("Nessun Vault","No vault"),tr("Solo locale","Local only"),"Clustered",tr("Locale + cluster","Local + cluster")]):
            xx=x+12+i*(bw+gap)
            box(s,xx,y-57,bw,28,GRAY if i<2 else BLUE)
            box(tr("Locale","Local") if i in (1,3) else "—",xx,y-83,bw,20,TEAL if i in (1,3) else GRAY)
            if i>=2: arrow(xx+bw/2,y-85,xx+bw/2,y-99)
        box(tr("Storage distribuito: solo membri opt-in","Distributed storage: opt-in members only"),x+w/2+5,y-125,w/2-17,25,NAVY)
    elif kind=="domains":
        bw=(w-32)/3
        for i,(site,mode,n,desc,col) in enumerate([
            ("a.example","SITE",2,tr("1 dominio","1 domain"),TEAL),
            ("b.example","SERVER",2,tr("2 domini","2 domains"),BLUE),
            ("c.example","LOCAL / NONE",2,tr("0 domini","0 domains"),GRAY)]):
            xx=x+8+i*(bw+8)
            label(site+"  |  "+mode,xx,y-25,bw,20,strong=True)
            for j in range(n): box("node-"+str(i*2+j+1),xx+2+j*(bw/2),y-58,bw/2-4,25,col)
            label(desc,xx,y-83,bw,20,strong=True)
        box(tr("6 server applicativi / 4 membri Vault / 3 domini / EC 2+1","6 app servers / 4 Vault members / 3 domains / EC 2+1"),x+12,y-118,w-24,28,NAVY)
    elif kind=="ec":
        label("2+1  |  3 "+tr("domini","domains")+"  |  66.7%",x+10,y-23,w-20,20,strong=True)
        slots(3,2,x+12,y-47,w-24)
        label("8+4  |  12 "+tr("domini","domains")+"  |  66.7%",x+10,y-77,w-20,20,strong=True)
        slots(12,8,x+12,y-103,w-24)
        label(tr("D = dati cifrati   P = parità","D = encrypted data   P = parity"),x+10,y-126,w-20,19)
    elif kind=="health":
        for i,(lost,caption) in enumerate([((),tr("Integro","Healthy")),((0,3),tr("Degradato: 4 validi","Degraded: 4 valid")),((0,2,4),tr("Bloccato: 3 validi","Blocked: 3 valid"))]):
            yy=y-35-i*39
            label(caption,x+7,yy,w*.36,26,RED if i==2 else NAVY,strong=True)
            slots(6,4,x+w*.39,yy,w*.58,lost)
    elif kind=="reshard":
        flow([tr("4+2 originale","Original 4+2"),tr("Ricostruisci e verifica","Rebuild and verify"),tr("8+4 nuovo","New 8+4"),tr("Attiva dopo verifica","Activate after checks")])
        label(tr("Il layout originale resta disponibile fino alla verifica completa.","Original layout remains available until full verification."),x+10,y-121,w-20,27)
    elif kind=="disk":
        flow([tr("Disco autorizzato","Authorized disk"),tr("Backup cifrato","Encrypted backup"),tr("Verifica","Verify"),tr("Espelli","Eject")])
        label(tr("Ripristino: collega il disco, autentica e scegli una nuova destinazione.","Restore: attach the disk, authenticate and select a new destination."),x+10,y-121,w-20,27)
    elif kind=="dump":
        flow(["Clustered Vault",tr("Namespace autorizzati","Authorized namespaces"),tr("Dump cifrato + EC","Encrypted dump + EC"),tr("Disco offline","Offline disk")])
        label(tr("Recuperabile su un altro server con la chiave originale.","Recoverable on another server with the original key."),x+10,y-121,w-20,27)
    elif kind=="keys":
        flow([tr("Chiave primaria","Primary key"),tr("10 errori consecutivi","10 consecutive failures"),tr("Blocco app","App lock"),tr("Fattore di sblocco","Unlock factor")])
        label(tr("Il fattore non decifra i dati; la protezione offline richiede hardware compatibile.","The factor does not decrypt data; offline protection needs compatible hardware."),x+10,y-121,w-20,27)
    else: raise ValueError(kind)
    return y-h-9
