# r578 · Retained backups and offline plugin review

## English

### A lost upload receipt

Follow [the recovery procedure](RC_AGENT_RECONCILE_R574.md). Pause scheduling, preserve both ciphertexts and update the servers before the agents. No migration. For slow storage an administrator can set `MULTI_BACKUP_AGENT_RECONCILE_MAX_SECONDS=900` on each server and restart the service. Allow enough time at the trusted HTTPS gateway. With the original approved profile and device, run

```sh
multi-backup-agent reconcile --config "$CONFIG" --profile "$PROFILE" --backup-id "$BACKUP_ID" --server-seconds 900
```

The default stays at 240 seconds on both sides. The signed request omits the default for compatibility. Both settings accept decimal 240 through 3600 without leading zeroes. A longer request requires explicit server permission. A malformed server setting disables comparisons. The client allows a further 60 seconds for the response. The window covers server processing after the empty body, excluding the prior local hash. The server stops waiting after five extra seconds. A blocked kernel or database operation can outlast cancellation. At most two comparisons run per process and only one can request extra time. No bandwidth exemption. At 64 MiB/s, 200 GiB requires about 3200 seconds before overhead. The rate check can reject an impossible comparison before server I/O. It cannot guarantee completion.

A revoked profile, registry change, file replacement, disconnection or timeout can invalidate the result. Authorization is checked before, during (roughly every 30 seconds of active reading) and after the read. Keep both files even on success. Test authenticated recovery into an isolated empty destination. An HTTP 200 match never authorizes spool deletion. Non-Unix systems still refuse the comparison because the identity and access checks are Unix-specific. Never weaken the checks.

### Review a signed catalog offline

Build with `cargo build --locked --manifest-path rust/Cargo.toml --bin multi-backup-plugin-catalog`. Use a trusted Unix account with private directories and regular, singly linked, owner-only inputs. Provide the full SHA-256 of the catalog envelope and the expected sequence from an independent administrator record. Replace the example paths and pin in a private request.

```json
{
  "policy": "/srv/mb/policy.json",
  "modules": "/srv/mb/modules",
  "catalog": "/srv/mb/catalog.json",
  "catalog_sha256": "<64 lowercase hexadecimal digits>",
  "sequence": 12,
  "channel": "stable",
  "packages": "/srv/mb/packages"
}
```

Run `multi-backup-plugin-catalog REQUEST.json`. Omit packages for inventory comparison only. The optional directory must contain the selected mbp-<package_sha256>.json files. Each envelope is limited to 16 MiB by the private reader. Only the four ordinary roles and the standard signed manifest are covered. The separate private-age capability is outside this package format. The command checks the signed catalog, expiry, exact pin and sequence, target, ABI, core version, revocations and installed inventory. It reports the highest compatible offer per ID. The early-release channel also accepts stable versions. A conflict at the same version requires investigation. Zero checked packages gives no package assurance. A successful inspection grants no installation or execution authority. No downloads, writes, releases or automatic changes. Keep the highest reviewed sequence and its pin independently. This command has no persistent anti-rollback state.

### Security review and scope

Protect the encrypted spool, service capacity, registry ownership, trust policy and plugin library bytes. Treat incoming metadata, files and catalog descriptors as untrusted. Keep the clock, owner-controlled paths, policy and the independent sequence record trusted. The catalog is advisory only. Existing signed task admission and exact local approval remain mandatory. No comparison fallback, plugin execution, signing key or installer in this change. Check the full Rust suite, native matrix and loopback TLS/PG16 cases before relying on the candidate. A 200 GiB calculation is a boundary test, not a measured transfer.

## Italiano

### Conferma di caricamento persa

Seguire la [procedura di recupero](RC_AGENT_RECONCILE_R574.md). Sospendere la pianificazione e conservare entrambe le copie cifrate. Aggiornare prima i server e poi gli agenti. Non serve migrare il database. Per dischi lenti impostare, ad esempio, `MULTI_BACKUP_AGENT_RECONCILE_MAX_SECONDS=900` su tutti i server e riavviare il servizio. Adeguare il timeout del proxy HTTPS fidato. Usare il comando riportato sopra con dispositivo e profilo originali.

Il valore predefinito resta 240 secondi e viene omesso dai metadati firmati per compatibilità. I due valori ammettono da 240 a 3600 secondi in decimale senza zeri iniziali. Serve il consenso esplicito del server per estendere la durata. Un valore server malformato blocca i confronti. L’agente attende altri 60 secondi per la risposta. Il tempo del server parte dopo il corpo vuoto ed esclude il calcolo locale precedente. Il server termina l’attesa con cinque secondi di margine. Una chiamata bloccata al kernel o al database può durare di più. Sono ammessi due confronti per processo, di cui uno solo prolungato. Restano i limiti di banda. Per 200 GiB a 64 MiB/s occorrono circa 3200 secondi più i tempi accessori. Il controllo preventivo può escludere un confronto impossibile, senza garantirne il successo.

Revoche, modifiche del registro, sostituzioni di file, disconnessioni o scadenze possono invalidare la verifica. Il server ricontrolla le autorizzazioni prima, durante la lettura (circa ogni 30 secondi) e al termine. Conservare entrambe le copie anche dopo una risposta HTTP 200. Provare il recupero autenticato in una destinazione isolata e vuota. Nessuna cancellazione automatica. Il confronto richiede ancora l’identità e i permessi dei file Unix.

### Catalogo firmato offline

Compilare il comando Rust indicato sopra. Usare un account Unix fidato, directory private e file regolari riservati al proprietario con un solo collegamento. Impostare nel JSON di esempio i percorsi effettivi, la sequenza prevista e lo SHA-256 dell’intero catalogo firmato ottenuti da un registro amministrativo indipendente. Eseguire `multi-backup-plugin-catalog REQUEST.json`. Omettere packages per il solo confronto con l’inventario. Nella directory facoltativa servono i pacchetti selezionati mbp-<package_sha256>.json fino a 16 MiB ciascuno. Sono previsti i quattro ruoli ordinari e il manifesto standard. La capacità separata private-age resta esclusa.

Il comando verifica firma, scadenza, impronta, sequenza, piattaforma, ABI, versione del programma, revoche e inventario installato. Mostra la versione compatibile più alta per ciascun ID. Il canale early-release include anche le versioni stabili. Verificare eventuali conflitti a parità di versione. Con zero pacchetti controllati manca la verifica dei loro contenuti. La consultazione è in sola lettura e non autorizza installazione o esecuzione. Conservare separatamente il massimo numero di sequenza esaminato e la sua impronta. Il comando non conserva uno stato persistente contro le regressioni.

### Sicurezza e limiti

Proteggere copie cifrate, risorse del servizio, titolarità nel registro, criteri di fiducia e librerie. Validare metadati, file e descrittori esterni. Proteggere orologio, percorsi privati e registro indipendente delle sequenze. Restano obbligatorie l’approvazione locale puntuale e le verifiche di ammissione dei moduli firmati. Nessun avvio di plugin o uso di chiavi di firma. Verificare suite Rust, matrice nativa e prove TLS/PG16 prima di utilizzare il candidato. Il caso da 200 GiB controlla il calcolo del limite senza misurare un trasferimento reale.

## Draft review / Revisione delle bozze

GitHub baseline [4babf94c](https://github.com/desalvo/multi-backup/commit/4babf94c0d9bc70763e9381b296c69669c93af40). Preserve every branch. Closure of a draft does not assert a merge or functional equivalence.

| Drafts | Evidence and disposition |
| --- | --- |
| #10–14 | #11–13 are ancestors of #14. At 32b8dbde94c0, 131 of 134 paths from #14 have identical blobs, with three documentation differences. The separate #10 WebDAV fixture has Full and parent_id=None in the current tree. |
| #21 | Older S3 and server line. Reviewed the newer schema, backup lease, encrypted pg_dump, monitoring and delegated SNMP paths in cluster.rs, internal_db_backup.rs and monitoring.rs. No revival of the parallel database implementation. |
| #36, #38, #39, #41 | #36 and #38 lead to #41. The r211 integration at 5554f9d06522, df7c3c56b90a and 9d8b2848b25a carried over the iSCSI and PVE/PBS modules and field fixtures. Today signed roles govern execution. |
| #56 | Static mount and CRUD paths retired by design. See 88e53877 and 55989c35. Do not restore legacy bridges. |
| #57, #84–88 | All six heads are ancestors of the working branch. #57 trails by 607 commits. A future integration must use current source and preserve default-branch publications. No main merge. |
| #76–78 | #76 and #77 are ancestors of #78. Reuse the read-only catalog and package checks from 5b36d040a. Retain the current broker, scoped capabilities, lifecycle and leases. Reassess durable catalog state, rollback, UI and worker isolation separately before release. No wholesale import of the experimental parallel runtime. |
| #83 | Port the outstanding six-target age prerequisite change from dd908a42e, with current tool pin, path filters and agent/catalog checks. |

Le bozze storiche restano disponibili nei rispettivi rami. La chiusura non certifica equivalenza o fusione. Il lavoro residuo sui plugin comprende stato persistente, ripristino della versione, interfaccia e isolamento. Prima di integrare il ramo corrente preservare manuali e attestazioni su main.

## r579 · Linux package matrix / Matrice dei pacchetti Linux

For each of 90 providers on x86-64 and ARM64, the hosted lab uses an ephemeral signer and the actual installed library. It checks the signed offer, manifest, native bytes and current version. Four refusals per package cover a mismatched sequence, wrong catalog pin, revoked package and modified envelope. The expected refusal requires exit 1, empty stdout and the generic error. The aggregator rejects missing, malformed or reused pins. Only checks and digests enter the reports. No private keys, signed packages or module binaries are uploaded. Operational restore and independent review remain separate.

Per ciascuno dei 90 provider su x86-64 e ARM64, la CI usa una chiave temporanea e la libreria effettivamente installata. Controlla offerta firmata, manifesto, contenuto nativo e versione. Per ogni pacchetto verifica quattro rifiuti con sequenza errata, impronta errata, pacchetto revocato e contenuto alterato. Sono richiesti codice 1, uscita standard vuota e messaggio generico. L’aggregazione respinge impronte mancanti, malformate o riutilizzate. I rapporti contengono solo verifiche e impronte. Le prove operative di ripristino e la revisione indipendente restano separate.

## r582 · Catalog history and operator rollback on Linux

The Plugins page now offers **Aggiornamenti plugin firmati (Linux)**. Supply an absolute path to the owner-only request above. A blank state path previews the signed offers without checking history. An explicit state directory requires the exact recorded sequence and pin. The panel runs in the background, shows offered and installed versions, the library digest and package count, and never grants execution, changes state or installs a plugin.

Keep one dedicated local directory per feed and channel. Use a trusted parent and an empty directory owned by the service with mode 0700. Use canonical absolute paths for the policy and modules. Place state outside the modules and outside any backup restore target. Include the packages directory. Verify the initial pin independently. Only the owner initializes a new feed. A check verifies the current catalog. After reviewing a newer pin and sequence, advance explicitly.

```sh
multi-backup-plugin-catalog --initialize-state "$STATE" "$FIRST_REQUEST"
multi-backup-plugin-catalog --check-state "$STATE" "$FIRST_REQUEST"
multi-backup-plugin-catalog --advance-state "$STATE" "$NEW_REQUEST"
multi-backup-plugin-catalog --check-state "$STATE" "$NEW_REQUEST"
```

The tracker locks the directory, binds the channel, policy path, module path and platform, then checks the inventory and all selected packages. It rejects missing or corrupt state, conflicting equal sequences, partial verification, invalid signatures and stale offers. Retrying the identical pin is safe. Writes use a private file, synchronization and atomic replacement. Stop for inspection after a crash or directory mismatch. Compare the last known pin with independent records before recovery. Never reinitialize to suppress a failure. A restored older disk image, compromised owner or untrusted clock requires independent verification. Local state alone cannot detect those events. Standalone previews and administrative installation are separate operations.

### Revert a module

Keep the previous signed package externally before updating. Suspend scheduling and drain workers. Review the current policy and both publisher keys. Retain the trusted verification key for the installed manifest during key rotation. Approve only the exact desired destination and permitted roles. If the previous key has been revoked, stop and use the separately controlled removal and clean installation procedure after incident review. A failed operation can leave the installed module unapproved until the owner reviews policy. Never automatically restore an authorization.

```sh
multi-backup-native plugins dynamic-rollback --module-root "$MODULES" --policy "$POLICY" \
  --source-root "$SAVED_PACKAGES" --host "$TRUSTED_HOST" --module "$ID" \
  --previous-digest "$CURRENT" --digest "$SAVED" --confirm-target "ROLLBACK:$ID:$CURRENT:$SAVED"
```

Both digests identify library bytes. The package source holds the provider directory with its manifest, detached signature and library. Use a trusted local filesystem supporting atomic directory exchange. An update strictly increases the numeric version. A rollback strictly decreases it, requires a new exact confirmation and keeps the catalog sequence unchanged. A shared task lease prevents replacement. The broker checks the installed signature and destination policy under lock, probes the staged library in a separate process and checks both packages again. Inspect the receipt and rescan before restarting work. After a post-exchange failure, inspect the installed digest and transaction directory before retrying. Restoring plugin code does not undo data or schema changes.

## r582 · Cronologia e ripristino dei plugin su Linux

Nella pagina Plugin aprire **Aggiornamenti plugin firmati (Linux)** e inserire il percorso assoluto della richiesta privata. Senza cartella di stato si ottiene un’anteprima senza verifica storica. Con la cartella si controllano la sequenza e l’impronta già registrate. Il pannello confronta le versioni in background, mostra l’impronta della libreria e il numero di pacchetti verificati. Non installa moduli né modifica le autorizzazioni.

Per ogni catalogo e canale usare una cartella locale vuota, privata del servizio, con permessi 0700, fuori dai moduli e dai percorsi di ripristino. Usare percorsi assoluti canonici e indicare i pacchetti. Verificare l’impronta iniziale tramite un canale indipendente. I comandi sopra inizializzano una sola volta, controllano la versione registrata, accettano una sequenza superiore dopo la revisione e ricontrollano lo stato.

Il controllo blocca la cartella durante l’operazione e verifica piattaforma, canale, percorsi, firme, inventario e pacchetti. Rifiuta sequenze precedenti, impronte discordanti a parità di sequenza, verifiche incomplete e stato mancante o danneggiato. Ripetere la stessa verifica è sicuro. La sostituzione del file è atomica. Dopo un’interruzione fermarsi e confrontare lo stato con un registro esterno. Evitare di reinizializzare la cartella per superare un errore. Il ripristino di un intero disco a una data precedente, un account compromesso o un orologio errato richiedono verifiche indipendenti.

Conservare il vecchio pacchetto firmato prima dell’aggiornamento. Sospendere la pianificazione e attendere che i processi terminino. Mantenere la chiave attendibile per verificare il manifesto installato e autorizzare solo la destinazione esatta con i ruoli necessari. In caso di chiave revocata fermarsi e valutare una rimozione e una nuova installazione dopo la revisione dell’incidente. Un errore può lasciare il modulo esistente senza autorizzazione. Riesaminare la politica prima di riattivarlo.

Usare il comando di rollback sopra con le impronte delle due librerie, la cartella dei pacchetti conservati e il processo di verifica fidato. Serve un filesystem locale con scambio atomico delle cartelle. L’aggiornamento richiede una versione superiore, il rollback una inferiore. La sequenza del catalogo rimane invariata. Il gestore blocca le modifiche durante i lavori attivi e verifica firma, autorizzazioni e integrità prima e dopo la prova del modulo. Controllare la ricevuta e ripetere l’inventario prima di riavviare i lavori. In caso di errore dopo lo scambio controllare l’impronta installata e la cartella della transazione. Il rollback del codice lascia invariati i dati e gli schemi.
