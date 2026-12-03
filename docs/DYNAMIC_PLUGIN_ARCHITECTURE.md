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

## r252: independent release discovery and planned lifecycle

Each plugin has its own numeric semantic version, independent of the application
version. A release offer declares its minimum compatible core version, exclusive
maximum core version, native ABI, OS, CPU architecture, role set, channel,
binary digest, package digest/size and publisher fingerprint. For example core
0.1.0, plugin 0.1.4, supported core range [0.1.0,0.2.0), ABI 1. The server
selects the highest compatible numeric version; same-version differing digest
or signer is flagged as a conflict, not a normal update. Stable and early
plugin channels are distinct from application updates.

The read-only candidate feed is the fixed official GitHub release asset
`plugin-catalog-v1/catalog.json`. Its envelope contains the exact UTF-8 JSON
payload string and detached Ed25519 signature encoded as hex. The payload
contains schema, monotonic sequence, issued_at, expires_at (UTC Unix seconds)
and releases. Trust is provisioned locally using the existing plugin policy,
not downloaded from GitHub. Catalog verification is not authorization of a
particular plugin artifact. Revocations override trust; invalid, expired,
oversized and ambiguous feeds are rejected. The server checks independently
every six hours and allows authenticated administrator refresh with CSRF
protection. The web settings page displays installed and candidate versions,
supported core interval, OS/CPU and roles; a separate banner counts compatible
updates. Offline backups remain unaffected. The current high-water sequence
is process-local; persistent replay/equivocation protection and the actual
signed feed publishing job remain prerequisites before mutation is enabled.

### Required installation/update transaction (not enabled in r252)

1. First installation provisions the compatible signed bundled plugins once;
   subsequent core upgrades respect the administrator's uninstall tombstones,
   enabled/disabled state and pinned versions.
2. Administrator (local owner on native desktop) selects one or more actions:
   install, update, enable, disable, uninstall, rollback. Show compatibility,
   signer, exact digest, roles, changes and authorization before confirmation.
3. Download into private bounded staging; reject redirects outside the
   official allowlist, archives with traversal, links, duplicate paths or
   decompression bombs, wrong target, bad signature/digest or revoked publisher.
4. Persist the transaction, block new job admission for the affected plugin,
   drain running jobs pinned to their current version, probe staged code in a
   restricted worker, and commit package plus exact local approval atomically.
   On interruption recover the transaction; rollback only to an authorized,
   non-revoked compatible version. Never overwrite archives or credentials.
5. Cluster rolling updates reconcile each architecture separately and only
   schedule against compatible, healthy nodes. Maintain an auditable record.
6. Disable and remove are different: disable retains the package, remove
   preserves configuration and backups, and leaves a tombstone. Restore jobs
   requiring an absent plugin report the requirement without data loss.

The currently compiled provider IDs remain protected against shadowing.
They must migrate to real dynamic task ABI modules before independent
installation/uninstallation is advertised as functional. The desktop preview now
checks the same feed after unlock and every six hours, shows a distinct banner
and manual refresh under Plugins; no package is changed. Cross-platform atomic
installation, durable anti-rollback,
publisher signing/publishing, restricted execution, and production qualification
are still open. No production release is authorized by catalog discovery alone.

### Configurazione (IT)

Dalla pagina Plugin dinamici l'amministratore può consultare il catalogo
verificato, controllare manualmente gli aggiornamenti e vedere il banner
indipendente dagli aggiornamenti del server. Per ogni offerta sono mostrati
versione installata e disponibile, intervallo di compatibilità con il core,
ABI, piattaforma e ruoli. L'assenza del catalogo non impedisce il backup.
La variabile opzionale MULTI_BACKUP_PLUGIN_CHANNEL seleziona stable o
early-release; altrimenti vale il canale predefinito della build.
In r252 questa funzione è di sola consultazione: installazione, rimozione,
abilitazione, disabilitazione e aggiornamento selettivo dei pacchetti sono
ancora da integrare con il runtime e il controllo transazionale.

## r253: transactional external package management preview

### Provisioning

The managed store is explicitly provisioned separately from the legacy
discovery directory. Server:
- MULTI_BACKUP_PLUGIN_DIR: private legacy discovery directory (can be empty).
- MULTI_BACKUP_PLUGIN_POLICY: protected exact authorization JSON (existing schema 1).
- MULTI_BACKUP_PLUGIN_STORE: private state and immutable package blobs; 0700 on Unix.
- MULTI_BACKUP_PLUGIN_CHANNEL: stable or early-release, independent of application updates.

Desktop uses the same optional variables and defaults to plugin-store,
plugins and plugin-policy.json alongside native-settings.json under the
per-user configuration directory. The store directory must be created
explicitly. Do not mount the store in a shared multi-writer filesystem.
Windows ACL provisioning and crash/power-loss testing remain required.

A package is a schema-1 JSON envelope with fixed base64 manifest, detached
Ed25519 signature and binary members (no archive paths). Its name is
mbp-<package SHA-256>.json. The core verifies the exact byte size/digest,
the signed manifest, ID, target, ABI, version, roles and publisher against
the signed catalog and the administrator's exact local approval.
The existing policy pins version, binary SHA-256, signer fingerprint and
authorized roles; approval is provisioned out of band in this preview.
Revocation overrides approval. Confirming an operation in the UI is not a
substitute for the protected policy file.

### State transitions

- Install: explicit user selection of a signed release, validate the
  fresh catalog and exact approval, persist immutable blob, atomically select
  new package. Already present or shadowed compiled/legacy IDs are rejected.
- Update: verify expected inventory generation and strictly newer version.
  Preserve disabled state; retain prior release for explicit rollback.
- Disable/enable: preserve package and data; enable revalidates the
  package. Neither starts a real job in this preview.
- Remove: persist a tombstone; keep the previous package bytes in the
  bounded store. An explicit install is required to restore the entry.
  Physical garbage collection/secure removal is a separate future operation.
- Rollback: only to retained, compatible, independently re-authorized
  and non-revoked release; never silently reactivate a revoked binary.

An exclusive filesystem lock and generation comparison reject concurrent
mutations. The catalog sequence and exact payload digest are durable;
a lower sequence or different signed payload at the same sequence is
rejected after restart. The blob is committed before the state pointer,
so interruption before pointer commit can leave an orphan, not a partially
selected release. No changes are made to backup archives, credentials or
the compiled provider execution engine. The configured private store is
the trust boundary, and external edits by privileged operators are not
protected against. Disabled modules are included in the catalog comparison
but are not an execution admission inventory.

### Independent publication

Use scripts/plugin_release.py package to generate a signed binary package
and descriptor with a key provisioned outside the checkout. Use its catalog
subcommand to validate the packages and sign a new monotonic sequence.
No private key is shipped with any app, uploaded or generated as a production
key by CI. The publisher script scripts/publish_plugin_release.py defaults
to offline verification; it publishes only with an explicit confirmation
and an authenticated owner gh session. The release owner must provision two
published, non-latest prereleases named plugin-packages-v1 and
plugin-catalog-v1, serialize publishing, upload immutable digest-addressed
blobs first, verify the remote readback, then publish the catalog last.
Catalog replacement via GitHub assets may briefly be unavailable; clients
fail closed and local backups are unaffected. Refresh the signed catalog
before its expiration even if no plugin version changes. Actual releases
remain unprovisioned until a production signing key, provider artifacts
and the relevant gates are qualified.

### Qualification boundary

r253 adds data-only package mutation in server and native UI, not a
production execution runtime. Native task ABI, worker isolation and
credential broker, dynamic migration of all 37 compiled providers, first
install bundles respecting tombstones, scheduler drain/version pinning,
HA/cluster orchestration, package garbage collection, power-loss and
Windows ACL acceptance, independent release signing/publishing and full
security/RC gates are still outstanding. Do not label a package as READY
for backup/restore solely because its signature or store state is valid.

### Manuale operativo IT

Configurare la directory dei plugin gestiti separata dalla directory
di discovery legacy e il file policy protetto. In Plugin dinamici
(server) o Plugin (desktop), aprire il catalogo firmato, scegliere
Installa o Aggiorna e confermare la versione, SHA-256 e firmatario.
Il pacchetto deve essere autorizzato esattamente nella policy locale.
Il pannello Pacchetti esterni gestiti mostra stato, verifica,
abilitazione/disabilitazione, rimozione e rollback. La rimozione
conserva il pacchetto nel deposito per recupero esplicito, non cancella
archivi o credenziali. Un cambio di policy può rendere non verificato un
pacchetto: correggere l'autorizzazione prima di riabilitarlo.
Questa anteprima non esegue ancora i provider dinamici.

## r254: initial bundle, pinned job admission and restricted task ABI

### Initial provisioning

Use scripts/build_plugin_bundle.py to build an offline, target-specific bundle
from the verified signed catalog and content-addressed package files. It
creates owner-private files, writes the catalog last, selects the highest
compatible version, and never creates local authorization policy. Configure
MULTI_BACKUP_PLUGIN_BUNDLE with its absolute path on server or native
desktop. The store initializes once, atomically selects valid packages,
and persists bundle_initialized. Existing entries and removal tombstones
are preserved; existing compiled providers or legacy module paths cannot
be shadowed. All selected external packages must be independently approved
in the protected policy file. A missing, invalid or incomplete bundle does
not authorize any package. The actual production installer integration and
complete set of signed provider bundles are not yet present.

### Job draining and capability-based placement

Each admitted local job obtains a shared cross-process lease on the
exact verified package and role. Update, disable, remove and rollback
require an exclusive provider lease; they fail without mutating that
provider if an admitted job is active. Drain is a persistent explicit
transition that blocks new admissions while existing leases are released.
Then the operator can retry the update or removal. Enable/resume clears
drain after re-verification. No new job is admitted when a plugin is disabled,
removed, draining, incompatible or unapproved. The worker must revalidate
the current local policy immediately before launch. This lease mechanism
does not kill a running job on revocation and does not substitute for
resource IAM or distributed fencing.

The local eligibility inventory is distinct from discovery. The new
capability-aware placement helper checks the required plugin ID, role,
version, ABI, publisher and per-OS/CPU binary digest in addition to
registered storage visibility, node health and capacity. Mixed architectures
may have different binary digests. The helper is data-only: authenticated
fresh node advertisements, durable distributed claims and real scheduler
integration remain prerequisites for HA use.

### Experimental native byte-task ABI

The dedicated host supports multi_backup_plugin_task_v1:
  int32_t task(uint32_t role, const uint8_t *input, size_t input_len,
               uint8_t *output, size_t output_capacity, size_t *output_len);

Role codes 1=B-In, 2=B-Out, 3=R-In, 4=R-Out. At most 1 MiB per invocation,
with no credentials or provider resource paths supplied by the transport.
The ABI is a bounded byte operation, not a streaming full-backup protocol.
The Linux-only candidate runner requires a trusted /usr/bin/bwrap,
non-root execution, isolated user/PID/network namespaces, no capabilities,
an empty root with only necessary system library directories and the
verified binary and host mounted read-only, cleared environment, bounded
CPU/address space/file size and deadline. It fails closed if namespace
setup fails. The acceptance test builds and signs a real native library,
then checks the result, isolation from a disposable host-only path,
environment and network negative, input bound and revocation. An endpoint
or production scheduler does not invoke this runner. macOS and Windows
restricted execution explicitly fail closed. PID/cgroup aggregate limits,
filesystem allowlist review, process containment, syscall policy,
trusted executable provisioning, secret broker, real streaming provider
operations and platform security qualification remain open.

### Configurazione IT

Il bundle iniziale firmato viene applicato una sola volta e non
reinstalla i plugin rimossi dall'amministratore. Prima di aggiornare
un plugin impegnato in un job, usare Drena job: i nuovi job vengono
rifiutati, le lease correnti mantengono la versione selezionata.
Al termine delle lease riprovare l'aggiornamento; Abilita / riprendi
annulla il drenaggio previa verifica. Queste sono funzionalità
del gestore in anteprima; lo scheduler di produzione non esegue
ancora gli adapter dinamici. I provider compilati non cambiano.
