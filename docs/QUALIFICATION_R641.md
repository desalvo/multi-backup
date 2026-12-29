# r641 · Restarting production checks / Riavvio dei controlli di produzione

## Evidence from r640 / Riscontri della r640

[Source](https://github.com/desalvo/multi-backup/commit/707d0b5e38e9bf1b6422a9a9126e824b93a12bc9) · [Integrated attempt 3](https://github.com/desalvo/multi-backup/actions/runs/52416330947/attempts/3) · [Production attempt 3](https://github.com/desalvo/multi-backup/actions/runs/52416330728/attempts/3) · [Linux lab](https://github.com/desalvo/multi-backup/actions/runs/52416330728/job/162248370014).

| Check / Prova | Integrated / Integrata | Production / Produzione |
|---|---|---|
| Vault ARM64 | [No runner](https://github.com/desalvo/multi-backup/actions/runs/52416330947/job/162237551295) | [No runner](https://github.com/desalvo/multi-backup/actions/runs/52416330728/job/162241738385) |
| Signed modules / Moduli firmati ARM64 | [No runner](https://github.com/desalvo/multi-backup/actions/runs/52416330947/job/162239129325) | [No runner](https://github.com/desalvo/multi-backup/actions/runs/52416330728/job/162244913303) |

GitHub reported insufficient macOS ARM capacity. None of the four jobs ran a step. All four installer builds and Galera passed in the integrated run. The Linux lab verified 90 modules, 284 roles and 568 archives on r640. Neither workflow qualified the build. No r640 evidence may qualify another revision.

GitHub ha segnalato capacità insufficiente su macOS ARM. Nessuno dei quattro job ha eseguito un passo. La CI integrata ha superato i quattro installer e Galera. Il laboratorio Linux ha verificato 90 moduli, 284 ruoli e 568 archivi sulla r640. Entrambe le esecuzioni hanno lasciato la build senza qualifica. Le prove valgono solo per quel commit.

## Running the checks

On an authorized full run, the two workflows share one queue for Apple Silicon. The installer, vault, desktop notification tests and signed module caller wait for each other. The signed module caller reserves the slot for the full reusable workflow to preserve its independently reviewed source. The later DMG and agent jobs also use the queue for ARM. Intel builds keep separate slots. Waiting may take longer. An unavailable hosted runner can still interrupt the run.

1. For a scheduling failure, inspect the job annotation and the runner assignment. Investigate test failures before retrying. In Production CI rerun **Verify source before production checks** with its dependent jobs. In the integrated run rerun **source** with its dependent jobs. Retain the original attempts for diagnosis.
2. Check the full commit, run ID and attempt for each workflow independently. Check every mandatory family and the signed matrix digest. A changed checkout, missing native result or stale receipt blocks acceptance. Never copy a receipt between attempts or combine partial workflows.
3. Accept the lab build only when both full runs pass on the same commit and the unsigned technical archive has been checked against the GitHub digest and internal inventory. Follow [trial limits](TECHNICAL_RC.md) and [role scope](QUALIFICATION_R638.md). This procedure neither signs nor publishes the product.

## Esecuzione dei controlli

Le due CI complete autorizzate condividono una coda per Apple Silicon. Installer, vault, notifiche desktop e moduli firmati attendono il proprio turno. Per conservare il sorgente già esaminato dei moduli firmati, il chiamante riserva il posto per tutta la verifica dei moduli. La stessa coda serve le build ARM successive di DMG e agente. Intel rimane indipendente. L’attesa può aumentare e resta possibile la mancata assegnazione di una macchina.

1. Se manca un runner, leggere le annotazioni di GitHub e controllare l’assegnazione. Analizzare prima eventuali errori nei test. In Production CI riavviare **Verify source before production checks** con tutte le dipendenze a valle. Nella verifica integrata riavviare **source** con i job a valle. Conservare i tentativi precedenti per la diagnosi.
2. Verificare separatamente per ogni flusso commit completo, esecuzione e tentativo. Controllare tutte le famiglie obbligatorie e l’impronta della matrice firmata. Sorgente alterato, prova nativa mancante o ricevuta obsoleta bloccano l’accettazione. Vietato trasferire ricevute fra tentativi o combinare esiti parziali.
3. Accettare la build di laboratorio solo dopo il successo completo dei due flussi sul medesimo commit e la verifica dell’archivio tecnico non firmato rispetto all’impronta GitHub e all’inventario interno. Consultare [limiti della prova](TECHNICAL_RC.md) e [perimetro dei ruoli](QUALIFICATION_R638.md). Firma e pubblicazione restano escluse.
