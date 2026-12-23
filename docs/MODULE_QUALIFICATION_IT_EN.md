# Qualificazione moduli / Module qualification — r516

## Italiano

90 moduli indipendenti, 284 ruoli ABI ammessi, di cui 280 schedulabili e 4 candidati locali con autorizzazione aggiuntiva AFS/iCloud. Non sono sinonimi di READY. Il workflow signed-candidate-packages verifica 180 installazioni reali (90 per architettura Linux x86_64/aarch64), firma Ed25519 effimera, digest, policy, probe, installazione, rifiuto duplicato e rimozione dopo revoca. Schema 3 distingue 560 dispatch negativi reali dello scheduler e 8 dispatch negativi locali; verifica anche il rifiuto pre-worker delle scritture locali in scheduler, della capability mancante e della revoca. Non certifica un backup positivo o un ripristino di ogni provider. La matrice è prerequisito del Production Gate unico.

Il riconciliatore delle evidenze dei 53 provider expansion riparte dall'archivio r488, non attribuisce risultati storici a codice cambiato, cerca run/job conclusi con successo e identità esatta dei blob e produce proposte parziali solo per record verificati. Gli altri mantengono lo stato corrente; nessuna promozione automatica. La qualifica produttiva resta separata e richiede i gate applicabili.

## English

90 independent modules, 284 admitted ABI roles, including 280 scheduler-capable and four explicitly authorized isolated local candidates for AFS/iCloud. This is not READY. The signed-candidate-packages matrix tests 180 native installations, ephemeral Ed25519 signatures, digests, policy, native probe, duplicate refusal and removal after revocation. Schema 3 records 560 real negative scheduler dispatches and eight local dispatches, including pre-worker denial of local-only writes via scheduler, missing capability and revocation. It does not prove positive provider recovery or release signing. The matrix is a prerequisite of the single Production Gate.

The 53-provider expansion reconciler uses the quarantined r488 historical scope only as a requirement for new matching evidence, validates completed runs/jobs and exact relevant source blobs, and emits partial proposals without changing authoritative status. Unresolved providers remain candidates. Physical hardware is not a mandatory release gate under RELEASE_QUALIFICATION_POLICY.json if representative software acceptance exists; scope limitations and genuine service tests must be reported honestly.

## r582–r585 · Module replacements / Sostituzione dei moduli

The [native Linux matrix](https://github.com/desalvo/multi-backup/actions/runs/51205757958) tested 90 modules on both x86-64 and ARM64. Each cycle installed the signed package, advanced its catalog from sequence 7 to 8, updated a module to a signed fixture with a distinct ELF metadata section and rolled it back to the original bytes. Every cycle checked 12 refusals for catalog state and 9 for package changes. The executable behavior of the two test revisions is the same. Temporary signing keys and synthetic version changes do not cover production upgrades or data migration. See [operator procedure](RC_RECOVERY_CATALOG_R578.md).

La [matrice Linux](https://github.com/desalvo/multi-backup/actions/runs/51205757958) ha collaudato i 90 moduli su x86-64 e ARM64. Per ciascun modulo ha installato il pacchetto firmato, avanzato il catalogo dalla sequenza 7 alla 8, aggiornato la libreria di prova e ripristinato i byte originali. Ogni ciclo ha verificato 12 rifiuti sullo stato e 9 sulle sostituzioni. Le due revisioni di prova differiscono nei metadati ELF e mantengono lo stesso codice eseguibile. Le chiavi temporanee e le versioni di laboratorio non qualificano una migrazione dei dati o un aggiornamento di produzione. Consultare la [procedura amministrativa](RC_RECOVERY_CATALOG_R578.md).
