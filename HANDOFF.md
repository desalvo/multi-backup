# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [e071a07f25a4f94aefbc76907cdc433aace470b6](https://github.com/desalvo/multi-backup/commit/e071a07f25a4f94aefbc76907cdc433aace470b6).

r582 adds Linux catalog sequence tracking, a read-only desktop comparison and an explicit signed downgrade procedure under the existing lifecycle lock. No PRs open at baseline. No main merge or release.

r578 passed native portability 6/6 and installer qualification 7/7 including Intel DMG. r579 passed the 180-package matrix. r581 passed documentation including 8 PDFs with pypdf 7.4.2, trigger policy and the 195-file AgID index. Security failed with one advisory in each Python manifest and pending history review. Production CI skipped. r582 local matrix evidence tests 6/6 passed. Verify the native matrix, GUI, installer and expansion runs on GitHub before attributing results to r582.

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
- **MB-04** (in_progress) Verify Linux recorded history, rollback and desktop review. Reconcile all 156 expansion roles on the new broker and review worker isolation.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
