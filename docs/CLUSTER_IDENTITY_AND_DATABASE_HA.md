# Cluster common UI, replicated metadata and data privacy / UI comune, replica e riservatezza

## Binding target / Obiettivo vincolante

All cluster servers present one logical application, reachable from any node's HTTPS UI, with consistent authoritative metadata and identical authorization decisions. A node has an immutable enrolled server ID, a unique editable alias, and explicit site ID/alias. Infrastructure objects identify server/site, physical storage and current placement; logical backup ownership does not change during migration or EC repair. The cluster creator's authenticated local administrator becomes the first cluster administrator by default. At least one cluster administrator is always retained; existing cluster administrators may appoint/revoke other cluster administrators with audit and fresh authorization. No cluster role implies global backup access.

Ogni Web UI presenta lo stesso server logico e la stessa vista autorizzata; alias univoco modificabile, ID server immutabile e sito esplicito. La collocazione fisica non cambia il proprietario logico di namespace e backup. L'admin del server inizializzatore è di default il primo cluster admin. Non è possibile eliminare l'ultimo cluster admin.

## Authority matrix / Matrice

| Actor | Common sanitized topology | Server administration | Cluster administration | Backup and namespace data |
|---|---|---|---|---|
| User | Yes | No | No | Own resources only |
| Server/site admin | Yes | Assigned site pool | No | Own resources and resources logically owned by managed site servers |
| Cluster admin | Yes | All infrastructure | Yes | Only own resources or those in explicitly managed server/site scopes |

Server administrators in a site automatically share that site's server administration and data scope once assignment is explicitly approved. One person may belong to multiple sites. Distinct sites remain isolated. Joining requires explicit cluster and existing site approval; never infer from hostname or email domain. Additional site grants require existing site approval; cluster administration alone cannot silently self-grant backup access. An operator must securely bootstrap a newly created site and its initial site authority through a separately audited enrollment process. Immutable principal IDs must be mapped from verified identity issuer and subject; identical usernames on different nodes are NOT identical principals. All reads and writes (list/search/count, download, restore, purge, job details, logs, notifications, APIs) must filter by current authoritative authorization before returning resource data; no client-side filtering. Raw keys/credentials never shown. Cluster admins may manage topology, upgrades, capacity, fencing and encrypted shard movement, without inspecting other sites' backup contents. Site administrators see those data because site access is a deliberate trust boundary, not because of replication.

A cluster admin controlling an infrastructure node at OS/root or PostgreSQL superuser level is a separate threat: application RBAC cannot hide plaintext rows or decryptable secrets from that privileged operator. Encrypt sensitive metadata and credentials with per-owner/site keys, separate key broker authorization from infrastructure administration, encrypt backups end-to-end, use OS/DB least privilege and audit. Replication role and backups must be protected; no private age identity or plaintext provider credential in a replicated shared catalog. Physical placement and EC redundancy do not grant plaintext access.

## Database HA / Replica

Use one authoritative PostgreSQL physical replication group, one writer, hot standbys across independent server/site failure domains. Default target three DB copies (primary + two standbys), synchronous acknowledgment by at least one standby, adjustable strict policy; additional approved database replicas may be placed on each cluster server where supported, with optional external HA service. Prefer managed local replication on all eligible servers for small clusters. Every application node connects through a stable fenced primary endpoint for current ACL/session and transactional operations; do not authorize from a stale local standby. PostgreSQL-major compatibility and DB system identifier/timeline are independent of application compatibility generation. Physical replication requires compatible DB format/major and architecture; heterogeneous application nodes may use the same authoritative DB over verified TLS even if local physical replication is unsupported. No independent multi-master merging. For larger clusters choose placement explicitly; never count disconnected replicas as up to date.

Join/replacement: authenticate node and site assignment, enroll least-privilege replication credentials, create a NEW private PGDATA from pg_basebackup and verify manifest/checksums, stream WAL over verified TLS, pin system identifier/major/timeline and catch up to durable acknowledged LSN; remain a non-voting learner until synchronized, eligible and admitted by joint quorum. Rejoining an old primary requires proven fencing and rewind or full reseed; never start stale PGDATA as writable. Distinct DB consensus/leader lease, failover fencing, WAL retention/slot limits, capacity/lag alerts, backups/PITR separate from replication. No automatic asynchronous downgrade when synchronous protection is unavailable: clustered writes stop rather than accept unsafe acknowledged data loss; independently self-sufficient backups remain possible in a separate local namespace.

Reference implementation design: PostgreSQL 16 warm standby/streaming replication and base backup documentation, https://www.postgresql.org/docs/16/warm-standby.html and https://www.postgresql.org/docs/16/app-pgbasebackup.html. A physical replica is not a disaster backup. Keep independent encrypted PITR/immutable exports.

## r359 implemented / Remaining gates

- cluster_access.rs: pure registry and role authorization model, founder, unique aliases/sites, site pool, explicit approvals, last-admin protection, revision checks, detach tombstone and ownership reconciliation guard, negative privacy tests. No HTTP identity mapping or authoritative persistence yet. Site creation bootstrap, enrollment signatures and auditable approval transactions remain.
- cluster_database_ha.rs: validated DB identity, expected durable LSN, verified seed/streaming learner gate and fenced promotion candidate. Observations must be authenticated and fresh; functions do not implement consensus, run PostgreSQL, or auto-promote. One writer and quorum controller are mandatory.
- scripts/ci/cluster-db-ha-live.sh: genuine disposable PostgreSQL 16 TLS streaming, verified base backup, synchronous remote_apply, controlled manual promotion after old writer stop and replacement seed/catch-up. New CI pending. Does not test automatic failover, multisite WAN, real application metadata/ACLs or production deployment.
- r358 EC compilation defect fixed. Existing legacy shared PostgreSQL catalog and session/admin routes are not yet scope-aware (including the old unfiltered backup inventory); **do not expose clustered mode to untrusted multi-site tenants or release it** until all authorization paths are migrated and tested. Existing clustered admin identity is username-based; must replace it with immutable issuer/subject mapping, not infer permissions. Do not silently use legacy unscoped inventory when new policy fails.
- Next: append-only schema, stable identity/auth mapping, transactional grants and authoritative server-side query predicates (and RLS defense in depth), private-key separation, scoped UI/navigation and per-request tests, replication deployment/HA controller, membership and lease integration, actual 5/7-node recovery and EC tests. Keep all plugin work and qualification gates.

## r360 offline catalogue and single-port transport

Every node maintains a durable encrypted local-owned catalogue and outbox even with external HA PostgreSQL. All peer traffic uses the same configurable HTTPS application origin; native PostgreSQL replication is carried inside an authenticated HTTPS tunnel, not exposed on a separate peer port. See `CLUSTER_OFFLINE_AND_TRANSPORT.md`. r360 implements bounded local storage and client policy candidates, not live sync/tunnel or offline restore.

## r361 configurable replica count / Numero repliche configurabile

Numero standby configurabile dalla Web UI comune, esclusivamente cluster admin: minimo 2 (3 copie totali incluso primario), massimo N−1 con N server membri ammessi. Default 2. Mostrare copie desiderate, pronte e in sincronizzazione, sito/alias, ritardo WAL e stato sincrono. Aumento: seed verificato e catch-up; riduzione: preservare primario e almeno due standby, quorum, conferma sincrona e preferire domini diversi. Nessuna cancellazione automatica prima di fencing, aggiornamento slot/replica e verifica. In caso di capacità insufficiente mantenere il target e segnalare blocco, senza abbassarlo silenziosamente.

Common Web UI standby count editable exclusively by cluster administrators: minimum 2 (3 total including primary), maximum N−1 for N admitted cluster servers. Default 2. Display desired, ready, synchronizing copies, site/alias, WAL lag and synchronous state. Increase through verified seed and catch-up; decrease preserves primary and at least two standbys, quorum and synchronous acknowledgement, preferring independent sites. No automatic deletion before fencing, slot/replication update and verification. Insufficient eligible capacity leaves target intact and reports blocker.

Implemented pure CopyPolicy and placement planner with revision-bound cluster-admin grant, membership bounds, site diversity and seed-before-retirement. These are proposals only. HTTP settings endpoint, durable authoritative CAS, controller execution, status UI and multi-node resize acceptance are pending; never expose mutation via legacy global admin. Managed replicas are distinct from externally administered PostgreSQL topology, which must be validated and shown as externally managed, not silently reconfigured. Every server retains its local offline catalogue regardless of copy placement.

## r364 durable copy policy candidate / Persistenza del numero repliche

New explicit isolated PostgreSQL schema stores current registry snapshot, epoch, desired total, mode and policy revision. A fenced authenticated controller must supply immutable principal and epoch; legacy admin is not sufficient. Row locking and revision CAS serialize mutations, audit is written in the same transaction, synchronous replay is checked before returning. External mode rejects changes; no-op does not increment revision. A lost/ambiguous commit response requires an authoritative reread. No runtime membership publisher, HTTP route, automatic placement executor or production activation yet. The disposable fixture now seeds two physical standbys and verifies policy/audit replay on both and on a replacement after controlled promotion; desired scale changes are policy changes, not actual automated resizing.

Il numero desiderato e l'audit sono ora persistenti nello schema candidato; modifiche concorrenti non possono sovrascrivere una revisione più recente. Nessuna configurazione attiva dalla GUI finché autenticazione, fencing, registry autorevole e controller non sono integrati. Il laboratorio verifica due standby fisici; non certifica il ridimensionamento automatico.


## r389 — live replica status projection / Stato reale delle repliche

Internal cluster-admin-only status function returns actual primary system identity, configured copies, mapped streaming/TLS/synchronous status, replay LSN and lag bytes, missing mapped replicas and unmapped connection count. Readiness fails on missing desired copies, unknown connections, or insufficient synchronous replicas. Trusted mappings must come from an independently authenticated controller; names alone are not identity or fencing. No HTTP route or write-side controller enabled. Physical PostgreSQL fixture extended; exact CI pending.

Funzione interna riservata al cluster admin: identità primaria, copie desiderate, stato streaming/TLS/sincrono, replay e ritardo WAL, repliche mancanti e connessioni non mappate. Nessuna autorizzazione al failover; mapping autenticato indipendentemente richiesto. UI e controller non ancora integrati.


## r391 — independent fence evidence candidate

The new verifier binds an external Ed25519 trust anchor (disjoint from enrolled peer keys), exact old primary and boot, cluster/epoch, intended standby, database identity and durable replay LSN, random challenge and short validity window. It rejects stale, mismatched and peer-signed evidence. Requires a real independently managed fencing device and durable single-use challenge/consensus, plus re-observation of a latched power-off or storage write revocation before any promotion. No execution or automatic failover enabled.


## r392 — durable single-use fence challenges

Internal authoritative PostgreSQL challenge schema binds the current cluster admin, membership/policy revision, epoch, old boot and candidate, trusted external key and durable database identity/LSN. Issue and consume are synchronous, revalidated after WAL replay, and evidence is never a promotion authorization. This path requires the current authoritative database; a separate consensus/fencing control plane remains mandatory for actual lost-primary failover. No public route.


r393 adds actual physical PostgreSQL challenge replay and rejection fixture with independently generated Ed25519 test key. The key is not a real external fencer; no power action is asserted.


r396 requires a separately provisioned enabled external-fencer key scoped to cluster and old primary, checked on challenge issue/consume and after durable replay. The internal challenge function cannot enroll or rotate a fencer. Deployment still needs separate administrative provisioning, privilege separation, real independently controlled devices and a quorum service independent of PostgreSQL.
