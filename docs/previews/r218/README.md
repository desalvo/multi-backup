# Multi Backup r218 — documentazione preview su main

Questa directory rende consultabili sul branch principale i **PDF tecnici
r218** già verificati con l'interfaccia Rust reale, senza effettuare merge
del software sperimentale r218 e senza qualificare una release stabile.

- [Manuale utente IT](Multi-Backup-Manuale-Utente-IT.pdf) (9 pagine, edizione tecnica)
- [User Manual EN](Multi-Backup-User-Manual-EN.pdf) (9 pagine, edizione tecnica)
- [Brochure illustrativa IT](Multi-Backup-Brochure-IT.pdf) (5 pagine, edizione tecnica)
- [Illustrative Brochure EN](Multi-Backup-Brochure-EN.pdf) (5 pagine, edizione tecnica)

**Attenzione:** questi quattro PDF sono la **baseline tecnica** antecedente
alla nuova impaginazione fotografica approvata il 2 dicembre 2026.
Le versioni fotografiche sono state generate e consegnate in conversazione
in un archivio ZIP separato, con 10 pagine per manuale e 6 per brochure.
Non chiamare la baseline "edizione fotografica" finché i rispettivi PDF
binari non siano stati importati e controllati su GitHub.

Per integrare le copertine originali senza sovrascrivere i documenti validati:

```bash
python3 -m pip install pymupdf
python3 scripts/ci/apply-photo-covers-r218.py \
  --approved-covers-zip Multi-Backup-r218-Documentazione-Fotografica-IT-EN.zip \
  --technical-pdfs docs/previews/r218 \
  --output /tmp/multi-backup-r218-photo
```

Pubblicare i PDF risultanti nel percorso preview solo dopo controlli
di pagine, screenshot Rust e SHA-256. Non sostituire i manuali stabili
`docs/manuals/` o le brochure stabili `docs/brochures/` senza
deliberata promozione della versione.

Provenienza e limiti: [PHOTO_COVER_PROVENANCE.md](PHOTO_COVER_PROVENANCE.md).

**Evidenza baseline:** [CI #44295235864](https://github.com/desalvo/multi-backup/actions/runs/44295235864)
con screenshot desktop Rust autentici e frontend server Rust con fixture API
sintetiche dichiarate; publicazione della baseline `10ace3d1`.
Codice r218: PR #55, ancora in bozza.


## Pubblicazione automatica delle copertine approvate

Il workflow [publish-r218-photo-documentation.yml](../../../.github/workflows/publish-r218-photo-documentation.yml)
verifica l'archivio fotografico approvato (SHA-256 e quattro PDF), conserva
tutte le pagine e screenshot Rust dei PDF tecnici qui presenti, aggiunge
solo la copertina e infine aggiorna **soltanto** questi quattro PDF Preview.

Per eseguire il passaggio, dalla cartella GitHub
`docs/previews/r218/` su `main` scegliere **Add file → Upload files**
e caricare il file
`Multi-Backup-r218-Documentazione-Fotografica-IT-EN.zip`
scaricato dalla conversazione, senza rinominarlo. Dopo il commit dello
ZIP, la CI parte automaticamente. Il documento
`PHOTO_PUBLICATION_STATUS.md` e `PHOTO_PDF_SHA256SUMS`
compaiono solo quando la pubblicazione verificata è passata.

**Fino alla presenza di entrambi questi file di prova, i PDF su main
sono quelli tecnici pre-fotografici, non la nuova edizione.**
