# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-23**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [c392f63e756fc340e6ca806ac2085bd2b98c9640](https://github.com/desalvo/multi-backup/commit/c392f63e756fc340e6ca806ac2085bd2b98c9640).

r589 implements owner approval MB-58 for one shared unpatched finding on the non-publishing RC branch until 2027-01-06 00:00 UTC. Production remains strict. Recheck upstream before expiry.

r588 weekly review failed only on the shared Python finding. Documentation and AgID inventory passed. Local r589 checks reproduced the finding and distinguished RC acceptance from production failure. Verify the new weekly run before closing #58.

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
- **MB-02** (blocked) Follow up MB-58 by 2026-12-30 and remove acceptance on remediation. Resolve pinned-source lint, complete 18 independent AgID reviews, operational qualification and release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Prioritize positive provider acceptance for the 90 experimental roles, worker isolation and remaining cluster safety gates. Revalidate or downgrade records before changing pinned source.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
