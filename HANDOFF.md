# multi-backup — portable handoff

**UAHP v1.0 • 2027-01-02**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [53dc6dce7edb2a357f1a6c64c45a9bad0fb2af0b](https://github.com/desalvo/multi-backup/commit/53dc6dce7edb2a357f1a6c64c45a9bad0fb2af0b).

r667 normalizes public Mac payload permissions, declares the app bundle type and checks fresh Gatekeeper verdicts and the read-only DMG before issuing a receipt.

Both full r663 runs passed on attempt 1. In Apple attempt 2 both apps reached Gatekeeper after notarization and ticket validation. The app assessment failed on both architectures. No final receipts. Require new first-attempt CI, owner approval and two verified receipts on r667. No publication.

90 independent providers and 284 candidate roles. No static, bridge or planned roles. Lab qualification does not promote live service operations. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- r663 · [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53233088705) · [Integrated CI](https://github.com/desalvo/multi-backup/actions/runs/53233088884) · [ARM64](https://github.com/desalvo/multi-backup/actions/runs/53233088543/job/164887150497) · [Intel](https://github.com/desalvo/multi-backup/actions/runs/53233088543/job/164887150499) · [Windows lab](https://github.com/desalvo/multi-backup/actions/runs/53233088555)

- [r661 Linux](https://github.com/desalvo/multi-backup/actions/runs/53227196652/job/164838534038) · [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53227196367) · [Windows lab](https://github.com/desalvo/multi-backup/actions/runs/53227196206) · [Rocky 10 desktop](https://github.com/desalvo/multi-backup/actions/runs/53212009948/job/164805734624) · [Rocky 10 agent](https://github.com/desalvo/multi-backup/actions/runs/53212009948/job/164805734703) · [r660 integrated](https://github.com/desalvo/multi-backup/actions/runs/53212010130) · [r660 production](https://github.com/desalvo/multi-backup/actions/runs/53212009948)

- r660 [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53212009948) · [Integrated verification](https://github.com/desalvo/multi-backup/actions/runs/53212010130) · [Apple import](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/3) · [Apple signing failure](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/4)

- [Apple Developer ID](docs/APPLE_SIGNING.md) · [r659 run 53183968609](https://github.com/desalvo/multi-backup/actions/runs/53183968609) · [r659 run 53183968600](https://github.com/desalvo/multi-backup/actions/runs/53183968600) · [r659 run 53183968372](https://github.com/desalvo/multi-backup/actions/runs/53183968372)

- [r658 run 53181944109](https://github.com/desalvo/multi-backup/actions/runs/53181944109) · [r658 run 53181944113](https://github.com/desalvo/multi-backup/actions/runs/53181944113) · [r658 run 53181944227](https://github.com/desalvo/multi-backup/actions/runs/53181944227)

- [Windows signing and consent](docs/SIGNPATH.md) · [Code signing policy](CODE_SIGNING.md) · [Privacy](PRIVACY.md)
- r657 [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53159372704) · [Integrated candidate](https://github.com/desalvo/multi-backup/actions/runs/53159372972)

- [Recovery before use](docs/QUALIFICATION_R657.md)

- [Role results and Rocky Linux build verification](docs/QUALIFICATION_R656.md)

- [Offline provider operations and scope](docs/QUALIFICATION_R655.md)

- [RC3 Early installation and rollback](docs/EARLY_RC3.md) · Verify signed evidence on the authorized source.
- [RC2 Early installation and rollback](docs/EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

- [Paired laboratory verification](docs/QUALIFICATION_R647.md)

- [Two-generation recovery](docs/QUALIFICATION_R646.md)

- [Mac installer retries](docs/QUALIFICATION_R645.md)

- [Native module scheduling](docs/QUALIFICATION_R644.md)

- [Native installations and service labs](docs/QUALIFICATION_R643.md)

- [Apple Silicon checks](docs/QUALIFICATION_R642.md)

- [Restart and acceptance](docs/QUALIFICATION_R641.md)

- [Production software lab](docs/QUALIFICATION_R638.md)

- [Trial components and module evidence](docs/QUALIFICATION_R636.md)

- [OIDC and trial evidence](docs/QUALIFICATION_R635.md)

- [Specialist assessments and inventories](docs/QUALIFICATION_R633.md) · [Current decisions](docs/AGID_SECURITY_CONTROLS.json)

- [Qualification and remaining evidence](docs/QUALIFICATION_R631.md) · [Native inventory](docs/NATIVE_PAYLOAD_INVENTORY.md)
- [GitHub](docs/GITHUB_RECOVERY_FIELD.md) · [Proxmox VE and PBS](docs/PVE_PBS_REAL_FIELD_R205_IT.md)

- [Verified r629 trial and installation limits](docs/RC_VERIFICATION_R629.md)

- [Internal review rules](docs/INTERNAL_QUALIFICATION.md) · [Risk owners and response](docs/SECURITY_DECISIONS.md)
- [A](docs/agid-evidence/r657-a.json) · [B](docs/agid-evidence/r657-b.json) · [C and D](docs/agid-evidence/r657-c.json)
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
- **MB-02** (in_progress) On January 1 PyPI still served Pillow 13.0.0. Recheck 13.1.0, both manifests, offline assets and audit results before January 6 UTC. No stable MB-58 waiver.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (done) Both r646 production laboratory reports match for 90 modules, 284 roles, 568 archives and 1,704 archive denials. Repeat the check on each build.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (done) Verified both full workflows and the original r645 ZIP with all four receipt groups at 37c928f.
- **MB-08** (done) Verify the new commit with verify-lab-pair.py after both workflows succeed. Require 180 matching module digests, 70 full and incremental pairs, 286 denials and six media restores per workflow.
- **MB-09** (done) RC2 published to Early after full workflows and verification of package and image identities.
- **MB-10** (done) r654 published RC3 Early after full CI, two PVE template restores and laboratory Authenticode verification.
- **MB-11** (done) r655 passed offline operations for all 118 restricted roles on two native Linux architectures. Full CI and stable trust tracked by MB-12.
- **MB-12** (done) Checked the corrected pycparser inventory, Rocky Linux 10 desktop and agent jobs and all 12 original r660 archives, including 180 matching module digests and both post-recovery reports per workflow. Reverify each new candidate.
- **MB-13** (blocked) Stable requires 270 production records, operational scope for 118 restricted roles, resolution of MB-58 and verifiable production signing including Apple and Windows. Rust version tags remain blocked.
- **MB-14** (done) Windows lab preparation passed both signing stages, seven file checks, tamper rejection and two uninstallations on r661. Public signing and Foundation onboarding remain outside the lab and blocked under MB-13.
- **MB-15** (in_progress) Verify two fresh first-attempt CI runs, then both Developer ID receipts and mounted app assessments with owner approval. Retain the imported identities.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
