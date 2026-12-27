# Internal review and qualification / Revisione e qualifica interne

## English

The owner selected three AI review sessions separate from the implementation session. Session review_a covers A, review_b covers B and review_c covers C and D. Each checks the mapped sections and exact tracked digest. A decision identifies its scope, inspected files and grounds. Only an explicit APPROVE covers a verified family. WITHHOLD remains pending. Automated test runs issue zero approvals. These records do not represent decisions by AgID or a third party. Protect the development and release branches and verify reviewer provenance separately before publication.

For an offline reader enable protection.networkPolicy.enabled and isolatedReader, provide non-empty gatewayNamespaceLabels and gatewayPodLabels and retain the hardened read-only vault. Only the matching gateway pods in the matching namespace can initiate TCP 8080 traffic. No outbound connection or external identity service is intended. Use an enforcing network plugin and check every other additive policy before use. Verify actual traffic in the intended environment. This profile is unsuitable for replicas and connected backups.

Run the migration checker with --catalog and --qualification-report against a clean commit. Each provider needs a summary for each of dynamic_field_evidence, signed_package_evidence and runtime_routing_evidence under docs/production-evidence as PROVIDER-KIND.json. Include schema 1, the exact identity fields from the manifest except receipt_sha256, distinct tested module digests in modules for x86_64 and aarch64, and positive boolean checks by role from RECEIPTS. The checker requires the same module bytes across the three reports, an explicit production scope, job, attempt, run and source. Bind the raw file digest in the manifest. Commit only sanitized summaries. Verify original jobs and signed artifacts separately. Never issue production records for development keys.

## Italiano

Il titolare ha scelto tre sessioni IA separate da quella di sviluppo. review_a valuta A, review_b valuta B e review_c valuta C e D. Ogni decisione indica perimetro, sezioni, motivazione, file esaminati e impronta. Solo APPROVE verifica una famiglia. WITHHOLD lascia il controllo aperto. Le prove automatiche non rilasciano approvazioni. Le decisioni sono interne al progetto. La provenienza dei giudizi e la protezione dei rami vanno verificate prima di pubblicare.

Per il lettore offline attivare enabled e isolatedReader in protection.networkPolicy e indicare entrambi i selettori del gateway. Mantenere la protezione del deposito in sola lettura. Il profilo ammette il gateway specificato sulla TCP 8080 e blocca le connessioni in uscita, incluso il DNS. Verificare che il plugin di rete applichi le regole e che altre policy non concedano accessi aggiuntivi. Provare i flussi prima dell'uso. Escludere repliche e servizi esterni.

Il rapporto --qualification-report elenca i ruoli e le ricevute mancanti per ogni modulo. Occorrono tre riepiloghi tracciati, relativi a recupero, pacchetto firmato e instradamento. Le impronte devono coincidere sulle due architetture tra le tre prove. Verificare i job originali e le firme separatamente. Conservare nel repository solo i metadati indispensabili. Le chiavi monouso del laboratorio restano escluse dalla qualifica produttiva.
