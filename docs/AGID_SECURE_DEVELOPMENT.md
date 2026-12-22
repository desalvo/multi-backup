# AgID secure development / sviluppo sicuro

Baseline: [official AgID catalogue](https://www.agid.gov.it/it/linee-guida), guideline 3 July 2024 and annexes A-D 27 June 2024. The 18 internal control families in AGID_SECURITY_CONTROLS.json are not official paragraph numbers. Complete detailed clause mapping and independent review remain open; no certification is claimed.

| Annex | Scope / Ambito | Open work / Attività residue |
|---|---|---|
| A | Lifecycle / Ciclo di vita | Independent review, complete SAST/DAST, SBOM, immutable action provenance, support lifecycle. |
| B | Coding / Codifica | Review all languages, unsafe/FFI, authentication, sessions, tenants, file races, error handling. |
| C | Configuration / Configurazione | Platform ACL, host/service isolation, signatures, installer and update/rollback qualification. |
| D | Threat modelling and privacy / Minacce e privacy | Complete data flow, misuse cases, privacy, recovery and incident validation. |

Existing source and tests are evidence candidates, not approvals. Development: `python3 scripts/ci/check-agid-security.py`. Production gate: `--require-complete` blocks publications when controls are pending, stale or invalid. `--source-digest` binds review to exact tracked bytes including executable modes and the immutable control policy, excluding only mutable review fields and flat review records. Independent reviewers must supply a dated public-safe record, digest of record and source, rationale and identity. Non-applicability must be scoped and justified. The checker validates evidence structure, not the identity or substantive judgement of a reviewer: independent review and branch protection are required. No confidential audit findings in public Git.

IT: completare riferimento puntuale ai requisiti ufficiali, revisione indipendente, evidenza di test, esito e motivazione per ogni controllo. Ogni modifica del sorgente rende la precedente attestazione insufficiente. Il gate non si basa su assert. I rapporti riservati restano privati, nel repository soltanto riferimenti non sensibili. La configurazione e gli obblighi dell'ente utilizzatore richiedono validazione separata.

### r344 — supply-chain inventory / inventario dipendenze
The scoped evidence CI and reusable security scan generate an exact lockfile-derived Rust component inventory for core, server and desktop. Registry checksums and immutable Git revision IDs are mandatory; raw source URLs are omitted. This is a preparatory inventory, not yet a complete runtime CycloneDX/SPDX SBOM: resolved Python, system/container packages, build provenance and license/target evidence remain open. IT: inventario riproducibile dei lockfile Rust, non ancora SBOM completa di runtime; integrazione dipendenze Python, pacchetti di sistema/container, licenze e provenienza build da completare.

### r345 — scoped provider authority / autorizzazioni per ruolo
Ceph signed tasks require an explicitly configured non-admin identity, protected config/keyring, secure messenger mode, role and exact FSID; separate principals for archive write/readback. Alfresco signed tasks use protected per-role password rather than process environment. Add native provider boundary checks. Pin actions/checkout in selected release and WebDAV workflows to the immutable commit already used by the mandatory security scan. Remaining mutable dependencies and CI actions, complete runtime SBOM, official detailed mapping and independent review remain outstanding. IT: queste modifiche sono evidenze candidate, non una certificazione; resta obbligatoria la verifica indipendente prima del rilascio.

### r346 — native cloud OAuth boundaries / confini OAuth cloud
Exact account, folder, version and role-specific token file; readback and independent SHA256; no plaintext spool, no token forwarding to signed content host, no arbitrary redirect or overwrite. Box generic backup and historical static restore reject the new provider. Negative signed task role/profile tests and URL validation supplement evidence, without asserting independent review or real account certification. IT: verifica con account reali, audit indipendente e SBOM completa ancora obbligatori.

### r347 — scoped service principals / identità per servizio
Signed GitHub operations scope explicit token to isolated child environment, pin account/repository and LFS endpoint; Kubernetes signed restore verifies the new UID and sanitized Service spec independently; WORM signed writer/recovery roles use explicit protected credentials, no private age identity in writer and independent full versioned receipt on recovery. Native provider signed acceptance and independent assurance remain pending. IT: nessuna attestazione di immunità ransomware o conformità completa, nessun bypass del gate AgID.

### r580 · Independent review index / Indice per la revisione indipendente

From a clean checkout of the exact source under review, run

```sh
python3 scripts/ci/agid-review-index.py --commit "$(git rev-parse HEAD)" --output review-index.json
python3 scripts/ci/check-agid-security.py --source-digest
```

Compare the digest to source_sha256 in the index. Use the commit and blob IDs for the proposed evidence of each control. Only tracked candidates are listed. The index omits source text, findings, reviewer names, record contents and rationales. The command refuses an unexpected commit, changes to tracked files or staging, untracked candidates, excluded review records and duplicate paths within a control. Use a fresh output name. The CI retains only the index from this step. Treat the index as a navigation aid and verify against the exact repository revision. Approval, clause mapping and evaluation of the underlying evidence remain the independent reviewer's responsibility. Publication still requires the separate mandatory checks. Never attach confidential scanner results.

Da una copia pulita del commit da esaminare, eseguire i comandi sopra e confrontare il secondo risultato con source_sha256. Usare commit e identificatori Git dei file per verificare le evidenze proposte per ciascun controllo. L’indice esclude contenuti, rilievi, nomi, motivazioni e verbali. Il comando rifiuta commit inattesi, modifiche locali ai file tracciati o all’indice Git, candidati esterni, verbali esclusi e duplicati per controllo. Scegliere un nome di uscita nuovo. In CI viene conservato soltanto l’indice di questo passaggio. Il revisore indipendente verifica le evidenze, associa i requisiti puntuali e valuta ogni controllo. Restano obbligatorie le verifiche di pubblicazione. Non allegare rapporti riservati.
