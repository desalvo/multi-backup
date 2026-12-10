# Local lazy cloud FUSE view — r530 / 0.1.0

## English

The Linux development candidate `multi-backup-cloud-cache-view lazy-mount MANIFEST SHA256` presents one independently pinned remote object as a read-only file and serves actual FUSE kernel read callbacks through the existing signed local range broker. Unlike mount (pre-materialized bindfs view), fetch (eager assembly), and windows (selective batch), lazy-mount does not acquire object bytes until a read request needs them. Google Drive, OneDrive, Dropbox and Box are the four eligible Range providers; iCloud is not admitted. No provider-specific network bridge is introduced.

The native C libfuse3 frontend is a minimal, separately SHA-256-pinned local transport. It exposes only one configured file, runs foreground/single-threaded, requests direct I/O with no kernel cache reuse, accepts only read-only opens, and sends bounded binary offset/length frames to the Rust parent through private pipes. It receives authenticated bytes or an error. It contains no credentials, remote paths or provider requests. The Rust coordinator independently validates all request bounds, full segment hashes and descriptor identities, dispatches misses through the exact module digest and current policy, retains a bounded session LRU and evicts only verified cache members. A read may span multiple segments. Derived byte slices are authenticated by the independently pinned full segments and their offsets, not by a separately supplied hash for every arbitrary kernel read. No full-object SHA-256 claim. Cached hits serve the admitted snapshot; they do not recheck current remote version or policy until a miss invokes the broker. End the mount to revoke local cached access.

### Build and manifest

On an approved Linux build host with libfuse3 development headers, pkg-config, a C compiler and Rust toolchain:

```bash
cc -std=gnu11 -O2 -Wall -Wextra -Werror rust/native/cloud-lazy-fuse.c $(pkg-config --cflags --libs fuse3) -o cloud-lazy-fuse
cargo build --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view
```

Install the compiled frontend in a trusted root- or operator-owned location, not group/world writable, and independently pin its exact SHA-256. Do not use a setuid helper. The runtime also requires fusermount3 and /dev/fuse, a dedicated trusted non-root UID, no active swap, owner-private no-swap RAM cache and a distinct empty private mountpoint, both with private parents. The manifest and authority files must be outside those directories. The coordinator verifies the frontend descriptor and launches it, disables core dumps, checks the kernel mount type, source, owner, mount ID and read-only/nodev/nosuid/noexec flags, denies allow_other/allow_root and attempts only normal teardown of the observed owned mount.

The outer manifest schema is:

```json
{
  "schema": 1,
  "filename": "object.bin",
  "frontend": "/private/bin/cloud-lazy-fuse",
  "frontend_sha256": "FRONTEND_SHA256",
  "scope": {
    "schema": 1,
    "provider": "box",
    "module_root": "/private/modules",
    "policy": "/private/policy.json",
    "host": "/private/bin/multi-backup-plugin-host",
    "module_sha256": "MODULE_SHA256",
    "profile": "/private/box-ram.json",
    "profile_sha256": "PROFILE_SHA256",
    "principal_id": "123",
    "drive_id": null,
    "parent_id": "456",
    "id": "789",
    "version": "1",
    "timeout_seconds": 300,
    "segment_timeout_seconds": 60,
    "source": "/private/ram/cache",
    "output": "/private/views/object",
    "object_bytes": 6,
    "segments": [
      {"name":"first","offset":0,"bytes":3,"sha256":"FIRST_SHA256"},
      {"name":"second","offset":3,"bytes":3,"sha256":"SECOND_SHA256"}
    ],
    "windows": []
  }
}
```

Replace all placeholders with independently known actual digests/identities. The inner scope uses the r529 windows authority fields, but requires windows empty and complete ordered contiguous segment coverage from zero to exact object length. OneDrive requires its exact drive ID. At most 4096 segments of 8 MiB each, so complete coverage supports at most 32 GiB in principle (and is additionally limited by the 1 MiB manifest and actual provider constraints). The earlier 16 TiB sparse protocol limit does not imply a 16 TiB complete mount. Each kernel request is capped at 1 MiB. Cache quota remains independently configured (maximum 512 MiB/4096 files). The mount/session deadline is 1–1800 seconds, and remote worker deadline is limited by remaining session time. Signal termination is checked between requests and dispatches; an in-flight worker may take up to its configured timeout. This is not a hard bound on all kernel filesystem operations.

```bash
multi-backup-cloud-cache-view lazy-mount /private/lazy.json MANIFEST_SHA256
```

The mount exposes no live directory listing, writes, arbitrary paths or additional objects. A failed authentication, changed cache, bad receipt, lost mount identity or deadline aborts further delivery. A session leaves its verified local cache members for explicit inspection/eviction; no implicit resume, no remote mutation. This protects cooperating processes, not the same UID/root or host memory/configuration attacks. No guarantees of zeroization of kernel/user buffers outside the coordinator.

### Verification status

r529 real RAM/FUSE lab 48383512011 and Rust 48383464289 passed; final package lifecycle 48383795380 passed. Documentation run 48383795261 failed due to obsolete source assertion conflating digest pinning with service admission; r530 updates the assertion to verify the distinct narrow local route and unchanged service-pinned route. r528 broker wave 29/32 succeeded, 3 cancelled, no failures. r530 adds a genuine kernel FUSE mount with explicitly synthetic range dispatch, cross-segment seek/read, cache hit, LRU/refetch, no unused segment dispatch, write denial and normal teardown. Exact r530 build/lab/documentation not yet established. Real vendor account Range acceptance and production packaging/GUI remain outstanding.

## Italiano

Il candidato lazy-mount espone un singolo oggetto remoto in sola lettura tramite vere richieste FUSE del kernel. Il frontend locale libfuse3 in C è minimale, separatamente vincolato mediante SHA-256, senza codice provider o credenziali; il coordinatore Rust traduce offset e lunghezza in segmenti autorizzati, acquisisce solo quelli mancanti tramite il broker firmato e usa la cache LRU di sessione. Supportati come candidati Google Drive, OneDrive, Dropbox e Box, non iCloud. È necessario un manifest con copertura completa e contigua da zero, fino a 4096 segmenti da 8 MiB: limite teorico 32 GiB per mount (ulteriormente limitato dal manifest e dal provider), richieste kernel fino a 1 MiB e cache fino a 512 MiB. Il limite di 16 TiB riguarda solo il protocollo sparso precedente. L'integrità delle letture deriva dagli hash indipendenti dei segmenti e dagli offset, non dalla verifica integrale dell'oggetto. Gli hit non riautorizzano la versione remota o la policy fino alla prossima acquisizione; terminare la vista per revocare l'accesso locale. Le opzioni di sola lettura e l'identità kernel sono verificate e lo smontaggio è normale, mai forzato. Il test nuovo usa un filesystem FUSE reale con trasporto cloud sintetico: non costituisce collaudo con account reali. Nessun supporto directory remoto live, scrittura, integrazione desktop/web o qualifica produttiva ancora verificato.
