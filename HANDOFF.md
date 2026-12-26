# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-26**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [415af9ca5c6ce56b9aeb7fb06a64a7af72931c83](https://github.com/desalvo/multi-backup/commit/415af9ca5c6ce56b9aeb7fb06a64a7af72931c83).

r617 staggers macOS work and adds a single retry entry point to regenerate every receipt at the same SHA and attempt after runner cancellation. No software check is optional. Only an integrated successful run with all seven assets qualifies the unsigned technical bundle for isolated testing.

r616 passed native Windows to Linux PG16, 21 recoveries, AgID automation and both Linux architectures for all 90 packages. The integrated ARM64 installer was cancelled before runner assignment. Separate native acceptance passed but cannot substitute for that receipt. The three technical reviews on r616 issued no formal approvals. Review and verify the r617 run before using any bundle.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [docs/AGID_SECTION_PAGES.json](docs/AGID_SECTION_PAGES.json)

- [docs/TECHNICAL_RC.md](docs/TECHNICAL_RC.md)

- [docs/SERVER_TRIAL_R614.md](docs/SERVER_TRIAL_R614.md)

- [docs/RC_EVIDENCE_R608.md](docs/RC_EVIDENCE_R608.md)

- [docs/RC_CYCLE_R604.md](docs/RC_CYCLE_R604.md)

- [docs/PROXMOX_VM_LAB.md](docs/PROXMOX_VM_LAB.md)

- [docs/CLUSTER_ACCEPTANCE_R599.md](docs/CLUSTER_ACCEPTANCE_R599.md)

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

- [docs/AGID_SECURE_DEVELOPMENT.md](docs/AGID_SECURE_DEVELOPMENT.md)
- [docs/SECURITY_CREDENTIALS_AND_RISK.md](docs/SECURITY_CREDENTIALS_AND_RISK.md)

- [docs/MODULE_QUALIFICATION_IT_EN.md](docs/MODULE_QUALIFICATION_IT_EN.md)

## Next steps / Prossimi passi

- **MB-01** (done) Windows native NTFS and Linux PG16 passed 34 cases with 21 comparisons. Repeat on each integrated source.
- **MB-02** (blocked) Keep all 18 formal AgID reviews pending until independent source-bound approval. Recheck MB-58 on 2026-12-30 before expiry on 2027-01-06 UTC.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Retain 90 dynamic candidates. Verify the two-architecture lifecycle on each trial and require full evidence for every production role.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (in_progress) Verify all installer receipts and gates within one integrated r617 attempt. Use the source job for a complete retry after runner cancellation.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
