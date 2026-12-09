# Local verified range assembly and cache eviction — r527 / 0.1.0

## English

The Linux candidate executable multi-backup-cloud-cache-view now accepts three local operations: mount, assemble, evict. It never accesses provider credentials or the network. The signed provider range acquisition operation remains separate. These operations require a dedicated trusted non-root UID, private canonical RAM directories and no active system swap; core dumps are disabled in the coordinator. Cooperating writers, assembly, eviction and views are coordinated with nonblocking directory leases. This is not a security boundary against unrelated same-UID applications, root or host reconfiguration.

### Assembly

Use independently pinned segment files acquired through cloud-file-ram-range-v1 in a dedicated RAM source directory. Verify the source object identity and version when provisioning the segments. The assembly manifest independently pins every segment, contiguous offsets starting at zero, byte counts, segment SHA-256, exact total bytes and whole-object SHA-256. A segment name alone or a digest computed only after untrusted acquisition is not independent evidence. Maximum 8 MiB per segment, 64 MiB total per assembled file, 4096 segments. The destination must be a new direct child of a distinct empty owner-private no-swap RAM directory. Both source and destination parents must be private. Example (replace hashes with actual independently known digests):

```json
{"schema":1,"source":"/private/ram/segments","destination":"/private/ram/output/object.bin","bytes":6,"sha256":"WHOLE_SHA256","segments":[{"name":"first","offset":0,"bytes":3,"sha256":"FIRST_SHA256"},{"name":"second","offset":3,"bytes":3,"sha256":"SECOND_SHA256"}]}
```

Save the manifest outside both directories, owner-private, and independently pin its exact SHA-256. Invoke:

```bash
multi-backup-cloud-cache-view assemble /private/assembly.json MANIFEST_SHA256
```

Exact source membership, file descriptor identity and permissions, individual lengths/hashes and contiguous non-overlapping offsets are verified. The operation streams into a private destination RAM inode and verifies the whole object before create-only publication in mode 0400. Source remains unchanged. A failure before publication does not publish the output; an uncertain final publication requires local inspection, never blind retry. Whole-object verification refers to bytes/hash, not a fresh remote object-version attestation. Mount the assembled output using the separate view manifest as in CLOUD_CACHE_VIEW_R524.md.

### Explicit cache eviction

For a dedicated cache directory, provide a manifest that independently pins its complete existing membership. The manifest must be outside the cache.

```json
{"schema":1,"source":"/private/ram/segments","files":[{"name":"first","bytes":3,"sha256":"FIRST_SHA256"},{"name":"second","bytes":3,"sha256":"SECOND_SHA256"}]}
```

```bash
multi-backup-cloud-cache-view evict /private/evict.json MANIFEST_SHA256
```

The operation refuses a busy cache, unlisted file, invalid digest or unsafe file. It verifies all members before unlinking, then rechecks each descriptor and hash before removing that exact member. No recursion, remote deletion, secure erasure claim or automatic LRU eviction. If interrupted after some unlinks, the operator must inspect remaining files and create a fresh independently pinned manifest; there is no transactional rollback. Cache file limit 64 MiB, total 512 MiB, up to 4096 files.

### FUSE identity correction

Actual r526 lab logs showed fuse.bindfs with all required kernel flags and the canonical RAM source path, not the requested custom fsname (bindfs 1.14.7). r527 checks that exact canonical source, current UID in kernel super-options, read-only/nodev/nosuid/noexec and absence of allow_other/allow_root, captures the observed kernel mount ID, monitors it, and unmounts only the observed matching owned mount. No weakening of required protection flags. The previous lab passed RAM publication and view unit tests but failed actual mount identity validation. The new lab includes positive two-segment 12 MiB assembly, whole hash/gap denial, exact cache eviction and shared lease denial, then actual FUSE checksum, random seek, mutation denial and normal teardown. Exact r527 lab/compile acceptance pending. No live provider account test, automatic remote lazy loading, automatic eviction, or production certification.

## Italiano

Il coordinatore locale Linux offre ora assemble ed evict oltre a mount. La ricomposizione richiede segmenti contigui da offset zero, hash indipendente per segmento e per l'intero oggetto, fino a 8 MiB per segmento e 64 MiB per file ricomposto. Il sorgente RAM rimane invariato e l'output in una directory RAM distinta e vuota viene pubblicato solo dopo le verifiche, senza sovrascrittura, con permessi 0400. Il manifest deve essere privato, esterno alle directory e vincolato mediante SHA-256. Lo svuotamento esplicito richiede un manifest con l'intera appartenenza alla cache e hash indipendenti; è vietato con writer o vista attiva. Non è ricorsivo, non cancella oggetti remoti, non è un algoritmo LRU e in caso di interruzione può lasciare una cache parzialmente svuotata: verificare e riprovisionare il manifest.

Corretto il controllo FUSE a partire dai log effettivi r526: bindfs riportava il percorso sorgente canonico anziché fsname. Restano obbligatori sorgente esatto, UID, ID kernel del mount e opzioni di protezione; nessun bypass. Il nuovo laboratorio verifica ricomposizione da 12 MiB, digest errato, gap, lock ed eviction, quindi lettura, seek, protezione da mutazioni e smontaggio. La CI r527 e gli account cloud reali restano da qualificare. Non è ancora un filesystem remoto live.
