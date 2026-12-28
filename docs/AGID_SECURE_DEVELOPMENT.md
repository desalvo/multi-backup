# AgID secure development / sviluppo sicuro

## r637 · Historical scanner findings / Riscontri storici

[Three verified Go metadata hashes](QUALIFICATION_R636.md) now have exact historical fingerprints. Recheck all controls and build from one attempt.

[Tre impronte verificate dei metadati Go](QUALIFICATION_R636.md) hanno eccezioni storiche puntuali. Ricontrollare tutti i controlli e ricostruire in un singolo tentativo.

## r636 · Trial evidence / Prove di collaudo

[English and Italian instructions](QUALIFICATION_R636.md) cover the component list, desktop notices, module signing keys and the native ARM test split. Verify each attempt separately.

[Procedura IT e EN](QUALIFICATION_R636.md) per distinta dei componenti, attribuzioni, chiavi dei moduli e prove ARM native. Verificare ogni tentativo separatamente.

Baseline: [official AgID catalogue](https://www.agid.gov.it/it/linee-guida), guideline 3 July 2024 and annexes A-D 27 June 2024. The 18 internal control families in AGID_SECURITY_CONTROLS.json are not official paragraph numbers. The project uses the verified section index and three separate internal AI reviewers. See [decisions](SECURITY_DECISIONS.md) and [evidence rules](INTERNAL_QUALIFICATION.md). The records cover the stated scope only.

| Annex | Scope / Ambito | Open work / Attività residue |
|---|---|---|
| A | Lifecycle / Ciclo di vita | Internal AI review, specialist test coverage, release SBOM, build provenance and support lifecycle. |
| B | Coding / Codifica | Review all languages, unsafe/FFI, authentication, sessions, tenants, file races, error handling. |
| C | Configuration / Configurazione | Platform ACL, host/service isolation, signatures, installer and update/rollback qualification. |
| D | Threat modelling and privacy / Minacce e privacy | Complete data flow, misuse cases, privacy, recovery and incident validation. |

Existing source and tests are evidence candidates, not approvals. Development: `python3 scripts/ci/check-agid-security.py`. Production gate: `--require-complete` blocks publications when controls are pending, stale or invalid. `--source-digest` binds review to exact tracked bytes including executable modes and the immutable control policy, excluding only mutable review fields and flat review records. Separate AI reviewers supply a dated public-safe record, digest of record and source, rationale and identity. Non-applicability must be scoped and justified. The checker validates evidence structure, not the identity or substantive judgement of a reviewer: reviewer provenance and branch protection require separate verification before release. No confidential audit findings in public Git.

IT: completare riferimento puntuale ai requisiti ufficiali, riesame IA distinto dallo sviluppo, evidenza di test, esito e motivazione per ogni controllo. Ogni modifica del sorgente rende la precedente attestazione insufficiente. Il gate non si basa su assert. I rapporti riservati restano privati, nel repository soltanto riferimenti non sensibili. La configurazione e gli obblighi dell'ente utilizzatore richiedono validazione separata.

### r344 — supply-chain inventory / inventario dipendenze
The scoped evidence CI and reusable security scan generate an exact lockfile-derived Rust component inventory for core, server and desktop. Registry checksums and immutable Git revision IDs are mandatory; raw source URLs are omitted. This is a preparatory inventory, not yet a complete runtime CycloneDX/SPDX SBOM: resolved Python, system/container packages, build provenance and license/target evidence remain open. IT: inventario riproducibile dei lockfile Rust, non ancora SBOM completa di runtime; integrazione dipendenze Python, pacchetti di sistema/container, licenze e provenienza build da completare.

### r345 — scoped provider authority / autorizzazioni per ruolo
Ceph signed tasks require an explicitly configured non-admin identity, protected config/keyring, secure messenger mode, role and exact FSID; separate principals for archive write/readback. Alfresco signed tasks use protected per-role password rather than process environment. Add native provider boundary checks. Pin actions/checkout in selected release and WebDAV workflows to the immutable commit already used by the mandatory security scan. Remaining mutable dependencies and CI actions, complete runtime SBOM, official detailed mapping and independent review remain outstanding. IT: queste modifiche sono evidenze candidate, non una certificazione; resta obbligatoria la verifica indipendente prima del rilascio.

### r346 — native cloud OAuth boundaries / confini OAuth cloud
Exact account, folder, version and role-specific token file; readback and independent SHA256; no plaintext spool, no token forwarding to signed content host, no arbitrary redirect or overwrite. Box generic backup and historical static restore reject the new provider. Negative signed task role/profile tests and URL validation supplement evidence, without asserting independent review or real account certification. IT: verifica con account reali, audit indipendente e SBOM completa ancora obbligatori.

### r347 — scoped service principals / identità per servizio
Signed GitHub operations scope explicit token to isolated child environment, pin account/repository and LFS endpoint; Kubernetes signed restore verifies the new UID and sanitized Service spec independently; WORM signed writer/recovery roles use explicit protected credentials, no private age identity in writer and independent full versioned receipt on recovery. Native provider signed acceptance and independent assurance remain pending. IT: nessuna attestazione di immunità ransomware o conformità completa, nessun bypass del gate AgID.

### r580 · Review index / Indice per la revisione

From a clean checkout of the exact source under review, run

```sh
python3 scripts/ci/agid-review-index.py --commit "$(git rev-parse HEAD)" --output review-index.json
python3 scripts/ci/check-agid-security.py --source-digest
```

Compare the digest to source_sha256 in the index. Use the commit and blob IDs for the proposed evidence of each control. Only tracked candidates are listed. The index omits source text, findings, reviewer names, record contents and rationales. The command refuses an unexpected commit, changes to tracked files or staging, untracked candidates, excluded review records and duplicate paths within a control. Use a fresh output name. The CI retains only the index from this step. Treat the index as a navigation aid and verify against the exact repository revision. Approval, clause mapping and evaluation of the underlying evidence remain the assigned AI reviewer's responsibility. Publication still requires the separate mandatory checks. Never attach confidential scanner results.

Da una copia pulita del commit da esaminare, eseguire i comandi sopra e confrontare il secondo risultato con source_sha256. Usare commit e identificatori Git dei file per verificare le evidenze proposte per ciascun controllo. L’indice esclude contenuti, rilievi, nomi, motivazioni e verbali. Il comando rifiuta commit inattesi, modifiche locali ai file tracciati o all’indice Git, candidati esterni, verbali esclusi e duplicati per controllo. Scegliere un nome di uscita nuovo. In CI viene conservato soltanto l’indice di questo passaggio. Il revisore IA assegnato verifica le evidenze, associa i requisiti puntuali e valuta ogni controllo. Restano obbligatorie le verifiche di pubblicazione. Non allegare rapporti riservati.

### Technical evidence / Evidenze tecniche

Run the following on a clean checkout with Python 3.12, Rust, age, project dependencies, PyYAML, packaging and Poppler. Use the four official URLs and SHA-256 values in `docs/AGID_AUTOMATION.json`. Save the PDFs as A.pdf through D.pdf in a private directory outside the checkout. The section checker verifies the exact bytes before text extraction and checks the heading on each specified page. The CI contract repeats the official PDF check when reference files change. A changed document requires review. Never refresh a pin automatically.

Eseguire su un checkout pulito con Python 3.12, Rust, age, dipendenze del progetto, PyYAML, packaging e Poppler. Salvare i quattro PDF ufficiali indicati in `docs/AGID_AUTOMATION.json` come A.pdf, B.pdf, C.pdf e D.pdf in una directory privata esterna al checkout. Il controllo verifica le impronte prima dell’estrazione e cerca l’intestazione sulla pagina indicata. Ogni variazione delle fonti richiede riesame.

```sh
python3 scripts/ci/agid-sections.py "$PDF_DIR"
python3 scripts/ci/agid-automation.py --commit "$(git rev-parse HEAD)" --output controls.json
python3 scripts/ci/check-agid-security.py --require-complete
```

The first two steps provide technical evidence. The final gate requires explicit source-bound decisions from the assigned AI reviewers. Automated regression counts cannot issue approvals. The separate Linux CI inventory resolves both Python manifests together and hashes all downloaded wheels, including transitive dependencies. These and the Rust lockfiles cannot establish installed runtime provenance, OS packages or container contents. Recheck the time-limited MB-58 exception on 2026-12-30 before expiry on 2027-01-06 UTC. Scheduled scans require the workflow on the default branch.

Le prime due verifiche producono evidenza tecnica. Il controllo finale richiede decisioni esplicite dei revisori IA assegnati alla revisione esatta del sorgente. I test automatici non emettono approvazioni. Un inventario separato risolve entrambi i manifest Python su Linux e calcola le impronte delle wheel scaricate, incluse le dipendenze transitive. Insieme ai lockfile Rust rimangono esclusi sistema operativo, livelli dei container e provenienza degli eseguibili installati. Riesaminare l’eccezione MB-58 il 30 dicembre 2026 prima della scadenza del 6 gennaio 2027 UTC. Le scansioni pianificate richiedono il workflow sul ramo predefinito.

## r619 · Evidence review / Esame delle prove

The [technical review](RC_VERIFICATION_R619.md) lists the evidence and limitations for all 18 controls. The r619 plan exercised 72 distinct checks. B-08 names six extra offline tests with temporary age keys for Dropbox and SAN recovery. Each test is selected individually. No live account, raw device or production approval is involved.

La [revisione tecnica](RC_VERIFICATION_R619.md) riporta i riscontri e i limiti per tutti i 18 controlli. Il piano r619 comprendeva 72 verifiche distinte. Per B-08 sono previsti sei test offline aggiuntivi con chiavi age temporanee per il recupero Dropbox e SAN. Ogni test viene selezionato singolarmente. Sono esclusi account reali, dispositivi a blocchi e approvazioni di produzione.
