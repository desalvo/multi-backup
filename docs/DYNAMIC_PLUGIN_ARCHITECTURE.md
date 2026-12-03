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
