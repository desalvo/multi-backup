# Multi Backup 0.1.0 · Unsigned technical RC / RC tecnica non firmata

## English

Laboratory use only. Use disposable isolated hosts with trusted administrators, synthetic data and separate keys. Preserve independent backups. Do not deploy, sign, publish, run against production accounts or enable automatic cleanup of real backups. This trial authorizes no release. It does not certify high availability, production keys, live cloud accounts, physical hardware or AgID compliance.

1. Match the repository, development branch and full source commit to the successful **Integrated candidate verification (no publication)** run. Compare the downloaded artifact digest to the digest shown by GitHub. From the extracted directory run `sha256sum --strict -c SHA256SUMS` on Linux. An internal digest detects corruption but cannot authenticate an unsigned download by itself.
2. Check schema 2 in `TECHNICAL-SCOPE.json` against `RC-MANIFEST.json`. Read `lab_qualified` for laboratory coverage. Use `lab_only` exclusively with synthetic fixtures. For service trials use only `service_eligible` under the exact stated limits. Keep signature, digest, role and authorization checks. A lab result grants no access.
3. The compiled catalog covers 37 providers. The other 53 use source-bound evidence with per-provider scope and source identity. The package matrix exercises 90 Linux modules on x86-64 and ARM64 with temporary CI keys. Installation, rejection tests and encrypted package recovery cannot establish live provider success. The separate 21 recovery fixtures cover four disposable services and 17 exported artifacts. The installers do not include a trusted production catalog of 90 signed modules.
4. Test recovery into a new destination. Stop on mismatched hashes, unsupported exclusive publication or paths containing colons (including some Unix Maildir archives). Keep the original data. Use a compatible isolated reader for legacy material after checking names. Do not weaken path validation. The monitoring REST status schema is now 2 with aggregate counts. Cluster and database endpoints return only grouped counters.
5. The Windows test uses native NTFS and a Windows client with a disposable Linux PostgreSQL 16 peer. It does not test every Windows filesystem, WAN or production topology. A local permission or hard-link denial must leave the request counter unchanged. An established agent with missing, corrupt or aliased counter state requires operator recovery.

## Italiano

Usare solo host isolati e sacrificabili, amministratori fidati, dati sintetici e chiavi dedicate. Conservare copie indipendenti. Sono esclusi distribuzione, firma, pubblicazione, account di produzione e pulizia automatica di backup reali. La prova non attesta alta disponibilità, firme di produzione, cloud reale, hardware fisico o conformità AgID.

1. Confrontare repository, ramo e commit completo con la verifica integrata GitHub conclusa con successo. Verificare l’impronta del download indicata da GitHub. Nella directory estratta eseguire su Linux `sha256sum --strict -c SHA256SUMS`. Le impronte interne rilevano alterazioni dei file e da sole non autenticano un download privo di firma.
2. Confrontare lo schema 2 di `TECHNICAL-SCOPE.json` con `RC-MANIFEST.json`. Consultare `lab_qualified` per la copertura di laboratorio. Usare `lab_only` esclusivamente con dati sintetici. Per le prove sui servizi utilizzare solo `service_eligible` entro i limiti specificati. Mantenere i controlli di firma, impronta, ruolo e autorizzazione. La qualifica di laboratorio non concede accessi.
3. Il catalogo compilato copre 37 moduli. Per gli altri 53 valgono i limiti e le prove vincolate ai singoli sorgenti. La matrice dei 90 moduli Linux x86-64 e ARM64 usa chiavi temporanee. Installazione, prove di rifiuto e ripristino cifrato dei pacchetti non dimostrano l’operatività dei servizi reali. Le 21 prove dedicate usano quattro servizi temporanei e 17 esportazioni. Gli installer non distribuiscono un catalogo di produzione firmato dei 90 moduli.
4. Ripristinare in una destinazione nuova. Fermarsi in caso di impronte errate, filesystem senza creazione esclusiva o nomi contenenti due punti, inclusi alcuni archivi Maildir Unix. Conservare i dati originali. Per il pregresso usare un lettore compatibile isolato dopo aver verificato i nomi. Mantenere i controlli sui percorsi. Lo stato REST usa lo schema 2 e soli aggregati. Le risposte cluster e database riportano solo contatori.
5. La prova Windows usa NTFS nativo e un client Windows con un servizio Linux e PostgreSQL 16 temporaneo. Altri filesystem, WAN e topologie produttive richiedono validazione specifica. Un rifiuto locale per permessi o collegamenti fisici deve lasciare invariato il contatore. Per un agente già inizializzato il recupero del contatore mancante, corrotto o condiviso richiede un operatore.

## Installation checks / Controlli di installazione

On Windows check the x64 Visual C++ runtime and Git for Git LFS. On macOS use the matching architecture. The r629 app requires Homebrew xz and its biometric adapter exceeds the stated OS minimum. For subsequent trials check all seven executables in the installed app with the command below. Verify native restore separately. The check covers direct imports and deployment targets only.

Su Windows verificare il runtime Visual C++ x64 e Git per Git LFS. Su macOS scegliere la propria architettura. La r629 dipende da xz di Homebrew e l’adattatore biometrico richiede una versione di macOS superiore al minimo dichiarato. Per le prove successive controllare tutti e sette i binari installati con il comando seguente dal checkout corrispondente. La verifica riguarda dipendenze dirette e versione minima. Provare a parte il ripristino nativo.

```sh
python3 -I scripts/ci/stage-macos-helpers.py --arch "$(uname -m)" --bundle "/Applications/Multi Backup Rust Preview.app"
```

## Trial boundaries / Limiti della prova

The unsigned RC covers 284 roles in the Linux laboratory. Of these, 166 retain their bounded scope (92 compiled and 74 expansion). The additional 118 roles on 35 modules qualify for synthetic lab data only. This includes R-Out on GitHub and PBS. Verify full and incremental recovery on the native local store, plus offline media recovery through Proxmox, PBS and oVirt. Keep Preview restrictions for actual services. An installed plugin can reject an invalid request even when its live operation is unavailable.

Keep the audit directory private and owner-only. Read SERVER_TRIAL_R614.md before upgrading. PostgreSQL enforces a shared limit of 100 concurrent sessions across replicas. Use trusted administrators and plan secure log rotation.

La RC non firmata copre 284 ruoli nel laboratorio Linux. Restano 166 ruoli a perimetro circoscritto (92 del catalogo compilato e 74 di espansione). I 118 ruoli aggiuntivi su 35 moduli sono qualificati solo su dati sintetici, incluso R-Out per GitHub e PBS. Verificare il recupero del completo e dell’incrementale sull’archivio locale nativo e il recupero offline dei supporti tramite Proxmox, PBS e oVirt. Mantenere i limiti Preview per i servizi reali. Un modulo installato può respingere una richiesta errata anche quando l’operazione reale non è disponibile.

Riservare la directory dei log di audit all’utente di servizio. Leggere SERVER_TRIAL_R614.md prima di aggiornare. PostgreSQL applica il limite di 100 sessioni simultanee fra tutte le repliche. Usare amministratori fidati e predisporre la rotazione protetta dei log.

For the joint check, retain all eight original ZIPs and follow [the verification procedure](QUALIFICATION_R647.md). The 118 additional roles stay in Preview on actual services.

Per il controllo congiunto conservare gli otto ZIP originali e seguire [la procedura di verifica](QUALIFICATION_R647.md). I 118 ruoli aggiuntivi restano in Preview sui servizi reali.

## CI recovery / Ripresa della CI

On a runner cancellation, wait for the integrated run to finish and rerun its **source** job with all dependent jobs. This recreates all trial evidence for one attempt. Recheck the new receipts and package checksums. A successful standalone installer cannot replace a missing integrated installer.

Se GitHub annulla un job, attendere la fine del ciclo integrato e ripetere il job **source** con tutti i dipendenti. Il nuovo tentativo rigenera insieme le prove della RC. Verificare le nuove ricevute e le impronte del pacchetto. Il risultato di una build separata resta escluso dall’assemblaggio.

Each intermediate artifact name starts with `try-N-` for the current attempt N. This isolates same-name files left by previous retries. The verifier checks the complete set of directories before removing the prefix locally. The gate, manifest, scope and run-specific test receipts bind the source, run and attempt. The compiled catalog records the source and run. Native and LXC receipts identify the source. Their attempt is selected by the artifact name. See [offline verification](RC_VERIFICATION_R619.md) in the repository before opening the installers.

Il prefisso `try-N-` separa gli artefatti intermedi dei singoli tentativi. I controlli verificano che tutte le directory appartengano al tentativo N prima di rimuovere il prefisso nella copia locale. Il controllo finale, il manifesto, il perimetro e le ricevute delle prove specifiche del ciclo riportano sorgente, esecuzione e tentativo. Il catalogo riporta sorgente ed esecuzione. Le ricevute native e LXC identificano il sorgente. Il nome dell’artefatto ne seleziona il tentativo. Prima di aprire gli installer consultare la [verifica offline](RC_VERIFICATION_R619.md) nel repository.

## Historical verification / Verifica storica

Verify the original r618 bundle with r619 (8af07d3e677264f688bc502abec5c4a8dd1c7382). Its role inventory predates the new readbacks. Use the checkout matching each subsequent trial to validate its AI review digests and provider scope.

Per lo ZIP originale r618 usare il verificatore e la politica della r619. Per le prove successive usare il checkout della singola prova per verificare le impronte delle revisioni IA e i limiti dei moduli.
