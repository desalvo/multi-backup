# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-28**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [d81ae29da49ca122ed78addfb5aa1d9f90ac8d02](https://github.com/desalvo/multi-backup/commit/d81ae29da49ca122ed78addfb5aa1d9f90ac8d02).

r633 records three internal AI specialist assessments for A-03, pins Windows helpers, tests the portable copy, verifies package notices and queues scarce Apple ARM runners. Use the exact-source review matrix for decisions. No release or field action authorized.

r632 attempt 6 passed 98 jobs. No Apple ARM runner was assigned to the vault job. The trial gate failed. A separate vault job passed on the same SHA. Production stopped on A-03 and A-05. Repeat all checks on r633 and keep all attempts separate.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [Specialist assessments and inventories](docs/QUALIFICATION_R633.md) · [Current decisions](docs/AGID_SECURITY_CONTROLS.json)

- [Qualification and remaining evidence](docs/QUALIFICATION_R631.md) · [Native inventory](docs/NATIVE_PAYLOAD_INVENTORY.md)
- [GitHub](docs/GITHUB_RECOVERY_FIELD.md) · [Proxmox VE and PBS](docs/PVE_PBS_REAL_FIELD_R205_IT.md)

- [Verified r629 trial and installation limits](docs/RC_VERIFICATION_R629.md)

- [Internal review rules](docs/INTERNAL_QUALIFICATION.md) · [Risk owners and response](docs/SECURITY_DECISIONS.md)
- [A](docs/agid-evidence/r633-a.json) · [B](docs/agid-evidence/r633-b.json) · [C and D](docs/agid-evidence/r633-c.json)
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
- **MB-02** (blocked) Check the 18 source-bound decisions and all three specialist reviews. Reconcile unresolved build and distribution evidence. MB-58 reviewed 2026-12-28. Recheck by December 30 and before the January 6 UTC expiry.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) 180 package recoveries and matching module hashes, 568 role checks, 1,704 denials and 21 recovery routes. Lab scope 166/284. Obtain three authorized production receipts per module. Keep 118 Preview roles excluded.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (in_progress) Recheck the integrated trial on one attempt, including the Apple ARM vault, Windows portable recovery and new OCI/LXC notice inventories. Reconcile all seven package digests before using a bundle.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
