# r631 · Module qualification and recovery / Qualifica dei moduli e ripristino

## Verified baseline / Base verificata

[Source r630](https://github.com/desalvo/multi-backup/commit/9dcd88d340b993c631bfa6d6043cc85ba4e40be8) · [Trial 52069009001, attempt 1](https://github.com/desalvo/multi-backup/actions/runs/52069009001) · [ZIP 17961880678](https://github.com/desalvo/multi-backup/actions/runs/52069009001/artifacts/17961880678) · [Production check after retry](https://github.com/desalvo/multi-backup/actions/runs/52069008904/job/161021699787).

SHA-256 `912d11cb9e88fca027a96c5c7180d2761ae5230fc08f9dd87534c65e3625ba25`

All 27 trial groups passed. The seven assets and the external receipts were checked offline. Two Linux builds agreed on all 180 module hashes. Production remained blocked on two of 18 internal controls. There were 166 eligible roles (92 ready and 74 scoped), 118 Preview roles on 35 providers and zero production-qualified providers. Recheck all results on each new commit.

Superati 27 gruppi di prova su 27. Verificati fuori linea i sette pacchetti e le ricevute. Le due build Linux concordano su 180 impronte. Due controlli interni su 18 restano sospesi. Sono ammessi in laboratorio 166 ruoli (92 pronti e 74 a perimetro limitato). Restano 118 ruoli Preview su 35 fornitori. Nessun modulo è qualificato per la produzione. Ripetere i controlli dopo ogni modifica.

## English

### A-03 · Verification scope

A restored policy could dispatch the wrong module or retain a revoked permission. For each architecture, restore the actual signed package into fresh directories, reject incomplete ciphertext before publication and challenge each declared role with inert malformed input. Check worker entry, then refuse missing permission, revoked signer and revoked digest before worker entry. Recheck the authorized path. Expected across both Linux targets are 568 role checks and 1,704 denials. This covers the routing boundary. Separate native service or archive recoveries cover 21 providers. Preview roles remain excluded.

[GitHub](GITHUB_RECOVERY_FIELD.md) exercises the signed plugin with disconnected service doubles and real Git, in addition to the public source workflow. [Proxmox VE and PBS](PVE_PBS_REAL_FIELD_R205_IT.md) check the signed aliases, dispatch and explicit capabilities offline. Keep the two manual field workflows disabled until separately authorized. They require a disposable private repository or four reserved guest IDs and a protected operator environment. Do not retain tokens, account data, names of guests, raw logs or customer content in the ledger.

The security reviewer must map the authorized specialist coverage to each distributed interface and exact build, record scope, exclusions, result, remediation and independent retest privately, then submit only an approved summary. Internal regressions alone cannot establish that coverage. See [review rules](INTERNAL_QUALIFICATION.md) and [ownership](SECURITY_DECISIONS.md).

### A-05 · Build identity

Prevent substitution across builds or retries. Use the same source, run and attempt for the [native payload reports](NATIVE_PAYLOAD_INVENTORY.md), the LXC inventories and the locally built OCI runtime. Record package versions, available copyright file digests, selected executable digests and layer identities. Bind both LXC archives and all five desktop assets to the manifest. The OCI image is a separate CI build. The release owner still has to reconcile missing licenses, platform prerequisites, base images, build inputs, final provenance and authorized distribution signatures. A matching digest does not grant redistribution rights.

### Operational evidence

The technical trial's unsigned gate artifact contains `qualification.json` and `qualification-ledger.json`. Inspect the latter per provider, including role exclusions, actual recovery route or null, two module hashes and missing operational checks. For preflight only, place redacted summaries in a private directory as `<provider>-<kind>.json`. Use the three kinds in the table. Require identical hashes across all summaries of the same provider. Authenticate the referenced jobs and operational authorizations separately before any promotion. No command below changes approval status.

## Italiano

### A-03 · Perimetro delle prove

Una configurazione recuperata potrebbe instradare verso un modulo errato o conservare un permesso revocato. Su ciascuna architettura si ripristina il pacchetto firmato in una destinazione nuova e si verifica il rifiuto di un archivio cifrato troncato. Una richiesta inerte e malformata verifica l’ingresso nel processo del modulo. Si controllano poi il rifiuto senza ruolo, con firmatario revocato e con impronta revocata, e il successivo ripristino del percorso autorizzato. Su Linux sono attese 568 verifiche di ruolo e 1.704 rifiuti prima dell’avvio. Le prove separate di recupero di servizi o archivi interessano 21 moduli. Restano esclusi i ruoli Preview.

[GitHub](GITHUB_RECOVERY_FIELD.md) usa Git reale con servizi simulati in una rete isolata, oltre alla prova sulla sorgente pubblica. [Proxmox VE e PBS](PVE_PBS_REAL_FIELD_R205_IT.md) verificano alias firmati, invocazione e permessi espliciti in locale. Per le prove manuali occorrono autorizzazione separata, un repository privato sacrificabile o quattro ID di guest riservati e un ambiente protetto. Escludere dal registro token, dati personali, nomi di guest, log grezzi e contenuti dei clienti.

Il revisore della sicurezza deve ricondurre le verifiche specialistiche autorizzate alle interfacce distribuite e alla build esatta, documentando privatamente perimetro, esclusioni, risultati, correzioni e nuova verifica indipendente. Registrare soltanto la sintesi approvata. Le regressioni interne coprono una parte del controllo. Consultare [regole](INTERNAL_QUALIFICATION.md) e [responsabilità](SECURITY_DECISIONS.md).

### A-05 · Identità dei pacchetti

Per evitare sostituzioni fra build o tentativi diversi si confrontano gli [inventari nativi](NATIVE_PAYLOAD_INVENTORY.md), gli archivi LXC e il contenuto dell’immagine OCI costruita in CI sulla stessa revisione, esecuzione e tentativo. Si registrano versioni, impronte dei file di copyright disponibili, degli eseguibili selezionati e dei livelli OCI. I due archivi LXC e i cinque pacchetti desktop devono coincidere con il manifesto. L’immagine OCI è separata. Il responsabile del rilascio deve ancora riconciliare licenze mancanti, prerequisiti, immagini di base, sorgenti di build, provenienza finale e firme di distribuzione autorizzate. La corrispondenza delle impronte non concede diritti di ridistribuzione.

### Evidenze operative

L’artefatto del controllo tecnico contiene `qualification.json` e `qualification-ledger.json`. Il secondo riporta per ogni modulo le esclusioni, il percorso di recupero provato o assente, due impronte e i controlli mancanti. Per il controllo preliminare usare una directory privata con sintesi minimizzate denominate `<modulo>-<tipo>.json`. Le tre sintesi di ogni modulo devono indicare le stesse impronte. Verificare separatamente autenticità dei job e autorizzazioni operative prima della promozione. I comandi non assegnano approvazioni.

| Kind / Tipo | Per-role evidence / Prove per ruolo |
|---|---|
| dynamic_field_evidence | Backup, integrity, fresh restore, readback and fault recovery / Copia, integrità, ripristino nuovo, rilettura e recupero dopo errore |
| signed_package_evidence | Authorized signature, installation, revocation, upgrade and rollback / Firma autorizzata, installazione, revoca, aggiornamento e ritorno alla versione precedente |
| runtime_routing_evidence | Dispatch, least privilege, unauthorized refusal and no static fallback / Instradamento, privilegi minimi, rifiuto senza permesso e assenza di ripiego statico |

```sh
python3 scripts/ci/check-dynamic-migration.py --catalog catalog.json --qualification-report qualification.json
python3 scripts/ci/review-production-receipts.py --directory "$PRIVATE_SUMMARIES" --output "$NEW_PRIVATE_REPORT" --require-all
python3 scripts/ci/check-agid-security.py --require-complete
python3 scripts/ci/check-dynamic-migration.py --catalog catalog.json --require-complete
```
