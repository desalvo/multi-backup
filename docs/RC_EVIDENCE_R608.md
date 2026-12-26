# r608 · Windows agent and Unix service / Agente Windows e servizio Unix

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
