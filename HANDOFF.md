# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [51b67da5c84618bf4e8923219c000083824310ca](https://github.com/desalvo/multi-backup/commit/51b67da5c84618bf4e8923219c000083824310ca).

r586 records 66 scoped Linux x86-64 administrator roles across 25 expansion providers and 90 experimental roles across the other 28. No production authorization or promotion. All 90 modules remain dynamic candidates. The 21 previous PRs are closed, no main merge or publication.

r585 audit revalidated 156/156 expansion roles, 216 distinct source pins and 34 jobs across 23 successful runs. r582 signed Linux matrix passed 180/180 update and rollback cycles, 473 Rust tests passed and 32 were ignored. r584 Ceph, policy and 8-PDF rebuild passed. Windows and Ubuntu installer tests passed. Recheck macOS, the refreshed package matrix, both inventories and regenerated manuals. Security last failed on r581 with one advisory per Python manifest and an unresolved private history scan. 18 independent AgID reviews pending.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

- [docs/AGID_SECURE_DEVELOPMENT.md](docs/AGID_SECURE_DEVELOPMENT.md)
- [docs/SECURITY_CREDENTIALS_AND_RISK.md](docs/SECURITY_CREDENTIALS_AND_RISK.md)

- [docs/MODULE_QUALIFICATION_IT_EN.md](docs/MODULE_QUALIFICATION_IT_EN.md)

## Next steps / Prossimi passi

- **MB-01** (in_progress) Extended comparison passed positive and negative PG/TLS fixtures. Measure long reads and review non-Unix file identity and ACLs.
- **MB-02** (blocked) Resolve remaining Python audit counts, private owner history review (#58), 18 independent AgID reviews, exact operational role and release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Confirm latest native jobs and scope rendering. Prioritize positive provider acceptance for the 90 experimental roles, worker isolation and remaining cluster safety gates. Revalidate or downgrade records before changing pinned source.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
