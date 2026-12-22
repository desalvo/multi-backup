# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-22**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [4babf94c0d9bc70763e9381b296c69669c93af40](https://github.com/desalvo/multi-backup/commit/4babf94c0d9bc70763e9381b296c69669c93af40).

r578 adds bounded signed comparison windows, offline signed plugin catalog and package inspection, six-target checks and historical draft review. Development only.

4babf94c documentation passed, production skipped. Local structural checks and four AgID contract tests passed. Rust, six native targets, extended TLS/PG16 and provider evidence pending on the new commit.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

## Next steps / Prossimi passi

- **MB-01** (in_progress) Test long reads, cancellation and authorization changes. Non-Unix comparison still requires a native identity and ACL implementation.
- **MB-02** (blocked) Recheck expansion evidence, owner-only historical Gitleaks review, 18 independent AgID controls, operational role and release gates.
- **MB-03** (in_progress) Resolve superseded drafts and review signed catalog continuity, durable sequence storage, rollback, UI and isolation without importing legacy execution.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
