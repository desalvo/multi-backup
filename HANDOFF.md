# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-28**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [8bcd8a7dd1859bef772e4cc851be21c0fb7c8b41](https://github.com/desalvo/multi-backup/commit/8bcd8a7dd1859bef772e4cc851be21c0fb7c8b41).

r638 adds signed production software qualification on lab data for 284 roles and 90 modules on both Linux architectures. Verify both same-SHA workflows. Service readiness and distribution stay separate.

r637 passed all 27 integrated software families, macOS ARM and Intel and 18 internal reviews. Production CI stopped at the separate operational receipts. Revalidate r638 from its own hosted runs.

90 independent providers and 284 candidate roles. No static, bridge or planned roles. Lab qualification does not promote live service operations. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- [Production software lab](docs/QUALIFICATION_R638.md)

- [Trial components and module evidence](docs/QUALIFICATION_R636.md)

- [OIDC and trial evidence](docs/QUALIFICATION_R635.md)

- [Specialist assessments and inventories](docs/QUALIFICATION_R633.md) · [Current decisions](docs/AGID_SECURITY_CONTROLS.json)

- [Qualification and remaining evidence](docs/QUALIFICATION_R631.md) · [Native inventory](docs/NATIVE_PAYLOAD_INVENTORY.md)
- [GitHub](docs/GITHUB_RECOVERY_FIELD.md) · [Proxmox VE and PBS](docs/PVE_PBS_REAL_FIELD_R205_IT.md)

- [Verified r629 trial and installation limits](docs/RC_VERIFICATION_R629.md)

- [Internal review rules](docs/INTERNAL_QUALIFICATION.md) · [Risk owners and response](docs/SECURITY_DECISIONS.md)
- [A](docs/agid-evidence/r638-a.json) · [B](docs/agid-evidence/r638-b.json) · [C and D](docs/agid-evidence/r638-c.json)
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
- **MB-02** (in_progress) Renew all 18 internal decisions for the updated source and verify the full CI. Recheck MB-58 by December 30 and before the January 6 UTC expiry.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Compare the signed production laboratory records for all 284 roles on two targets with a separate integrated run. Preserve service limits for 166 bounded and 118 Preview roles.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (in_progress) Verify macOS ARM and Intel on the new commit and check the seven unsigned assets, role records, notices and SBOM.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
