#!/usr/bin/env python3
"""Illustrated bilingual product overview; no engineering changelog."""
from __future__ import annotations

import argparse
import importlib.util
from pathlib import Path

from reportlab.lib.units import mm
from reportlab.pdfgen import canvas

SPEC = importlib.util.spec_from_file_location("handbook_layout", Path(__file__).with_name("build-current-manual-r218.py"))
assert SPEC is not None and SPEC.loader is not None
layout = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(layout)

TEXT = {
    "IT": [
        ("Proteggi ciò che conta", "Backup cifrati, verificati e recuperabili.", ["Una soluzione gratuita e open source per documenti, repository, infrastrutture, database e servizi remoti. Proteggi i dati con archivi cifrati, copie indipendenti e verifiche d'integrità.", "Un backup non è soltanto una copia: è la possibilità di ripartire dopo un errore, un guasto o una compromissione."], ["Acquisisci","Cifra","Verifica","Ripristina"], "desktop-dashboard.png"),
        ("Un ecosistema di connettori", "Una strategia per ambienti diversi.", ["Dai filesystem POSIX e NAS (NFS, SMB, CephFS, Lustre, GlusterFS, GPFS) agli object store S3, GitHub e Cloud Drive: scegli il connettore adatto al ruolo. PVE/PBS, VMware, oVirt, database PostgreSQL/MySQL/Oracle e SAN hanno profili dedicati.", "Tape Library usa volumi LTFS montati; Dovecot/Cyrus acquisisce export mailbox preparati. Le operazioni disponibili variano per provider e modalità: consulta la matrice del manuale."], ["Sorgente","Plugin B-In","Archivio","Destinazione"], "desktop-plugins.png"),
        ("La sicurezza è parte del flusso", "Crittografia, identità e recupero controllato.", ["Proteggi gli archivi con age, verifica chunk e manifest, conserva la chiave fuori dal sistema e usa destinazioni nuove per il recupero. Le copie ZIP64 portabili facilitano il trasferimento.", "Abbina vault indipendenti e S3 WORM a politiche di retention, credenziali separate e verifiche periodiche. Un deposito locale da solo non garantisce immunità al ransomware."], ["Chiave privata","Backup cifrato","Vault separato","Restore"], "desktop-vault.png"),
        ("Ovunque ti serva", "Dal desktop alla console del datacenter.", ["Client per Windows, macOS e Linux; server Linux, OCI, Kubernetes, Proxmox LXC e manifest dedicati OpenShift/OKD. Accedi alla console responsive da browser, smartphone o tablet.", "HTTPS diretto o reverse proxy TLS, autenticazione configurata, audit, agenti, PostgreSQL e limiti di carico. Il client remoto non è un motore di backup del telefono."], ["Desktop","HTTPS","Server","Storage"], "web-cloud-drives-fixture.png"),
        ("Riparti senza ricostruire tutto", "La continuità inizia da un restore provato.", ["In caso di sostituzione di VM o CT, riconcilia gli store locali identificati con la chiave originale anche su percorsi diversi. Mantieni credenziali, registry e configurazione del database fuori dal server.", "Scegli una copia, controlla l'integrità, ripristina in un'area nuova e confronta i dati. In cluster isola il vecchio writer prima del trasferimento di proprietà. Consulta il manuale per i limiti operativi."], ["VM isolata","Storage","Verifica","Nuovo server"], "mobile-cloud-drive-fixture.png"),
    ],
    "EN": [
        ("Protect what matters", "Encrypted, verified, recoverable backups.", ["A free and open-source solution for documents, repositories, infrastructure, databases and remote services. Protect data with encrypted archives, independent copies and integrity checks.", "A backup is more than a copy: it is the ability to recover from error, failure or compromise."], ["Capture","Encrypt","Verify","Recover"], "desktop-dashboard.png"),
        ("An ecosystem of connectors", "One strategy for different environments.", ["From POSIX and NAS filesystems (NFS, SMB, CephFS, Lustre, GlusterFS, GPFS) to S3 object stores, GitHub and Cloud Drive: choose a connector for each role. PVE/PBS, VMware, oVirt, PostgreSQL/MySQL/Oracle databases and SAN have dedicated profiles.", "Tape Library uses mounted LTFS volumes; Dovecot/Cyrus imports prepared mailbox exports. Available operations vary by provider and mode: consult the handbook matrix."], ["Source","B-In plugin","Archive","Destination"], "desktop-plugins.png"),
        ("Security is part of the workflow", "Encryption, identity and controlled recovery.", ["Protect archives with age, verify chunks and manifests, retain keys away from the protected system and use new restoration targets. Portable ZIP64 bundles simplify transfers.", "Combine independent vaults and S3 WORM with retention policies, separate credentials and periodic verification. A local repository alone does not guarantee ransomware immunity."], ["Private key","Encrypted backup","Separate vault","Restore"], "desktop-vault.png"),
        ("Wherever you need it", "From desktop to the data-centre console.", ["Windows, macOS and Linux clients; Linux server, OCI, Kubernetes, Proxmox LXC and dedicated OpenShift/OKD manifests. Access the responsive console from a browser, smartphone or tablet.", "Direct HTTPS or external TLS proxy, configured authentication, audit, agents, PostgreSQL and load controls. Remote clients are not local phone backup engines."], ["Desktop","HTTPS","Server","Storage"], "web-cloud-drives-fixture.png"),
        ("Recover without rebuilding everything", "Continuity begins with a tested restore.", ["When replacing a VM or CT, reconcile identified local stores with the original key even at different paths. Preserve credentials, registry and database configuration outside the server.", "Choose a copy, check integrity, restore into a new area and compare data. In a cluster fence the previous writer before transferring ownership. See the handbook for operational boundaries."], ["Fenced VM","Storage","Verify","New server"], "mobile-cloud-drive-fixture.png"),
    ]
}


def build(lang, out, screenshots):
    name = out / f"Multi-Backup-Brochure-{lang}.pdf"
    c = canvas.Canvas(str(name), pagesize=layout.A4, pageCompression=1)
    c.setTitle("Multi Backup")
    c.setAuthor("Multi Backup Project")
    layout.LABELS[lang]["guide"] = "BROCHURE ILLUSTRATIVA" if lang == "IT" else "ILLUSTRATED OVERVIEW"
    for i, (title, lead, paragraphs, flow, shot) in enumerate(TEXT[lang], 1):
        y = layout.page(c, lang, "Multi Backup", f"{i:02d}", title, lead)
        for paragraph in paragraphs:
            y = layout.put(c, layout.p(paragraph), y, gap=9)
        y = layout.diagram(c, flow, y)
        y = layout.picture(c, screenshots/shot, layout.LABELS[lang]["fixture" if "fixture" in shot else "screen"], y, max_mm=95)
        layout.put(c, layout.p("Software libero e gratuito · EUPL-1.2" if lang == "IT" else "Free and open-source software · EUPL-1.2", "sub"), y)
        c.showPage()
    c.save()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--screenshots", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for lang in ("IT", "EN"):
        build(lang, args.out, args.screenshots)
