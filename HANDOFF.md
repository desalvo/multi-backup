# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-26**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [f243831ca736bfa631aa64f99c29afed01c2bd26](https://github.com/desalvo/multi-backup/commit/f243831ca736bfa631aa64f99c29afed01c2bd26).

r611 binds 18 AgID control families to executable checks, adds package recovery and native suites for all 90 modules, and requires Windows/Linux and 21 bounded service or artifact labs in the combined software gate.

r610 passed 32 native Windows to Linux PG16 HTTPS scenarios including 19 comparisons. The r611 worktree passed 455 Python tests, 566 module tests with 12 ignored, 90 local Linux x86_64 encrypted package restores and reinstalls, and 41 regression selections. Hosted results and independent approvals remain separate.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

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

- **MB-01** (done) Native Windows client interoperability passed 32 Linux PG16 cases on r610, including 19 retained-copy comparisons. Repeat inside each full software gate.
- **MB-02** (blocked) Review the 18 source-bound AgID records independently after automated regressions. Recheck MB-58 on 2026-12-30 before the Pillow exception expires on 2027-01-06 UTC.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Collect positive provider evidence for 126 preview roles. Package recovery and negative dispatch across 90 modules do not qualify production backup or restore. Recheck scoped evidence after source changes.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (in_progress) Inspect exact-source full CI package, Windows, provider and control receipts. Preserve private signer boundaries and collect positive role evidence and independent security decisions before release.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
