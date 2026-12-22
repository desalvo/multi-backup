# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-22**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [2a34eb16e0d5573b81c2af5f1d4412f22b167d70](https://github.com/desalvo/multi-backup/commit/2a34eb16e0d5573b81c2af5f1d4412f22b167d70).

r579 extends native signed-package tests with offline catalog inspection. All 21 historical drafts closed after review, no branches removed. Main and releases unchanged.

r578 at 2a34eb16 passed Rust (378 core, 68 server), live PG16 with 29 HTTPS cases, signed AFS, OIDC, Linux age, documentation (8 PDFs), trigger policy, AgID contract and expansion audit. Linux and Windows portability passed on both architectures. macOS and installer workflows still pending at checkpoint. New package matrix pending.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

## Next steps / Prossimi passi

- **MB-01** (in_progress) Extended comparison passed positive and negative PG/TLS fixtures. Measure long reads and review non-Unix file identity and ACLs.
- **MB-02** (blocked) Owner-only Gitleaks review (#58), 18 independent AgID reviews, exact operational role and release gates remain.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Verify signed catalog/package matrix. Retain independent review of durable sequence state, rollback, UI and worker isolation.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
