# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-22**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [8f3bfa7b853781eab5692f9202d06b780d622ffa](https://github.com/desalvo/multi-backup/commit/8f3bfa7b853781eab5692f9202d06b780d622ffa).

r581 updates the PDF dependency, shares its manifest across CI, checks atomic cover assembly and triggers audits for both Python manifests. 21 historical draft PRs closed after review, no branch deletion or main merge. No RC or production release.

r578 passed native portability 6/6, core/server, 29 HTTPS fixtures, 156/156 expansion evidence and installer recovery on Ubuntu, Windows and macOS ARM64. Recheck Intel DMG. r579 passed 13 signed package jobs with 180 installs, 720 catalog denials and 568 dispatch denials. r580 passed documentation, policy and AgID inventory. The security run failed on Python dependencies (1 and 2 advisories per manifest) and private history review. Rust audit and Bandit medium/high counts were zero. Three r581 local PDF regressions passed with the prior local library. Verify the upgraded dependency and audit results on GitHub.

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
- **MB-04** (in_progress) Catalog and native package matrix passed. Pending durable sequence state, rollback, UI and worker isolation review.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
