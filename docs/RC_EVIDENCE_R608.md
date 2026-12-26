# r608 · Windows agent and Unix service / Agente Windows e servizio Unix

> Historical baseline. The current [trial procedure](TECHNICAL_RC.md) requires 34 cases and 21 comparisons, including two NTFS denials before signing.
>
> Riferimento storico. La [prova attuale](TECHNICAL_RC.md) richiede 34 casi e 21 confronti, inclusi due rifiuti locali NTFS prima della firma.

## English

The native Windows job imports a disposable Linux filesystem built from the same commit, checks the image digest, runs PostgreSQL 16 on loopback and calls the Linux server's real registry and HTTPS handlers. Synthetic age ciphertext replaces the external AFS producer. A private NTFS directory hands off one-time enrollment data, case identifiers and outcomes. Only the native Windows processes send the signed requests, upload and reconciliation over verified HTTPS. The Linux harness checks the actual SQL rows, leases, object bytes and decryption. Successful reconciliation must keep both copies. Only a valid committed upload receipt allows local removal.

The 32 cases include wrong CA, expired/reissued leases, revoked devices, ACK loss, truncation, changed metadata, changed ciphertext, collision and replay. The Unix-only suite retains all 34 cases, including two POSIX-only file checks. Windows ACL and sharing tests remain separate. The CI guest has no provisioned trust, production keys or data. The guest and scratch directory are removed after the test. The public receipt excludes enrollment material. Require a completed same-source run before claiming success. No physical separation or access to a production AFS cell is implied.

## Italiano

Il processo Windows usa un disco NTFS privato e comunica su HTTPS con il server Linux compilato sullo stesso sorgente. PostgreSQL 16 è confinato al laboratorio. La directory di scambio inizializza il dispositivo con credenziali effimere e trasporta i risultati dei test. Le richieste firmate, il caricamento e il confronto transitano sulla connessione TLS. Il server controlla le righe SQL, le scadenze, il contenuto e la decifratura. Il confronto preserva entrambe le copie, anche quando si perde la conferma.

I 32 casi includono CA errata, scadenze, riemissione, revoche, perdita di conferma, troncamento, alterazioni, collisioni e replay. I due controlli specifici di permessi e collegamenti Unix restano nella suite originale da 34 casi. I controlli ACL e di condivisione Windows sono separati. Si usa un archivio cifrato di prova senza contattare una cella AFS. L’ambiente temporaneo viene eliminato a fine lavoro. Il risultato è valido solo dopo il completamento sul commit indicato. Nessun segreto compare nella ricevuta.

### r609 · Guest prerequisites / Prerequisiti del laboratorio

The first Windows run built and imported the image but its restricted search path excluded runuser. Verify the executable during image construction and use the explicit system administration directory. PostgreSQL still runs as its unprivileged user.

La prima prova ha importato l’immagine ma si è fermata prima dell’avvio del database. La ricerca di runuser include ora la directory amministrativa di sistema e la creazione dell’immagine ne controlla la presenza. PostgreSQL resta privo di privilegi amministrativi.

### r610 · Native file owner / Proprietario dei file nativi

The r609 guest reached real TLS uploads. Its first negative reconciliation did not reach the server. An elevated Windows runner can create files with the Administrators group as owner. Provision and read back the owner and protected allow list for every temporary input, including the upload sequence. Require a sequence increment and a real server response even for expected denials. Never repair customer ACLs at runtime.

Il laboratorio r609 ha completato caricamenti TLS ma il primo confronto negativo non ha raggiunto il server. Il laboratorio ora imposta e rilegge proprietario e ACL degli input temporanei. Anche i casi negativi richiedono l’avanzamento del contatore e il riscontro del server. Le autorizzazioni dei file utente restano invariate.

## r611 · Continuous evidence / Verifiche automatiche

### English

The signed package matrix now runs each provider's own Rust library tests on both native Linux architectures. It archives the signed manifest, signature and module with age, verifies the archive, rejects a second identity, restores to a fresh directory, refuses overwrite and compares all three files. A separate install must load the restored binary using the original policy and digest. The aggregate rejects missing or repeated ciphertext digests, changed manifests, missing denial evidence and empty suites. These disposable signing keys cannot authorize production.

The software gate requires the Windows guest, a targeted control report and 21 additional B-In/R-Out labs. Redis, etcd, SQLite and ClickHouse use temporary databases or services. The other 17 cover artifact handoffs, including two synthetic forge layouts. They do not authenticate to operator accounts. The SQLite job covers the native route only. Each result names the real binary and test script digest. A different binary built for another matrix must be matched independently. Failure of one case leaves it pending and fails the gate.

The control map in [AGID_AUTOMATION.json](AGID_AUTOMATION.json) binds all 18 internal families to official document hashes, sections, page numbers and specific tests. Each must run and report actual assertions on a clean checkout. The report links to the digest used by the independent reviewer and includes no raw logs. It supplies evidence for the named scenarios. It cannot certify regulatory compliance, replace the distinct independent review, turn synthetic service tests into production proof or promote a module automatically.

### Italiano

La matrice firmata esegue le suite dei singoli provider su Linux x86_64 e AArch64. Verifica e ripristina con age i tre file del pacchetto, confronta i byte, installa la copia in una seconda directory ed esige l’accettazione dell’host nativo. Sono obbligatori i rifiuti della chiave errata e della sovrascrittura. Le firme di prova non autorizzano il rilascio.

La verifica software richiede il laboratorio Windows, il rapporto sui controlli e 21 prove aggiuntive di acquisizione e ripristino. Redis, etcd, SQLite e ClickHouse usano basi dati o servizi temporanei. Altri 17 casi riguardano il trasferimento di artefatti, inclusi due formati sintetici per repository Git. SQLite copre solo il percorso nativo. Impronte diverse richiedono riscontri distinti. Un errore resta visibile anche se le altre prove riescono.

Per ciascuna delle 18 famiglie la mappa collega allegato, impronta, sezione e pagina a prove eseguibili. Il rapporto distingue gli esiti automatici dalla revisione indipendente, che resta obbligatoria sul digest indicato. Non vengono caricati log grezzi, chiavi o archivi del laboratorio.

### Reproduce / Riproduzione

```bash
sha=$(git rev-parse HEAD)
out=$(mktemp -d)
python3 scripts/ci/agid-automation.py --commit "$sha" --output "$out/controls.json"
python3 scripts/ci/agid-review-index.py --commit "$sha" --output "$out/index.json"
python3 scripts/ci/check-agid-security.py --require-complete
```

The last check intentionally blocks pending reviews. L’ultimo controllo resta bloccante in presenza di revisioni pendenti.

### Production records / Registrazioni di produzione

Retirement checks accept independent candidates and fully evidenced modules. A promotion requires operational coverage of every approved role. Each of the three evidence fields must identify its kind, provider id, complete roles, production scope, run and job IDs, receipt SHA-256 and source SHA-256 from qualification_source in check-dynamic-migration.py. The source fingerprint covers the tracked Git trees for Rust, server, desktop, scripts, tests and workflows. A declared record is a structural check only. Review the referenced signed evidence separately. The historical notes and CI-only keys are insufficient.

I controlli di rimozione dei percorsi statici riconoscono i moduli indipendenti in entrambe le fasi. La promozione richiede tutti i ruoli e tre riscontri strutturati con identificativi della prova, impronta della ricevuta e del sorgente. I controlli sulla struttura non verificano da soli l’autenticità delle attestazioni. Le note storiche e i firmatari temporanei restano esclusi.

### r612 · Isolated XML checks / Verifiche XML isolate

The [r611 runner](https://github.com/desalvo/multi-backup/actions/runs/51928356377/job/160551481397) installed the XML parser in the user site. The libvirt subprocess runs Python with `-I`, so it could not import that parser. Use a disposable virtual environment for the complete control job. Check the import under `-I` before compiling Rust. Preserve the refusal of DTDs, entities, oversized documents and unsupported devices. The environment and all private test outputs stay outside the uploaded directory. Every failure still blocks the job.

Il [runner r611](https://github.com/desalvo/multi-backup/actions/runs/51928356377/job/160551481397) ha installato il parser XML nella directory utente, esclusa da Python con `-I`. La verifica usa ora un ambiente virtuale temporaneo e controlla l’importazione in modalità isolata prima di compilare Rust. Restano obbligatori i rifiuti di DTD, entità, file troppo grandi e dispositivi non ammessi. L’ambiente e gli output privati restano fuori dalla cartella dei rapporti. Un errore interrompe il controllo.

For local reproduction, activate the environment before running the three commands above. Per riprodurre le verifiche, attivare l’ambiente prima dei tre comandi precedenti.

```bash
env_dir=$(mktemp -d)
python3 -m venv "$env_dir/assurance-env"
source "$env_dir/assurance-env/bin/activate"
python3 -I -m pip --require-virtualenv install -r requirements.txt 'PyYAML>=6,<7' 'packaging>=24.2,<27'
python3 -I -c 'from defusedxml import ElementTree'
```

### r612 · CephFS acceptance / Collaudo CephFS

The [r611 three-node lab](https://github.com/desalvo/multi-backup/actions/runs/51928356377/job/160551481920) verified RGW and stopped during client provisioning when EPEL mirrors failed to return matching metadata. The disposable Tentacle pod now uses the same pinned age 1.4 Linux archive as the Ubuntu acceptance job. Verify the archive length and hash before extraction and both executable hashes inside the pod before use. Reject pre-existing destinations. Disable EPEL only on the remaining client package transactions. Keep all CephFS, metadata, RBD, quorum and encryption tests mandatory.

Nella [prova a tre nodi r611](https://github.com/desalvo/multi-backup/actions/runs/51928356377/job/160551481920) RGW ha superato la verifica, poi i mirror EPEL non hanno fornito i metadati richiesti. Il pod temporaneo Tentacle usa la stessa coppia di eseguibili age 1.4 del laboratorio Ubuntu. Si verificano dimensione e impronta prima dell’estrazione, si rifiutano destinazioni esistenti e si riconfrontano i due file nel pod prima dell’uso. EPEL è escluso solo per le operazioni DNF del client di prova. Restano obbligatori i collaudi CephFS, metadati, RBD, quorum e cifratura.
