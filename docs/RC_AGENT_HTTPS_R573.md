# Native agent upload and recovery · r573

## English

### Administrator

Pause scheduled pushes and polls. Drain in-flight work, update every server, then update the agents before resuming. No database migration is required. Do not mix server versions behind the same ingress. Previous agents cannot acquire a new pull lease. An updated agent cannot confirm an old server's short reply and will keep its encrypted copy. Older push clients lack the new receipt check.

Restrict access to the agent spool and the server upload root to their service identities (0700 directories on Unix). Use a verified HTTPS origin, protect the TLS terminator and isolate its backend. The trust boundary includes that endpoint. The receipt is authenticated by TLS and refers to a device-signed request. It carries no separate server signature or proof of replication.

A pull requires the signed poll capability and an approved device and profile with the exact provider and hash. The server returns the job ID and PostgreSQL lease expiry in integer microseconds. The agent signs both values in its upload manifest. The server compares the same live lease before receiving the file and when committing the job. A later assignment of the same job has a new expiry. Keep database time reliable. The 15-minute lease has no renewal. A slow transfer can therefore require manual recovery.

### Operator

The server verifies the byte count, age header and signed ciphertext digest, flushes the file and publishes it without replacing an existing backup. It returns HTTP 201 only after the registry transaction commits. The agent accepts only a complete JSON object of at most 4096 bytes with the expected version, positive outcome, agent, sequence, backup ID, size and both SHA-256 digests. The metadata digest binds the exact signed manifest including profile, recipient, source and any lease. After a match the agent checks the local file identity again before removal.

If the command fails, protect the encrypted spool and pause retries. Compare its SHA-256 and length against the authorized registry entry for the same agent and profile, then verify the remote ciphertext and authenticated recovery to a new isolated target. A lost or invalid reply may leave a committed backup and a valid local copy. A late revocation or database failure may leave only an unregistered server file in addition to the local copy. Keep that file isolated and investigate before any retry or cleanup. Never infer success from a filename or automatically purge either copy. Interrupted staging files have a cleanup guard during normal process unwinding. Process crashes and filesystem errors still require inspection.

### Test scope

The dedicated PG16 job runs `bash scripts/ci/agent-https-pg.sh` with a disposable loopback database, ephemeral CA, TLS listener, native agent test process and real age encryption and decryption. It checks push and pull, wrong CA, queued approval changes, device and profile revocation, expired and reissued leases, altered and short payloads, collision, profile and lease changes during streaming, empty JSON and lost confirmation. The test injects a fixture at the verified file boundary. It does not exercise a real AFS volume, production ingress, synchronous replication, a signed server receipt, disaster recovery or live key custody. No role or release promotion follows from this test.

## Italiano

### Amministratore

Sospendere gli invii e le interrogazioni pianificate. Attendere la fine dei lavori in corso, aggiornare tutti i server e poi gli agenti prima di riprendere. Lo schema del database resta invariato. Evitare versioni miste dei server dietro lo stesso ingresso. I vecchi agenti non possono ottenere una nuova assegnazione pull. Un agente aggiornato conserva la copia cifrata se un vecchio server invia la risposta breve. I vecchi client push non verificano la nuova ricevuta.

Riservare le directory di transito dell'agente e del server alle rispettive identità di servizio (0700 su Unix). Usare HTTPS con certificato verificato, proteggere il terminatore TLS e isolare il backend. La fiducia comprende chi termina TLS. La ricevuta arriva sul canale autenticato e identifica la richiesta firmata dal dispositivo. Non costituisce una firma separata del server né una prova di replica.

Per il pull occorrono la dichiarazione firmata di supporto del protocollo, il dispositivo approvato e il profilo corrente con provider e hash esatti. Il server restituisce l'identificativo del lavoro e la scadenza PostgreSQL in microsecondi interi. L'agente firma entrambi nel manifesto. Il server verifica la validità della stessa assegnazione prima della ricezione e durante il commit. Una riassegnazione dello stesso lavoro ha una nuova scadenza. Mantenere affidabile l'orologio del database. Il limite di 15 minuti non prevede rinnovo. Un trasferimento lento può richiedere recupero manuale.

### Operatore

Il server controlla lunghezza, intestazione age e hash firmato del file cifrato. Sincronizza il file e lo pubblica senza sovrascrivere copie esistenti. Restituisce HTTP 201 solo dopo il commit nel registro. L'agente richiede un oggetto JSON completo di massimo 4096 byte con versione, esito positivo, agente, sequenza, identificativo del backup, lunghezza ed entrambi gli SHA-256 attesi. L'hash dei metadati comprende profilo, destinatario, origine ed eventuale assegnazione. Prima della rimozione l'agente ricontrolla l'identità del file locale.

Se il comando fallisce, preservare la copia cifrata e sospendere i tentativi. Confrontare SHA-256 e dimensione con la voce autorizzata del registro per agente e profilo, quindi verificare il file remoto e il ripristino autenticato in una nuova destinazione isolata. Se la conferma manca o è errata, il backup remoto potrebbe essere già registrato. Una revoca tardiva o un errore del database può lasciare sul server un file privo di registrazione. Isolarlo e chiarire l'esito prima di riprovare o rimuovere copie. Il nome del file non attesta il successo. I temporanei vengono rimossi quando si interrompe normalmente la gestione della richiesta. Arresti improvvisi ed errori del filesystem richiedono comunque una verifica.

### Limiti del collaudo

Il job PG16 esegue `bash scripts/ci/agent-https-pg.sh` con database temporaneo su loopback, CA dedicata, server TLS, agente nativo di prova e cifratura e decifratura age reali. Verifica push e pull, CA errata, modifiche del profilo in coda, revoca di dispositivo e profilo, scadenza e riassegnazione, dati alterati o troncati, collisione, modifiche del profilo e della scadenza durante la ricezione, JSON vuoto e conferma persa. Il file di prova entra nel percorso di invio al posto del dump AFS. Restano da verificare cella reale, ingresso di produzione, replica sincrona, gestione operativa delle chiavi e recupero completo. Nessuna promozione di ruolo o release.
