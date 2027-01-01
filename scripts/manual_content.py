# -*- coding: utf-8 -*-
"""Editorial content: user workflows, not development history."""

LABELS = {
  "IT": {
    "guide": "MANUALE D'USO E AMMINISTRAZIONE",
    "filename": "Multi-Backup-Manuale-Utente-IT.pdf",
    "contents": "Indice",
    "intro": "Proteggi i dati. Verifica le copie. Riparti quando serve. Una guida pratica per operatori e amministratori.",
    "procedure": "Come procedere",
    "note": "Da ricordare",
    "fixture": "Interfaccia web reale con dati dimostrativi; nessun account reale.",
    "screen": "Schermata dell'applicazione desktop (profilo dimostrativo).",
    "photo": "Illustrazione editoriale da materiale fotografico approvato.",
    "reference": "Appendice",
    "catalog_intro": "Quattro ruoli distinti: acquisizione e destinazione del backup, lettura dell'archivio e destinazione del ripristino.",
    "provider": "Provider / plugin",
    "statuses": {
      "ready": "Disponibile*",
      "preview": "Anteprima",
      "experimental": "Sperimentale",
      "planned": "Previsto",
      "unsupported": "—"
    },
    "catalog_note": "* Disponibile nel perimetro documentato, non per ogni variante del provider. Anteprima: verificare su ambiente isolato. Previsto / —: non usare per operazioni reali. Consultare i profili dei plugin e le procedure del progetto.",
    "catalog_titles": [
      "Compatibilità dei plugin · A",
      "Compatibilità dei plugin · B"
    ]
  },
  "EN": {
    "guide": "USER AND ADMINISTRATOR GUIDE",
    "filename": "Multi-Backup-User-Manual-EN.pdf",
    "contents": "Contents",
    "intro": "Protect your data. Verify your copies. Recover when it matters. A practical guide for operators and administrators.",
    "procedure": "How to proceed",
    "note": "Keep in mind",
    "fixture": "Actual web interface with demonstration data; no real account.",
    "screen": "Desktop application screenshot (demonstration profile).",
    "photo": "Editorial illustration from approved photographic artwork.",
    "reference": "Appendix",
    "catalog_intro": "Four distinct roles: backup source and destination, archive input and restore destination.",
    "provider": "Provider / plugin",
    "statuses": {
      "ready": "Available*",
      "preview": "Preview",
      "experimental": "Experimental",
      "planned": "Planned",
      "unsupported": "—"
    },
    "catalog_note": "* Available within the documented scope, not every provider variant. Preview: validate in isolation. Planned / —: do not use for real operations. Consult project plugin profiles and procedures.",
    "catalog_titles": [
      "Plugin compatibility · A",
      "Plugin compatibility · B"
    ]
  }
}

CHAPTERS = {
  "IT": [
    [
      "Inizia",
      "Scegli come proteggere i tuoi dati",
      "Un'unica strategia, dal portatile al datacenter.",
      [
        "Multi Backup è un progetto gratuito e open source per acquisire dati, conservarli in archivi cifrati, verificarli e recuperare file o insiemi di dati. Puoi utilizzare il client desktop per attività locali oppure un server per la consultazione remota e l'orchestrazione.",
        "Nel backup distinguiamo Backup Input (B-In), acquisizione dalla sorgente, e Backup Output (B-Out), scrittura dell'archivio cifrato nel deposito; nel ripristino Restore Input (R-In), lettura e verifica dell'archivio, e Restore Output (R-Out), restituzione dei dati alla destinazione autorizzata. Non tutti i provider offrono tutti i ruoli."
      ],
      [
        "Definisci cosa non puoi perdere e quanto tempo puoi tollerare senza accesso.",
        "Scegli almeno una copia indipendente dal sistema sorgente.",
        "Prova subito un ripristino e conserva la chiave fuori dallo storage."
      ],
      "Il risultato di un backup è utile soltanto se può essere letto e ripristinato.",
      [
        "photo",
        0
      ]
    ],
    [
      "Inizia",
      "Installazione e primo accesso",
      "Desktop, server o client remoto: scegli il punto di partenza.",
      [
        "Su macOS verifica la ricevuta della propria architettura e Gatekeeper. Per i candidati Developer ID consulta docs/APPLE_SIGNING.md. Per il desktop usa il pacchetto della piattaforma (macOS, Windows o Linux) disponibile nelle distribuzioni del progetto. Verifica provenienza e SHA-256 prima di installarlo. Sul server configura l'identità di cifratura, il deposito persistente e una connessione HTTPS.",
        "Il client mobile accede al server: non è un agente che acquisisce i dati del telefono. Usa una connessione attendibile."
      ],
      [
        "Installa l'applicazione e avviala con un profilo utente dedicato.",
        "Apri Vault e chiavi; crea o recupera l'identità e proteggila con password.",
        "Nella Dashboard controlla le cartelle configurate e apri Backup o Storage chunk."
      ],
      "Non importare una chiave sconosciuta né affidare l'unica copia delle credenziali al computer protetto.",
      [
        "screen",
        "desktop-dashboard.png"
      ]
    ],
    [
      "Uso quotidiano",
      "Il primo backup",
      "Dalla sorgente alla copia protetta.",
      [
        "La pagina Backup gestisce il lavoro locale; per repository GitHub autorizza l'accesso tramite le credenziali richieste e scegli una directory di destinazione con spazio sufficiente. Per sorgenti di file montate usa il plugin adatto nella sezione Storage chunk.",
        "Un lavoro interrotto può essere ripreso quando la modalità lo permette. Non rinominare o eliminare lo staging durante una ripresa."
      ],
      [
        "Seleziona la sorgente o il profilo e verifica i permessi di lettura.",
        "Imposta il percorso di output e l'identità prevista; avvia Start nuovo backup.",
        "Leggi avanzamento e risultato; usa Resume senza rinominare soltanto per il lavoro compatibile."
      ],
      "Controlla lo spazio libero e prova il ripristino; il 100% di avanzamento da solo non è prova di integrità.",
      [
        "screen",
        "desktop-backup.png"
      ]
    ],
    [
      "Uso quotidiano",
      "Storage a chunk e catene",
      "Un archivio logico, molti file, copie incrementali.",
      [
        "Uno store a chunk conserva contenuti cifrati e manifest logici; i dati identici possono essere riutilizzati. Scegli zstd (predefinito), xz/LZMA2, gzip o nessuna compressione alla creazione. La scelta vale per lo store.",
        "Il backup completo costituisce una base; l'incrementale usa un genitore identificato. Non eliminare manualmente i blocchi di una catena."
      ],
      [
        "Apri Storage chunk, specifica un percorso nuovo e il destinatario age.",
        "Usa Crea storage v1, quindi scegli la sorgente e crea un backup logico.",
        "Aggiorna l'elenco, visualizza Informazioni e dimensioni della catena e verifica l'integrità."
      ],
      "Per cambiare compressore crea uno store distinto; non riscrivere i chunk esistenti.",
      [
        "screen",
        "desktop-storage.png"
      ]
    ],
    [
      "Uso quotidiano",
      "Archivi, ricerca e protezione",
      "Trova la copia giusta prima di intervenire.",
      [
        "In Archivi puoi consultare i backup protetti e selezionare il set da utilizzare. In Storage chunk il browser logico consente di vedere i percorsi interni e le informazioni della catena; Proteggi backup impedisce le operazioni di eliminazione previste dal prodotto.",
        "La protezione logica non equivale a immutabilità hardware. Un amministratore del filesystem può aggirarla."
      ],
      [
        "Aggiorna l'elenco e seleziona il backup desiderato.",
        "Verifica data, etichetta, contenuti e integrità; proteggi le copie importanti.",
        "Usa anteprima retention e GC prima di liberare spazio."
      ],
      "Rimuovi una protezione soltanto dopo autorizzazione e conferma; non cancellare a mano i file interni.",
      [
        "screen",
        "desktop-archives.png"
      ]
    ],
    [
      "Uso quotidiano",
      "Ripristino completo e selettivo",
      "Recupera in una directory nuova, senza sovrascrivere l'originale.",
      [
        "Il ripristino richiede l'identità age originale e un archivio integro. Puoi recuperare tutto il backup oppure una selezione di file o directory; il server crea l'export sul proprio filesystem.",
        "Per verificare senza sostituire i dati di produzione, usa una destinazione temporanea separata e confronta i file recuperati."
      ],
      [
        "Apri Ripristina o il browser dello store, seleziona l'archivio e Verifica integrità.",
        "Indica una directory nuova, seleziona i file e avvia Ripristina o Restore selezione.",
        "Controlla contenuto, dimensioni e permessi; trasferisci nella destinazione finale solo dopo verifica."
      ],
      "Non tutti i plugin ripristinano direttamente su un provider; consulta la tabella in appendice.",
      [
        "screen",
        "desktop-restore.png"
      ]
    ],
    [
      "Uso quotidiano",
      "Archivi portabili e manutenzione",
      "Sposta le copie, non i problemi.",
      [
        "Lo store permette export ZIP64 multivolume, import in una directory nuova, esportazione age compatibile e copia verificata dello storage. L'indice cifrato identifica i volumi attesi; verifica ogni volume prima di usare il set.",
        "La retention conserva le copie previste; la garbage collection elimina soltanto i blocchi divenuti orfani dopo il purge e il periodo di grazia."
      ],
      [
        "Seleziona un backup e Esporta ZIP64; conserva indice e tutte le parti insieme.",
        "Importa in uno store nuovo e verifica il contenuto con la chiave originale.",
        "Prima di una cancellazione controlla dipendenze, protezioni e Anteprima spazio liberabile."
      ],
      "Non usare la copia manuale di alcuni chunk come archivio portabile.",
      [
        "diagram",
        [
          "Store cifrato",
          "Indice + volumi",
          "Verifica",
          "Nuovo store"
        ]
      ]
    ],
    [
      "Connettori",
      "Il catalogo dei plugin",
      "Associa sorgente e destinazione per l'operazione richiesta.",
      [
        "Apri Plugin per scegliere la coppia compatibile. Le voci locali POSIX, NFS, SMB, SSHFS, CephFS, GlusterFS, Lustre e GPFS via NFS/SMB usano mount preparati dall'operatore. WebDAV dispone anche di profili HTTPS dedicati.",
        "I connettori per blocchi, database, hypervisor e servizi cloud richiedono credenziali e profili specifici; una voce elencata non rende disponibile qualsiasi tipo di restore."
      ],
      [
        "Verifica il ruolo B-In/B-Out oppure R-In/R-Out nella tabella in appendice.",
        "Configura la sorgente montata o il profilo privato e testa su dati non critici.",
        "Avvia il backup, conserva il manifest e verifica il recupero su una nuova destinazione."
      ],
      "La copia di file regolari non garantisce da sola ACL, xattr, snapshot consistenti o database applicativi.",
      [
        "screen",
        "desktop-plugins.png"
      ]
    ],
    [
      "Connettori",
      "File, NAS e object storage",
      "Conserva i dati su filesystem locali o remoti.",
      [
        "Per NFS, SMB, CephFS, GlusterFS, Lustre, SSHFS e GPFS prepara il mount esatto e controlla che non sia una directory locale vuota. I profili S3 richiedono endpoint, bucket, chiavi autorizzate e TLS verificato; Ceph RGW, MinIO e RustFS richiedono la verifica del comportamento specifico.",
        "Per AFS usa il profilo di volume e le credenziali previste. I dump e le acquisizioni a livello di file hanno requisiti differenti."
      ],
      [
        "Monta la sorgente in sola lettura o usa uno snapshot consistente ove disponibile.",
        "Configura il plugin e l'output cifrato; limita banda e parallelismo se supportati.",
        "Verifica l'archivio e ripristina in un filesystem nuovo; controlla i metadati richiesti."
      ],
      "Non montare una destinazione non attendibile come amministratore del server; non assumere compatibilità S3 completa.",
      [
        "diagram",
        [
          "File / NAS",
          "Plugin",
          "Cifratura",
          "Store / S3"
        ]
      ]
    ],
    [
      "Connettori",
      "GitHub e Cloud Drive",
      "Proteggi repository e documenti condivisi.",
      [
        "Per GitHub scegli account/organizzazione e directory di backup. L'accesso a repository, LFS, metadati e asset dipende dai permessi effettivi. I segreti GitHub non sono esportabili in chiaro; conserva separatamente le credenziali di ripristino.",
        "Il catalogo distingue accesso personale, misto e amministrativo (utilizzo delegabile), indipendentemente da B-In, B-Out, R-In, R-Out e READY. Backup cifrato e restore sono funzionalità comuni ai contesti autorizzati; l’accesso a una risorsa condivisa non autorizza gli archivi altrui. La nuova policy del core è in collaudo: la console server usa ancora i profili condivisi configurati dall’operatore; non sono ancora disponibili credenziali personali e deleghe persistenti per i job. Per Dropbox, Google Drive, iCloud, OneDrive, ownCloud, Nextcloud e Box il browser remoto usa una configurazione rclone privata. Navigazione e download sono normalmente in sola lettura; upload e delete richiedono abilitazione esplicita. Per il backup di file singoli usa i comandi dedicati cloud-file-import, cloud-file-upload e cloud-file-recover, con SHA-256 atteso indipendente, destinatario/identità age, configurazione privata, --max-bytes e --rate-bps opzionale. Sono supportati anche i profili backup-only HDFS (Kerberos, privacy) e Alfresco (WebDAV HTTPS); non il ripristino nativo di ACL e revisioni. L'upload crea un nome casuale e verifica la rilettura, senza garanzia atomica del provider."
      ],
      [
        "Autorizza il servizio con i permessi minimi e conserva il profilo fuori dagli archivi.",
        "Nella console Cloud Drive seleziona provider e cartella, quindi esplora il contenuto.",
        "Per un backup ZIP64 usa ispezione e ripristino autenticati; non confondere file remoti e manifest logici."
      ],
      "iCloud può richiedere 2FA; i provider cloud non offrono tutti le stesse operazioni atomiche.",
      [
        "screen",
        "web-cloud-drives-fixture.png"
      ]
    ],
    [
      "Connettori",
      "Database e consistenza applicativa",
      "Una copia dei file non sostituisce un backup del database.",
      [
        "PostgreSQL/Patroni, MySQL/MariaDB/Galera e Oracle usano profili dedicati: dump logico, acquisizione fisica o conservazione dei media RMAN secondo la modalità disponibile. WAL/binlog e PITR richiedono una base e una sequenza continua dei log.",
        "Il backup di una macchina che ospita un database non garantisce il recupero transazionale senza una procedura coerente."
      ],
      [
        "Prepara account di backup dedicato e spazio per dump o log.",
        "Scegli il metodo supportato, crea il backup e conserva i metadati di consistenza.",
        "Ripristina su una nuova istanza isolata; verifica schema, query e punto temporale prima dello switch."
      ],
      "Il restore fisico Oracle/PDB/CDB e le topologie distribuite richiedono qualificazione specifica; non promuovere un dump a prova di PITR.",
      [
        "diagram",
        [
          "Database",
          "Base consistente",
          "WAL / binlog",
          "Istanza di prova"
        ]
      ]
    ],
    [
      "Connettori",
      "GitHub, SSH e cloud DAV",
      "Identità fissate e archivi cifrati con recupero verificato.",
      [
        "GitHub: il comando github-repository-backup acquisisce un singolo repository autorizzato con Git mirror, tentativo completo LFS e metadati in due archivi age. github-repository-restore-offline controlla il nome del repository, verifica Git fsck in staging privato e pubblica una nuova directory. LFS non vuoto, organizzazioni private e creazione remota restano da qualificare.",
        "SSH: ssh-backup legge un file con dimensione e hash indipendenti. ssh-output-backup/restore supportano archiviazione cifrata in una nuova directory remota, host key fissata, banda limitabile e rilettura; il profilo sftp non usa shell, richiede un nodo Unix. Non è restore plaintext remoto.",
        "ownCloud/Nextcloud: cloud-dav-backup/restore verifica prodotto e stato HTTPS alla stessa origine DAV, poi usa PUT condizionale e GET indipendente con chiave age. Limite di banda via profilo o CLI; nessuna sovrascrittura. Revisioni, ACL e dati delle applicazioni non sono inclusi."
      ],
      [
        "Autorizza il singolo account o repository, salva i profili in file privati e verifica la CA o host key.",
        "Scegli una nuova destinazione e imposta i limiti di trasferimento.",
        "Verifica la ricevuta e prova il ripristino in una directory nuova."
      ],
      "Le operazioni sono CLI dedicate; il dispatcher generico e il restore remoto in chiaro non vengono abilitati automaticamente. Staging Git locale privato; nessun token nei comandi o nei log.",
      ["diagram",["Sorgente","Identità fissata","Archivio age","Rilettura"]]
    ],
    [
      "Connettori",
      "Macchine virtuali, SAN e cluster",
      "Acquisisci entità con identità e snapshot verificati.",
      [
        "PVE/PBS, VMware e oVirt usano profili e formati specifici: inventario, media di backup o esportazione secondo il provider. RBD e iSCSI richiedono snapshot o device isolati. Per NVMe/TCP il percorso dedicato accetta solo namespace esterni quiescenti e read-only, NQN/NSID/WWID e SHA-256 indipendenti, e recupera un file immagine in una directory nuova. Fibre Channel è in anteprima: richiede un LUN read-only a percorso singolo, WWPN initiator/target, LUN, WWID, lunghezza e SHA-256 verificati; non scrive sui LUN. Il ripristino raw verso namespace NVMe/TCP o LUN FC predisposti e completamente azzerati è in anteprima: richiede conferma esplicita, esclusività e rilettura. Multipath e provisioning automatico non sono qualificati; il percorso LVM è descritto nel capitolo seguente.",
        "Kubernetes, OpenShift/OKD e KubeVirt consentono l'esportazione dei manifest selezionati con token a privilegi minimi, paginazione limitata e frequenza API configurabile; non acquisiscono automaticamente Secret, dischi VM, PVC o etcd."
      ],
      [
        "Seleziona l'identità stabile del guest, LUN o risorsa; verifica che sia la sorgente corretta.",
        "Crea uno snapshot o export coerente prima di leggere; usa permessi read-only quando possibile.",
        "Ripristina su una nuova entità, controlla il boot o il servizio prima di collegarlo alla rete."
      ],
      "Non scrivere su LUN o VM esistenti; verifica i ruoli e i limiti in appendice.",
      [
        "diagram",
        [
          "VM / LUN",
          "Snapshot",
          "Archivio",
          "Nuova entità"
        ]
      ]
    ],
    [
      "Connettori",
      "RBD, PBS e Kubernetes: archivi e risorse",
      "Percorsi dedicati senza sovrascrittura; RBD e Service Kubernetes collaudati.",
      [
        "RBD: il ruolo b-out del modulo rbd firmato crea una nuova immagine che contiene solo l'archivio age, senza mapping. La ricevuta privata conserva FSID, pool, nome e ID immutabile dell'immagine, byte e SHA256; il ruolo r-in verifica identità, padding e digest prima del recupero in nuova directory. Il ripristino di un disco raw resta un percorso distinto.",
        "PBS: il ruolo b-out del modulo pbs firmato invia un'immagine di ciphertext age con gruppo host casuale, snapshot fissato, limite di banda e due identità distinte. La rilettura tramite client ufficiale e la verifica age devono riuscire prima della ricevuta. I dati non vengono mai inviati in chiaro; non equivale a restore di VM/CT o WORM.",
        "Kubernetes: cluster-restore-services ricrea solo Service ClusterIP interni in namespace diverso, con conferma esplicita, token RBAC dedicato, dry-run e POST create-only. Non conserva IP assegnati, UID, status, annotazioni o riferimenti al proprietario; nessun avvio workload e nessun dato PVC."
      ],
      [
        "Usa profili e ricevute privati, con credenziali autorizzate per la singola operazione.",
        "Conferma la nuova destinazione e applica i limiti di trasferimento.",
        "Controlla il risultato e prova il ripristino su una destinazione nuova."
      ],
      "RBD e Service ClusterIP hanno superato i laboratori reali dedicati; PBS resta Preview. OKD/OpenShift, multipath e ripristino VM/CT completi non sono certificati.",
      ["diagram",["Sorgente","Cifratura / manifest","Destinazione nuova","Verifica"]]
    ],
    [
      "Connettori",
      "iSCSI, CephFS, S3 e OpenAFS",
      "Percorsi di backup e ripristino distinti, con identità verificata.",
      [
        "iSCSI: B-In da LUN read-only con IQN, LUN, seriale, byte e digest fissati. Il ripristino raw crea una nuova LUN locale TGT. B-Out/R-In su filesystem ext4/XFS dedicato già montato usa il modulo iscsi firmato tramite dynamic-execute nei ruoli b-out/r-in, profilo privato, limite di banda e checksum pubblicato dopo la rilettura. Non montare simultaneamente filesystem locali da più initiator.",
        "CephFS: il percorso montato per file ordinari e archivio cifrato è collaudato sul laboratorio reale Rook con tre OSD. Il percorso PAX con ACL/xattr è separato. S3: importazione di oggetti versionati e archivio cifrato con Object Lock COMPLIANCE sono collaudati con MinIO e Ceph RGW; bucket non protetti e restore plaintext non sono qualificati.",
        "OpenAFS: il backup FULL/incrementale di volume con vos e il recupero su nuovo volume sono stati verificati con cella, Kerberos, VLDB e volserver reali. Il modulo e la fixture restano identici alla revisione collaudata. I ruoli di archivio montato sono ancora in anteprima."
      ],
      [
        "Configura il profilo appropriato e verifica l'identità della sorgente.",
        "Crea archivi cifrati distinti, senza sovrascrittura.",
        "Rileggi e prova il ripristino in una destinazione nuova."
      ],
      "Le qualifiche sono specifiche per operazione e configurazione; non implicano HA, multipath, ACL generiche o provisioning automatico.",
      ["diagram",["Sorgente","Identità","Archivio age","Rilettura"]]
    ],
    [
      "Connettori",
      "Fibre Channel e LVM: sorgenti e destinazioni",
      "Separa il trasporto SAN dalla gestione dei volumi logici.",
      [
        "B-In FC raw: presenta al nodo Linux un LUN quiescente read-only, con WWPN initiator/target, LUN, WWID, lunghezza e SHA-256 indipendenti. B-In LVM: prepara uno snapshot RO con UUID di VG/LV e digest; per FC+LVM vincola anche tutti i device FC sottostanti. L'immagine cifrata si recupera in una directory nuova.",
        "B-Out e R-In: monta un filesystem ext4/XFS dedicato su LUN FC diretto oppure LV (anche su FC). Usa il modulo firmato fc o lvm tramite dynamic-execute con i ruoli b-out/r-in. Scrittura di soli archivi age nuovi, rilettura e verifica, marker SHA-256 finale e limite di banda configurabile.",
        "LVM non clustered e cluster-local usano VG locali; shared-exclusive e HA-exclusive richiedono un VG DLM/sanlock e un lock LV esclusivo. Per cluster-shared, il B-In raw richiede sempre lock esclusivo dello snapshot; B-Out/R-In condivisi in anteprima richiedono GFS2 lock_dlm, VG DLM, quorum Corosync e STONITH configurato. Mai ext4/XFS con attivazione condivisa. L'amministratore deve garantire fencing effettivo; il controllo non lo sostituisce."
      ],
      [
        "Prepara snapshot o filesystem su nodo autorizzato; non usare un volume di sistema.",
        "Fissa UUID, identità FC, mountpoint e chiave in configurazioni private; verifica il profilo e il lock.",
        "Esegui il backup e controlla la ricevuta; ripristina in una nuova directory, non su un device esistente."
      ],
      "Anteprima: il comando lvm-restore-new-lv può creare un LV nuovo in un VG locale con conferma esplicita, senza sovrascrivere. Il recupero FC raw su LUN nuova completamente vuota è in anteprima; provisioning automatico, ripristino raw clustered, multipath, fencing automatico e failover cluster non sono qualificati. Il nodo Linux esegue l'I/O; i client remoti non montano direttamente SAN.",
      ["diagram",["FC / disco","PV / VG / LV","Snapshot o mount","Archivio age"]]
    ],
    [
      "Connettori",
      "Mail server e Tape Library",
      "Due supporti specializzati per archivi e conservazione.",
      [
        "Il plugin Dovecot/Cyrus acquisisce un export immutabile preparato e attestato dall'operatore tramite SSH con host key fissata. Sono verificati hash e dimensione. L'helper dovecot-export.sh usa dsync; cyrus-cold.py prepara e recupera un'istanza a singola partizione da una copia a freddo. Discovery e dispatch agent non sono automatici.",
        "Tape usa un volume LTFS montato dall'operatore: inventario delle ricevute con tape-list, scrittura/rilettura dell'archivio age e verifica con barcode confermato."
      ],
      [
        "Prepara l'export mailbox o monta il volume LTFS esatto e controlla il barcode.",
        "Esegui il profilo mail-server dynamic-execute B-In o tape-write / tape-read con la chiave corretta.",
        "Verifica SHA-256 e decifratura; prova la rilettura su un'area locale nuova."
      ],
      "Per più cartucce usa tape-span-plan, write, read e assemble con piano cifrato conservato separatamente. Su Linux tape-robot-inventory rileva slot e drive tramite mtx, con seriale SCSI verificato; tape-robot-load/unload richiedono barcode, slot, drive e conferma EXCLUSIVE:SERIALE:BARCODE:SLOT:DRIVE:load|unload. Smonta LTFS e isola tutti gli altri initiator prima del movimento; il lock è solo locale. Il fine nastro automatico e WORM fisico non sono gestiti. La qualifica release usa test software e simulatori; la compatibilità con hardware fisico specifico non è implicita.",
      [
        "photo",
        1
      ]
    ],
    [
      "Amministrazione",
      "Chiavi, vault e anti-ransomware",
      "Tieni una copia che il sistema compromesso non può cancellare.",
      [
        "Vault e chiavi gestisce la protezione dell'identità age; sul desktop usa una password robusta e, dove disponibile, lo sblocco biometrico. Esporta una copia protetta della chiave e conservala separatamente.",
        "Il vault locale e S3 WORM sono strumenti distinti: la protezione locale non sostituisce un deposito indipendente. Per S3 verifica Object Lock, retention e permessi di cancellazione."
      ],
      [
        "Apri Vault e chiavi; crea o sblocca la chiave e conserva una copia offline.",
        "Configura il deposito separato e verifica l'accesso senza privilegi distruttivi.",
        "Crea, elenca e verifica uno snapshot; prova il restore da una copia indipendente."
      ],
      "Perdere la chiave originale rende inaccessibili gli archivi cifrati.",
      [
        "screen",
        "desktop-vault.png"
      ]
    ],
    [
      "Amministrazione",
      "Pianificazione e controllo del carico",
      "Proteggi le sorgenti senza saturare rete e dischi.",
      [
        "Configura numero di lavori concorrenti, thread per job, banda in byte/s e soglie CPU/RAM ove supportate. I controlli CPU/RAM sono cooperativi; le politiche non equivalgono a limiti hardware. I budget di trasferimento sono per job salvo specifica indicazione; tape condivide la banda tra copia e rilettura checksum, l'API cluster consente un limite richieste/s.",
        "Le opzioni --input-max-transfer-bps e --output-max-transfer-bps agiscono sui flussi supportati; per le destinazioni montate può servire staging cifrato locale. Non tutti i flussi di verifica o metadati sono limitati."
      ],
      [
        "Stima finestra di backup e throughput disponibile; imposta limiti prudenziali.",
        "Scagliona le attività e controlla durata, errori e spazio temporaneo.",
        "Adatta retention e frequenza usando risultati e restore di prova, non solo il throughput."
      ],
      "Nel pannello Cluster, limiti aggregati, scegli direzione, gruppo, alias e quote facoltative; salva o rimuovi con autorizzazione offline. Il pannello mostra job attivi/in riconciliazione e banda prenotata, non misurata. In alternativa per i job filesystem del cluster usa configure-endpoint-budget source|destination GRUPPO MAX_JOB|- MAX_BPS|- ALIAS... dalla console amministratore. Associa percorsi sorgente esatti o ID storage destinazione, anche multipli, allo stesso gruppo. I limiti sono opzionali, indipendenti dai job; la banda è una quota logica di lettura, non traffico fisico. Per rimuovere una policy usa due trattini senza alias; arresta prima i job coinvolti. Il comando storico configure-storage-budget conserva il proprio comportamento. Con PostgreSQL usa alias agent:ID sorgente, agent:spool destinazione o cloud:NOME per la console cloud (anche ispezione e restore ZIP64). Sono quote payload server/rclone, non I/O del server remoto o traffico fisico. IOPS, altri restore e job autonomi non sono coperti. Se un processo muore, verifica che abbia cessato ogni I/O prima di usare list-endpoint-transfers e release-endpoint-transfer TICKET FENCED.",
      [
        "diagram",
        [
          "Finestra",
          "Limiti per job",
          "Monitoraggio",
          "Verifica"
        ]
      ]
    ],
    [
      "Amministrazione",
      "Console server e accesso mobile",
      "Consulta gli archivi e gestisci il recupero da browser.",
      [
        "Usa l'URL HTTPS configurato e accedi con l'account autorizzato. Archivi logici elenca i backup autenticati; la sezione Esportazione selettiva ricostruisce i file sul server. Audit, Cloud Drive e cluster dipendono dalle autorizzazioni e dalla configurazione.",
        "Il client responsive consente l'accesso da smartphone/tablet: non avvia un backup dei contenuti locali del dispositivo."
      ],
      [
        "Accedi al server, aggiorna Archivi logici e seleziona il backup.",
        "Seleziona i file da esportare e fornisci l'autorizzazione di recupero se richiesta.",
        "Controlla il risultato nella directory di export del server e chiudi la sessione."
      ],
      "La UI può mostrare funzioni non abilitate per quel server; non condividere token o autorizzazioni offline.",
      [
        "screen",
        "web-archives-fixture.png"
      ]
    ],
    [
      "Amministrazione",
      "Installare il server in Proxmox LXC",
      "Un container sostituibile, uno storage persistente.",
      [
        "Carica nello storage CT Templates di Proxmox l'archivio Debian 12 o 13 amd64 distribuito dal progetto. Crea un CT non privilegiato, senza nesting, con rete, DNS e disco separato dimensionato per i backup.",
        "Avvia il CT e apri la console: multi-backup-setup propone nuova installazione o recupero. HTTPS diretto è il default; HTTP per proxy esterno, locale e gateway mTLS sono alternative."
      ],
      [
        "Carica il template .tar.zst, crea il CT e aggiungi i mount persistenti.",
        "Esegui multi-backup-setup; scegli origin, allowlist e certificato.",
        "Opzionale: installa la chiave SSH pubblica e usa multi-backup-enable-ssh; apri l'URL configurato."
      ],
      "Conserva chiave age e registry fuori dal CT. Usa multi-backup-https configure per cambiare certificato o accessi.",
      [
        "diagram",
        [
          "Template CT",
          "Setup",
          "HTTPS / proxy",
          "Storage persistente"
        ]
      ]
    ],
    [
      "Amministrazione",
      "Server in VM, container e Kubernetes",
      "Scegli il deployment in base alla tua infrastruttura.",
      [
        "Il server può essere installato come servizio Linux, immagine OCI oppure mediante manifest Kubernetes/Helm. Usa volumi persistenti, secret separati, policy di rete e un gateway HTTPS. OpenShift/OKD ha manifest dedicati per UID assegnato dalla SCC.",
        "Su Kubernetes configura namespace, PVC, origin pubblico e secret TLS, quindi esamina i manifest prima di applicarli. Il wizard Kustomize prepara un overlay; non applica da solo le risorse."
      ],
      [
        "Prepara identità, hash admin, storage persistente e DNS.",
        "Configura ingress/gateway e segreti, quindi installa il servizio.",
        "Verifica healthz/readyz, login e un ripristino; controlla la persistenza dopo restart."
      ],
      "Un deployment con più repliche non è automaticamente HA; richiede DB condiviso, storage qualificato e fencing.",
      [
        "diagram",
        [
          "Browser",
          "Gateway TLS",
          "Server",
          "PVC / DB"
        ]
      ]
    ],
    [
      "Amministrazione",
      "HTTPS, identità e accesso",
      "Autentica utenti e limita la superficie esposta.",
      [
        "Il setup LXC genera un certificato self-signed con SAN sul nome/IP scelto; verifica il fingerprint e installa la fiducia sul client. Puoi importare certificato e chiave PEM da una CA. Per HTTP dietro proxy TLS, autorizza soltanto gli IP, subnet o range del proxy.",
        "Il server supporta login locale, integrazioni LDAP e OIDC configurate e notifiche SMTP(S). Conserva password hash, client secret, CA e token nei file privati. Il gateway interno non deve fornire l'autorizzazione separata al restore."
      ],
      [
        "Imposta HTTPS origin esatto; configura firewall e allowlist IPv4/IPv6.",
        "Configura gli account autorizzati e le eventuali integrazioni LDAP/OIDC con TLS verificato.",
        "Prova login, rifiuto di accessi non autorizzati e notifiche; ruota i segreti secondo policy."
      ],
      "Non esporre la porta interna 8080; il tratto HTTP dal proxy al CT richiede una rete fidata.",
      [
        "diagram",
        [
          "Utente",
          "TLS / firewall",
          "Login",
          "Recovery separato"
        ]
      ]
    ],
    [
      "Amministrazione",
      "Cluster, agenti e monitoraggio",
      "Distribuisci il lavoro senza duplicare i writer.",
      [
        "Il server con PostgreSQL gestisce repliche, catalogo, capacità, job e agenti. Uno storage locale appartiene a un nodo; uno condiviso richiede registrazione esplicita e accesso verificato. Gli agenti devono essere approvati e usare profili autorizzati.",
        "La sezione Cluster, agenti e backup paralleli mostra inventario e job; Monitoraggio e Audit aiutano a individuare problemi. Proteggi anche il database interno con backup separati."
      ],
      [
        "Configura PostgreSQL, identità uniche delle repliche e storage raggiungibili.",
        "Registra e approva gli agenti, verifica profili e limiti di concorrenza.",
        "Controlla lease, job in riconciliazione, stato del database e notifiche."
      ],
      "Un lease scaduto non dimostra che il vecchio writer sia fermo; isola il nodo prima di riprovare il job.",
      [
        "screen",
        "web-cluster-fixture.png"
      ]
    ],
    [
      "Amministrazione",
      "Disaster recovery di VM e CT",
      "Riaggancia i dati senza dipendere dal vecchio path.",
      [
        "Il registry identifica gli store cifrati e le directory registrate. Conserva off-host il registry, la chiave age, i profili, le credenziali e i backup del DB. La nuova istanza può trovare i dati anche se il mount cambia percorso.",
        "Il rilevamento segnala corrispondenze, spostamenti, assenze e duplicati. Un'identità errata o ambigua blocca il recupero: non viene inizializzato automaticamente un nuovo store."
      ],
      [
        "Isola il server originale; riaggancia i filesystem con UID/GID corretti.",
        "Nel setup scegli recover e fornisci chiave e registry originali; controlla il rapporto.",
        "Per cluster trasferisci la proprietà dopo fencing e verifica; riconcilia i job sospesi prima di ripartire."
      ],
      "Il trasferimento automatico di entità raw e il fencing fisico richiedono procedure specifiche; non collegare due writer.",
      [
        "diagram",
        [
          "Vecchia VM isolata",
          "Storage riagganciato",
          "Verifica ID",
          "Nuovo server"
        ]
      ]
    ],
    [
      "Amministrazione",
      "Aggiornamenti, impostazioni e diagnosi",
      "Mantieni l'ambiente ripristinabile anche dopo un aggiornamento.",
      [
        "In Aggiornamenti controlla la versione su GitHub e verifica firma e hash. Per il controllo all’avvio attiva l’opzione in Impostazioni e salva. L’installazione rimane manuale. Su Windows la firma LAB vale per le prove.",
        "Per errori controlla permessi, credenziali, CA, spazio libero, mount esatti e journal del servizio. Una copia protetta della configurazione e una procedura di ritorno sono indispensabili."
      ],
      [
        "Salva configurazione, chiavi e backup del DB; verifica un restore.",
        "Controlla aggiornamenti e SHA-256; applica il pacchetto compatibile a servizio fermo quando richiesto.",
        "Verifica login, catalogo e restore; in caso di regressione usa il rollback documentato."
      ],
      "Non cancellare staging, registry o chiavi per tentare di correggere un errore.",
      [
        "screen",
        "desktop-updates.png"
      ]
    ],
    [
      "Appendice",
      "Riferimento operativo e assistenza",
      "Comandi essenziali, da eseguire con identità e permessi corretti.",
      [
        "multi-backup-setup configura il CT; multi-backup-https configure modifica certificato e allowlist; multi-backup-enable-ssh abilita SSH con chiave pubblica.",
        "multi-backup-native storage list / verify / restore lavorano sullo store cifrato; recovery identify / discover / resolve-root verificano le identità. Usa --root, --identity e --registry secondo il comando; restore richiede anche --id e --destination nuova."
      ],
      [
        "Consulta multi-backup-native senza argomenti per la sintassi completa.",
        "Per assistenza raccogli log e descrizione del problema senza segreti, token o chiavi.",
        "Consulta la documentazione tecnica e le segnalazioni nel repository ufficiale."
      ],
      "Conserva una procedura scritta di restore e verifica periodicamente che sia eseguibile da un altro operatore.",
      [
        "table",
        [
          [
            "Problema",
            "Controllo"
          ],
          [
            [
              "Login rifiutato",
              "Origin HTTPS, account, CA e allowlist"
            ],
            [
              "Storage assente",
              "Mount, permessi, chiave e registry"
            ],
            [
              "Restore fallito",
              "Integrità, spazio, destinazione nuova"
            ]
          ]
        ]
      ]
    ]
  ],
  "EN": [
    [
      "Getting started",
      "Choose how to protect your data",
      "One strategy, from a laptop to the data centre.",
      [
        "Multi Backup is a free, open-source project for capturing data, retaining encrypted archives, verifying them and recovering files or data sets. Use the desktop client for local work or a server for remote browsing and orchestration.",
        "The workflow separates the source (B-In), destination (B-Out), archive input (R-In) and recovery target (R-Out). Providers do not necessarily offer every role."
      ],
      [
        "Identify what you cannot lose and how much downtime you can tolerate.",
        "Choose at least one copy independent of the source system.",
        "Test recovery immediately and keep the encryption key away from the backup media."
      ],
      "A backup is valuable only if it can be read and restored.",
      [
        "photo",
        0
      ]
    ],
    [
      "Getting started",
      "Installation and first access",
      "Desktop, server or remote client: choose your starting point.",
      [
        "On macOS verify the receipt for your architecture and Gatekeeper. For Developer ID candidates see docs/APPLE_SIGNING.md. For desktop use the package for your platform (macOS, Windows or Linux) available from the project. Verify origin and SHA-256 before installation. On the server configure the encryption identity, persistent repository and HTTPS connection.",
        "The mobile client connects to the server; it is not an agent capturing data from your phone. Use a trusted connection."
      ],
      [
        "Install the application and start it using a dedicated user profile.",
        "Open Keys and Vault; create or recover your identity and protect it with a password.",
        "Check configured folders on the Dashboard, then open Backup or Chunk Storage."
      ],
      "Never import an unknown key or keep the only credentials on the protected computer.",
      [
        "screen",
        "desktop-dashboard.png"
      ]
    ],
    [
      "Daily use",
      "Your first backup",
      "From the source to a protected copy.",
      [
        "The Backup page manages local work; for GitHub repositories authorize the requested access and choose a destination directory with sufficient space. For mounted file sources use the appropriate plugin in Chunk Storage.",
        "An interrupted job can be resumed where supported. Do not rename or delete its staging area during a resume."
      ],
      [
        "Choose the source or profile and check read permissions.",
        "Specify the output path and required identity; start a new backup (Start nuovo backup).",
        "Read progress and the final result; use Resume without renaming only for a compatible interrupted job."
      ],
      "Check free space and test restoration; 100% progress alone does not demonstrate integrity.",
      [
        "screen",
        "desktop-backup.png"
      ]
    ],
    [
      "Daily use",
      "Chunk storage and backup chains",
      "One logical archive, many files, incremental copies.",
      [
        "A chunk store retains encrypted content and logical manifests; identical data may be reused. Select zstd (default), xz/LZMA2, gzip or no compression at creation. The setting belongs to the store.",
        "A full backup is a base; an incremental uses an identified parent. Never manually remove the blocks of a chain."
      ],
      [
        "Open Chunk Storage (Storage chunk), specify a new path and the age recipient.",
        "Choose Create storage v1, then choose the source and create a logical backup.",
        "Refresh the list, view chain information and size, and verify integrity."
      ],
      "To change compression, create a separate store; never rewrite existing chunks.",
      [
        "screen",
        "desktop-storage.png"
      ]
    ],
    [
      "Daily use",
      "Archives, browsing and protection",
      "Find the right copy before taking action.",
      [
        "Archives lets you browse protected backups and select the set to use. The logical browser in Chunk Storage displays internal paths and chain information; Protect backup prevents supported deletion operations.",
        "Logical protection is not hardware immutability. A filesystem administrator can bypass it."
      ],
      [
        "Refresh the list and choose the desired backup.",
        "Check its date, label, contents and integrity; protect important copies.",
        "Use retention and garbage collection previews before releasing space."
      ],
      "Remove protection only with authorization and confirmation; do not delete internal files by hand.",
      [
        "screen",
        "desktop-archives.png"
      ]
    ],
    [
      "Daily use",
      "Full and selective restoration",
      "Recover into a new directory without overwriting the original.",
      [
        "Restoration requires the original age identity and an intact archive. Recover an entire backup or selected files and folders; server exports are created on the server filesystem.",
        "To verify without replacing production data, restore to a separate temporary destination and compare the recovered files."
      ],
      [
        "Open Restore or the storage browser, select an archive and verify integrity.",
        "Choose a new directory, select files and start Restore or Restore selection.",
        "Check content, sizes and permissions; transfer to the final target only after verification."
      ],
      "Not every plugin restores directly to a provider; consult the appendix.",
      [
        "screen",
        "desktop-restore.png"
      ]
    ],
    [
      "Daily use",
      "Portable archives and maintenance",
      "Move your copies, not your problems.",
      [
        "The store supports multi-volume ZIP64 export, import into a new directory, compatible age archive export and verified store copying. The encrypted index identifies expected volumes; verify all volumes before using the set.",
        "Retention keeps required backups; garbage collection removes only orphaned blocks after purge and the grace period."
      ],
      [
        "Select a backup and Export ZIP64; keep its index and every part together.",
        "Import into a new store and verify content using the original key.",
        "Before deletion check dependencies, protections and the reclaimable-space preview."
      ],
      "Manually copying a few chunks is not a portable backup.",
      [
        "diagram",
        [
          "Encrypted store",
          "Index + volumes",
          "Verify",
          "New store"
        ]
      ]
    ],
    [
      "Connectors",
      "The plugin catalogue",
      "Match the source and destination to the operation.",
      [
        "Open Plugins to choose a compatible pair. Local POSIX, NFS, SMB, SSHFS, CephFS, GlusterFS, Lustre and GPFS via NFS/SMB use operator-prepared mounts. WebDAV also has dedicated HTTPS profiles.",
        "Block, database, hypervisor and cloud connectors require their own credentials and profiles; a catalogue entry does not imply every recovery method is available."
      ],
      [
        "Check B-In/B-Out or R-In/R-Out in the appendix table.",
        "Configure the mounted source or private profile and test with noncritical data.",
        "Start the backup, retain the manifest and verify recovery to a new target."
      ],
      "Regular-file copying alone does not guarantee ACLs, xattrs, consistent snapshots or application databases.",
      [
        "screen",
        "desktop-plugins.png"
      ]
    ],
    [
      "Connectors",
      "Files, NAS and object storage",
      "Retain data on local or remote filesystems.",
      [
        "For NFS, SMB, CephFS, GlusterFS, Lustre, SSHFS and GPFS prepare the exact mount and confirm it is not an empty local directory. S3 profiles require an endpoint, bucket, authorized keys and verified TLS; validate the specific behaviour of Ceph RGW, MinIO and RustFS.",
        "For AFS use the volume profile and required credentials. Volume dumps and file-level capture have different requirements."
      ],
      [
        "Mount the source read-only or use a consistent snapshot where available.",
        "Configure the plugin and encrypted output; limit bandwidth and concurrency where supported.",
        "Verify the archive and restore to a new filesystem; check required metadata."
      ],
      "Do not mount an untrusted target as server administrator or assume complete S3 compatibility.",
      [
        "diagram",
        [
          "Files / NAS",
          "Plugin",
          "Encryption",
          "Store / S3"
        ]
      ]
    ],
    [
      "Connectors",
      "GitHub and Cloud Drive",
      "Protect repositories and shared documents.",
      [
        "For GitHub choose the account/organization and backup directory. Access to repositories, LFS, metadata and assets depends on actual permissions. GitHub secrets cannot be exported in plaintext; preserve recovery credentials separately.",
        "The catalogue separates personal, hybrid and administrative (delegatable use) access from B-In, B-Out, R-In, R-Out and READY. Encrypted backup and restore are common to authorized contexts; shared storage access does not authorize other users’ archives. The new core policy is under qualification: the server console still uses operator-configured shared profiles; personal credentials and persistent job delegations are not yet available. For Dropbox, Google Drive, iCloud, OneDrive, ownCloud, Nextcloud and Box the remote browser uses private rclone configuration. Browsing and downloads are normally read-only; upload and delete require explicit enablement. For single-file backup use cloud-file-import, cloud-file-upload and cloud-file-recover, with independently pinned SHA-256, age recipient/identity, private configuration, optional --max-bytes and --rate-bps. Backup-only HDFS (Kerberos, privacy) and Alfresco (HTTPS WebDAV) profiles are also available; native ACL and revision restore are not supported. Upload uses a random new name and verified readback, not a provider-side atomic creation guarantee."
      ],
      [
        "Authorize the service with least privilege and keep the profile outside the archives.",
        "In Cloud Drive select provider and folder, then browse the contents.",
        "For a ZIP64 backup use authenticated inspection and restoration; distinguish remote files from logical manifests."
      ],
      "iCloud may require 2FA; cloud providers do not all offer identical atomic operations.",
      [
        "screen",
        "web-cloud-drives-fixture.png"
      ]
    ],
    [
      "Connectors",
      "Databases and application consistency",
      "File copies are not a substitute for database backups.",
      [
        "PostgreSQL/Patroni, MySQL/MariaDB/Galera and Oracle use dedicated profiles: logical dump, physical capture or RMAN media preservation according to the supported mode. WAL/binlog and PITR require a base and uninterrupted log sequence.",
        "Backing up a machine hosting a database does not guarantee transactional recovery without a consistent procedure."
      ],
      [
        "Prepare a dedicated backup account and space for dumps or logs.",
        "Choose the supported method, create a backup and retain consistency metadata.",
        "Restore on a new isolated instance; validate schema, queries and target time before switching."
      ],
      "Physical Oracle/PDB/CDB restore and distributed topologies require specific qualification; a dump alone does not demonstrate PITR.",
      [
        "diagram",
        [
          "Database",
          "Consistent base",
          "WAL / binlog",
          "Test instance"
        ]
      ]
    ],
    [
      "Connectors",
      "GitHub, SSH and cloud DAV",
      "Pinned identities and verified encrypted archive recovery.",
      [
        "GitHub: github-repository-backup imports one authorized repository using a Git mirror, full LFS fetch attempt and separate age metadata archive. github-repository-restore-offline verifies the requested repo name, runs Git fsck in private staging and publishes a new directory. Nonempty LFS, private organizations and remote creation remain unqualified.",
        "SSH: ssh-backup reads one independently size/hash-pinned file. ssh-output-backup/restore use a new remote ciphertext folder, pinned host key, configurable bandwidth and independent readback; SFTP profile is shell-less and requires a Unix node. No remote plaintext restore.",
        "ownCloud/Nextcloud: cloud-dav-backup/restore verifies vendor identity and health on the same HTTPS origin as DAV, then performs conditional PUT and independent GET with age verification. Profile or CLI bandwidth limit, no overwrite. Revisions, ACLs and application data are not included."
      ],
      [
        "Authorize only the selected account or repository, use private profiles and verify CA or host key.",
        "Choose a new target and set transfer limits.",
        "Inspect the receipt and test recovery into a new directory."
      ],
      "Dedicated CLI operations do not enable generic dispatch or remote plaintext restore. Git uses private local staging; no tokens in command arguments or logs.",
      ["diagram",["Source","Pinned identity","Age archive","Readback"]]
    ],
    [
      "Connectors",
      "Virtual machines, SAN and clusters",
      "Capture entities using verified identities and snapshots.",
      [
        "PVE/PBS, VMware and oVirt use specific profiles and formats: inventory, backup media or exports depending on the provider. RBD and iSCSI require snapshots or isolated devices. The dedicated NVMe/TCP path accepts only externally quiesced read-only namespaces with pinned NQN/NSID/WWID, size and independent SHA-256; recovery creates an image file in a new directory. Fibre Channel is a preview requiring a single-path read-only LUN, pinned initiator/target WWPN, LUN, WWID, length and SHA-256. Neither writes to remote LUNs. Raw recovery onto explicitly provisioned fully zero-filled NVMe/TCP or FC targets is preview, requiring exact confirmation, exclusive access and readback. Multipath and automatic provisioning are not qualified; the following chapter covers LVM.",
        "Kubernetes, OpenShift/OKD and KubeVirt can export selected manifests using a least-privilege token, bounded pagination and request pacing; they do not automatically capture Secrets, VM disks, PVCs or etcd."
      ],
      [
        "Select the stable guest, LUN or resource identity; confirm the correct source.",
        "Create a consistent snapshot or export before reading; use read-only access where possible.",
        "Restore into a new entity and validate boot or service before connecting it to the network."
      ],
      "Do not write to existing LUNs or VMs; check roles and boundaries in the appendix.",
      [
        "diagram",
        [
          "VM / LUN",
          "Snapshot",
          "Archive",
          "New entity"
        ]
      ]
    ],
    [
      "Connectors",
      "RBD, PBS and Kubernetes: archives and resources",
      "Dedicated create-only paths; RBD and Kubernetes Services tested.",
      [
        "RBD: signed rbd role b-out creates a new image containing only the age archive, without mapping. The private receipt pins FSID, pool, name, immutable image ID, bytes and SHA256; role r-in verifies identity, padding and digest before recovery to a new directory. Raw guest-disk recovery is separate.",
        "PBS: signed pbs role b-out uploads an age ciphertext image with random host group, pinned snapshot, bandwidth limit and two distinct principals. Official-client readback and age authentication must pass before receipt issuance. No plaintext upload; not full VM/CT recovery or WORM.",
        "Kubernetes: cluster-restore-services recreates only internal ClusterIP Services in a different namespace, with explicit confirmation, separate RBAC token, server dry-run and create-only POST. Assigned IPs, UID, status, annotations and owner references are discarded; no workload starts or PVC data."
      ],
      [
        "Use private profiles and receipts with credentials authorized for the exact operation.",
        "Confirm a new target and apply transfer limits.",
        "Inspect the result and test recovery into a new destination."
      ],
      "RBD and ClusterIP Services passed their genuine dedicated labs; PBS remains Preview. OKD/OpenShift, multipath and full VM/CT recovery are not certified.",
      ["diagram",["Source","Ciphertext / manifest","New destination","Verification"]]
    ],
    [
      "Connectors",
      "iSCSI, CephFS, S3 and OpenAFS",
      "Separate backup and recovery paths with verified identity.",
      [
        "iSCSI: B-In from a read-only LUN with pinned IQN, LUN, serial, bytes and digest. Raw recovery creates a new local TGT LUN. Mounted B-Out/R-In on a dedicated pre-mounted ext4/XFS filesystem uses the signed iscsi module through dynamic-execute roles b-out/r-in, private profile, bandwidth cap and checksum published after readback. Never simultaneously mount local filesystems from multiple initiators.",
        "CephFS ordinary-file and encrypted mounted archive paths are tested on a genuine three-OSD Rook lab. The PAX ACL/xattr path is separate. S3 pinned version import and Object Lock COMPLIANCE ciphertext archives are tested with MinIO and Ceph RGW; unlocked buckets and plaintext remote restore remain unqualified.",
        "OpenAFS volume FULL/incremental vos dump and new-volume recovery were tested with a genuine cell, Kerberos, VLDB and volserver. The adapter and field fixture remain identical to the tested revision. Mounted archive roles remain Preview."
      ],
      [
        "Configure the appropriate profile and verify source identity.",
        "Create separate encrypted archives with no overwrite.",
        "Read back and test recovery to a fresh destination."
      ],
      "Qualification is operation- and configuration-specific, not blanket HA, multipath, generic ACL or automatic provisioning support.",
      ["diagram",["Source","Identity","Age archive","Readback"]]
    ],
    [
      "Connectors",
      "Fibre Channel and LVM: sources and destinations",
      "Separate SAN transport from logical volume management.",
      [
        "Raw FC B-In: expose an externally quiesced read-only LUN to Linux, with pinned initiator/target WWPN, LUN, WWID, independent length and SHA-256. LVM B-In: prepare a read-only snapshot with VG/LV UUIDs and digest; for FC-backed LVM also pin all underlying FC devices. Recover the encrypted image into a new directory.",
        "B-Out and R-In: mount a dedicated ext4/XFS filesystem on a direct FC LUN or LV (including FC-backed LVM). Use the signed fc or lvm module through dynamic-execute roles b-out/r-in. New age archives only, independent readback, final SHA-256 marker and configurable bandwidth limit.",
        "Local and cluster-local LVM use local VGs; shared-exclusive and HA-exclusive require a DLM/sanlock VG with an exclusive LV lock. For cluster-shared, raw B-In always requires exclusive snapshot activation; shared B-Out/R-In preview requires GFS2 lock_dlm, a DLM VG, Corosync quorum and configured STONITH. Never use ext4/XFS with shared activation. Administrators must ensure effective fencing; preflight checks do not replace it."
      ],
      [
        "Prepare a snapshot or filesystem on an authorized node; never use a system volume.",
        "Pin UUIDs, FC identity, mountpoint and key in private configurations; verify profile and lock.",
        "Run the backup and verify the receipt; recover into a new directory, never an existing device."
      ],
      "Preview: lvm-restore-new-lv can create a fresh LV in a local VG with explicit confirmation and no overwrite. Raw FC recovery on a separately provisioned blank LUN is preview; automated provisioning, clustered raw restore, multipath, automated fencing and cluster failover acceptance are not qualified. Linux nodes perform I/O; remote clients do not mount SAN directly.",
      ["diagram",["FC / disk","PV / VG / LV","Snapshot or mount","Age archive"]]
    ],
    [
      "Connectors",
      "Mail servers and Tape Library",
      "Specialized media for archiving and retention.",
      [
        "The Dovecot/Cyrus plugin imports an immutable operator-prepared and attested export through SSH with a pinned host key. Hash and length are verified. The dovecot-export.sh helper uses dsync; cyrus-cold.py captures and recovers a cold single-partition instance. Discovery and agent dispatch are not automatic.",
        "Tape uses an operator-mounted LTFS volume: tape-list inventories receipts, write/read verifies the age archive using the confirmed barcode."
      ],
      [
        "Prepare the mailbox export or mount the exact LTFS volume and check its barcode.",
        "Run the mail-server dynamic-execute B-In or tape-write / tape-read profile with the appropriate identity.",
        "Verify SHA-256 and decryption; test reading into a new local area."
      ],
      "For multiple cartridges use tape-span-plan, write, read and assemble with the encrypted plan kept separately. On Linux tape-robot-inventory discovers slots and drives using mtx with verified SCSI serial; tape-robot-load/unload require barcode, slot, drive and EXCLUSIVE:SERIAL:BARCODE:SLOT:DRIVE:load|unload confirmation. Unmount LTFS and fence every other initiator before moving media; locking is local only. Automatic end-of-medium handling and physical WORM are not managed. Release qualification uses software tests and simulators; compatibility with specific physical devices is not implied.",
      [
        "photo",
        1
      ]
    ],
    [
      "Administration",
      "Keys, vault and ransomware protection",
      "Keep a copy a compromised system cannot erase.",
      [
        "Keys and Vault manages protection of the age identity; on desktop use a strong password and biometric unlocking where available. Export a protected copy of the key and retain it separately.",
        "The local vault and S3 WORM are distinct tools: local protection is not an independent repository. For S3 verify Object Lock, retention and deletion permissions."
      ],
      [
        "Open Keys and Vault; create or unlock your key and retain an offline copy.",
        "Configure a separate repository and verify access without destructive privileges.",
        "Create, list and verify a snapshot; test restoration from an independent copy."
      ],
      "Losing the original key makes encrypted archives inaccessible.",
      [
        "screen",
        "desktop-vault.png"
      ]
    ],
    [
      "Administration",
      "Scheduling and load controls",
      "Protect sources without saturating networks and disks.",
      [
        "Configure concurrent jobs, threads per job, bandwidth in bytes/s and CPU/RAM thresholds where supported. CPU/RAM checks are cooperative rather than hardware limits. Transfer budgets are per job unless stated otherwise; tape shares the budget across copy and checksum readback, while the cluster API supports a requests/s cap.",
        "The --input-max-transfer-bps and --output-max-transfer-bps options apply to supported streams; mounted output may require local encrypted staging. Not every verification or metadata stream is capped."
      ],
      [
        "Estimate the backup window and available throughput; set conservative limits.",
        "Stagger work and monitor duration, errors and temporary disk use.",
        "Adjust retention and frequency using results and test restores, not throughput alone."
      ],
      "In Cluster, aggregate resource policies, choose direction, group, aliases and optional quotas; save or remove with offline approval. The panel displays active/reconciling jobs and reserved, not measured, bandwidth. Alternatively, for cluster filesystem jobs, use configure-endpoint-budget source|destination GROUP MAX_JOBS|- MAX_BPS|- ALIAS... at the administrator console. Group exact source paths or destination storage IDs, including multiple aliases. Optional limits are independent of jobs; bandwidth means logical input, not physical traffic. Remove a policy with two hyphens and no aliases; stop affected jobs first. Legacy configure-storage-budget keeps its behaviour. With PostgreSQL, use source agent:ID, destination agent:spool or cloud:NAME for cloud console operations (including ZIP64 inspection and restore). These are server/rclone payload quotas, not remote host I/O or physical traffic. IOPS, other restores and standalone jobs are not covered. After process death, confirm all I/O has stopped before using list-endpoint-transfers and release-endpoint-transfer TICKET FENCED.",
      [
        "diagram",
        [
          "Window",
          "Per-job limits",
          "Monitoring",
          "Verification"
        ]
      ]
    ],
    [
      "Administration",
      "Web console and mobile access",
      "Browse archives and manage recovery from a browser.",
      [
        "Use the configured HTTPS URL and sign in with an authorized account. Logical archives lists authenticated backups; Selective export reconstructs files on the server. Audit, Cloud Drive and cluster views depend on authorization and configuration.",
        "The responsive client supports smartphone/tablet access; it does not back up local device content."
      ],
      [
        "Sign in, refresh Logical archives and select a backup.",
        "Choose files to export and supply recovery authorization when required.",
        "Check the result in the server export directory and sign out."
      ],
      "The UI may show features disabled on that server; never share tokens or offline approvals.",
      [
        "screen",
        "web-archives-fixture.png"
      ]
    ],
    [
      "Administration",
      "Deploy the server in Proxmox LXC",
      "A replaceable container, persistent storage.",
      [
        "Upload the distributed Debian 12 or 13 amd64 archive to Proxmox CT Templates storage. Create an unprivileged CT without nesting, with network, DNS and separate storage sized for backups.",
        "Start the CT and open its console: multi-backup-setup offers new installation or recovery. Direct HTTPS is default; HTTP for an external proxy, local and hardened mTLS gateway are alternatives."
      ],
      [
        "Upload the .tar.zst template, create the CT and attach persistent mounts.",
        "Run multi-backup-setup; choose origin, allowlist and certificate.",
        "Optional: install your SSH public key and use multi-backup-enable-ssh; open the configured URL."
      ],
      "Keep the age key and registry outside the CT. Use multi-backup-https configure to replace certificates or access rules.",
      [
        "diagram",
        [
          "CT template",
          "Setup",
          "HTTPS / proxy",
          "Persistent storage"
        ]
      ]
    ],
    [
      "Administration",
      "Server in VMs, containers and Kubernetes",
      "Choose the deployment for your infrastructure.",
      [
        "Install the server as a Linux service, OCI image or through Kubernetes/Helm manifests. Use persistent volumes, separate secrets, network policy and an HTTPS gateway. OpenShift/OKD has dedicated manifests for SCC-assigned UID.",
        "On Kubernetes configure namespace, PVC, public origin and TLS secret, then review manifests before applying them. The Kustomize wizard prepares an overlay but does not apply resources itself."
      ],
      [
        "Prepare identity, admin hash, persistent storage and DNS.",
        "Configure ingress/gateway and secrets, then install the service.",
        "Check healthz/readyz, login and test restoration; verify persistence after restart."
      ],
      "Multiple replicas are not automatically HA: shared DB, qualified storage and fencing are required.",
      [
        "diagram",
        [
          "Browser",
          "TLS gateway",
          "Server",
          "PVC / DB"
        ]
      ]
    ],
    [
      "Administration",
      "HTTPS, identities and access",
      "Authenticate users and minimize the exposed surface.",
      [
        "LXC setup generates a self-signed certificate with the chosen hostname/IP SAN; verify its fingerprint and install client trust. Import a PEM chain and key from a CA if desired. For HTTP behind TLS termination, authorize only proxy IPs, subnets or ranges.",
        "The server supports local login, configured LDAP/OIDC integration and SMTP(S) notifications. Keep password hashes, client secrets, CA and tokens private. The internal gateway must never supply separate recovery authorization."
      ],
      [
        "Set exact HTTPS origin; configure firewall and IPv4/IPv6 allowlist.",
        "Configure authorized users and optional LDAP/OIDC integrations with verified TLS.",
        "Test login, denial of unauthorized access and notifications; rotate secrets according to policy."
      ],
      "Never expose internal port 8080; the HTTP hop from proxy to CT needs a trusted network.",
      [
        "diagram",
        [
          "User",
          "TLS / firewall",
          "Login",
          "Separate recovery"
        ]
      ]
    ],
    [
      "Administration",
      "Cluster, agents and monitoring",
      "Distribute work without duplicate writers.",
      [
        "A PostgreSQL-backed server manages replicas, catalogue, capacity, jobs and agents. Local storage belongs to one node; shared storage needs explicit registration and verified access. Agents require approval and authorized profiles.",
        "Cluster, agents and parallel backup displays inventory and jobs; Monitoring and Audit help identify problems. Protect the internal database with separate backups."
      ],
      [
        "Configure PostgreSQL, unique replica identities and accessible storage.",
        "Register and approve agents, verify profiles and concurrency limits.",
        "Monitor leases, jobs requiring reconciliation, database health and notifications."
      ],
      "An expired lease does not prove a writer has stopped; fence the old node before retrying.",
      [
        "screen",
        "web-cluster-fixture.png"
      ]
    ],
    [
      "Administration",
      "VM and CT disaster recovery",
      "Reattach data without depending on its old path.",
      [
        "The registry identifies encrypted stores and registered directories. Keep the registry, age key, profiles, credentials and database backups off-host. A replacement instance can discover data at a different mount path.",
        "Discovery reports matches, moved entities, missing entities and duplicates. An incorrect or ambiguous identity blocks recovery; a new store is never automatically initialized."
      ],
      [
        "Fence the original server; reattach filesystems with correct UID/GID.",
        "Select recover in setup and provide original key and registry; review the report.",
        "For clusters transfer ownership after fencing and verification; reconcile suspended jobs before resuming."
      ],
      "Automatic raw-entity transfer and physical fencing need specific procedures; never connect two writers.",
      [
        "diagram",
        [
          "Old VM fenced",
          "Reattached store",
          "Verify ID",
          "New server"
        ]
      ]
    ],
    [
      "Administration",
      "Updates, settings and troubleshooting",
      "Keep the environment recoverable after an update.",
      [
        "In Updates check GitHub for releases and verify the signature and hash. To check at startup, enable the option in Settings and save. Installation stays manual. The Windows LAB signature is for testing.",
        "For errors check permissions, credentials, CA, free space, exact mounts and the service journal. Keep protected configuration and a rollback procedure."
      ],
      [
        "Save configuration, keys and database backups; verify a restore.",
        "Check updates and SHA-256; apply the compatible package with service stopped when required.",
        "Check login, catalogue and restore; use the documented rollback if a regression occurs."
      ],
      "Do not delete staging, registry or keys in an attempt to fix an error.",
      [
        "screen",
        "desktop-updates.png"
      ]
    ],
    [
      "Appendix",
      "Operational reference and assistance",
      "Essential commands, with the correct identity and permissions.",
      [
        "multi-backup-setup configures the CT; multi-backup-https configure changes certificates and allowlists; multi-backup-enable-ssh enables public-key SSH.",
        "multi-backup-native storage list / verify / restore work on encrypted stores; recovery identify / discover / resolve-root verify identities. Use --root, --identity and --registry as appropriate; restore also requires --id and a new --destination."
      ],
      [
        "Run multi-backup-native without arguments for full syntax.",
        "For assistance collect logs and a problem description without secrets, tokens or keys.",
        "Consult the technical documentation and issue tracker in the official repository."
      ],
      "Keep a written restore procedure and periodically verify that another operator can execute it.",
      [
        "table",
        [
          [
            "Problem",
            "Check"
          ],
          [
            [
              "Login denied",
              "HTTPS origin, account, CA and allowlist"
            ],
            [
              "Storage missing",
              "Mount, permissions, key and registry"
            ],
            [
              "Restore failed",
              "Integrity, free space, new destination"
            ]
          ]
        ]
      ]
    ]
  ]
}

# Detailed workflows inserted into the corresponding chapters.
CHAPTERS["IT"][6:6] = [
  [
    "Uso quotidiano",
    "Esempio pratico: recupero di un documento",
    "Esegui una prova completa prima di affidarti al backup.",
    [
      "Prepara una cartella di esempio con un documento e una seconda directory vuota da usare per il ripristino. In Storage chunk registra la sorgente POSIX e crea un backup con un'etichetta riconoscibile. Non usare dati riservati in una prova condivisa.",
      "Il browser del backup visualizza i percorsi interni e permette di selezionare un singolo file. La verifica dell'integrità e il restore sono operazioni diverse: eseguile entrambe."
    ],
    [
      "Seleziona il backup logico, quindi Verifica integrità.",
      "Seleziona il documento nel browser e scegli Restore selezione, indicando una directory non esistente.",
      "Apri il documento recuperato e confrontalo con l'originale. Ripeti dopo un backup incrementale."
    ],
    "Una prova documentata con esito positivo rende misurabili le procedure di recupero.",
    [
      "screen",
      "desktop-storage.png"
    ]
  ]
]
CHAPTERS["IT"][11:11] = [
  [
    "Connettori",
    "Recuperare un backup dal cloud",
    "Ispeziona l'archivio cifrato, non soltanto i file remoti.",
    [
      "Nel browser Cloud Drive scegli il provider e la directory che contiene bundle.index.age e tutti i part-NNNNNN.zip. La funzione di ispezione usa l'identità originale e verifica l'indice, i volumi e i manifest. I volumi possono richiedere spazio temporaneo locale.",
      "L'amministratore deve abilitare il recupero cloud e la protezione HTTPS, configurare un profilo rclone privato e conservare l'autorizzazione offline separatamente."
    ],
    [
      "Seleziona la directory del backup e avvia l'ispezione.",
      "Scegli uno o più percorsi del manifest verificato e la destinazione nuova sul server.",
      "Fornisci l'autorizzazione al recupero prevista; verifica il contenuto ripristinato."
    ],
    "Il browser responsive può essere usato da telefono o tablet; non è una cattura nativa del dispositivo.",
    [
      "screen",
      "mobile-cloud-drive-fixture.png"
    ]
  ]
]
CHAPTERS["IT"][21:21] = [
  [
    "Amministrazione",
    "Configurare LDAP, OIDC e SMTP",
    "Accesso centralizzato e notifiche controllate.",
    [
      "Configura le integrazioni nel file di ambiente protetto del servizio, usando TLS attendibile. Non inserire password o token direttamente nei manifest pubblici. Per OIDC registra presso l'identity provider il callback HTTPS del server /oidc/callback; limita i subject ammessi. LDAP richiede URL, DN template e lista utenti/gruppo.",
      "SMTP(S) richiede host, porta, modalità TLS (STARTTLS o TLS implicito), mittente, destinatario ed eventuali credenziali protette."
    ],
    [
      "LDAP: imposta MULTI_BACKUP_LDAP_URL, LDAP_USER_DN_TEMPLATE e LDAP_ALLOWED_USERS con il prefisso MULTI_BACKUP_.",
      "OIDC: imposta MULTI_BACKUP_OIDC_ISSUER, OIDC_CLIENT_ID, OIDC_SECRET_FILE e OIDC_ALLOWED_SUBJECTS con lo stesso prefisso.",
      "SMTP: imposta MULTI_BACKUP_SMTP_HOST, SMTP_TLS, SMTP_PORT, SMTP_FROM, SMTP_TO e, se necessario, SMTP_USER/SMTP_PASSWORD_FILE; testa l'invio."
    ],
    "Prima di disabilitare un accesso precedente, verifica il nuovo login e mantieni una procedura di recupero amministrativo.",
    [
      "screen",
      "web-smtp-fixture.png"
    ]
  ],
  [
    "Amministrazione",
    "Monitoraggio, audit e backup del DB",
    "Controlla il servizio e la possibilità di ricostruirlo.",
    [
      "Nella console Monitoraggio genera token REST con scope monitor.read e durata limitata. Conserva il token al momento della creazione, non condividerlo e revocalo se compromesso. Le risposte REST di stato, cluster e database usano lo schema 2 con soli contatori aggregati. Aggiorna i client che leggono dati dei singoli nodi. Configura listener e credenziali dedicati per Prometheus, REST e SNMP e proteggili dalla rete pubblica.",
      "Nella sezione Database interno configura il piano di backup automatico verso S3 WORM COMPLIANCE e controlla storico e standby. Audit è riservato all'amministratore e permette ricerca e paginazione."
    ],
    [
      "Apri Monitoraggio, crea un token con descrizione e scadenza, verifica accesso in sola lettura.",
      "Apri Database e HA, seleziona frequenza e destinazione WORM; esegui Backup database adesso.",
      "Controlla lo storico, esegui un recupero isolato e usa Audit per identificare gli eventi."
    ],
    "Non utilizzare lo stesso segreto per monitoraggio, gestione degli agenti e autorizzazione di recupero.",
    [
      "screen",
      "web-monitoring-fixture.png"
    ]
  ]
]
CHAPTERS["IT"].append([
  "Appendice",
  "Parametri di installazione del server",
  "Riferimento rapido per servizio Linux, OCI e orchestratori.",
  [
    "Imposta le variabili nel file EnvironmentFile del servizio o tramite secret protetti. Per Proxmox il wizard prepara /etc/multi-backup/server.env e le credenziali; non pubblicare questo file. Nei container OCI e Kubernetes il gateway gestisce il TLS esterno.",
    "Il mount dei backup deve essere persistente; la directory degli export deve essere distinta. Il server va eseguito con un account dedicato e privilegi minimi."
  ],
  [],
  "Per il recupero mantieni separatamente MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY e la chiave originale; configura anche i mount e la proprietà degli storage.",
  [
    "table",
    [
      [
        "Variabile (prefisso MULTI_BACKUP_)",
        "Significato"
      ],
      [
        [
          "ADMIN_USER / ADMIN_HASH_FILE",
          "Account locale e file hash Argon2id"
        ],
        [
          "PUBLIC_ORIGIN / BIND",
          "Origin browser HTTPS esatto / listener interno"
        ],
        [
          "DATA_ROOT / EXPORT_ROOT",
          "Store cifrato / destinazione export"
        ],
        [
          "AGE_IDENTITY_FILE",
          "Identità originale in file privato"
        ],
        [
          "AUDIT_LOG",
          "Log persistente degli eventi"
        ],
        [
          "PRIVATE_GATE_SECRET_FILE / RECOVERY_SECRET_FILE",
          "Segreti distinti del gateway e del recupero"
        ]
      ]
    ]
  ]
])
CHAPTERS["EN"][6:6] = [
  [
    "Daily use",
    "Worked example: recover a document",
    "Complete a test before relying on your backup.",
    [
      "Prepare a sample folder containing a document and a separate empty area for restoration. In Chunk Storage register the POSIX source and create a backup with a recognizable label. Never use confidential data in a shared demonstration.",
      "The backup browser displays internal paths and lets you select a single file. Integrity checking and restoration are different operations: perform both."
    ],
    [
      "Select the logical backup, then Verify integrity.",
      "Select the document in the browser and choose Restore selection, specifying a new directory.",
      "Open the recovered document and compare it with the original. Repeat after an incremental backup."
    ],
    "A documented successful test makes recovery procedures measurable.",
    [
      "screen",
      "desktop-storage.png"
    ]
  ]
]
CHAPTERS["EN"][11:11] = [
  [
    "Connectors",
    "Recover a backup from the cloud",
    "Inspect the encrypted archive, not just remote files.",
    [
      "In Cloud Drive choose the provider and directory containing bundle.index.age and all part-NNNNNN.zip files. Inspection uses the original identity and verifies the index, volumes and manifests. Volumes may require temporary local space.",
      "The administrator must enable cloud recovery and HTTPS protection, configure a private rclone profile and retain offline authorization separately."
    ],
    [
      "Select the backup directory and inspect it.",
      "Choose one or more paths from the verified manifest and a new destination on the server.",
      "Provide required recovery authorization and verify restored content."
    ],
    "The responsive browser can be used on phones and tablets; this is not a native device screenshot.",
    [
      "screen",
      "mobile-cloud-drive-fixture.png"
    ]
  ]
]
CHAPTERS["EN"][21:21] = [
  [
    "Administration",
    "Configure LDAP, OIDC and SMTP",
    "Centralized access and controlled notifications.",
    [
      "Configure integrations in the protected service environment using trusted TLS. Never embed passwords or tokens in public manifests. For OIDC register the server HTTPS callback /oidc/callback with the identity provider and restrict allowed subjects. LDAP requires the URL, DN template and allowed user/group configuration.",
      "SMTP(S) needs host, port, TLS mode (STARTTLS or implicit TLS), sender, recipient and any protected credentials."
    ],
    [
      "LDAP: set MULTI_BACKUP_LDAP_URL, LDAP_USER_DN_TEMPLATE and LDAP_ALLOWED_USERS with the MULTI_BACKUP_ prefix.",
      "OIDC: set MULTI_BACKUP_OIDC_ISSUER, OIDC_CLIENT_ID, OIDC_SECRET_FILE and OIDC_ALLOWED_SUBJECTS with the same prefix.",
      "SMTP: set MULTI_BACKUP_SMTP_HOST, SMTP_TLS, SMTP_PORT, SMTP_FROM, SMTP_TO and optionally SMTP_USER/SMTP_PASSWORD_FILE; test delivery."
    ],
    "Before disabling previous access, test the new login and retain an administrative recovery procedure.",
    [
      "screen",
      "web-smtp-fixture.png"
    ]
  ],
  [
    "Administration",
    "Monitoring, audit and database backups",
    "Monitor service health and the ability to rebuild it.",
    [
      "In Monitoring generate REST tokens with monitor.read scope and limited lifetime. Save a token at creation, never share it and revoke it if compromised. REST status, cluster and database responses use schema 2 with aggregate counts only. Update clients that read individual node details. Configure separate listeners and credentials for Prometheus, REST and SNMP and keep them off public networks.",
      "In Internal database configure scheduled backups to S3 WORM COMPLIANCE and monitor history and standbys. Audit is administrator-only and supports search and pagination."
    ],
    [
      "Open Monitoring, create a named token with expiry and test read-only access.",
      "Open Database and HA, select frequency and WORM destination; run Backup database now.",
      "Check history, perform isolated recovery and use Audit to identify events."
    ],
    "Never use the same secret for monitoring, agent administration and recovery approval.",
    [
      "screen",
      "web-monitoring-fixture.png"
    ]
  ]
]
CHAPTERS["EN"].append([
  "Appendix",
  "Server installation parameters",
  "Quick reference for Linux service, OCI and orchestrators.",
  [
    "Set variables in the protected service EnvironmentFile or through protected secrets. On Proxmox the wizard prepares /etc/multi-backup/server.env and credentials; do not publish that file. In OCI and Kubernetes deployments the gateway handles external TLS.",
    "The backup mount must be persistent; the export directory must be distinct. Run the server under a dedicated least-privilege account."
  ],
  [],
  "For recovery retain MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY and the original key separately; also configure mounts and storage ownership.",
  [
    "table",
    [
      [
        "Variable (MULTI_BACKUP_ prefix)",
        "Purpose"
      ],
      [
        [
          "ADMIN_USER / ADMIN_HASH_FILE",
          "Local account and Argon2id hash file"
        ],
        [
          "PUBLIC_ORIGIN / BIND",
          "Exact browser HTTPS origin / internal listener"
        ],
        [
          "DATA_ROOT / EXPORT_ROOT",
          "Encrypted store / export target"
        ],
        [
          "AGE_IDENTITY_FILE",
          "Original identity in private file"
        ],
        [
          "AUDIT_LOG",
          "Persistent event log"
        ],
        [
          "PRIVATE_GATE_SECRET_FILE / RECOVERY_SECRET_FILE",
          "Separate gateway and recovery secrets"
        ]
      ]
    ]
  ]
])
