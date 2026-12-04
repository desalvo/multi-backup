# Cluster compatibility and Vault self-healing / Compatibilità e autoriparazione

## Normative target / Obiettivo vincolante
Compatible versions coexist; incompatible server versions cannot participate in cluster execution. Prefer the newest approved compatibility generation once a quorum is stable. Resume automatically without additional service restart. Old-version members then remain suspended until updated. Membership is durable and never shrinks on heartbeat failure. Quorum is max(configured minimum, floor(N/2)+1), default minimum 3, not three arbitrary servers irrespective of N. A three-node cluster pauses if any incompatible upgrade removes quorum; five nodes allow 3/5 and seven require 4/7. A single authoritative PostgreSQL control plane must itself be highly available; no local election when it is unavailable.

Versioni compatibili convivono; quelle incompatibili non possono eseguire operazioni cluster. Preferire la generazione più nuova approvata raggiunto il quorum stabile. Ripresa automatica senza ulteriore riavvio; versioni vecchie sospese fino ad aggiornamento. Membership durabile, mai ridotta per un heartbeat mancante. Quorum max(minimo configurato, maggioranza), minimo predefinito 3. PostgreSQL di controllo deve essere HA; nessuna elezione locale in sua assenza.

## Default policy / Parametri
| Parameter | Default | Purpose |
|---|---:|---|
| minimum_voters | 3 | Hard floor / soglia minima |
| heartbeat_ttl_secs | 90 | Detect unavailable / scadenza |
| upgrade_stable_secs | 30 | Prevent flapping / stabilità |
| repair_grace_secs | 180 | Temporary outage grace / grazia |
| rebalance_stable_secs | 600 | Delay rebalance / stabilità |
| max_repair_jobs | 2 | Concurrent repair cap / concorrenza |
| max_repair_bytes_per_sec | 67108864 | 64 MiB/s aggregate target / limite aggregato |

Policy values are configurable through validated model in r358; runtime configuration/API and enforcement of repair budgets are pending. Exact releases must be approved and mapped to an ordered compatibility generation; no implicit SemVer compatibility. Plugin compatibility is independently approved by exact release, platform, ABI, signer, digest and role; same logical compatible generation may use different OS/CPU binaries. Locally revoked or unverified artifacts always fail.

## Control-plane state / Stato
1. Authenticated membership, boot incarnation and trusted DB-clock heartbeat; unknown releases and unapproved nodes cannot vote.
2. Keep old compatible cohort while it holds quorum; new incompatible cohort waits. Once newer generation holds stable quorum, stop old admission, fence old writers, commit monotonic epoch by a serializable compare-and-swap; allow only new compatible cohort. No downgrade or restart requirement. An incompatible schema migration cannot be allowed to shut down local-only service.
3. Join approved learner, validate data/identity, joint old/new quorum then commit; detach drains work and repairs or migrates storage, fences old credentials/writers, verifies both quorums, retains tombstone. No auto-rejoin from a stale heartbeat.
4. Isolated nodes: independently authorized backup only, private independent source access, local credential availability, exclusive target and metadata namespace, no shared job lease/catalog/agent-spool/Vault dependency. An offline powered-off server of course cannot execute work.
5. Authenticated UI and per-administrator SMTP alert outbox: blocking incompatible versions/plugin roles/no quorum, distinguish planned maintenance, dedup changes, retry failed delivery, send recovery notice, don't leak credentials.

## Data-plane / Vault
Keep committed EC profile and independent server/site placement. If fewer than k verified shards, unrecoverable until additional good shards restored; no destructive write. If k available but not enough independent domains for k+m, recoverable degraded, report shortage; do not lower m or duplicate domains silently. Grace then reconstruct missing slots on spare capacity. Retain valid placements; returning/new node triggers delayed deterministic rebalance. Authenticate source manifest, validate ciphertext digests, write create-only epoch/slot objects, independently read all destination slots, commit catalog atomically. Retained references MUST point to exact prior immutable objects; catalog includes per-slot generation, not merely manifest epoch. Only after durable commit, old reader leases expire, retention/WORM and redundancy verified may retired objects be garbage-collected. No deletion in pure repair planner; retire targets are hints, not object IDs or GC authorization.

## r358 implementation and release blockers
Implemented in rust/src/cluster_control.rs: validated policy, monotonic generation proposals, node states, joint membership proposal, plugin exact compatibility, local-only proof predicate, alert deltas and hysteresis. Implemented in rust/src/cluster_vault.rs: bounded authenticated repair/rebalance plans, retained slots and full independent readback validation. Unit tests cover 3/5 vs 3/7, old generation exclusion/no downgrade, stale/unsafe membership, plugin trust/role, repair with spare/no spare, returning node and readback. **No live automatic controller enabled**. The caller must establish authenticated observations, actual fencing and durable CAS. Existing cluster DB and legacy workers are not yet gated by this model. Next mandatory tranche:
- Append-only control-plane registry and monotonic epoch transaction, per-incarnation identity, explicit bootstrap and joint consensus; back-compatible deployment phase and revoke/fence older binaries before enabling.
- Enforce generation/epoch at all claims, renewals, commit, agent uploads, inventory, internal DB backup and vault writes, also under DB/network partition; standalone namespace with safe offline persistence; no fallback to shared writers.
- Live join/detach APIs and local control loop with hot policy reload, approved exact compatibility matrices, signed plugin admission and role gates.
- Durable notification outbox, authenticated Web UI, recipient management, severity, dedup/retry/recovery, integration against SMTP fixture.
- Durable EC work queue, remote create-only authenticated shard transport, per-slot catalog, independent target readback, fenced commit, stale-reader retention and safe garbage collection; enforce budgets, free-space and failure-domain limits.
- Real 5-node and 7-node rolling upgrade, partition, stale writers, DB failover, plugin mixed versions, join/detach, node loss/corruption/rejoin, EC backfill/rebalance/crash/retry tests. Cross-platform and independent AgID review remain required.

## r359 database HA and common UI/privacy

See `CLUSTER_IDENTITY_AND_DATABASE_HA.md`: PostgreSQL one fenced writer and verified physical standby seeding, current authoritative ACL, site-scoped administration, immutable principals, unique server aliases and explicit site assignments. No cluster admin data bypass. Legacy unscoped catalog and username-based shared sessions are release blockers. r359 pure policy and controlled replication test are not yet live controller or runtime authorization.

## r360 single-port offline continuity

Single configurable application ingress for UI, heartbeat, control, WAL tunnel, event sync and Vault EC. Prefer private/VPN; explicit WAN opt-in. Persistent node-local encrypted catalogue/outbox and ordered idempotent reconciliation are mandatory, including external DB deployments. See CLUSTER_OFFLINE_AND_TRANSPORT.md; actual server routes and failover integration remain pending.
