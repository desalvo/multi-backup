# RC qualification blockers — r548 audit of r547

Exact source: `305378dd310bc2ed2ad95f738083233ce0c12ef2`. Production run: [49830904873](https://github.com/desalvo/multi-backup/actions/runs/49830904873). Audit branch only: do not merge audit into a frozen candidate while its production run is active.

## English

The r546 genuine RAM/FUSE lab passed. r547 production CI is running; no production success claimed. Static source audit against the exact r547 Git tree finds 90/90 providers without static execution, 284 applicable roles, 49 providers with historical field evidence, and 0 fully qualified. All 53/53 archived expansion records (156/156 roles) contain changed source blobs. All 18/18 independent security reviews are pending. 0 missing evidence-candidate path references (not a review result).

The companion JSON records each provider, historical source pin mismatch and control's evidence-candidate paths. It is not approval, certification or current runtime evidence. A valid review must be performed independently, with real reviewer identity, date, rationale, record digest and the source digest from `python3 scripts/ci/check-agid-security.py --source-digest` in a clean checkout of the exact reviewed candidate. Do not copy fabricated review records or mark controls verified from a green CI. `--require-complete` must succeed before release. Existing candidate package lifecycle and routing records are historical, not positive live provider qualification.

## Italiano

La r546 ha superato il laboratorio RAM/FUSE. La Production CI r547 è avviata, non ancora qualificata. Audit statico sull'albero Git esatto: 90/90 provider senza esecuzione statica, 284 ruoli applicabili, 49 provider con evidenze di campo registrate e 0 qualificati integralmente. Tutte le 53/53 evidenze archiviate di espansione (156/156 ruoli) contengono pin sorgente modificati. Tutti i 18/18 controlli AgID attendono revisione indipendente. Riferimenti a file candidati mancanti: 0; questo non costituisce un esito di revisione.

Il JSON allegato individua i singoli provider, le sorgenti cambiate e i percorsi candidati per la revisione dei controlli. Ordine operativo: (1) completare CI r547 e analizzare i job effettivi; (2) eseguire riconciliazione delle evidenze sui blob correnti con marker reali e job riusciti; (3) revisione indipendente dei 18 controlli sull'esatto digest sorgente; (4) verificare packaging, routing e gate prima della promozione. Nessun aggiornamento dello stato approvato. Il ramo candidato non viene modificato dall'audit.

| Controllo | Stato | Evidenze candidate |
|---|---|---:|
| A-01 — Requisiti e responsabilità del ciclo di vita | pending_review | 35 |
| A-02 — Revisione indipendente e criteri di accettazione | pending_review | 42 |
| A-03 — Analisi statica/dinamica, regressione e penetration test | pending_review | 1 |
| A-04 — Vulnerabilità, patch, disclosure e fine supporto | pending_review | 1 |
| A-05 — Supply chain, SBOM, provenienza immutabile e lockfile | pending_review | 7 |
| B-01 — Validazione input e prevenzione injection | pending_review | 71 |
| B-02 — Autenticazione, sessioni, autorizzazione e isolamento tenant | pending_review | 29 |
| B-03 — Ciclo di vita delle credenziali, minimo privilegio e zeroizzazione | pending_review | 74 |
| B-04 — Crittografia, TLS verificato, integrità e protezione replay | pending_review | 29 |
| B-05 — File, archivi, staging sicuro e protezione race condition | pending_review | 31 |
| B-06 — Errori sicuri, diagnostica anonima, audit e privacy | pending_review | 52 |
| B-07 — Sicurezza memoria, unsafe/FFI e limiti risorse | pending_review | 2 |
| B-08 — Integrità backup/restore e protezione operazioni distruttive | pending_review | 78 |
| C-01 — Hardening piattaforme, container, cluster e host | pending_review | 1 |
| C-02 — Default sicuri, segmentazione e minimo privilegio deployment | pending_review | 1 |
| C-03 — Installazione firmata, aggiornamento, rollback e revoca | pending_review | 26 |
| D-01 — Threat model, confini, abusi e rischio residuo | pending_review | 54 |
| D-02 — Privacy by design, minimizzazione, retention, recupero e risposta incidenti | pending_review | 2 |
