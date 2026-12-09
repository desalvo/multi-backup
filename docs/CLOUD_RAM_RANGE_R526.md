# Signed native cloud byte ranges — r526 / 0.1.0

## English

The development candidate operation `cloud-file-ram-range-v1` is available only through the local signed B-In broker for Google Drive, OneDrive, Dropbox and Box, with the separate policy capability `b-in-ram-read`. It is not a new ABI role. iCloud, other providers, pinned service, web and scheduler paths deny the operation. Ordinary full-file RAM read remains available for all five cloud modules.

Use the same owner-private ram-read profile, pinned config, exact account/drive/folder, read-only credential and RAM cache limits as described in CLOUD_RAM_READ_R523.md. Independently establish the object version, whole-object byte count, requested offset, requested length, and SHA-256 of exactly those bytes. A metadata listing or whole-file hash alone is insufficient to authenticate an arbitrary range. One range is 1 byte to 8 MiB within an object up to 16 TiB (protocol candidate bound, not a provider file-size entitlement). Zero-based offset, no overflow or out-of-object reads. Example, with all placeholders replaced by the operator:

```json
{"operation":"cloud-file-ram-range-v1","profile":"/private/ram-profile.json","id":"FILE_ID","version":"VERSION","object_bytes":1000000000,"offset":1048576,"bytes":4096,"sha256":"SEGMENT_SHA256","destination":"/private/ram/segment.bin","confirm":"RAM-RANGE-CLOUD:google-drive:ACCOUNT:-:PARENT:FILE_ID:VERSION:1000000000:1048576:4096:SEGMENT_SHA256:/private/ram/segment.bin"}
```

Confirmation order: provider, account, drive or dash, parent, file ID, version, total size, offset, segment length, lowercase independent segment SHA-256, exact RAM destination. Optional rate uses the established transfer policy. Each of two fresh independent requests pins the provider metadata before and after transfer; accepts only exact single HTTP 206 with matching Content-Range, identity encoding and length if supplied; streams and verifies exact bytes. HTTP 200 fallback is denied, never silently downloaded as a full object. For Graph apply Range to the approved signed download URL; for Box reapply Range to the validated content redirect; no OAuth forwarded to signed hosts. Dropbox verifies the returned revision/ID/total-size evidence. The shared cache writer verifies both streams and publishes only the segment, create-only, mode 0400. The receipt explicitly distinguishes a segment from a verified whole object. Do not mount a segment under the original whole-file name or treat it as a complete backup. No automatic range manifest assembly, lazy FUSE dispatch, eviction or full-object hash proof. Live provider 206 behavior remains to be tested. No production certification.

API references:
- https://developers.google.com/workspace/drive/api/guides/manage-downloads
- https://learn.microsoft.com/en-us/graph/api/driveitem-get-content?view=graph-rest-1.0
- https://www.dropbox.com/developers/documentation/http/documentation
- https://developer.box.com/reference/get-files-id-content

## Italiano

Nuova operazione candidata locale B-In, `cloud-file-ram-range-v1`, per Google Drive, OneDrive, Dropbox e Box, con capacità separata `b-in-ram-read`. iCloud e scheduler/web restano esclusi. La configurazione è quella RAM-read esistente. Per ogni segmento sono obbligatori versione, dimensione totale, offset a base zero, lunghezza e hash SHA-256 indipendente del segmento. Limite per intervallo 8 MiB; dimensione totale ammessa dal contratto fino a 16 TiB, senza implicare che il provider accetti file di tali dimensioni. Due richieste indipendenti, HTTP 206 e Content-Range esatti, verifica del contenuto e del contesto prima/dopo. Risposta 200 rifiutata. Nessun URL arbitrario o credenziale inoltrata ai redirect firmati. Il file RAM contiene soltanto i byte del segmento: non è un file completo, né un backup verificato dell'intero oggetto. Ricomposizione e lazy mount ancora da implementare. Test negativi di contratto e dispatch firmato aggiunti; test con account effettivi pendenti.

The preceding r525 RAM lab established actual tmpfs noswap, positive 12 MiB synthetic stream publication in Box/iCloud shared helper, and native view unit tests. It failed at kernel FUSE mount identity/protection validation (run 48247671770). r526 explicitly supplies ro and subtype and reports actual kernel flags/source match; cleanup inspects mountinfo even for disconnected mounts. No relaxed mount acceptance. New FUSE acceptance pending.
