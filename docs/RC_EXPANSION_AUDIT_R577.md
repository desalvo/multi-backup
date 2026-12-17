# Rechecking the 156 expansion roles · r577

## English

The audit compares each required source file with the exact commit used by the candidate workflow. The shared set includes the server entry point, its security checks and the age runtime resolver alongside the Rust manifests, locks, broker, age format, core library, archive and chunk store. The catalog check and online reconciliation use one definition of this set. A matching historical subset cannot cover a new required file. The offline report flags missing pins even when the remaining files still match.

After the provider workflows finish, submit the full tested SHA in `.github/ci-requests/expansion-requalification.sha` on the development branch. Keep one SHA per line, up to eight. Use a previous commit only where all required file hashes match. The existing read-only workflow checks the archived scope, current source requirements and branch filters before querying completed runs. It records only the proposed evidence, never raw logs or credentials. Verify the run and job attempt, optional reusable workflow and exact markers for each role. Failure or missing evidence keeps the role unresolved. Recheck the affected suite before another audit.

The output directory contains an offline report and, after online checks, a reconciliation report. A complete proposal requires 156 revalidated roles. A partial proposal retains the unresolved declarations. Neither file changes the authoritative inventory. Independent review, field checks and production controls still apply. The test matrix includes restricted experiments such as guard checks. A revalidated guard remains a guard.

## Italiano

Il controllo confronta ciascun file richiesto con il commit esatto eseguito dalla CI. Ai manifesti e ai file di blocco Rust, al gestore dei plugin, al formato age, alla libreria, all’archivio e al deposito dei blocchi si aggiungono esplicitamente il punto di ingresso del server, i suoi controlli di sicurezza e il codice che individua l’eseguibile age. Il catalogo e la verifica online usano la stessa lista. Il rapporto offline segnala un file richiesto privo di riferimento storico anche se tutti gli altri coincidono.

Dopo il completamento dei workflow dei provider, indicare lo SHA completo verificato in `.github/ci-requests/expansion-requalification.sha` sul ramo di sviluppo. Inserire uno SHA per riga fino a otto. Riutilizzare commit precedenti solo se coincidono tutti gli hash necessari. Il workflow in sola lettura verifica il perimetro storico, i requisiti sui sorgenti e i filtri del ramo prima di esaminare le esecuzioni concluse. Registra le prove proposte ed esclude log grezzi e credenziali. Verificare esecuzione, tentativo del job, eventuale workflow richiamato e marcatori esatti per ciascun ruolo. In caso di errore o prove mancanti, il ruolo rimane irrisolto. Ricontrollare la suite interessata prima di ripetere la verifica.

La directory dei risultati contiene il rapporto offline e, dopo i controlli online, il rapporto di verifica. Per una proposta completa occorrono 156 ruoli riconvalidati. Una proposta parziale conserva le dichiarazioni dei ruoli irrisolti. L’inventario ufficiale rimane invariato. Servono ancora revisione indipendente, prove sul campo e controlli di produzione. Le prove limitate al rifiuto di un’operazione restano tali anche dopo la riconvalida.
