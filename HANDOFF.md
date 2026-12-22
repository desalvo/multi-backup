# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-22**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [96f1220aa3216201b011181f47b282c3bc350439](https://github.com/desalvo/multi-backup/commit/96f1220aa3216201b011181f47b282c3bc350439).

r580 prepares the source-bound independent review index and rejects incomplete histories before the private owner scan. All 21 draft PRs closed after review, no branch deletion or main merge. No RC or production release.

r579 passed 13 signed package jobs, documentation, trigger policy and AgID contract. 180 real Linux installs and catalog checks, 720 catalog denials, 568 negative worker dispatches. r578 passed core/server, 29 HTTPS cases, 156/156 expansion evidence checks and Ubuntu DEB recovery. Native portability passed on Linux and Windows on both architectures and macOS Intel. Check outstanding macOS ARM64 and native installer jobs on r578. r580 local policy checks and 16 tests passed. Check remote CI on the checkpoint itself.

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
- **MB-02** (blocked) Owner-only Gitleaks review (#58), 18 independent AgID reviews, exact operational role and release gates remain.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Catalog and native package matrix passed. Pending durable sequence state, rollback, UI and worker isolation review.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
