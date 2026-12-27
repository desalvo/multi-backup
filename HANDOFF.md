# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-27**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [3acf955da5b148cd9ccd3b4e12fccc0fe231353a](https://github.com/desalvo/multi-backup/commit/3acf955da5b148cd9ccd3b4e12fccc0fe231353a).

r628 ships the upstream-verified age 1.4.0 helper in disposable Debian 12 and 13 images and tests classic and hybrid recovery. Review all 18 internal AI decisions for this source. 166 of 284 roles admitted within scope, 118 Preview, 0 of 90 production-qualified modules.

r627 revalidated all 156 expansion roles, passed 497 Python cases and 322 core tests. Its LXC readers failed two of 16 age combinations. Do not use those images with hybrid keys. Check r628 full CI and the exact trial receipts before using new images. A trial never authorizes release.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [Internal review rules](docs/INTERNAL_QUALIFICATION.md) · [Risk owners and response](docs/SECURITY_DECISIONS.md)
- [A](docs/agid-evidence/r628-a.json) · [B](docs/agid-evidence/r628-b.json) · [C and D](docs/agid-evidence/r628-c.json)
- [Four native readbacks](https://github.com/desalvo/multi-backup/actions/runs/52040080085) · [PG16 replication](https://github.com/desalvo/multi-backup/actions/runs/52038625186/job/160901872195)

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
- **MB-02** (blocked) Use the separate internal AI reviews in docs/agid-evidence. Resolve each withheld decision, verify provenance and repeat on source changes. The test runner never grants acceptance. Recheck MB-58 on 2026-12-30 before expiry on 2027-01-06 UTC.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) 166 scoped laboratory roles, 118 Preview. Collect verified operational recovery, signed package and routing receipts for each of the 90 modules. No production qualifications issued.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (done) Verified the r618 unsigned technical RC on run 51959589852 attempt 2. Four native receipts, four external evidence groups and seven assembled assets matched. No publication or production trust.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
