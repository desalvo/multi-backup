# Local sparse cloud byte windows and session LRU — r529 / 0.1.0

## English

The Linux candidate command `multi-backup-cloud-cache-view windows MANIFEST SHA256` reads an ordered set of independently authorized byte windows. It uses the existing signed, digest-pinned local B-In range broker for missing segments, and reuses independently verified cached segments within the same invocation. The coordinator contains no provider-specific network implementation. Only Google Drive, OneDrive, Dropbox and Box are supported. iCloud remains full-object only. This is a demand-selective batch backend, not a FUSE kernel read callback, arbitrary remote directory traversal or an interactive live filesystem.

The owner-private, independently SHA-256-pinned manifest uses the same authority fields as the r528 acquisition plan, but replaces assembly with sparse segment and window definitions:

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
  "source": "/private/ram/segments",
  "output": "/private/ram/windows",
  "object_bytes": 1073741824,
  "segments": [
    {"name":"first","offset":104857600,"bytes":3,"sha256":"FIRST_SHA256"},
    {"name":"second","offset":104857603,"bytes":3,"sha256":"SECOND_SHA256"}
  ],
  "windows": [
    {"name":"cross","offset":104857601,"bytes":4,"sha256":"WINDOW_SHA256"},
    {"name":"repeat","offset":104857604,"bytes":2,"sha256":"REPEAT_SHA256"}
  ]
}
```

All example digest placeholders must be replaced with actual independently established lowercase 64-character SHA-256 values, including the exact requested window digests. OneDrive requires its exact drive ID. All other providers use null. The segment map is sorted, nonoverlapping and may be sparse, but every requested window must have complete contiguous coverage. Maximum object size in the internal range contract: 16 TiB (not a provider entitlement); up to 4096 segment pins, each <=8 MiB; up to 128 windows, each <=64 MiB, total output <=512 MiB. The manifest itself is bounded to 1 MiB. These limits permit reading windows beyond 64 MiB without assembling the entire object.

Use distinct empty owner-private no-swap RAM directories with private parents and adequate physical memory. The separately pinned ram-read profile points at source, and its cache budgets (defaults 64 MiB/128 files, maxima 512 MiB/4096 files) govern the segment cache; each segment must fit. Output is bounded separately. Each miss is admitted by the current signed broker policy, exact module and source pins. Cached hits reuse local verified bytes; they are not new remote version attestations or new broker requests. Only known verified session members can be evicted, least-recently-used first, under the exclusive cache lease. Every window is independently SHA-256 verified before create-only 0400 publication. No payload in receipts. Each receipt reports cumulative real cache hits, misses and evictions. Unknown files or any mismatched pin, receipt, lease or deadline fail closed. No persistent LRU metadata, implicit resume, rollback, automatic cleanup at exit or remote deletion. On error inspect remaining segments/output; earlier successful windows may remain. The overall deadline bounds remote dispatch and per-segment processing checkpoints, not all kernel I/O.

```bash
multi-backup-cloud-cache-view windows /private/windows.json MANIFEST_SHA256
```

The existing fetch, assemble, evict and mount commands are unchanged. Window files are fragments, not complete verified backups or whole-object copies. The real no-swap RAM lab adds explicitly synthetic signed-receipt dispatch to test sparse cross-segment extraction beyond offset 100 MiB, hit, LRU eviction and refetch in a single-segment cache, unused-segment denial, and nonempty cache refusal. Live provider positive Range behavior and actual lazy FUSE dispatch remain unqualified. The new exact CI is pending; r527 real FUSE remains the last confirmed full local lab.

## Italiano

Il nuovo comando windows legge finestre di byte da un oggetto remoto mediante i segmenti indipendentemente autorizzati nel manifest. Il motore acquisisce tramite broker firmato solo i segmenti mancanti necessari, riutilizza quelli verificati e applica LRU locale nella sessione quando la cache raggiunge il limite. Sono supportati Google Drive, OneDrive, Dropbox e Box; iCloud resta escluso dalla lettura Range. Il manifest può essere sparso e gli offset possono superare 64 MiB, fino al limite interno di 16 TiB per oggetto, ma ogni finestra deve essere completamente coperta da segmenti contigui, con SHA-256 indipendente per segmento e finestra. Limiti: 8 MiB/segmento, 64 MiB/finestra, 128 finestre, 512 MiB di output complessivo. La cache ha quote separate. Le directory RAM devono essere private, distinte e vuote all'inizio. Nessuna cancellazione remota; solo eviction dei membri verificati della sessione sotto lock. Le ricevute riportano hit, miss ed eviction effettivi. I cache hit non effettuano nuove richieste remote. Nessun ripristino automatico dopo errore, nessun accesso arbitrario, nessuna certificazione dell'intero oggetto. Questo è un backend batch selettivo, non ancora un mount FUSE lazy. Test sintetici su vera RAM no-swap aggiunti; CI r529 e account reali da qualificare.
