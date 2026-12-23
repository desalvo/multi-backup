# multi-backup — portable handoff

**UAHP v1.0 • 2026-12-24**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `feature/r423-independent-virtual-storage`  
Baseline source commit: [ea12100c5b02d6413c6fba522378b69ee891a242](https://github.com/desalvo/multi-backup/commit/ea12100c5b02d6413c6fba522378b69ee891a242).

r601 adds a local Proxmox guest observer with read-only preflight, manual UI or separately confirmed API operation and two replicated witnesses. Offline journal tests resolve the temporary parent on macOS and still reject aliased store paths.

r599 passed 14 PG16 checks and 34 agent HTTPS cases. The Intel Mac failed two offline tests through a temporary symlink. Both failures reproduced locally before the fix. r600 passed both Patroni faults, encrypted PostgreSQL recovery and signed Kubernetes Service recovery. Check the multi-worker result separately. Local r601 passed 439 Python tests including 18 offline observer tests, 47 cluster tests with aliased TMPDIR and the removable-store roundtrip. No guest has been powered off.

90 providers, 284 dynamic candidate roles, zero static, bridge, planned or production-qualified roles. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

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

- **MB-01** (in_progress) Exercise the Windows client against a Unix server with PostgreSQL. Test interruption during sequence replacement and cancellation on slow storage.
- **MB-02** (blocked) Recheck MB-58 on 2026-12-30 before the Pillow exception expires on 2027-01-06 UTC. Complete the 18 independent AgID control reviews and the remaining release gates.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (in_progress) Prioritize positive provider acceptance for the 90 experimental roles and worker isolation. Revalidate or downgrade records before changing pinned source.
- **MB-05** (in_progress) Verify native portability and the multi-worker job. Run the separate VM trial only in a prepared isolated lab with operator approval. Three independent physical hosts and external fencing remain unverified.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
