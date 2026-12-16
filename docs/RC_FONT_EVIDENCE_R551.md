# r551 — coordinated font dependency fix and evidence backlog

## English

r550 desktop focused validation (49844537155, job 153586952934) failed at ab_glyph 0.2.32 because owned_ttf_parser 0.25.3 made PreParsedSubtables.face private. The r551 desktop lockfile updates ab_glyph to registry-verified 0.2.33, which explicitly requires owned_ttf_parser ^0.25.3. Existing rasterizer and font dependency names remain unchanged; no downgrade to yanked releases. Actual locked build and GUI unit tests still required. This does not resolve ttf-parser's upstream unmaintained warning.

Expansion reconciliation r550 (49844537040/job 153586811005) passed its five unit tests, produced 42 revalidated roles and 114 unresolved roles (156 total), and deliberately exited 2. Artifact 17023160231 contains the partial candidate and reports. The result is a scoped evidence proposal, not production admission. r551 adds a structured unresolved backlog grouped by reason and by provider, with the historical required workflow paths and a redacted static summary in CI. The existing complete-only exit, pin equality, job success, markers and strict validators remain unchanged. No promotion or authoritative inventory modification.

Core Rust audit had zero findings at r549. r550 weekly scan is still in progress at the time of this revision, with the Python step failed; its completed log is not yet available. Remaining Rust dependency and Gitleaks/independent AgID review blockers remain. No release, tag, or full production rerun requested.

## Italiano

Il desktop r550 non ha compilato a causa del campo face divenuto privato in owned_ttf_parser 0.25.3, usato da ab_glyph 0.2.32. La r551 aggiorna ab_glyph a 0.2.33, che richiede esplicitamente owned_ttf_parser ^0.25.3, con checksum verificato nel registro. Nessun downgrade a versione ritirata. Compilazione locked e test GUI da confermare; resta la segnalazione ttf-parser non mantenuto.

La riconciliazione r550 ha ottenuto 42 ruoli rivalidati e 114 irrisolti (su 156); codice 2 intenzionale. Artifact 17023160231 con proposta parziale. Aggiunto backlog strutturato per motivazione e provider, con workflow richiesti dalle evidenze storiche e riepilogo privo dei dettagli del validatore. Vincoli sui blob, sui job riusciti e sui marker invariati, nessuna promozione. Lo scan settimanale r550 è ancora in corso alla pubblicazione, con fase Python fallita e log finale non disponibile. Restano blocchi sicurezza e revisione indipendente. Nessuna RC.
