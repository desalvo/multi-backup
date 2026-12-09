# Signed local cloud RAM materialization — r523 / 0.1.0

## English

The five signed native cloud modules (Google Drive, OneDrive, Dropbox, Box, iCloud) implement the development-candidate operation `cloud-file-ram-read-v1` for one independently pinned, nonempty file of at most 8 MiB. This is a prerequisite for a future read-only mount, not a mounted filesystem. No directory traversal, lazy arbitrary file opening, FUSE, WebDAV bridge, browser download, automatic cache eviction, write, or production certification is provided.

### Local authority

Only explicit local B-In execution through the signed broker is permitted. The exact module version, signer, digest, manifest B-In role and separate policy capability `b-in-ram-read` are mandatory. Ordinary B-In permission is insufficient. The additional capability is not an ABI role; it is restricted to these five provider IDs. Pinned service, web and scheduler paths deny the operation even with the extra capability. Existing iCloud isolated write capabilities remain separate. Use a dedicated short-lived provider credential with read-only permissions; do not grant write authority. The operator must independently establish the exact byte count and lowercase SHA-256 of the source file; a folder listing or provider metadata alone is not a content hash.

### Native API providers

Create an owner-private profile and config outside the destination RAM stage. The profile contains exactly:

```json
{"provider":"box","access":"ram-read","config":"/private/box.json","config_sha256":"<64 lowercase hex characters>","ram_stage":"/private/ram"}
```

The existing native config format pins provider, principal_id, parent_id, optional drive_id, and private token_file. The profile's config SHA-256 pins the config bytes. Request example (all placeholder values must be independently replaced):

```json
{"operation":"cloud-file-ram-read-v1","profile":"/private/ram-profile.json","id":"12345","version":"67890","bytes":42,"sha256":"<64 lowercase hex characters>","destination":"/private/ram/object.bin","confirm":"RAM-CLOUD:box:ACCOUNT:-:PARENT:12345:67890:42:<sha256>:/private/ram/object.bin"}
```

Confirmation order: provider, exact account, drive or dash, parent ID, file ID, version, byte count, SHA-256, absolute destination. Use the actual provider identifier syntax, including Dropbox IDs and OneDrive drive IDs. Optional rate limits use the existing bounded transfer policy. Two fresh client reads verify the exact provider scope, version, byte count and hash; inconsistent results fail.

### iCloud

Use the existing dedicated iCloud config with a SHA-256 pin and private RAM stage. Profile schema: provider=icloud, access=ram-read, config, config_sha256, ram_stage, remote_parent, optional operation_timeout_seconds. The remote must be one direct file child of the exact approved parent; no aliases or traversal. Request:

```json
{"operation":"cloud-file-ram-read-v1","profile":"/private/icloud-ram.json","remote":"icloud:Approved/file.bin","bytes":42,"sha256":"<64 lowercase hex characters>","destination":"/private/ram/object.bin","confirm":"RAM-ICLOUD:<config-sha256>:icloud:Approved:icloud:Approved/file.bin:42:<sha256>:/private/ram/object.bin"}
```

Two fresh isolated rclone reads independently verify the supplied length and hash. No provider-version guarantee is claimed for iCloud.

### Local destination and invocation

The Linux operator provisions a canonical owner-private ramfs or tmpfs with explicit noswap. Active system swap is refused at worker guard checks, and worker core dumps are disabled. This is not a guarantee against a privileged administrator, host reconfiguration or memory inspection. The destination must be one exact previously absent direct child of the pinned RAM directory. The worker stages data using that directory descriptor, verifies bytes, links without replacement, verifies the published file, and sets mode 0400. No plaintext is returned in a receipt. The file remains in RAM until explicitly removed by its owner or the RAM filesystem is lost. The operator is responsible for a bounded staging lifecycle, cleanup and preventing swap from being enabled during use. Do not copy the resulting plaintext to persistent storage unintentionally.

Use the existing local signed broker, with owner-private request JSON:

```bash
multi-backup-native plugins dynamic-execute --module-root /private/modules \
  --policy /private/policy.json --module box --role b-in \
  --host /absolute/path/multi-backup-plugin-host \
  --request /private/request.json --timeout-seconds 120 --json
```

On timeout or uncertain local publication, inspect the target; never overwrite or automatically repeat. Exact provider contract tests currently cover missing capability, malformed requests, wrong roles and revocation. Real vendor account tests, positive no-swap RAM publication and mount integration are not yet qualified. Empty files and files above 8 MiB are not supported by this candidate.

## Italiano

I cinque moduli firmati supportano, come candidato di sviluppo, una nuova operazione locale per materializzare un singolo file di dimensione compresa fra 1 byte e 8 MiB in RAM. Occorrono il ruolo B-In, la capacità aggiuntiva `b-in-ram-read`, credenziali dedicate in sola lettura, profilo privato, hash SHA-256 indipendente e conferma esatta. La sola autorizzazione B-In non basta; scheduler, web e servizi con digest fissato rifiutano l'operazione.

Per Google Drive, OneDrive, Dropbox e Box si verificano account, drive/cartella, ID/versione, lunghezza e hash attraverso due letture indipendenti. Per iCloud si verifica la configurazione fissata, il figlio diretto e due letture indipendenti; la versione nativa non è garantita. Gli esempi di profilo, richiesta e invocazione sono sopra. La destinazione deve essere un nuovo file in una directory RAM privata canonica, ramfs o tmpfs con noswap esplicito, con swap di sistema assente ai controlli del worker. La pubblicazione è senza sovrascrittura, con permessi 0400 e verifica locale. Il contenuto non viene incluso nella ricevuta. La pulizia della RAM resta responsabilità dell'operatore. Non si tratta ancora di un mount FUSE/WebDAV, né di un download web o di una qualifica produttiva. I test reali sui provider e sulla pubblicazione RAM positiva sono ancora da completare.

## r524 — bounded cache and native local read-only view

Each ram-read profile optionally accepts max_cache_bytes (default 67108864, maximum 536870912) and max_cache_files (default 128, maximum 4096). All writers targeting one cache must use the same operator-provisioned budgets. A descriptor-backed nonblocking exclusive lease serializes admission and publication; invalid or incomplete members, full cache and unsafe names fail closed. No automatic eviction. The file cap remains 8 MiB. The optional local FUSE view in docs/CLOUD_CACHE_VIEW_R524.md is a fixed manifest of already verified files, not a live provider mount. Real laboratory qualification pending.

Italiano: limiti configurabili per spazio e numero di file, lock esclusivo non bloccante, rifiuto di voci anomale e saturazione, nessuna eliminazione automatica. La vista FUSE locale usa esclusivamente file già materializzati e verificati; non è un mount remoto live. Collaudi reali pendenti.

## r525 — larger streaming cloud file materialization

The per-file candidate cap is now 64 MiB (rather than 8 MiB), still subject to the configured cache capacity and file count. All five modules stream two fresh independent full reads through bounded writers; the first is staged in a private RAM inode, the second is hashed and discarded. Both streams must independently match exact length and SHA-256, with native provider version and account/folder checks where supported. The shared publication boundary validates both streams again and verifies the staged and published inode through 64 KiB zeroizing read buffers. No whole-file heap copies are needed in this operation. Existing ordinary encrypted backup/recovery limits are unchanged. Cache quota remains default 64 MiB / 128 files, maximum 512 MiB / 4096 files. A transport, second-read, digest or capacity failure must not publish the target. An uncertain final publication still requires local inspection. Full-object streaming is not provider-side ranged fetch, on-demand mount, or unlimited file size. The real no-swap lab adds synthetic 12 MiB streamed publication, mismatch on the second read and independent local FUSE seek. Exact live cloud and real RAM/FUSE acceptance pending.

Italiano: limite candidato 64 MiB per file, subordinato alla quota complessiva della cache. Due letture complete indipendenti in streaming, con verifica di lunghezza e SHA-256, prima copia su inode RAM privato e seconda scartata dopo verifica. Nessuna doppia allocazione integrale nell'heap. La verifica locale usa buffer da 64 KiB. I limiti dei normali backup/ripristini cifrati non cambiano. Non sono ancora supportate richieste HTTP Range al provider o acquisizioni remote lazy da FUSE. Collaudi effettivi pendenti.
