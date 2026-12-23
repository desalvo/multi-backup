# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [1dac8f21618a66c13aa96b5fc2936dcc93d60e98](https://github.com/desalvo/multi-backup/commit/1dac8f21618a66c13aa96b5fc2936dcc93d60e98).

r595 provisions the installer-pinned Go 1.27.4 toolchain for both native macOS portability jobs and checks version and target before building the two age commands. A regression test requires setup before use. No product or release scope change.

r594 passed security with one RC-only MB-58 exception, AgID inventory, CI policy and manuals. Both Linux and both Windows jobs passed. Intel macOS failed before compilation because go was missing. The r593 Intel job passed after 611 seconds of Homebrew setup and its Apple Silicon job was cancelled before starting. Local r595 CI policy checks passed 15 tests each on Python 3.11 through 3.13. Check the r595 native matrix.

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

- **MB-01** (in_progress) PG16 and HTTPS passed all 34 cases. Long local comparisons passed. Qualify Windows file handles, reparse points, owner and effective ACLs before enabling reconciliation. Validate cancellation under real slow storage.
- **MB-02** (blocked) Recheck MB-58 on 2026-12-30 before the Pillow exception expires on 2027-01-06 UTC. Complete the 18 independent AgID control reviews and the remaining release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Prioritize positive provider acceptance for the 90 experimental roles, worker isolation and remaining cluster safety gates. Revalidate or downgrade records before changing pinned source.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
