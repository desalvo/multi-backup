# Qualificazione moduli / Module qualification

## Italiano
Tre denominatori distinti: 90 moduli compilabili, 284 ruoli applicabili,
278 ruoli attualmente ammessi dal broker. Due ruoli iCloud non hanno
implementazione dinamica; quattro HDFS/OpenAFS sono candidati interni
di scrittura non ammessi. L'inventario non deve confondere un candidato
con un ruolo ammesso o un test locale con una qualifica di produzione.

Il workflow signed-candidate-packages esegue 90 installazioni reali per
architettura Linux (x86_64 e aarch64), divise in sei shard. Verifica
firma Ed25519, approvazione digest/ruoli, integrità del file, probe
nativo, installazione, rifiuto duplicato, rifiuto rimozione approvata
e rimozione dopo revoca. Conserva soltanto report JSON con digest e
identità esatta del run/source. Il signer è effimero; nessuna chiave
privata o libreria pubblicata. Il risultato non certifica un pacchetto
di release, le operazioni del provider, il routing GUI/cluster o la
sicurezza della produzione. Il gate di promozione resta invariato.

Secondo RELEASE_QUALIFICATION_POLICY.json non è obbligatorio possedere
hardware fisico se un laboratorio software rappresentativo soddisfa
i requisiti applicabili. Le limitazioni dell'evidenza devono essere
esplicite; non attribuire all'hardware reale una prova virtuale.

## English
The denominators are distinct: 90 buildable modules, 284 applicable
roles, 278 broker-admitted roles. Two iCloud write roles lack dynamic
implementation; four HDFS/OpenAFS write candidates remain unadmitted.
The signed-candidate-packages workflow runs six shards per native
Linux architecture, testing actual signed installation and probe,
tampered signature/binary and missing approval refusal, duplicate
install refusal, approved removal refusal and removal after revocation.
Only source/run-bound JSON digest reports are uploaded. An ephemeral
CI signer does not establish release signing, actual provider recovery,
production GUI/cluster routing or final qualification. No production
state is promoted by this workflow. Physical hardware is not a
mandatory release gate under the existing qualification policy;
representative software acceptance and honest scope remain required.

## r415: qualificazione negativa del routing / Negative routing acceptance

La matrice usa lo scheduler reale, il broker e il worker nativo di ogni
modulo. Un wrapper esclusivamente di laboratorio registra ruolo e SHA256
della libreria effettivamente ricevuta dal broker, quindi esegue il vero
host, senza leggere payload o credenziali. Le richieste vuote devono
essere negate dal modulo ammesso. I ruoli non ammessi, digest errato
e revoca devono essere bloccati prima del worker. Il journal deve
conservare il tentativo incerto e impedire un secondo avvio. Il report
schema 2 aggrega 556 dispatch negativi effettivi (278 per architettura)
e le negazioni pre-worker. Non è un test funzionale positivo di tutti
i provider né routing GUI/distribuito o firma di produzione.

The real scheduler and broker dispatch malformed requests to the actual
installed native modules; a disposable observation wrapper records
only the received role and staged module SHA256 before execing the real
host. Unadmitted roles, wrong digest and revoked module never reach the
worker. Durable journal blocks all retries. Schema 2 reports 556
negative worker dispatches across both architectures. This is not
positive provider acceptance, production signing or GUI/cluster routing.
