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
