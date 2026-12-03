# OpenStack Swift — native simple-object read candidate

IT: Profilo privato con storage_url HTTPS esatto /v1/AUTH_account, account, container, token_file assoluto owner-only. B-In e R-In fissano ETag, SHA e byte; HEAD+GET condizionali, no redirect, rifiuto DLO/SLO/symlink. B-In cifra direttamente, R-In autentica age e pubblica solo file nuovo. Limite 32 GiB. B-Out/R-Out restano Planned finché non è verificata una modalità create-only anche con concorrenza distribuita; non usare un semplice HEAD/PUT. Retention lato store; nessuna eliminazione remota. Accesso con token scoped e autorizzato; field Swift reale da eseguire.

EN: Private HTTPS exact /v1/AUTH_account URL, account/container/token. Conditional HEAD+GET pinned simple object ETag/bytes/SHA; reject large-object manifests and symlinks. B-In streams age, R-In authenticates before new local publication. 32 GiB. B-Out/R-Out pending distributed create-only semantics; no generic HEAD+PUT. No remote deletion. Real Swift qualification pending.

Reference: https://docs.openstack.org/api-ref/object-store/index.html

## B-Out/R-Out candidate — single writer scope only

IT: Il PUT Swift non è una garanzia di atomicità distribuita. Provisioning obbligatorio di container dedicato, un solo host writer autorizzato e file lock 0600 con dev/inode fissati, in directory privata, contenuto esatto SWIFT-SINGLE-WRITER:URL:ACCOUNT/CONTAINER seguito da newline. Tutti i worker dello stesso host devono usare il medesimo lock; credenziali di scrittura non distribuite ad altri host. Profilo aggiunge single_writer_lock, lock_dev, lock_ino. Acquisisce flock esclusivo, verifica container e assenza target, PUT condizionale e rilettura ETag/SHA, mai delete. B-Out archive/*.age, R-Out restored/*, 8/16 MiB. Se lock occupato rifiuta, nessun failover; non qualificato contro writer esterni o HA. EN: Dedicated container and single credential-holding Linux writer host, same pinned private scoped flock; authenticated container/target check, conditional PUT and independent ETag/SHA readback. Explicitly no distributed fencing, no other writers or automatic failover. 8/16 MiB; field pending.
