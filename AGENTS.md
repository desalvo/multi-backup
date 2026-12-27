# Mandatory secure development / Sviluppo sicuro obbligatorio

All Multi Backup source, native apps, server, agents, plugins, scripts, packaging, CI/CD and dependencies must meet applicable AgID secure development guidelines (official 2024 catalogue, annexes A-D: https://www.agid.gov.it/it/linee-guida). Before changes, identify assets, trust boundaries, applicable security requirements and misuse cases. Enforce least privilege, secure defaults, protected credentials, input validation, verified TLS, authenticated encryption, anonymous diagnostics and no unintended destructive restore. Review unsafe/FFI, concurrent file operations and cancellation. Add positive and negative regression tests and update bilingual docs and control inventory. No silent fallback, insecure TLS, unsigned execution or fabricated assurance. Separate AI reviewers assess the exact source and detailed official clauses for internal acceptance. Follow docs/INTERNAL_QUALIFICATION.md and docs/SECURITY_DECISIONS.md. Retain their full decisions, including withheld approvals. Only the owner can authorize publication. Never bypass release gate or publish confidential evidence.

IT: requisito permanente per l'intero progetto; ogni modifica deve includere analisi minacce, controllo dei privilegi, protezione credenziali, validazione input, test negativi e documentazione IT/EN. Nessuna dichiarazione di conformità o promozione READY senza evidenze. Registrare lacune come pending e non eludere il gate.

## Mandatory independent plugin architecture / Architettura plugin indipendenti

The production target is all 90 approved providers and all 284 applicable roles implemented as separately versioned, signed, locally authorized independent modules. No provider-specific execution in the core, no legacy bridge, no static fallback. Shared provider-neutral primitives may remain in the core/SDK. New providers must be independent from their first executable candidate. Count independently extracted, bridge, static and planned roles separately; only exact-source integration and field evidence can qualify a role. Never delete working legacy dispatch before replacement scope and recovery equivalence have been verified.

IT: obiettivo vincolante 90 plugin indipendenti e 284 ruoli qualificati; zero bridge, zero provider statici e zero fallback. I nuovi plugin nascono indipendenti; mantenere distinte disponibilità dinamica, indipendenza architetturale e qualifica reale. Nessuna rimozione anticipata senza equivalenza operativa e collaudi di recupero.

## Development batch discipline

Prefer large, coherent end-to-end batches over repetitive micro-commits. Combine implementation, negative tests, genuine service acceptance where feasible, security evidence and bilingual manual/inventory updates before a single cumulative push. Minimize redundant CI runs, but never suppress required release/security or exact-source evidence gates. Explicitly report incomplete scope, failed tests and remaining bridge/static/planned roles; do not inflate READY or independent counts.

## Operational role promotion

Promote a bounded signed role to READY* only with actual native provider roundtrip and actual hardened local administrator server route, exact roles and bilingual limitations, source-bound evidence and negative authorization/integrity/no-overwrite tests. Record distinct scope from production dynamic_qualified. Requalify or explicitly downgrade stale evidence; shared broker, release, OS and independent AgID gates are never bypassed. Include a promotion tranche in larger batches whenever evidence permits.

## Mandatory clustered operation / Cluster

Compatible mixed releases only. Incompatible servers suspend; prefer newest approved generation after a stable quorum of at least three AND majority of committed voters, with monotonic fenced epoch and automatic resume without additional restart. No split brain or automatic downgrade. Join/detach via authenticated joint quorum and safe drain/storage/fencing; suspended/detached nodes only independently authorized self-sufficient backups. Per-role signed plugin compatibility, blocking UI and email notifications with retries. Vault EC heal/rebalance like Ceph: preserve k+m and failure domains, reconstruct on available spare capacity, never silent degradation; full verified new placements and atomic catalog before retire, reader leases/retention/WORM honored. Integrate every write path and test partitions, upgrades, failover and recovery before RC. See docs/CLUSTER_COMPATIBILITY_AND_HEALING.md.

## Common cluster UI, replicated database and data privacy

One logical authorized UI on any node, immutable server/principal ID, unique alias/site, initial cluster admin defaults to founding server admin; never remove last cluster admin. Site pools explicitly approved; admins manage all assigned sites, cluster admins manage infrastructure globally but data only own/managed site scopes; users own items only. Enforce server-side authorization on every metadata/read/write/export/restore/purge path, no client-only filtering or implicit role elevation. Separate credentials and per-owner/site key authority from infrastructure. PostgreSQL single fenced primary, verified physical standby bootstrap and WAL TLS, default 3 copies and synchronous protection, new learner catches up before join; no stale ACL reads or async downgrade. Legacy unscoped cluster routes and shared username identity are release blockers. See docs/CLUSTER_IDENTITY_AND_DATABASE_HA.md.

## Single-port transport and offline continuity

All inter-server communication on one configurable HTTPS application origin/port also serving UI; native TLS or trusted HTTPS reverse proxy with isolated HTTP backend. Prefer private IP/VPN, explicit WAN opt-in, dedicated peer authentication. PostgreSQL protocol requires authenticated HTTPS tunnel on same peer ingress. Every node maintains encrypted durable local-owned catalogue and outbox, even external DB, local-only bounded authorization and self-sufficient backup/restore; ordered typed event replay, transactional dedup and durable ACK, no silent eviction or shared SQL/ACL/purge offline. No production cluster until actual server endpoints, tunnels, sync, capacity and partition/fault tests pass. See docs/CLUSTER_OFFLINE_AND_TRANSPORT.md.

## Managed PostgreSQL replica count

Cluster admin only via common Web UI, 1 primary + 2..N−1 standby replicas, default two standbys. Revision-bound authoritative policy, verified seeding/catch-up before retirement, preserve synchronous protection and failure domains; shortage blocks rather than reduces desired target. No extra DB ingress ports, no change to per-node local catalogue. External HA topology externally managed. See CLUSTER_IDENTITY_AND_DATABASE_HA.md.

## Offline receiver durability

Require authenticated enrolled peer, current epoch and namespace key grant, atomic encrypted event/projection/cursor and explicit synchronous standby WAL replay before ACK. Do not expose candidate schema or legacy unscoped routes as production endpoints. Preserve exact pending events on any failure.

## Shared AI contributor instructions (UAHP v1.0)

Read [the protocol](.handoff/PROTOCOL.md), [HANDOFF.md](HANDOFF.md), [.handoff/state.json](.handoff/state.json), [.handoff/tasks.json](.handoff/tasks.json), [.handoff/history.jsonl](.handoff/history.jsonl) and the project documents referenced there before any work. All AI models and human contributors use the same GitHub-first workflow, with a non-authoritative versioned ChatGPT Library backup. Follow local security, licensing, confidentiality, branch and release constraints; owner authorization is required for pushes, merges, releases and deployments. Update the handoff and validate it at every checkpoint. No release or progress claim solely from documentation.

IT: GitHub unica fonte autorevole. Inizia sempre dal ramo autorizzato e SHA remoto, verifica le differenze, CI, backlog e Handoff; aggiorna tutto a ogni checkpoint. La sola copia corrente in Libreria è di sicurezza, mai autorevole; aggiornala in ChatGPT da GitHub. Claude deve aggiornare GitHub e segnalare l'eventuale sincronizzazione Libreria differita. Nessun segreto o pubblicazione non autorizzata.
