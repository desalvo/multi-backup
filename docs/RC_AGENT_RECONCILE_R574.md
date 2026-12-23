# Comparing retained agent uploads · r574

## English

### When an upload ends without confirmation

Pause scheduled uploads and polling for the affected profile. Protect both copies. New push and pull uploads use a single random 64-character lowercase hexadecimal backup ID. Find it in the agent's private encrypted spool in the name `pending-afs-<id>.age`. The ID is the part between the prefix and extension. Keep filenames, command output and logs private. Do not rename a standalone dump or an older 32-character spool file. Those require the manual investigation in [r573](RC_AGENT_HTTPS_R573.md).

Use the same Unix service account, HTTPS origin, device credentials and approved profile as the upload. Replace the three placeholders below. The profile argument is its local ID. The agent accepts only the 64 hexadecimal digits for the backup ID.

```sh
multi-backup-agent reconcile --config "$CONFIG" --profile "$PROFILE" --backup-id "$BACKUP_ID"
```

- Exit 0 with `registered_copy_matches=true` and `local_retained=true` means the authorized registry entry and the two encrypted files agreed during the check. The response includes the backup ID and byte count. Both copies remain in place. Avoid repeating the upload. Verify authenticated age recovery to a new isolated target before any separate retention decision.
- Any failure leaves the comparison unconfirmed. Keep both copies, stop retries and check approval, spool ownership, capacity, endpoint limits, the registry and the original worker logs privately. An unregistered server file stays isolated. A refusal cannot distinguish a missing backup from an authorization failure. Do not weaken permissions or approval to obtain a match.

The command cannot confirm which pull lease or upload sequence completed. It neither changes job state nor recreates a receipt. It cannot prove replication, historical integrity, decryption or volume recovery. Only the live upload handler can remove its spool after an exact HTTP 201 receipt.

### Deployment and security review

Keep the schedules paused while updating servers and then agents. No database migration. Expose POST `/api/agents/reconcile` only through the existing trusted HTTPS agent ingress. Strip forwarded client headers, set one trusted proxy secret and exactly one HTTPS protocol header on **all** agent routes. Duplicate protocol or secret headers are refused. Keep the backend isolated. Use canonical absolute private directories (0700), private regular files (0600), one link per ciphertext and matching service ownership. Both comparison peers require Unix file identity checks. Other platforms refuse comparison. Standalone dumps and existing upload confirmation semantics are unchanged.

The new request carries a signed query in metadata and an empty body. It consumes a fresh device sequence. Its source fingerprint covers the cell, volume and recipient. The server verifies the token, signature, nonce, current device and profile, owner, registered source, path, size and digest. It builds its own path under the configured root. The query cannot select an arbitrary file. It repeats authorization after reading, checks file identity on both sides and returns a bounded HTTP 200 result bound to the signed query. TLS authenticates the peer. Neither ciphertext nor plaintext is sent by this command. Sequence, last-seen and budget accounting can change. Backups and pull jobs remain untouched.

Each side reads the entire file in blocks of up to 64 KiB. Server admission uses the same agent and spool budgets as uploads, with at most two comparisons per process. The server requests cancellation after 240 seconds or disconnection and stops waiting after 245 seconds. A blocked OS or database operation may take longer. Large or throttled files may need manual investigation. Keep service accounts, directory ancestors, DB, proxy and clock trusted. Checks give a point-in-time result. They cannot prevent later replacement by an authorized writer.

The isolated test uses PG16, an ephemeral loopback TLS peer, a real age file and a fresh CLI process after the original agent exits. It covers lost replies for push and pull, replay, bad confirmations, local and remote changes, hard links, approval, owner, profile, source, path and unregistered files. Ingress header checks are separate unit tests. Real OpenAFS, production ingress, HA durability, independent review and field qualification remain open.

## Italiano

### Se manca la conferma di un invio

Sospendere gli invii pianificati e il polling del profilo interessato. Proteggere entrambe le copie. I nuovi invii push e pull usano un unico ID casuale di 64 cifre esadecimali minuscole. Nello spool cifrato privato dell’agente, ricavare l’ID dal nome `pending-afs-<id>.age`, escludendo prefisso ed estensione. Mantenere riservati i nomi dei file, i risultati e i log. Per i dump autonomi e per i vecchi file con ID di 32 cifre usare la [verifica manuale della r573](RC_AGENT_HTTPS_R573.md) senza rinominare i file.

Usare lo stesso account di servizio Unix, la stessa origine HTTPS, le credenziali del dispositivo e il profilo approvato dell’invio. Sostituire le tre variabili. Indicare il profilo tramite il suo ID locale e il backup tramite le sole 64 cifre esadecimali.

```sh
multi-backup-agent reconcile --config "$CONFIG" --profile "$PROFILE" --backup-id "$BACKUP_ID"
```

- Il codice di uscita 0 con `registered_copy_matches=true` e `local_retained=true` indica che la registrazione autorizzata e le due copie cifrate coincidevano durante la verifica. Il risultato include ID e numero di byte. Rimangono entrambe le copie. Evitare un secondo invio. Prima di decidere sulla conservazione, verificare un ripristino autenticato con age in una nuova destinazione isolata.
- In caso di errore il confronto resta inconcludente. Conservare entrambe le copie, sospendere i tentativi e verificare in modo riservato approvazioni, proprietario dello spool, capacità, limiti, registro e log originali. Isolare i file del server privi di registrazione. Il rifiuto può dipendere sia dall’assenza del backup sia da un problema di autorizzazione. Mantenere i vincoli sui permessi e sulle approvazioni.

Il confronto non identifica la specifica assegnazione pull o la sequenza di invio conclusa. Lascia invariato lo stato del lavoro e non ricrea una ricevuta. Replica, integrità storica, decifratura e recupero del volume richiedono prove separate. Solo l’invio in corso può rimuovere la copia locale dopo la verifica della ricevuta HTTP 201 esatta.

### Installazione e sicurezza

Tenere sospese le pianificazioni mentre si aggiornano prima i server e poi gli agenti. Lo schema del database resta invariato. Esporre POST `/api/agents/reconcile` solo attraverso il proxy HTTPS attendibile già in uso per gli agenti. Rimuovere gli header del client e impostare una sola volta il segreto del proxy e il protocollo HTTPS su **tutti** i percorsi degli agenti. I duplicati vengono rifiutati. Isolare il backend. Usare directory private assolute e canoniche (0700), file ordinari privati (0600), un solo collegamento per file e proprietario corrispondente all’account del servizio. Entrambi i lati richiedono i controlli Unix sull’identità del file. Le altre piattaforme rifiutano il confronto. Restano invariati i dump autonomi e la conferma dell’invio.

La richiesta ha corpo vuoto e metadati firmati con una nuova sequenza. L’impronta dell’origine comprende cella, volume e destinatario. Il server verifica token, firma, unicità della richiesta, dispositivo, profilo, proprietario, origine, percorso, dimensione e digest registrati. Costruisce il percorso nella propria directory e ripete i controlli di autorizzazione dopo la lettura. Entrambi i lati ricontrollano l’identità del file. La risposta HTTP 200 ha dimensione limitata ed è legata alla richiesta firmata. TLS autentica il server. Durante il confronto non viaggiano dati del backup. Possono cambiare il contatore, l’ultimo accesso e le prenotazioni delle risorse. Backup e lavori pull restano invariati.

Entrambi i lati leggono il file intero in blocchi fino a 64 KiB. Il server applica i limiti dell’agente e dello spool e ammette due confronti per processo. Richiede l’interruzione dopo 240 secondi o alla disconnessione e termina l’attesa dopo 245 secondi. Una chiamata bloccata al sistema o al database può durare di più. Per file grandi o forti limiti di velocità può servire la verifica manuale. Proteggere account di servizio, directory superiori, database, proxy e orologio. La verifica vale per il momento del confronto. Un soggetto autorizzato alla scrittura può modificare i file in seguito.

Il collaudo isolato usa PostgreSQL 16, TLS temporaneo su loopback, un vero file age e un nuovo processo CLI dopo l’uscita dell’agente iniziale. Copre conferme perse in push e pull, richieste ripetute, risposte errate, modifiche locali e remote, link aggiuntivi, revoche, proprietario, profilo, origine, percorso e file senza registrazione. I test unitari controllano separatamente gli header del proxy. Restano aperti OpenAFS reale, ingresso di produzione, durabilità in alta affidabilità, revisione indipendente e qualifica sul campo.

## r593 · File identity during recovery / Identità del file durante il recupero

### English

Use a private, canonical, absolute spool directory owned by the agent or server account and accessible to that account for reading and traversal (typically 0700). Keep the original encrypted file private (typically 0600), regular and singly linked. Both peers retain an open directory descriptor while comparing. They open only a single name relative to that directory, without following a final symlink. A new job can add unrelated siblings safely.

During active reading, both peers recheck directory and file identity, ownership, permissions and file metadata approximately once a second and again at completion. A blocked filesystem operation can delay detection. These are sampled checks. They cannot detect every transient change. Keep the parent path trusted, restrict ACLs separately and avoid replacing the directory during recovery. Server registry checks retain their separate interval. On a refusal preserve both files and investigate before retrying. A match does not authorize deletion.

Windows and other non-Unix targets still reject this comparison locally. The current reader cannot establish equivalent owner and ACL restrictions or verify handle identity and reparse points there. Do not retry with a less strict reader. Restore a separate verified copy into an isolated location if necessary.

### Italiano

Usare una directory di lavoro privata, assoluta e canonica, di proprietà dell’account del servizio, con permessi di lettura e attraversamento per il proprietario (tipicamente 0700). Il file cifrato deve essere ordinario, privato (tipicamente 0600) e con un solo collegamento. Agente e server tengono aperta la directory e aprono il file per nome al suo interno, senza seguire collegamenti simbolici. Altri lavori possono aggiungere file indipendenti.

Durante la lettura, circa ogni secondo e al termine, vengono ricontrollati identità, proprietario e permessi della directory e del file, oltre ai metadati del file. Una chiamata al filesystem bloccata può ritardare il controllo. Modifiche transitorie tra due controlli possono sfuggire. Proteggere le directory superiori, verificare separatamente le ACL ed evitare di sostituire la directory durante il recupero. Le verifiche del registro sul server mantengono la propria cadenza. In caso di rifiuto conservare entrambe le copie e verificare la causa prima di riprovare. Anche dopo un riscontro positivo conservare le copie.

Su Windows e sugli altri sistemi non Unix il confronto resta disabilitato. Mancano verifiche equivalenti di proprietario, ACL, identità degli handle e punti di reindirizzamento. Evitare lettori meno restrittivi. Se necessario ripristinare separatamente una copia verificata in una destinazione isolata.

### Reproducible timing check / Prova di durata ripetibile

Run on Unix with an isolated synthetic file. Allow just over four minutes. The test checks the local reader only. The PostgreSQL and HTTPS job separately checks both peers with disposable credentials and real encrypted files.

Eseguire su Unix con un file sintetico isolato. Servono poco più di quattro minuti. La prova misura il lettore locale. La verifica separata PostgreSQL e HTTPS collauda i due estremi con credenziali temporanee e file cifrati reali.

```sh
cargo test --locked --manifest-path rust/Cargo.toml --lib \
  agent_protocol::copy::tests::extended_read_crosses_default_window_and_retains_source \
  -- --ignored --exact
```
