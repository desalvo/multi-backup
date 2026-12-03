# FTP/FTPS — encrypted read candidate

IT: Profilo privato con `url` esatto ftp:// (solo modalità explicit con AUTH TLS obbligatorio) o ftps:// (implicit), `mode`, `credential_file` JSON owner-only con username/password. B-In cifra direttamente il flusso ricevuto; R-In recupera ciphertext age e verifica la chiave. Byte/SHA indipendenti, TLS obbligatorio su controllo e dati, certificati verificati, niente redirect, proxy, curlrc o fallback FTP non cifrato. Limite 32 GiB; nessuna scrittura o cancellazione remota. B-Out/R-Out Planned finché non è disponibile creazione esclusiva affidabile; FTP in chiaro richiederà separata politica di rete isolata. Accesso personale autorizzato; retention locale e ricevute. Test server FTPS reale e piattaforme native da completare.

EN: Private exact FTP URL, explicit TLS-required or implicit FTPS, owner-only credential JSON. Verified TLS control/data, no downgrade, proxy, redirect or external curl config. Pin bytes/SHA and encrypt/authenticate age before new local publication. 32 GiB bound. Writes and cleartext isolated mode pending; no deletion. Real FTPS server acceptance required.

Lab evidence: 47125124952 PASS genuine explicit FTPS control/data TLS and B-In/R-In, rejection of plaintext downgrade and wrong credentials/hash/key. Implicit TLS code remains candidate, write roles Planned.

## B-Out/R-Out candidate: unique creation

IT: FTPS esplicito, Python di sistema, STOU con nome univoco assegnato dal server, non STOR/RNTO. Il profilo url contiene il prefisso richiesto e la directory esatta, la ricevuta contiene remote_path effettivo: conservare questo percorso per R-In. Conferma NEW-FTPS-UNIQUE:HOST:PORT:DIRECTORY:PREFIX. Per B-Out prefix archive-*.age; R-Out restored-*. Il server deve restituire 125/150 FILE: con nome distinto e coerente prima dei dati; TLS anche sulla data connection, verifica indipendente su nuova sessione. 8/16 MiB. Due richieste possono creare due nomi diversi; non sovrascrivere un nome richiesto, non cancellare residui. EN: Explicit FTPS STOU, server-generated unique filename, actual path in receipt, strict preliminary response and independent readback. Never STOR/RNTO, exact prefix/directory approval. 8/16 MiB. Two requests may create distinct names; no arbitrary existing-name restore. Lab pending. RFC 959 / RFC 1123.

Four-role acceptance: 47131513552 PASS real explicit FTPS, distinct STOU concurrent names, prefix sentinel preserved, independent readback. Implicit and isolated plaintext mode not field-qualified.
