# Isolated Apache HTTPS WebDAV check · r576

## English

The r575 hosted runner passed the Apache syntax check and failed at the system service restart before the first DAV request. The job did not identify a root cause. The disposable fixture now starts a separate Apache process as www-data with a private configuration, PID, log and lock database, listening only on 127.0.0.1 port 24443. It leaves the host's Apache service and enabled modules alone. It refuses to reuse previous fixture paths. The temporary CA enters the disposable runner trust store for the native signed workers and is removed during cleanup.

The script requires both GitHub Actions and a GitHub-hosted runner. Keep it off user workstations and production servers. Readiness requires a TLS connection verified against the generated CA and an HTTP 401 challenge. The subsequent signed tasks must still verify authenticated backup, publication, recovery and restore with separate roles, strong ETags, digest checks and no overwrites. Failure diagnostics retain only method, status and Apache message codes from the fixture logs. A failed job still blocks the entire reusable matrix. No evidence is promoted.

## Italiano

Nella r575 Apache ha superato la verifica sintattica, ma il riavvio del servizio di sistema è fallito prima della prima richiesta DAV. Il job non ha individuato la causa. Il collaudo avvia ora un processo Apache dedicato come www-data, con configurazione, PID, log e database dei blocchi separati. Ascolta solo su 127.0.0.1 alla porta 24443. Lascia invariati il servizio Apache di sistema e i moduli abilitati. Rifiuta percorsi di prova preesistenti. La CA temporanea viene inserita tra le autorità attendibili del runner usa e getta per i processi firmati e rimossa durante la pulizia.

Lo script richiede sia GitHub Actions sia un runner ospitato da GitHub. Evitare workstation personali e server di produzione. Prima di usare le credenziali verifica il certificato TLS rispetto alla CA generata e richiede una risposta HTTP 401. Le prove firmate continuano a verificare acquisizione, pubblicazione, recupero e ripristino con ruoli separati, ETag forti, controllo dei digest e divieto di sovrascrittura. In caso di errore estrae dai log solo metodi, stati e codici Apache. Un job fallito blocca l’intera matrice. La qualifica rimane invariata.
