# Qualificazione moduli / Module qualification — r516

## r638 · Production software lab / Laboratorio per la qualifica produttiva

[Read the acceptance criteria and limits](QUALIFICATION_R638.md). The branch profile checks signed lifecycle, restored role dispatch and native archive roundtrips for 284 roles on both Linux targets. The service tiers and release checks below remain separate.

[Perimetro e criteri di accettazione](QUALIFICATION_R638.md). La CI del ramo verifica pacchetti firmati, instradamento dei ruoli dopo il recupero e ripristino di dati sintetici per i 284 ruoli su entrambe le architetture Linux. Restano separati i livelli operativi dei servizi e i controlli di rilascio.

## Italiano

90 moduli indipendenti, 284 ruoli ABI ammessi, di cui 280 schedulabili e 4 candidati locali con autorizzazione aggiuntiva AFS/iCloud. Non sono sinonimi di READY. Il workflow signed-candidate-packages verifica 180 installazioni reali (90 per architettura Linux x86_64/aarch64), firma Ed25519 effimera, digest, policy, probe, installazione, rifiuto duplicato e rimozione dopo revoca. Schema 3 distingue 560 dispatch negativi reali dello scheduler e 8 dispatch negativi locali; verifica anche il rifiuto pre-worker delle scritture locali in scheduler, della capability mancante e della revoca. Non certifica un backup positivo o un ripristino di ogni provider. La matrice è prerequisito del Production Gate unico.

Il riconciliatore delle evidenze dei 53 provider expansion riparte dall'archivio r488, non attribuisce risultati storici a codice cambiato, cerca run/job conclusi con successo e identità esatta dei blob e produce proposte parziali solo per record verificati. Gli altri mantengono lo stato corrente; nessuna promozione automatica. La qualifica produttiva resta separata e richiede i gate applicabili.

## English

90 independent modules, 284 admitted ABI roles, including 280 scheduler-capable and four explicitly authorized isolated local candidates for AFS/iCloud. This is not READY. The signed-candidate-packages matrix tests 180 native installations, ephemeral Ed25519 signatures, digests, policy, native probe, duplicate refusal and removal after revocation. Schema 3 records 560 real negative scheduler dispatches and eight local dispatches, including pre-worker denial of local-only writes via scheduler, missing capability and revocation. It does not prove positive provider recovery or release signing. The matrix is a prerequisite of the single Production Gate.

The 53-provider expansion reconciler uses the quarantined r488 historical scope only as a requirement for new matching evidence, validates completed runs/jobs and exact relevant source blobs, and emits partial proposals without changing authoritative status. Unresolved providers remain candidates. Physical hardware is not a mandatory release gate under RELEASE_QUALIFICATION_POLICY.json if representative software acceptance exists; scope limitations and genuine service tests must be reported honestly.

## r582–r585 · Module replacements / Sostituzione dei moduli

The [native Linux matrix](https://github.com/desalvo/multi-backup/actions/runs/51205757958) tested 90 modules on both x86-64 and ARM64. Each cycle installed the signed package, advanced its catalog from sequence 7 to 8, updated a module to a signed fixture with a distinct ELF metadata section and rolled it back to the original bytes. Every cycle checked 12 refusals for catalog state and 9 for package changes. The executable behavior of the two test revisions is the same. Temporary signing keys and synthetic version changes do not cover production upgrades or data migration. See [operator procedure](RC_RECOVERY_CATALOG_R578.md).

La [matrice Linux](https://github.com/desalvo/multi-backup/actions/runs/51205757958) ha collaudato i 90 moduli su x86-64 e ARM64. Per ciascun modulo ha installato il pacchetto firmato, avanzato il catalogo dalla sequenza 7 alla 8, aggiornato la libreria di prova e ripristinato i byte originali. Ogni ciclo ha verificato 12 rifiuti sullo stato e 9 sulle sostituzioni. Le due revisioni di prova differiscono nei metadati ELF e mantengono lo stesso codice eseguibile. Le chiavi temporanee e le versioni di laboratorio non qualificano una migrazione dei dati o un aggiornamento di produzione. Consultare la [procedura amministrativa](RC_RECOVERY_CATALOG_R578.md).

## r586 · Reviewed expansion scope / Ambito di espansione verificato

The [reconciliation run](https://github.com/desalvo/multi-backup/actions/runs/51210500885) checked all 156 roles across the 53 expansion providers. The reviewed records refer to 216 source files and 34 jobs in 23 successful workflow runs. The [RADOS run](https://github.com/desalvo/multi-backup/actions/runs/51207999387) used the corrected Tentacle client. The other results refer to the unchanged relevant files from [r582](https://github.com/desalvo/multi-backup/commit/ac2f64cd0516f475c17ed93fa15e22520d65c2e2).

La [verifica](https://github.com/desalvo/multi-backup/actions/runs/51210500885) copre i 156 ruoli dei 53 provider aggiuntivi. I riferimenti comprendono 216 file e 34 job di 23 esecuzioni concluse con successo. Il laboratorio RADOS ha usato il client Tentacle aggiornato. Per gli altri risultati i file rilevanti corrispondono alla r582.

| Scope / Ambito | Providers | Roles / Ruoli | Evidence / Prova |
| --- | ---: | ---: | --- |
| READY* | 25 | 66 | Native provider and signed local administrator route on Linux x86-64 / Provider nativo e percorso amministrativo locale firmato su Linux x86-64 |
| Preview / Anteprima | 28 | 90 | 32 unit checks, 36 signed boundary checks, 22 signed artifact handoffs / 32 controlli unitari, 36 sui limiti delle operazioni firmate, 22 sul trasferimento di artefatti firmati |

Read the specific limits for each provider in the [expansion inventory](PROVIDER_EXPANSION_BACKLOG.json) before planning recovery. READY* covers only the listed operations. Examples include an offline disk and a local emulator. The designation gives no authority to run a task. Deployment and qualification of all 284 roles remain separate.

Consultare i limiti del singolo provider nell’[inventario](PROVIDER_EXPANSION_BACKLOG.json) prima di pianificare un ripristino. READY* copre soltanto le operazioni indicate, in alcuni casi su disco offline o emulatore locale. La classificazione non concede privilegi di esecuzione. Restano separati il rilascio e la qualifica di produzione dei 284 ruoli.

## Checking a proposal pair / Verifica dei due registri

The online reconciliation tool writes both the expansion backlog and the module inventory when at least one role has new evidence. Review files with the same suffix together. A partial proposal preserves all unresolved entries. Its nonzero exit status still signals incomplete coverage. The offline check only identifies changed sources.

Use the final `requalification-report.json` in the same output directory. Confirm the target Git commit and both SHA-256 values in `proposal_sha256` before reviewing a pair. Discard incomplete outputs. Each Preview label must match the validated job, run, scope and source and must remain excluded from production. The hashes check the files in transit. Verify the origin of the report and the underlying job evidence independently. The tool leaves tracked files unchanged.

La riconciliazione online propone insieme il registro dei provider e l’inventario dei moduli quando ci sono nuove prove. Esaminare i due file con lo stesso suffisso. Una proposta parziale conserva le voci irrisolte e termina con un codice di errore. La modalità offline identifica soltanto i sorgenti cambiati.

Prima della revisione controllare il commit e le due impronte SHA-256 nel campo `proposal_sha256` del rapporto finale `requalification-report.json`. Scartare output incompleti. Verificare anche la provenienza del rapporto e i risultati originali dei job. Le etichette Preview devono riferirsi alle stesse esecuzioni e restano escluse dalla produzione. Il comando lascia invariati i file versionati.

[r623 package matrix](https://github.com/desalvo/multi-backup/actions/runs/52039284991). The verified artifact 17948500491 has SHA-256 `2897e00fcf85adc5bc43c09640e10ec92e9820f00829dc26b5432a7fe4735e30`. All 180 entries include ELF build protection checks. Le 180 voci coprono le due architetture Linux, con firme effimere. Le prove comprendono 180 aggiornamenti e 180 ritorni alla versione precedente.

## r625 · Scoped native readback / Rilettura nativa limitata

[Hosted proof](https://github.com/desalvo/multi-backup/actions/runs/52040080085). Four pairs of B-In and R-Out roles on Linux x86_64 moved from Preview to local signed administrator tasks. The handoff accepts quiescent files up to 8 MiB. The lab checks Cassandra SSTables, an InfluxDB portable backup and an OpenSearch index on fresh instances. Gitea readback covers Git history and object integrity only. The service export and import steps are external to the module. Each record in PROVIDER_EXPANSION_BACKLOG.json pins both signed routes, module hash, image digest, run, attempt, job, archive digest and relevant source files.

Otto ruoli escono da Preview nel solo perimetro di passaggio di file quiescenti fino a 8 MiB su Linux x86_64 con amministratore locale. Il laboratorio esegue esportazione e importazione esternamente al modulo. Verifica una riga Cassandra, un punto InfluxDB, un documento OpenSearch e la storia Git del dump Gitea. Non copre il ripristino completo del servizio o la pianificazione remota. I 166 ruoli ammessi e i 118 ruoli esclusi si riferiscono alla nuova politica. Per verificare lo ZIP storico r618 usare la revisione r619 e la sua politica.
