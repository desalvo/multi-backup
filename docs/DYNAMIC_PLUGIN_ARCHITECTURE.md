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
