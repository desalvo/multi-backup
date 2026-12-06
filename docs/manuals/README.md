# Manuali utente — Multi Backup r218 (IT / EN)

**Versione corrente verificata: r218, documentazione generata dal codice Rust.**
I PDF seguenti sono stati realmente rigenerati e pubblicati dal workflow
[`Multi Backup r218 - current Rust UI manuals and brochures (IT EN)`](../../.github/workflows/brochures-r218.yml)
con esito verde nel [run GitHub Actions #44295235864](https://github.com/desalvo/multi-backup/actions/runs/44295235864).

- [Manuale utente italiano — 9 pagine](Multi-Backup-Manuale-Utente-IT.pdf)
- [User manual English — 9 pages](Multi-Backup-User-Manual-EN.pdf)

**Provenienza:** generati dal codice sorgente esatto
`1ea5c44b4c6c447c3c36ad7ea4de2421fe993042`, pubblicati dal commit CI
`10ace3d15cfb3136ad3cf5a4a5738a477de77979`.
Le immagini sono in `../screenshots-current/` e il corrispondente
`SOURCE_SHA` documenta la versione originaria. Sono schermate vere
dell'applicazione nativa Rust egui avviata in Xvfb, o dell'attuale frontend
server Rust HTML/CSS/JS eseguito con **API fixture sintetiche esplicitamente
marcate**. L'immagine mobile è una viewport browser responsive, **non**
una cattura da dispositivo iOS/Android fisico.

**Rigenerazione:** eseguire prima
`scripts/ci/capture-rust-desktop-r218.py` in CI con il binario Rust,
quindi `scripts/ci/capture-rust-server-r218.py`, e poi
`python3 scripts/build-current-manual-r218.py --screenshots generated-screenshots --out generated-publications`.
Il workflow acquisisce, genera, valida PDF e screenshot, e pubblica solo a test superati.
Lo ZIP con PDF, PNG e SHA256SUMS è disponibile come artefatto del run indicato.

**Limiti:** le procedure sono documentazione tecnica preview, non certificano
firmware, account cloud reali, firma/notarizzazione, app native mobili distribuite
o fault test HA su tre host fisici. I precedenti manuali r018/r038 e screenshot
Python/Tk in `../screenshots/` restano solo materiale storico, non la UI corrente.
Licenza progetto EUPL-1.2.

## Aggiornamento continuo della guida / Continuous handbook maintenance

Le nuove configurazioni Vault sono documentate nelle fonti bilingui `scripts/manual_vault_content.py` e `scripts/manual_vault_diagrams.py`, integrate nell'indice e nel generatore principale. Gli otto capitoli includono topologia e appartenenza opzionale, failure domain, profili EC, recupero, resharding, dischi locali, detachable vault e chiavi. Gli schemi vettoriali sono illustrazioni concettuali, non screenshot. Le funzioni distribuite non ancora disponibili sono marcate come previste. I dettagli riservati restano esclusi dal repository pubblico e dai PDF pubblici.

**Regola di manutenzione:** ogni modifica funzionale, configurazione, UI o correzione di sicurezza che cambia l'uso del prodotto deve aggiornare nello stesso ciclo i manuali IT/EN, le procedure, gli esempi, gli schemi, gli screenshot reali quando disponibili, i limiti e la matrice dei plugin. Sostituire le anticipazioni con procedure verificate soltanto dopo collaudo pertinente, senza inserire cronologia di sviluppo nei capitoli utente. La CI deve rigenerare i PDF, controllare indice, link, diagrammi e impaginazione, conservare copertine approvate e pubblicare i documenti predefiniti dopo superamento dei gate. Nessuna pubblicazione di dettagli riservati.

**Maintenance rule:** every user-visible change to functionality, settings, UI or security must refine both languages, task instructions, examples, diagrams, genuine screenshots, limitations and plugin matrix in the same development cycle. Only replace planned workflows with tested procedures after applicable acceptance. Keep development history outside operator chapters and restricted material out of public PDFs. The feature branch produces preview artifacts only; publication to default paths is gated on integration and the existing publication workflow.

## Terminologia dei ruoli / Role terminology

Ogni manuale corrente (utente, server, atlante architetturale, in italiano e inglese) introduce prima dell'indice le quattro abbreviazioni B-In (Backup Input), B-Out (Backup Output), R-In (Restore Input), R-Out (Restore Output), con direzione dei flussi ed esempi. La CI verifica l'ordine nel testo dei sei PDF effettivamente generati; le copertine approvate non vengono modificate. I PDF pubblicati storicamente non vengono sostituiti prima del collaudo.

Every current user, server and architecture handbook defines the four roles before its contents, in both languages. The rendered six-PDF gate verifies first occurrence and ordering. Historical published PDFs remain unchanged until validation.
