# r655 · Offline role operations / Prove operative isolate

[Source r654](https://github.com/desalvo/multi-backup/commit/5e3d610a839c2cca847d42dbb72c0fbddf8eed8f) · [Production CI](https://github.com/desalvo/multi-backup/actions/runs/52899735887) · [Integrated RC](https://github.com/desalvo/multi-backup/actions/runs/52899735996) · [Early RC3](https://github.com/desalvo/multi-backup/actions/runs/52899735660)

## English

The r654 release passed the two [PVE container restores](https://github.com/desalvo/multi-backup/actions/runs/52899735660/job/163823893652) and the [Windows laboratory signing checks](https://github.com/desalvo/multi-backup/actions/runs/52899735660/job/163823893673). The signed RC3 evidence covers 284 roles on 90 independent modules. Of the 118 restricted roles, 28 had a positive provider operation in that release. This additional offline suite requires an operation with actual data and checked output for every restricted role. It preserves the [two-generation recovery tests](QUALIFICATION_R646.md) and [paired build verification](QUALIFICATION_R647.md).

### Local observations

On Linux x86-64, cycle `38fdd5cb776192333972c0d82dac1a52` exercised 33 B-In, 25 B-Out, 25 R-In and 35 R-Out operations. The 118 stock identities and route restrictions matched the signed RC3-roles.json (SHA-256 `26e4450017d6b2423b3738cd115c7ef369b8c3213e08d53ea42f68468747a36b`). Each module is installed with a fresh disposable local policy and signature. The original CLI, worker and server came from the RC3 Debian 13 packages. All data was generated locally. Results are observations by the operator of a disposable runner. They cannot establish a trusted vendor session or a field installation.

| Provider group | Operations | Original binary | Test build | Negative provider requests |
|---|---:|---:|---:|---:|
| Box, Dropbox, Google Drive, OneDrive, pCloud, GCS, kDrive | 28 | 28 | 0 | 133 |
| Azure Files, B2, OCI, MEGA, Proton Drive, Storj, iCloud, AFS | 32 | 28 | 4 | 110 |
| BeeGFS, DAOS, dCache, GPFS, OrangeFS, XRootD, FC, Proxmox | 32 | 5 | 27 | 103 |
| Seafile, Sia, GitHub | 9 | 9 | 0 | 43 |
| AD, CMIS, GitLab, Google Workspace, Microsoft 365, SQL Server, Xen, oVirt, PBS | 17 | 17 | 0 | 54 |
| **Total** | **118** | **87** | **31** | **443** |

The 114 successful administrator tasks include permission, confirmation, modified request, revocation, completion and replay checks. Four isolated writes (AFS and iCloud B-Out and R-Out) require HTTP 403 with the actual approved request and a separate successful CLI execution. For every modeled operation the original signed worker must also reject the test endpoint, adding 31 separate refusal checks. A refusal alone does not establish which kernel check was reached. GitHub B-In only prepares the repository for R-Out. PBS only exercises offline R-Out.

### Scope and recovery limits

* Stateful HTTPS and command fixtures exercise client request handling, encryption, integrity, conflict handling and readback. GitHub uses actual local Git repositories and fsck. No paid account, public repository creation, vendor IAM, ACL or multi-client behavior is inferred.
* The archive adapters consume bounded generated exports. Verify the archive and recovered bytes. Native application startup and database import are separate. PVE and oVirt use simulated APIs, and virtual recovery creates new offline images. The separate r654 PVE container results cover the published templates.
* Separate source trees model six mounted storage services on tmpfs, AFS on ramfs and FC topology with a regular file. Only FC offline image R-Out uses the original FC binary. The local AFS setup used a private path under /run and both isolated clients had private ext4 journals. Hosted jobs use a private /mnt view and the runner's persistent filesystem. No raw device write, hardware attestation or cross-node lock is authorized.
* In an initial local rebuild, Cargo reused paths shared by two workspaces. Module reconciliation rejected eight collisions. A debug kDrive binary exceeded the 16 MiB module limit. Discard that attempt. Keep the two target directories separate and use release builds for unmodified CI modules. Retain the size limit.

The rebuilt x86-64 control cycle `45a56d1e8c276be439619e243d2a543a` used separate stock output, stripped the debug kDrive library before signing and reused the eight test models. Its counts matched the first cycle. Nine R-Out receipt digests were deterministic across runs. Recheck all roles with strict disposable TLS chains, synthetic oVirt authorization outside the process arguments, and individual checksums over the cycle and the complete row. This detects accidental splicing. The checksum does not authenticate a worker. Receipt uniqueness applies within each cycle.

### Repetition and acceptance

Run the [read-only workflow](../.github/workflows/qualification-roles.yml) on an authorized full CI push. It rebuilds from the trigger commit on native x86-64 and ARM64 Ubuntu. On each disposable machine reconcile 35 providers against the catalog and migration inventory. Use fresh mount and network namespaces per provider, loopback only, private trust, a scrubbed environment and an unprivileged user without capabilities. Never install test clients, trust anchors or model binaries on an operator system. Never upload keys, profiles, payloads, endpoints or request logs. The report keeps only public IDs, counts, runtime and receipt hashes. A compromised runner could forge local observations. Compare both reports against the exact run, attempt, architecture and commit before accepting the Linux pair. Reject missing roles, duplicate receipts, mismatched module hashes, relabeled models, extra fields, mixed cycles and any incorrect route.

Require the full production and integrated workflows, current independent review, package integrity and stable signing checks separately. The [release policy](RELEASE_QUALIFICATION_POLICY.json) allows software laboratories. Absent physical hardware alone does not veto release. The service catalog still has 166 bounded roles and 118 restricted roles. A service promotion requires native roundtrip, applicable hardened server route, authorization and recovery evidence for that scope. The RC3 laboratory certificate and temporary MB-58 exception grant no stable signing trust or stable risk acceptance. No release, host change, service grant or production deployment is authorized by this profile.

## Italiano

La r654 ha superato i due recuperi dei container PVE e i controlli sulla firma Windows di laboratorio. Il profilo precedente comprende 90 moduli indipendenti e 284 ruoli. Per 28 dei 118 ruoli limitati era già documentata almeno un’operazione positiva sul fornitore. Questa prova aggiunge operazioni con dati e verifica dei risultati per ciascuno dei 118, conservando i controlli sulle due generazioni e sulle due build.

### Risultati locali

Su Linux x86-64 il ciclo indicato sopra ha verificato 33 acquisizioni, 25 scritture di backup, 25 letture per recupero e 35 ripristini. Le 118 impronte originali e i vincoli di instradamento coincidono con il registro firmato della RC3. La tabella riporta 87 esiti positivi con binari pubblicati e 31 con moduli di laboratorio. Ogni installazione usa una firma e una politica locali effimere. CLI, esecutore e server provengono dai pacchetti Debian 13 della RC3. I dati sono generati localmente.

Per le 114 operazioni amministrative verificare autorizzazione, conferma, integrità della richiesta, revoca, stato finale e rifiuto della ripetizione. Per le scritture B-Out e R-Out di AFS e iCloud verificare il rifiuto HTTP 403 della richiesta approvata e il successo da CLI isolata. Ai 443 rifiuti previsti per i singoli ruoli si aggiungono 31 rifiuti dei moduli originali sugli ambienti simulati. Il rifiuto da solo non identifica il controllo del kernel raggiunto. GitHub B-In prepara soltanto la sorgente. PBS copre il ripristino offline.

### Limiti e ripetibilità

* I servizi HTTPS e i client simulati verificano richieste, cifratura, conflitti, integrità e rilettura. GitHub utilizza repository Git locali e fsck. Restano da verificare sul servizio le identità, le autorizzazioni e gli accessi concorrenti.
* Gli archivi applicativi sintetici consentono di confrontare i dati recuperati. L’importazione nei database e l’avvio delle applicazioni richiedono prove distinte. PVE e oVirt usano API simulate. I risultati sui due template PVE pubblicati restano quelli della r654.
* I sei filesystem distribuiti usano tmpfs, AFS usa ramfs e Fibre Channel usa una topologia simulata con un file ordinario. Per FC il ripristino offline dell’immagine usa il modulo originale. Il test locale AFS usa un percorso privato sotto /run. I registri persistenti delle scritture isolate risiedono su ext4. La CI prevede una vista privata di /mnt. Nessuna scrittura su dispositivi fisici.
* Nel primo confronto della ricompilazione il controllo ha rilevato otto collisioni fra i percorsi Cargo condivisi e il modulo kDrive di debug eccedeva i 16 MiB. La sessione è scartata. Usare directory di compilazione indipendenti e il profilo release per i moduli originali della CI, mantenendo il limite.

Il secondo ciclo x86-64 ha riprodotto i conteggi con programmi e moduli ricompilati separatamente. Prima della firma sono stati rimossi i simboli di debug di kDrive. Sono stati riutilizzati gli otto modelli. Nove ricevute R-Out hanno impronte deterministiche uguali nelle due esecuzioni. Ripetere le prove con verifica TLS rigorosa, autorizzazione sintetica oVirt fuori dagli argomenti del processo e impronte che associano ogni riga al ciclo. Le impronte consentono di rilevare scambi accidentali. L’identità del processo richiede controlli indipendenti.

Il workflow in sola lettura richiede un push autorizzato con CI completa. Verificare su Ubuntu x86-64 e ARM64 lo stesso commit, la stessa esecuzione e lo stesso tentativo. Ogni macchina temporanea riconcilia 35 moduli con i cataloghi. Isolare i montaggi e la rete, consentire solo loopback, eliminare privilegi e credenziali ereditati. Conservare solo identificativi pubblici, conteggi e impronte. Scartare prove parziali, ricevute riutilizzate, campi aggiuntivi, moduli sostituiti e percorsi errati. Un esecutore compromesso può falsificare le osservazioni locali.

La politica ammette la qualifica software in laboratorio anche in assenza di hardware fisico. Per la stabile restano separati CI integrata e di produzione, revisione indipendente, integrità, firme attendibili e trattamento di MB-58. La deroga RC3 e il certificato di laboratorio non autorizzano la stabile. I 166 ruoli con ambito operativo delimitato e i 118 limitati ai dati di prova mantengono le autorizzazioni precedenti. Per ampliare l’ambito servono operazioni native, controlli delle autorizzazioni e delle vie amministrative applicabili e prove di recupero. Nessuna pubblicazione o modifica agli host.
