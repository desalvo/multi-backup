# Qualificazione moduli / Module qualification — r516

## Italiano

90 moduli indipendenti, 284 ruoli ABI ammessi, di cui 280 schedulabili e 4 candidati locali con autorizzazione aggiuntiva AFS/iCloud. Non sono sinonimi di READY. Il workflow signed-candidate-packages verifica 180 installazioni reali (90 per architettura Linux x86_64/aarch64), firma Ed25519 effimera, digest, policy, probe, installazione, rifiuto duplicato e rimozione dopo revoca. Schema 3 distingue 560 dispatch negativi reali dello scheduler e 8 dispatch negativi locali; verifica anche il rifiuto pre-worker delle scritture locali in scheduler, della capability mancante e della revoca. Non certifica un backup positivo o un ripristino di ogni provider. La matrice è prerequisito del Production Gate unico.

Il riconciliatore delle evidenze dei 53 provider expansion riparte dall'archivio r488, non attribuisce risultati storici a codice cambiato, cerca run/job conclusi con successo e identità esatta dei blob e produce proposte parziali solo per record verificati. Gli altri mantengono lo stato corrente; nessuna promozione automatica. La qualifica produttiva resta separata e richiede i gate applicabili.

## English

90 independent modules, 284 admitted ABI roles, including 280 scheduler-capable and four explicitly authorized isolated local candidates for AFS/iCloud. This is not READY. The signed-candidate-packages matrix tests 180 native installations, ephemeral Ed25519 signatures, digests, policy, native probe, duplicate refusal and removal after revocation. Schema 3 records 560 real negative scheduler dispatches and eight local dispatches, including pre-worker denial of local-only writes via scheduler, missing capability and revocation. It does not prove positive provider recovery or release signing. The matrix is a prerequisite of the single Production Gate.

The 53-provider expansion reconciler uses the quarantined r488 historical scope only as a requirement for new matching evidence, validates completed runs/jobs and exact relevant source blobs, and emits partial proposals without changing authoritative status. Unresolved providers remain candidates. Physical hardware is not a mandatory release gate under RELEASE_QUALIFICATION_POLICY.json if representative software acceptance exists; scope limitations and genuine service tests must be reported honestly.
