# FTP/FTPS — encrypted read candidate

IT: Profilo privato con `url` esatto ftp:// (solo modalità explicit con AUTH TLS obbligatorio) o ftps:// (implicit), `mode`, `credential_file` JSON owner-only con username/password. B-In cifra direttamente il flusso ricevuto; R-In recupera ciphertext age e verifica la chiave. Byte/SHA indipendenti, TLS obbligatorio su controllo e dati, certificati verificati, niente redirect, proxy, curlrc o fallback FTP non cifrato. Limite 32 GiB; nessuna scrittura o cancellazione remota. B-Out/R-Out Planned finché non è disponibile creazione esclusiva affidabile; FTP in chiaro richiederà separata politica di rete isolata. Accesso personale autorizzato; retention locale e ricevute. Test server FTPS reale e piattaforme native da completare.

EN: Private exact FTP URL, explicit TLS-required or implicit FTPS, owner-only credential JSON. Verified TLS control/data, no downgrade, proxy, redirect or external curl config. Pin bytes/SHA and encrypt/authenticate age before new local publication. 32 GiB bound. Writes and cleartext isolated mode pending; no deletion. Real FTPS server acceptance required.

Lab evidence: 47125124952 PASS genuine explicit FTPS control/data TLS and B-In/R-In, rejection of plaintext downgrade and wrong credentials/hash/key. Implicit TLS code remains candidate, write roles Planned.
