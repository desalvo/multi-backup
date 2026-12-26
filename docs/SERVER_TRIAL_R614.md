# Server trial r614 / Prove server r614

## English

The login paths for passwords, LDAP and OIDC now use one admission function. Each standalone server removes expired entries before enforcing the 100-session limit. Replicas use one shared limit of 100 concurrent sessions per database. PostgreSQL serializes admission and removes expired rows before deciding capacity. A failed insert must not issue a cookie. A full table returns HTTP 429. During an upgrade avoid mixed admission policies and validate session turnover before exposing the service.

The service needs a private audit directory with no untrusted writers or alternate paths. On Unix verify file ownership, single link, regular file type and owner-only permissions before upgrade. Inspect existing logs and preserve their contents before correcting any prior group or world access. The service now opens new logs with mode 0600, refuses aliases, validates the opened descriptor and limits audit reads to 32 MiB. Arrange secure rotation in advance. A refused write emits a generic warning. Audit storage failure still needs operator action. Treat privileged filesystem administration and tamper-resistant retention as separate responsibilities.

The read-only REST status response uses schema 2 with cluster and database counters. The individual cluster and database routes return the matching counters. Agent counts stay on schema 1. The updated desktop reads both status formats and displays aggregates only. Upgrade the desktop before the server. Keep service keys private.

## Italiano

Password, LDAP e OIDC usano un unico controllo di ammissione. Il server singolo elimina le sessioni scadute prima di applicare il limite di 100. In presenza di repliche il massimo è condiviso fra le istanze collegate allo stesso database. PostgreSQL serializza le ammissioni ed elimina le righe scadute. Il server risponde HTTP 429 a capacità esaurita ed emette il cookie solo dopo la registrazione. Evitare criteri misti durante un aggiornamento e verificare il ricambio delle sessioni prima di esporre il servizio.

Riservare la directory dei log all’utente di servizio e impedire scrittori estranei e percorsi alternativi. Su Unix controllare prima dell’aggiornamento proprietario, singolo collegamento, tipo di file e permessi riservati al titolare. Preservare i dati preesistenti prima di correggere eventuali permessi di gruppo o pubblici. I nuovi log hanno modalità 0600. Il servizio verifica il descrittore aperto, rifiuta i collegamenti e limita la lettura a 32 MiB. Predisporre la rotazione protetta. Gli errori di scrittura producono un avviso generico e richiedono un intervento. Amministrazione del filesystem e conservazione a prova di manomissione richiedono controlli dedicati.

La risposta REST di stato usa lo schema 2 con contatori del cluster e del database. Le rotte dedicate restituiscono i relativi contatori. Gli agenti mantengono lo schema 1. Il client desktop aggiornato legge entrambe le versioni dello stato e mostra solo aggregati. Aggiornare prima il desktop e poi il server. Mantenere riservate le chiavi del servizio.
