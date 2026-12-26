# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-26**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [a50868936262778f8422e997eaba4c1e1298b70d](https://github.com/desalvo/multi-backup/commit/a50868936262778f8422e997eaba4c1e1298b70d).

r605 binds Proxmox witnesses through psql, aligns desktop OpenAFS expectations and exercises signed, public-only GitHub mirrors with identity and visibility checks, anonymous Git/LFS and encrypted offline recovery.

r604 portability passed on all six native runners. The initial integrated and production runs reported a retired GitHub command, the obsolete desktop expectation and two Bandit findings. The scoped Pillow acceptance worked. Local r605 passed 20 VM, 27 desktop and 9 GitHub module tests. Hosted public recovery and aggregate gates still require verification.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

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

- **MB-01** (in_progress) Verify Windows client interoperability with a Unix server backed by PostgreSQL. Recheck the new interrupted read and denied replacement cases on each native target.
- **MB-02** (blocked) Recheck MB-58 on 2026-12-30 before the Pillow exception expires on 2027-01-06 UTC. Complete the 18 independent AgID control reviews and the remaining release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Prioritize positive provider acceptance for the 90 experimental roles and worker isolation. Revalidate or downgrade records before changing pinned source.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (in_progress) Verify signed public recovery and the security rescan, finish the native receipt review and retest failed integrated labs. Retain the independent security review and signed provider qualification requirements.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
