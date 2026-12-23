# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [ac2f64cd0516f475c17ed93fa15e22520d65c2e2](https://github.com/desalvo/multi-backup/commit/ac2f64cd0516f475c17ed93fa15e22520d65c2e2).

r583 repairs a YAML test filter and checks that all six native runners test the shared catalog module and compile its CLI. No product code change since r582. No release.

r582 SQLite and signed AFS suites passed. Portability failed to parse the unquoted Rust test filter. A separate policy job parses all workflows. Check both again on r583. The corrected workflows parse locally and the targeted policy test passed. Native package, installer and service suites still running on r582. r581 security review remains blocked.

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
- **MB-04** (in_progress) Check r583 portability and policy. Verify r582 package changes and repeat expansion reconciliation after the provider runs complete.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
