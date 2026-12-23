# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [31eb8a8c17da947b9d49eee940967ce5ef64ff72](https://github.com/desalvo/multi-backup/commit/31eb8a8c17da947b9d49eee940967ce5ef64ff72).

r585 validates job provenance on each active expansion record and requests a fresh review of 156 roles against the r582 code and r584 RADOS lab. No automatic promotion.

r582 passed 378 core, 68 server and 27 desktop tests with 32 ignored. 180 Linux updates and rollbacks, 2160 state denials, 1620 change denials, 720 catalog denials and 568 negative dispatches passed. All 14 dynamic module jobs passed. r584 passed the three-node Ceph rerun including RGW WORM, four native RADOS roles and four signed admin routes. Policy and PDF jobs passed. macOS installer and portability still pending after ARM64 runner cancellation. r581 security blockers remain.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

- [docs/AGID_SECURE_DEVELOPMENT.md](docs/AGID_SECURE_DEVELOPMENT.md)
- [docs/SECURITY_CREDENTIALS_AND_RISK.md](docs/SECURITY_CREDENTIALS_AND_RISK.md)

## Next steps / Prossimi passi

- **MB-01** (in_progress) Extended comparison passed positive and negative PG/TLS fixtures. Measure long reads and review non-Unix file identity and ACLs.
- **MB-02** (blocked) Resolve remaining Python audit counts, private owner history review (#58), 18 independent AgID reviews, exact operational role and release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Read the r585 expansion audit, check referenced jobs and source pins, apply only substantiated role scopes. Verify pending native macOS jobs and independent review requirements.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
