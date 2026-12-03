# OpenStack Swift — native simple-object read candidate

IT: Profilo privato con storage_url HTTPS esatto /v1/AUTH_account, account, container, token_file assoluto owner-only. B-In e R-In fissano ETag, SHA e byte; HEAD+GET condizionali, no redirect, rifiuto DLO/SLO/symlink. B-In cifra direttamente, R-In autentica age e pubblica solo file nuovo. Limite 32 GiB. B-Out/R-Out restano Planned finché non è verificata una modalità create-only anche con concorrenza distribuita; non usare un semplice HEAD/PUT. Retention lato store; nessuna eliminazione remota. Accesso con token scoped e autorizzato; field Swift reale da eseguire.

EN: Private HTTPS exact /v1/AUTH_account URL, account/container/token. Conditional HEAD+GET pinned simple object ETag/bytes/SHA; reject large-object manifests and symlinks. B-In streams age, R-In authenticates before new local publication. 32 GiB. B-Out/R-Out pending distributed create-only semantics; no generic HEAD+PUT. No remote deletion. Real Swift qualification pending.

Reference: https://docs.openstack.org/api-ref/object-store/index.html
