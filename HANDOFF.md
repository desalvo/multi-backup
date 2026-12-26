# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-26**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [8af07d3e677264f688bc502abec5c4a8dd1c7382](https://github.com/desalvo/multi-backup/commit/8af07d3e677264f688bc502abec5c4a8dd1c7382).

r620 corrects the build revision on manuals and brochures. The unsigned 0.1.0 technical RC remains the verified r618 ZIP (9f7906dd4161). Use the r619 offline verifier or later with the matching role policy. All 126 Preview roles remain excluded.

The r618 integrated run 51959589852 attempt 2 passed 27/27 software families, package lifecycle and RAM checks. Seven package hashes matched. Separate production run 51959589823 attempt 3 ended when GitHub cancelled the unassigned macOS ARM64 module job. Its production gate did not execute. The r619 hosted policy, AgID evidence and documentation jobs passed. Both manifests and all eight r619 PDF covers carried an outdated r612 label. Use regenerated r620 PDFs after checking the new run. The r619 plan passed 170 local tests. All 18 formal approvals and 284 production role qualifications remain outstanding.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [Verified unsigned r618 ZIP](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · [Verification and digests](docs/RC_VERIFICATION_R619.md)

- [docs/RC_VERIFICATION_R619.md](docs/RC_VERIFICATION_R619.md)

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
- **MB-07** (done) Verified the r618 unsigned technical RC on run 51959589852 attempt 2. Four native receipts, four external evidence groups and seven assembled assets matched. No publication or production trust.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
