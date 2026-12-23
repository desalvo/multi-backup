# Cluster verification / Verifiche cluster

## English

A quorum of compatible voters must share a continuous observed interval. Time since the last heartbeat does not extend it. The partition tests enumerate all 168 subsets of 3, 5 and 7 voters and check the complementary side. They exercise eligibility and fencing decisions in software.

For protected PostgreSQL operations the configured synchronous target and observed distinct TLS streaming peers must both meet policy. Two candidates for ANY 1 do not satisfy a two-copy requirement. The replay check uses the WAL insert position and a bounded wait. A timeout after commit is indeterminate. Reconcile the operation by its stable identifier before retrying.

Run the locked Rust tests with the cluster filter in the core and all server targets. On disposable GitHub runners the PostgreSQL 16 suite checks policy downgrade, missing standby, paused replay, signed rolling cohorts, competing epochs and both replacements after promotion. The failure workflow runs separate Patroni primary loss, network namespace isolation and three-node kind tests. A passing kind job exercises restricted workloads, not a live OpenShift installation. Check the exact revision and individual job results before crediting any suite.

All replicas, containers and virtual network links in each hosted job share a host. Signed identities are not independent machines. The tests do not establish physical power isolation, external fencing or production readiness. Keep the separately authorized three-host Redfish trial independent.

## Italiano

Per autorizzare l’aggiornamento serve un intervallo osservato in comune tra i votanti compatibili. Il silenzio dopo l’ultimo heartbeat non lo estende. Le 168 combinazioni su 3, 5 e 7 votanti includono la verifica della partizione complementare. Si verificano le decisioni software sul quorum e sull’esclusione del vecchio scrittore.

Le operazioni protette richiedono sia una configurazione sincrona sufficiente sia repliche distinte in streaming TLS. Due candidati con ANY 1 non garantiscono due copie. La verifica attende per un tempo limitato che le repliche applichino il WAL fino alla posizione di inserimento. Dopo un timeout successivo al commit, controllare l’identificativo dell’operazione prima di ripeterla.

Eseguire i test Rust con le dipendenze bloccate, filtrando per cluster nel core e includendo tutti i target del server. Su runner GitHub temporanei la suite PostgreSQL 16 verifica la riduzione del quorum configurato, la perdita di una replica, la pausa del replay, gli aggiornamenti con identità firmate, la contesa tra scrittori e le due repliche dopo la promozione. Il workflow separato prova la perdita del primario Patroni, la partizione di rete e tre nodi kind. Quest’ultima prova usa carichi con permessi limitati e non qualifica un’installazione OpenShift. Controllare i risultati dei singoli job sul commit esatto.

Ogni job usa un solo host. Le identità firmate non equivalgono a macchine indipendenti. Restano separate la prova fisica Redfish su tre host con autorizzazione esplicita, la verifica del fencing esterno e la qualifica di produzione.

## r600

The r599 PG16 tests passed with reduced quorum, loss of a standby and stalled replay. Both signed cohorts rejected stale requests. The two Patroni jobs retained the acknowledged row through a crash and a network split. The Kubernetes build stopped before creating the cluster. The builder now copies only the missing public age trust anchor from packaging. The retry also covers encrypted Patroni backup into a new target and signed Kubernetes Service recovery. These jobs are isolated, with no image publication.

Le prove r599 hanno verificato il rifiuto del quorum ridotto, la perdita di una replica, il replay in pausa e le richieste obsolete in entrambi i gruppi firmati. Patroni ha conservato il dato confermato dopo il crash e la partizione. La build Kubernetes si è interrotta prima della creazione del cluster. Il Dockerfile ora include la chiave pubblica di age richiesta in compilazione. Il nuovo ciclo copre anche il ripristino cifrato di un database su una destinazione nuova e il recupero firmato di un Service Kubernetes. Nessuna immagine viene pubblicata.

## r602

Two distinct workers passed verified TLS registration, private login, cross-pod revocation and replacement in [r600](https://github.com/desalvo/multi-backup/actions/runs/51466835402). The restricted workload started, but its test still expected a fixed credential path. The revised test inspects the generated private directory and all four file modes and owners, requires a new directory after replacement, reads the known encrypted files from the replacement pod, restores into a fresh directory and compares the fixture byte for byte. The workflow now builds the required native CLI explicitly. No change to deployment permissions. See the [separate VM lab](PROXMOX_VM_LAB.md) for guest failover.

Due worker distinti hanno superato le verifiche di registrazione TLS, accesso privato, revoca tra pod e sostituzione nella r600. Il pod con permessi limitati si è avviato, ma il test cercava le credenziali in un percorso fisso obsoleto. La nuova prova controlla la directory privata generata, i permessi e il proprietario dei quattro file e richiede una nuova directory al riavvio. Legge poi i file cifrati dal pod sostitutivo, esegue il ripristino in una directory nuova e confronta i dati originali byte per byte. La CI compila esplicitamente la CLI necessaria. I permessi del deployment restano invariati. Per la prova su VM seguire la [guida separata](PROXMOX_VM_LAB.md).
