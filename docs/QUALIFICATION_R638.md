# r638 · Production software qualification on lab data / Qualifica produttiva software con dati di laboratorio

## r639 · Separate decisions for modules and the build / Decisioni distinte per moduli e build

The production-module-lab job qualifies the Linux module contract on the exact branch push. It depends on security scanning, the native signed package matrix and the RAM/FUSE lab. It compiles its own current catalogue and checks both the source-bound decisions and the same-attempt matrix digest. Its read-only job saves the report as try-N-production-module-lab. Check the original Actions job, run, attempt and artifact digest. A local replay cannot authorize a build. A missing job or invalid signature leaves module qualification unconfirmed.

Production Gate repeats verification from the release build and independently emits try-N-production-software-lab. Compare both reports byte for byte when available. It still requires all eight prerequisites. Neither publishers nor build gates consume the early report. Missing macOS, integrated software or packaging results block acceptance of the full build. Do not mix receipts across attempts.

Il job production-module-lab qualifica il contratto dei moduli Linux sul commit del ramo. Attende la scansione di sicurezza, la matrice dei pacchetti firmati e le prove RAM/FUSE. Ricompila il catalogo, controlla i giudizi sul codice e verifica le firme e l’impronta della matrice dello stesso tentativo. Conserva il rapporto in try-N-production-module-lab. Verificare su GitHub l’origine, il numero di tentativo e l’impronta del file. La ripetizione locale serve al riscontro. Un job assente o una firma non valida impediscono di confermare la qualifica.

Production Gate conserva gli otto prerequisiti e ripete la verifica sul catalogo della build ottimizzata. Confrontare i due rapporti byte per byte se disponibili. Il rapporto anticipato non abilita la distribuzione. L’assenza di prove macOS, di integrazione o di confezionamento impedisce l’accettazione dell’intera build. Dopo un nuovo avvio usare solo le misure del tentativo corrispondente.

## What the decision covers

The owner accepts lab data without physical tests. On the development branch, Production CI checks the signed module lifecycle, authorization and shared archive contract for all 284 roles of 90 modules. It requires both native Linux targets. No hardware observation, tenant access, signing credential for distribution or publication permission follows from this result.

Each of twelve hosted workers uses a fresh Ed25519 key. After installing, recovering, updating and rolling back each package, the lab signs the observations with that package's key. The signed message includes the commit, run, attempt and module record. A changed record or a reused signer in a different worker group fails verification. The collector checks all 180 records. Production CI takes the matrix digest from the producing job, downloads the current attempt and verifies it again. The trust boundary is the repository's workflow and hosted workers. A locally generated key, an environment variable or a self-contained JSON file cannot authenticate a GitHub job.

For each declared role and architecture the native archive command encrypts and verifies a fresh challenge bound to the exact package, signer and build. A separate age reader and Python tar reader check the original bytes. A new restore must match. A wrong key and a truncated archive must leave no destination. A second restore must preserve existing files. The restored worker test independently confirms which executable receives an inert invalid request and verifies denial before launch when authorization is removed, the signer is revoked or the digest is revoked. The four isolated output roles of AFS and iCloud stay local.

The job writes `production-software-lab.json` only after all checks in the profile. Inspect the 284 role rows and 270 two-target records for recovery, package lifecycle and dispatch. Check that the entire Production CI run and the separate integrated candidate run succeeded on the same SHA before accepting the build. Inspect each attempt separately. Do not mix receipts after a retry.

## Reading the service limits

A positive archive operation uses the shared native archive engine. A worker dispatch uses an invalid request on purpose. Neither operation tests a successful write to an external provider. The service catalogue remains separate, with 166 bounded roles and 118 Preview roles at the r637 baseline. The report retains the original service receipts and limitations. The profile does not promote READY*, change the scheduler, grant access or replace the strict release check on main and tags. Retain all distribution and vulnerability restrictions, including MB-58. The existing unsigned technical trial keeps its own scope.

## Perimetro e lettura dei risultati

Il titolare accetta le prove di laboratorio senza collaudi fisici. Sul ramo di sviluppo la CI produttiva verifica i 90 moduli e i 284 ruoli su Linux x86‑64 e ARM64. Per ogni modulo controlla recupero, ciclo di vita del pacchetto firmato e instradamento. Le 12 chiavi monouso firmano 180 registrazioni vincolate a commit, esecuzione e tentativo. Il secondo controllo confronta il file con l’impronta fornita dal job che lo ha prodotto. Per verificare la provenienza occorre risalire al job originale su GitHub.

Per ciascuno dei 568 abbinamenti tra ruolo e architettura il motore nativo cifra e verifica un campione diverso. Un lettore indipendente confronta i dati originali con quelli decifrati. Il ripristino in una cartella nuova deve restituire gli stessi byte. Chiave errata, troncamento e sovrascrittura devono essere respinti senza danni. Il processo ripristinato riceve una richiesta intenzionalmente non valida. Se si toglie il ruolo o si revocano firma o binario, il processo deve restare fermo. Le quattro uscite isolate di AFS e iCloud restano locali.

Controllare le 284 righe per ruolo e le 270 registrazioni per modulo e tipo di prova in `production-software-lab.json`. Accettare la build solo dopo il completamento della CI produttiva e del collaudo integrato sullo stesso commit. Tenere separati i tentativi. I campioni verificano il motore comune e le autorizzazioni. Le operazioni verso i servizi mantengono esattamente i limiti del catalogo, con 166 ruoli a perimetro definito e 118 in anteprima alla r637. Restano invariati READY*, le autorizzazioni, i vincoli di distribuzione e sicurezza, MB-58 e i controlli di rilascio su main e tag. Nessuna prova fisica richiesta.

## Failure analysis / Analisi dei guasti

Private temporary directories contain only synthetic data and disposable keys. Reject ambiguous JSON, altered role grants, missing targets, mixed attempts, replayed challenges and altered digests. A failed operation prevents the qualification report from being accepted. Rebuild the entire attempt after a failure. No operator data, credentials or binaries are included in these observations.

Le cartelle temporanee private contengono dati sintetici e chiavi monouso. Le prove respingono JSON ambigui, ruoli modificati, architetture mancanti, tentativi mescolati, campioni riutilizzati e impronte alterate. Dopo un errore ripetere l’intero tentativo. Il rapporto esclude dati degli utenti, credenziali e binari.
