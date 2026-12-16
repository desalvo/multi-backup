# r556 — source-bound FTPS migration evidence

## English

r555 reconciliation run 49855113430/job 153624609150 passed seven regression tests, then reported 24/156 revalidated and 132 unresolved (38 native/server, 90 preview/matrix, four missing required path). The previous 42/156 result belonged to earlier source pins; it is not the current count. r553 real FTPS 49853878896 passed all four roles and exact native and hardened server markers. The missing path is exclusively its intentionally deleted Python helper; the strict validator also still demanded that obsolete file.

The archive is unchanged. For the FTPS scoped record only, the reconciler now replaces the retired helper source requirement with rust/plugins/ftp-ftps/src/unique.rs, requires the old file absent and new file present, and retains every other source pin, exact workflow and native plus per-role hardened markers. The strict current validator requires the native module pin and rejects retired helper path/record. No generic missing path exception and no acceptance of old Python evidence. Regression covers missing native module, both implementations, unrelated missing pins and immutable archive. The actual r553 run can supply the new receipt only if every required blob matches. New audit triggered through the reconciliation script; current application/lockfiles untouched.

At initial review r553 had 24 successful workflows, six running, three queued, two cancelled and one intentionally skipped. r554 native labs still pending (two running, three queued). Security remains in progress. No positive B402 scan result yet. Signed matrix is pending, which blocks many preview roles even when native markers are available. No authoritative state change, security exception, release or tag.

## Italiano

Riconciliazione r555 (49855113430): sette test riusciti, 24/156 ruoli rivalidati e 132 irrisolti. I 42 precedenti erano riferiti a pin sorgente precedenti e non rappresentano il candidato corrente. I quattro ruoli con file mancante appartengono esclusivamente a FTPS: il validatore richiedeva ancora l'helper Python rimosso, nonostante il laboratorio nativo r553 riuscito.

Archivio storico immutato. Solo per FTPS scoped il riconciliatore sostituisce il pin dell'helper con unique.rs, richiedendo assenza dell'helper e presenza del nuovo modulo, conservando tutti gli altri pin, workflow, marker nativo e marker hardened per ogni ruolo. Anche il validatore rigoroso impone il nuovo pin e rifiuta l'helper. Nessuna deroga generica ai file mancanti. Test di regressione per assenza del modulo, compresenza delle implementazioni, altri pin mancanti e archivio immutato. Il run r553 è utilizzabile solo con tutti i blob corrispondenti.

24 workflow r553 superati alla verifica iniziale, sei in corso, tre in coda, due annullati, uno saltato intenzionalmente. Laboratori r554 e audit ancora pendenti; la matrice firmata blocca molti ruoli preview. Nessuna modifica applicativa, lockfile, stato approvato o policy di sicurezza. Nessuna promozione RC.
