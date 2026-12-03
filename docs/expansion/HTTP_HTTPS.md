# HTTPS object adapter (candidate)

IT: Profilo privato JSON con `url` HTTPS esatto, `etag` forte opzionale e `token_file` assoluto opzionale. B-In `https-object-backup` cifra il flusso di un oggetto con SHA-256 e byte attestati, senza spool in chiaro; R-In `https-archive-recover` verifica ciphertext e autenticazione age prima di pubblicare un nuovo file. Nessuna scrittura remota, redirect, query firmata o HTTP in chiaro. Limite 32 GiB; nessuna cancellazione remota; retention locale. Accesso personale autorizzato; firma/distribuzione e GUI da integrare.

EN: Private JSON profile with exact HTTPS `url`, optional strong `etag` and optional absolute `token_file`. B-In streams independently pinned bytes/SHA into age; R-In authenticates pinned ciphertext before create-only local publication. No remote writes, redirects, signed query or plaintext HTTP. 32 GiB cap; local retention, no remote deletion. Authorized personal access; signing/distribution and GUI integration pending.
