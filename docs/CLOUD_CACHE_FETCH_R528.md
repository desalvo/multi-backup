# Local signed cloud range acquisition coordinator — r528 / 0.1.0

## English

The Linux candidate command `multi-backup-cloud-cache-view fetch MANIFEST SHA256` coordinates a bounded sequence of signed B-In range operations and assembles the verified result into a new RAM file. Unlike the preceding local-only assembly, it invokes the dynamic broker for each segment; it has no provider-specific network implementation. Only Google Drive, OneDrive, Dropbox and Box are supported. Each broker invocation uses the exact module digest inside the package lease, revalidates the signed module and current local policy, and requires the explicit b-in-ram-read authority. The new local entry point is restricted to this operation and role, not the service-pinned route. Web and scheduled plaintext operations remain denied.

Prerequisites are the existing private read-only provider credentials and pinned config, separately authorized module, trusted provisioned plugin host, dedicated non-root Linux user, no active swap, and two distinct empty private RAM directories with private parents. A private profile with access=ram-read and ram_stage pointing at the segments directory must have sufficient cache capacity. All paths are canonical and outside the RAM directories except the segment and destination paths. The original owner-private profile is independently SHA-256 pinned and snapshotted for the run; the worker independently verifies its pinned config. The snapshot contains profile metadata only, not file payload.

Example private acquisition manifest (replace every placeholder with independently established values):

```json
{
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
  "assembly": {
    "schema": 1,
    "source": "/private/ram/segments",
    "destination": "/private/ram/output/object.bin",
    "bytes": 6,
    "sha256": "WHOLE_SHA256",
    "segments": [
      {"name":"first","offset":0,"bytes":3,"sha256":"FIRST_SHA256"},
      {"name":"second","offset":3,"bytes":3,"sha256":"SECOND_SHA256"}
    ]
  }
}
```

For OneDrive supply the exact drive ID; other providers use null. Offsets must start at zero and cover the whole object contiguously, each segment no larger than 8 MiB, at most 128 segments in this acquisition plan and at most 64 MiB total. The configured cache quota and physical RAM must accommodate segments and assembled output. Independently establish every segment hash and whole-file hash; do not generate them solely from untrusted remote reads. Pin the manifest itself after reviewing it.

```bash
multi-backup-cloud-cache-view fetch /private/acquisition.json MANIFEST_SHA256
```

The coordinator derives only exact Range requests, verifies each signed receipt's provider, role, source, version, total size, offset, length, SHA-256 and read-only flags, and independently checks the exact local segment set after each worker. Progress reports verified segment count and bytes, not an estimated remote rate. Each worker uses the lesser of the per-segment timeout and remaining overall acquisition deadline (1–1800 seconds). The deadline gates remote dispatch and entry into assembly; it is not an absolute bound on kernel filesystem calls or final local assembly. No automatic retry/resume or overwrite. A failure leaves any already acquired segments for explicit local inspection; a new run needs empty dedicated directories. The existing assemble and evict commands remain available. On success the output is independently whole-object verified, create-only and mode 0400. Use the existing mount command separately to expose the output.

This is eager, manifest-authorized acquisition, not lazy FUSE dispatch, remote directory traversal, automated LRU, iCloud Range support, scheduler/web integration, or production qualification. The new test uses explicitly synthetic dispatch to verify the coordinator on actual no-swap RAM; the broker boundary has negative admission tests. No positive live provider claim.

## Italiano

Il nuovo comando locale fetch acquisisce sequenzialmente i segmenti autorizzati tramite i moduli dinamici firmati, senza codice di trasporto statico nel coordinatore. Supporta Google Drive, OneDrive, Dropbox e Box. Ogni richiesta è vincolata al digest esatto del modulo e alla policy locale con capacità b-in-ram-read, con nuova autorizzazione per ciascun segmento. Il manifest privato fissa profilo, account, drive, cartella, oggetto, versione, dimensioni, offset, hash dei segmenti e hash dell'intero file. Limiti: 8 MiB per segmento, 128 segmenti per piano, 64 MiB per file, entro le quote RAM. Le due directory devono essere distinte, vuote e private. La progressione indica byte e segmenti effettivamente verificati; timeout per segmento e deadline cumulativa limitano le richieste remote. Le ricevute e i file locali sono verificati prima di passare al segmento successivo. Nessun retry o ripresa automatica in caso di esito incerto; i segmenti esistenti restano per ispezione esplicita. Il file ricomposto è pubblicato senza sovrascrittura e con permessi 0400. Il mount rimane un'operazione separata. Il laboratorio reale r527 RAM/FUSE 48381299090 e Rust 48381299061 sono PASS; il nuovo ciclo r528 è da qualificare. Non si tratta ancora di un mount remoto lazy o di una qualifica produttiva.
