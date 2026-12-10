# Local manifest-authorized lazy cloud tree — r531 / 0.1.0

## English

The Linux candidate `multi-backup-cloud-cache-view lazy-tree MANIFEST SHA256` extends the single-object lazy mount with an explicitly provisioned tree of up to 32 files. It is not a live synchronization of a remote provider folder. Directories are inferred only from the declared file paths; absent paths and undeclared files are not accessible. The relative paths are ASCII, at most 512 bytes and eight components, each <=160 bytes, without traversal, empty components, duplicate names or file/directory prefix conflicts.

The outer manifest contains schema=1, frontend (canonical executable path), frontend_sha256 (independently pinned digest), and files, an array of {path,scope} objects. Each scope is the exact inner WindowPlan described in CLOUD_LAZY_FUSE_R530.md, with windows empty and a complete independently authenticated segment map. All scopes must share the same exact mountpoint (output) and session timeout. Each object has its own separate, initially empty owner-private no-swap RAM source/cache directory, pinned profile, account/drive/parent/object/version and signed module digest. Cache directories cannot be nested, aliased or shared. All authority paths, manifest and frontend must be outside every cache and the mountpoint. Each cache's byte/file budgets are enforced separately, with aggregate configured limits of 512 MiB and 4096 cache files for the tree. Total segment pins across all objects <=4096, segment <=8 MiB, total theoretical pinned data <=32 GiB; the manifest is bounded to 1 MiB. Actual provider limits may be lower. Every object must be nonempty.

For example, build the private manifest by taking two independently reviewed complete r530 scope objects from private JSON files:

```bash
umask 077
jq -n --arg helper /private/bin/cloud-lazy-fuse \
  --arg sha FRONTEND_SHA256 --slurpfile a /private/first-scope.json \
  --slurpfile b /private/second-scope.json \
  '{schema:1,frontend:$helper,frontend_sha256:$sha,files:[
    {path:"first.bin",scope:$a[0]},
    {path:"docs/nested/second.bin",scope:$b[0]}]}' > /private/tree.json
multi-backup-cloud-cache-view lazy-tree /private/tree.json MANIFEST_SHA256
```

Replace the placeholder pins with independently established SHA-256 values after reviewing the scope and manifest. Recompile and repin the r531 C frontend using the r530 build command: its binary protocol is now MBR2 (object index, offset and length), incompatible with the r530 helper. The single-object lazy-mount command remains available using the newly compiled frontend. All FUSE reads are direct I/O, bounded to 1 MiB per frame. The coordinator validates the file index and routes to the exact object's own cache and signed broker authority. Even equal segment names/offsets in distinct files do not share cache data. Only a miss invokes the provider; authenticated cache hits serve the admitted snapshot until the session ends. No provider-specific network code in the frontend. The same owner-only read-only kernel mount and teardown rules from r530 apply. No remote writes, arbitrary paths, whole-object SHA-256 claim, automatic discovery, scheduler or browser admission. A session leaves cache data for explicit operator inspection/eviction.

The real FUSE lab now exercises both single-object and nested multi-object mounts with explicitly synthetic range dispatch, including directory listing, cross-segment seek/read, independent same-offset contents, LRU/refetch, no unused segment dispatch, read-only denial and teardown. Ordinary Rust tests cover conflicting names, traversal, cache aliasing, incomplete segment maps and incompatible deadlines. r530 Rust, final lifecycle and documentation passed; its lazy FUSE lab was cancelled, not passed. r531 exact compilation/lab and real provider account acceptance remain pending.

## Italiano

Il candidato lazy-tree monta una gerarchia di massimo 32 file dichiarati nel manifest, con sottodirectory implicite, senza accesso a oggetti non dichiarati. Ogni file ha una mappa completa dei segmenti, profilo, versione, digest del modulo e cache RAM privata indipendente; le cache non possono essere condivise o sovrapposte. Le quote aggregate sono 512 MiB e 4096 file di cache, con massimo 4096 segmenti da 8 MiB complessivi (32 GiB teorici, subordinati al manifest e ai provider). Ogni richiesta kernel contiene indice dell'oggetto, offset e lunghezza, fino a 1 MiB; il broker firmato viene invocato solo sui cache miss. La versione r531 richiede di ricompilare e fissare il digest del nuovo frontend MBR2 anche per lazy-mount singolo. Nessun elenco remoto dinamico, scrittura o qualificazione produttiva implicita. Il laboratorio effettivo comprende letture di file diversi allo stesso offset, directory annidate, rifiuto delle mutazioni, cache isolate e smontaggio. Il trasporto cloud del test è sintetico. La CI r530 Rust/lifecycle/documentazione è verde; il laboratorio lazy precedente è stato annullato. La nuova CI r531 e gli account reali devono ancora essere qualificati.
