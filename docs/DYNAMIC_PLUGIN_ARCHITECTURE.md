# Dynamic plugin migration — contract and qualification

This is a candidate implementation, not a production plugin runtime. The
existing compiled adapters remain supported during migration; external modules
cannot shadow them. No private repository is required.

## Native target matrix

Both x86_64 (AMD64/x64/Intel) and ARM64 (Rust aarch64) are first-class target
architectures. Linux, macOS and Windows require separate native binaries for
each supported CPU/OS pair; no fallback to another architecture. Docker OCI
uses linux/amd64 and linux/arm64. Debian packages use amd64/arm64, RPM uses
x86_64/aarch64; platform packaging and updater asset selection must retain
the exact CPU target. The CI verifies the actual native Rust toolchain host
and loads a compiled cdylib on each of the six runner combinations.

The signed manifest contains OS, architecture, ABI, plugin ID, version,
binary SHA-256 and roles. Local policy pins the exact artifact and signer,
allows only approved roles and denies revoked hashes/signers. Cross-architecture
cluster balance means identical approved logical plugin IDs, versions, ABI,
signer and roles; native binary SHA-256 may legitimately differ between
architectures. Among nodes on the same target the approved digest must match.
Real scheduling still requires atomic durable node inventory and a lease-time
capability check; current inventory comparison is a foundation, not integration.

## Lifecycle and delivery requirements

- Separate versioned native shared libraries loaded outside the server
  process. A dedicated restricted worker and least-privilege credential
  broker are required before real jobs execute. Process isolation alone
  does not prevent OS-level access or malicious code execution.
- Startup, periodic and on-demand rescans; discovery and signature
  verification precede authorization and health checks. Invalid packages
  never execute. Revocation overrides approvals. Uninstall/update drain
  active jobs, prevent new admissions, and preserve rollback data.
- GitHub signed plugin catalog and package distribution; locally authorized
  publishers and optional offline import. No universal signing private key
  in packages or repository. Official public verification keys must be
  provisioned independently of the untrusted download source.
- All compatible current providers bundled by default at build time.
  New ones installable from server UI and native apps without server restart.
- Nodes advertise healthy, authorized plugin versions/roles and compatible
  ABI. Route jobs only to eligible replicas; warn on logical plugin drift,
  request reconciliation, and do not route unsupported work to healthy but
  incompatible nodes. Mixed x86_64/ARM64 is normal, not itself an imbalance.
- Server and native app release channels: stable for an installation
  originating from a stable tag, early-release otherwise; administrator/user
  can change channel persistently. Periodic update discovery without
  mandatory credentials or registration; visible authenticated web footer
  banner and native startup banner when a newer build exists. Offline
  operation remains possible. Every successfully qualified published
  development build is an early release; stable only for qualified tags.
  Existing code-signing and production-security gates are not waived.
- Validate all native installers and Linux container architecture variants.
  Preserve backup format, authorization, lease fencing and resource limits.

## Current implementation boundary

Signed local package discovery, exact local approval, revoked signer/digest
checks, platform and ABI checks, separately executed bounded native health
probe, and heterogeneous inventory comparison are implemented in PR #67.
Six-platform native CI is configured; results must be inspected. Windows
filesystem ACL enforcement, sandboxing, actual task ABI, live registry,
authenticated UI and runtime install/uninstall, signed release feed,
migration of all existing adapters, package bundling and update banners
remain unqualified or not implemented. Do not promote the RC on this basis.

## r321 mandatory migration

All 90 approved providers (284 roles) must become independently signed and
versioned dynamic modules, including all 37 previously compiled providers.
New planned providers are dynamic-only. The shared core retains generic
archive, crypto, security, scheduling and runtime interfaces; it must not
retain a production static provider fallback.

The v1 task ABI now supports an explicit role, bounded request via an anonymous
input descriptor and integer completion status. The local Linux broker
rechecks the signature, exact manifest, role grant and revocation immediately
before launch; the verified bytes are staged in a private directory. The host
loads the library out of process. Timeout kills the process group, but this
is NOT a sandbox, and successful status is not proof of backup integrity.
Production still requires OS-level restricted worker isolation, resource
grants, credential brokerage, fencing, typed receipts and cluster routing.

Swift is the first actual separately versioned cdylib; its adapter code is
moved to rust/plugins/swift. The temporary legacy-swift feature remains
enabled for static/dynamic lab parity. Do not remove the bridge before
the signed dynamic live-service roundtrip and runtime integration pass.
The earlier static Swift lab passed all four roles (47140350333), not the
new dynamic path. Migration remains incomplete for every provider.
The exact inventory and --require-complete validation cover all 90 entries;
the gate must be called by the future production RC orchestration and
supplements, not replaces, exact-SHA signed package and execution evidence.

Diagnostics schema 2 collects no absolute time or local session ID in
exports, rounds relative and operation timing to 100 ms, buckets byte counts,
and accepts only fixed public provider IDs, typed phases/outcomes and HTTP
status. It is not a guarantee of statistical anonymity. Old schema-1
journals are refused by the schema-2 exporter. Never attach raw logs.
The dynamic task broker currently records its authorization, launch,
role result and timeout; adapter-internal diagnostic forwarding remains
to be implemented.

## r322 candidate scope

Swift (four roles) and HTTP/HTTPS (B-In/R-In only) have independent native
provider crates. HTTP streaming, pinned length/SHA and TLS/ETag validation
use actual implementation, not a mock. Shared archive helpers are retained
in core; default legacy bridges remain until live signed task parity,
trusted distribution and runtime routing are verified. No legacy provider
has yet been removed from the production binary. Linux task requests use
sealed anonymous memory descriptors; this is not full process sandboxing.
The task host refuses non-Linux execution pending security qualification.

## r323 — no transitional static fallback

Owner confirmed no historical provider usage. Swift and HTTP are now dynamic-only
candidates: no old feature flags, core provider module imports or legacy CLI
execution branches. Real service acceptance uses only signed modules. Do not
retain legacy provider execution merely for compatibility. Production gate still
requires all remaining modules, signed distributions, worker isolation and
runtime routing. Shared archive/crypto helpers remain compiled core services.

## r323 — mandatory dynamic-only cutover

Five actual provider implementations (18 applicable roles) are independent
native modules; compiled protocol dispatch removed. No unused historical
compatibility required. Task ABI v2 provides bounded operational receipts
for authorized callers, distinct from minimized support diagnostics. Real
service qualification now uses exclusively signed modules. Remaining 85
providers and full runtime integration are not complete; no stable RC.

## r324 — complete first-tranche extraction

Ten independent signed task candidates / 38 roles have static native provider
entry points removed. Shared code for Azure/GCS and ZFS/Btrfs is built outside
the core; module requests bind the provider identity. Exact-source live tests,
secure lifecycle, application routing and native worker isolation remain gates.

## r326 — second-tranche native snapshots and telemetry

13 signed independent candidates / 44 applicable roles. Redis RDB and etcd
snapshot modules are native from inception, scoped to Linux and bounded
isolated restore. SQLite/Azurite/ZFS/Btrfs labs now recorded. Linux opt-in
worker telemetry is a separate fixed-size typed channel, distinct from
private operational receipts. Exact-source qualification, routing, signed
packages, per-identity isolation and native worker sandbox remain required.

## r327 — worker privilege and descendant cleanup guards

Linux task host sets PR_SET_NO_NEW_PRIVS in addition to zero core dump limit
and PR_SET_DUMPABLE=0 before reading task input or loading native code. This
prevents elevation through later exec, not access under privileges already
held by the worker. Broker checks exit using waitid WNOWAIT and terminates
the ordinary task process group before reaping the leader, including success
and failure paths. A lingering receipt pipe is a contract error, not success.
Synthetic signed fixture checks the privilege flags and orphan rejection.
This is not containment of malicious code escaping the process group or
using existing root privileges. Namespace/identity/capability isolation,
macOS/Windows task containment and qualification remain mandatory.

## r328 — local signed package lifecycle (Linux candidate)

The CLI commands dynamic-install, dynamic-update and dynamic-remove require
a canonical owner-private module root, a separate owner-only policy, an exact
module ID/digest and explicit confirmation. Installation verifies the signed
source against fresh policy, stages exact signed bytes, checks again, runs the provisioned native host ABI probe and rechecks policy,
then publishes using renameat2 NOREPLACE. Update requires the previous digest,
checks the existing three-file layout and uses atomic EXCHANGE. Removal
requires prior withdrawal/revocation of that digest; no recursive removal
of arbitrary installed content. Lifecycle operations are serialized by a
private lock, an interrupted transaction blocks further mutations until
inspected. No automatic download, approval, rollback, migration of live
jobs or cross-node mutation. Functional provider qualification and task admission remain separate;
a valid signature alone does not establish operational readiness. The server
continues to expose discovery only; a trusted local administrator must act.
Windows/macOS lifecycle operations fail closed until ACL/atomicity qualified.

Installation and update require --host TRUSTED_HOST; a signed but ABI-invalid module cannot replace the installed package. Stale private transaction state is reported as rejected inventory. Existing tasks must be drained by the administrator before an update; no automatic cancellation or rollback.

## r340 mounted filesystem family

Nine separate signed native packages share a Linux exact-file implementation outside the core. Seven legacy identifiers have explicit, compile-time development bridge authorization for the dedicated dynamic-task endpoint only. These are not fully extracted providers, and the migration inventory and production gate distinguish them from the removed static adapters. No automatic fallback or production promotion. New BeeGFS and OrangeFS modules require actual provider mount evidence; a local mount cannot impersonate them. All nine require pinned source, filesystem type, mount descriptor identity and read-only input or read-write output. Whole-tree scheduler routing, cluster lease fencing, filesystem metadata and protected field acceptance remain required before production.

## r341

GPFS CES NFS/SMB and SSH/SFTP join explicit signed development bridges. All static routes remain separate pending complete scheduler migration. Fixed provider constants are verified against inventory by the lightweight CI and production migration gate. No native GPFS or cluster qualification.

## r342 — signed S3 and DAV bridges
Four separately signed Linux task packages implement pinned exact-file B-In/B-Out/R-In/R-Out using private per-role config and credential files. S3 requires HTTPS and version IDs, COMPLIANCE lock for archive output, versioned non-lock bucket for plaintext restore. Generic DAV uses exclusive resource or collection lock and readback; ownCloud/Nextcloud require vendor status and strong ETag. Limits 8 MiB plaintext / 16 MiB ciphertext. Legacy full directory, scheduling and WORM manifest dispatch remain in the core until migrated. No auto fallback. Genuine provider qualification pending.

## r344 — signed SAN bridges
Four independent signed candidates for iSCSI, FC, LVM, NVMe-oF reuse transport-specific kernel identity checks and native encrypted store/mounted archive operations. Exact new destinations, private credentials and typed snapshot provenance. R-Out deliberately recovers only to new offline regular images; direct new/blank SAN provisioning remains a separate static path. No hardware/cluster certification, no automatic fallback. LVM2 live signed roundtrip and real unrelated loop-device rejection are separate tests. RBD requires explicit isolated Ceph identity and FSID design before bridge authorization.

## r345 — Ceph, virtualization and Alfresco signed bridges
Six independently built native candidates: RBD, PVE, PBS and Alfresco have four scoped roles; VMware and oVirt have B-In/R-Out only (broker rejects archive roles). Ceph explicit protected config/keyring and non-admin client, secure messenger, exact FSID and role, separate writer/readback principal for ciphertext archive, verified new image restore. PVE/PBS restore only to new offline media from the bridge; VMware imports a new VM with separate authority; oVirt verifies typed manifest and restores a single offline disk. Alfresco uses explicit role-bound password instead of ambient environment, native REST and exact node/parent identity, pre/post read proof and no overwrite. All are candidates; no real provider signed qualification, guest boot certification or static scheduler removal claimed. No automatic fallback.

## r346 — native cloud exact-file tasks
Four signed Linux candidates: Google Drive, OneDrive, Dropbox and Box (new expansion). Separate role profiles and protected access tokens; native HTTPS account/folder/file/version identity before/after read; SHA256, authenticated age and no plaintext spool. Google reserved ID, Graph conflict-fail upload session, Dropbox add/strict-conflict/no-autorename, Box new-file multipart upload; no update endpoints. Signed content URLs limited to approved public cloud hosts with no OAuth forwarding, no redirects. B-In/R-Out max 8 MiB, B-Out/R-In max 16 MiB. Box backup execution is restricted to signed task route; its generic filesystem browser is separate. Signed malformed-request, role boundary and URL validation tests added, genuine live account qualification remains pending. See BOX_NATIVE_PLUGIN.md.

## r347 — signed service bridges
GitHub B-In/R-Out: short-lived explicit token scoped to one thread and isolated child process configuration, numeric account and repository ID, verified encrypted mirror, new private personal repository only, Actions disabled before atomic ref push. Kubernetes B-In/R-Out: private Service-only RBAC export and create-only ClusterIP restore to another namespace, server dry-run and independent GET. WORM B-Out/R-In: protected explicit S3 principal (writer/recovery role capability gate), HTTPS, locked archive and final manifest; writer has no private age identity; recovery compares escrowed receipt and active retention, verifies age and member count before create-only extraction. No plaintext remote write, no automatic fallback or root immunity. All remain candidates pending actual provider signed tests; legacy routes remain. Manual expansion chapters derive dynamic identity from inventory, and Box bilingual chapter is in canonical generator input.

## r348 partial signed iCloud bridge

Only B-In and R-In are broker-authorized. The two remaining remote write roles stay static Preview and are not counted as dynamic. Each exact read uses a fresh private configuration snapshot pinned by SHA256, a clean rclone environment, mandatory TLS verification, independent double read, bounded memory and create-only local encrypted publication. No provider-side atomic write, Apple account identity proof, real Apple account acceptance or complete scheduler integration is claimed. The production gate still blocks all bridges.

## r349 mandatory independent destination and HPC expansion

All 90 approved providers must end as independent signed modules with 284 qualified roles, no bridge, no static provider execution or fallback. New DAOS dfuse and EOS mounted-path packages are independent; their shared adapter is outside the core and uses provider-neutral primitives. DAOS requires fuse.daos and dfuse source; EOS candidate only explicit fuse.eos/fuse.eosx/fuse.eosxd and host:/eos/ source. Actual EOS subtype varies and generic FUSE is deliberately rejected; native XRootD/SciTokens, DAOS pool/container identity and real cluster create-only qualification are not claimed. Both require role-specific access, pinned mount ID, exact bounded file and independent digest/readback. The broker reserves all approved expansion IDs and denies any planned ID or unsupported role even with a valid local signature. Independent field evidence and full scheduler routing are still required.

## r350 Alfresco independent extraction

The complete bounded REST document protocol now lives in rust/plugins/alfresco/src/api.rs; core does not compile it and old direct CLI commands fail closed. Generic rclone Alfresco backup dispatch is denied. All four roles require signed dynamic execution and role-specific protected credential files; no ambient password path. Previous Community acceptance was for the static implementation; new actual signed Community four-role lab must pass before qualification. No archive-format change, but CLI/profile migration is required. No claim for delegated field identity, whole repository, versions or ACLs.

## r351 shared native cloud extraction

Google Drive, OneDrive, Dropbox and Box now compile their shared native REST API implementation from rust/plugins/native-cloud-common/api.rs, outside the core. Native direct restore and Google reservation CLI routes fail closed. Google ID reservation is a strict signed write-role request {profile,operation:"reserve-id",confirm:"RESERVE-GOOGLE-ID:PRINCIPAL:PARENT"}; it does not create a file. Compiled module identity is verified by the profile loader and client. Other large-file rclone, directory recovery and Dropbox-specific legacy paths remain, so Google/OneDrive/Dropbox are still bridge candidates. No full cloud-account or scheduler qualification. Alfresco r350 actual signed acceptance failed; anonymous phase evidence added for precise triage without secrets.

## r352 independent kDrive and Alfresco read assurance

kDrive is a signed independent bounded WebDAV candidate, not native whole-account backup. Its module binds numeric drive ID to the official Infomaniak HTTPS origin and a non-root dedicated path, uses protected application-password role profiles, and requires exact ETag/size/SHA, age and generic DAV locks plus readback. No conditional-only vendor shortcut; unsupported locks fail closed. No actual account acceptance. Alfresco r351 anonymous evidence located the failure after GET; r352 uses bounded pinned-copy, independently repeated GET and stable metadata checks with phase separation. The root cause and actual lab outcome remain pending.

## r353 HDFS read-only signed scope

HDFS is a partial bridge candidate, not an independent migrated provider: signed B-In/R-In only, explicit private Kerberos FILE cache SHA256, klist principal and validity, generated single NameNode/KDC realm configuration in nonswappable RAM, mandatory HDFS privacy and exact double read. B-Out/R-Out are rejected by broker and ABI. Legacy large-file/write routes remain until equivalent signed qualification; AFS is now the sole entirely static provider. Alfresco uses an explicitly requested whole-object byte range with strict HTTP 200/206 complete-object validation and independent digest/readback, never partial acceptance. Numeric status telemetry only; exact lab outcome pending.

## r354 OpenAFS and HDFS signed read qualification

OpenAFS B-In/R-In now have a separate signed exact-file candidate, not native volume-chain migration. AFS magic, explicit FIDs, token ID, read/list ACL and crypt evidence must match; external dedicated PAG/UID, modern protected transport and snapshot consistency remain operator attestations, not measured isolation. No remote mutation or cache-flush claim. AFS is no longer wholly static, but two write roles remain static and native dump/restore legacy flows remain. HDFS real upstream KDC/Hadoop integration baseline now invokes the actual signed B-In and R-In worker; same disposable lab user, actual outcome pending. Alfresco r353 actual signed four-role acceptance passed, scoped evidence recorded, no production qualification.

## r355 native create-only cloud family

Seafile and pCloud are independent signed bounded exact-file candidates with separate provider code, shared neutral orchestration and four roles each. Explicit library/account/folder and object identity; read-only Seafile repository token versus rw token, pCloud dedicated account and privilege attestation. Capability URLs never receive the original credentials. Preflight name absence and documented no-replacement flags, exact created name and independent digest readback; on provider auto-rename fail closed and reconcile, no delete/retry. Real accounts and provider-specific privilege/consistency guarantees remain unqualified. HDFS r354 real signed B-In/R-In passed; no new signed writes or legacy removal.

## r356 — evidence-bound operational READY*

READY* is a narrowly scoped status of an expansion role executed via the signed Linux x86_64 local administrator task, not production dynamic_qualified, distribution, cross-platform, delegated user or scheduler readiness. SQLite B-In/R-Out have genuine WAL transaction consistency and isolated restore plus hardened server route on exact r354, native 47315099241/144979988745 and server 47315099248/144979989357. Source blob pins on provider, shared crypto and server routing and lab inputs must remain unchanged, or requalify/downgrade. Git blob IDs are source traceability, not signatures. Shared broker/workspace changes still require exact-head regressions and full independent production/security gates. No permission or automatic production route derives from the status. Redis, etcd and OpenLDAP need provider-specific server tests before analogous promotion.

## r357 — database READY* and media qualification tranche

Redis RDB, etcd v3 and OpenLDAP MDB B-In/R-Out are now scoped operational READY* based on exact r356 genuine hardened server and independent service recovery logs. Combined integration jobs are accepted only with distinct successful native and per-role server log markers, provider/shared source pins and explicit bilingual exclusions. SQLite qualification remains unchanged. This is not package/production authorization. Raw block image and libvirt offline package acceptance now use the same local administrative server route for both positive roles and independent readback; actual new results pending. Physical block writes, VM boot, live/multi-disk/backing-chain fidelity are not qualified.

## r358 cluster compatibility and EC self-healing

See CLUSTER_COMPATIBILITY_AND_HEALING.md for the binding IT/EN target and remaining acceptance gates. Explicit approved release generations, max(3, majority) quorum, stable upgrade cohort, monotonic epoch, joint join/detach, independent backup-only proof and exact plugin compatibility implemented as pure policy. Authenticated EC same-profile repair and deterministic delayed rebalance planners preserve valid shards, require complete readback, and never delete. No automatic server-side enforcement or distributed repair yet; existing cluster DB must be integrated and older writers fenced before activation. UI/email outbox, durable CAS, per-slot object references, transport/GC and live tests pending.

## r359 common cluster UI, database HA and site data privacy

See CLUSTER_IDENTITY_AND_DATABASE_HA.md. Pure access and DB HA policies, controlled PostgreSQL 16 physical replica test and replacement fixture. No live HTTP or database authorization migration, no automatic promotion, no production tenant exposure. Logical ownership independent of physical placement. Infrastructure administrators cannot inherit backup data privileges via cluster role. Legacy unscoped catalog and username-based sessions are blocking gaps. r358 EC digest compile mismatch fixed.

## r360 single-port transport and offline catalogue

See CLUSTER_OFFLINE_AND_TRANSPORT.md. Dedicated mTLS client policy and encrypted bounded local catalogue/outbox candidate with typed ordered events and exact receipt semantics. Single HTTPS ingress and PostgreSQL tunnel are binding design, not operational endpoints. Live auth, durable receiver, local backup integration and offline restore remain pending.


## r395 — signed mounted tree candidates

Eight legacy mounted modules now accept explicit operation tree-backup-v1 / tree-restore-v1 alongside the bounded flat-file contract. Full/incremental backup uses the shared encrypted chunk store and pinned read-only mount guard; restore verifies the exact storage/backup identity and publishes a new directory with Linux RENAME_NOREPLACE, never ordinary overwrite-capable rename. Nested mounts and overlapping local store/credential paths denied. These are local signed worker candidates; existing static UI/scheduler routes and remote-native acceptance remain incomplete. GPFS is CES NFS/SMB only. ACL, ownership, empty directories, metadata and concurrent privileged remount protection are not certified.
