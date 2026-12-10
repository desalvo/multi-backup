# Independent reference-derived segment manifests — r533 / 0.1.0

## English

The Linux candidate command `multi-backup-cloud-cache-view pin-tree MANIFEST SHA256` automates segment digest generation for an operator-selected r531 tree using independently authenticated local reference copies. It is an offline preparation step, not a provider request or a mount. An already trusted whole-file SHA-256 for each reference is mandatory; a digest calculated solely from an untrusted cloud download does not establish independent provenance.

The owner-private, independently pinned input manifest contains:
- schema=1, catalog (canonical absolute path), catalog_sha256 (exact independently reviewed r532 catalog digest).
- tree: the complete r531 lazy-tree structure, except every scope's segments array must be empty. Every other scope field, including exact provider/account/drive/parent/object/version/length, module and profile pins, remains required. windows must be empty.
- segment_bytes: uniform requested segment size, from 1 byte to 8 MiB. The last segment may be shorter.
- timeout_seconds: 1–1800 seconds, bounding reference hashing checkpoints, not all kernel I/O.
- references: exactly one {path,reference,whole_sha256} mapping per tree file. path is the explicit virtual tree path, reference is the canonical absolute path of an independent owner-private regular single-link file, and whole_sha256 is the pre-established trusted digest of its complete contents. Duplicate paths or references are denied. Reference files must be outside the mount, caches and authority paths.

Example using a reviewed tree skeleton with empty segment arrays:

```bash
umask 077
jq -n --slurpfile tree /private/tree-skeleton.json \
  --arg catalog /private/catalog.json --arg csha CATALOG_SHA256 \
  --arg whole TRUSTED_WHOLE_SHA256 \
  '{schema:1,catalog:$catalog,catalog_sha256:$csha,tree:$tree[0],
    segment_bytes:8388608,timeout_seconds:300,
    references:[{path:"docs/report",reference:"/private/reference/report",whole_sha256:$whole}]}' \
  > /private/pin-plan.json
multi-backup-cloud-cache-view pin-tree /private/pin-plan.json PLAN_SHA256 > /private/tree.json
```

Replace all placeholders; use a new output filename and review the exact result before independently pinning it for lazy-tree. Shell redirection is not create-only. The command prevalidates the catalog/tree and bounds before reading content, checks descriptor ownership, permissions, size, identity and stable metadata before and after each reference, and hashes through a 64 KiB zeroizing buffer. It computes the whole-object digest alongside every segment hash and refuses the complete result on any mismatch. No file payload or reference path is included in the resulting tree. No remote access, writes to reference files, automatic mount or proof that the current remote version has matching content. That content is verified on actual lazy reads by the signed broker. The operator is responsible for provenance, independent whole-file pins and a trusted host; this is not protection against root or malicious same-UID applications. No active swap and disabled process core dumps are required for pin-tree.

Existing tree bounds remain: 32 objects, at most 4096 segments in total, at most 8 MiB per segment, theoretical 32 GiB of pinned data, 1 MiB manifest, and independently bounded cache quotas. A smaller segment size can reduce cache use but increases the segment count. Zero-length objects are still excluded.

Unit tests exercise exact hashes and offsets, final short segment, wrong whole digest/length/deadline, hard links and unsafe permissions. A separate non-root no-swap test covers full catalog-bound tree generation, wrong reference digest and changed object metadata. The real FUSE lab is configured not to cancel a running job on a new revision (a superseded pending job may still be cancelled). This avoids repeated cancellation of the expensive kernel test; exact-source results must still be tracked separately. r532 Rust and lifecycle passed; its lab was cancelled before a confirmed result. r533 exact compilation and real lab remain pending, as do genuine cloud accounts.

## Italiano

Il candidato pin-tree genera automaticamente gli hash dei segmenti di un albero autorizzato partendo da copie di riferimento indipendenti, private, con SHA-256 integrale già noto e fidato. Non scarica il contenuto dal cloud e non certifica un oggetto remoto a partire dai soli metadati. Il piano contiene il catalogo vincolato, uno scheletro r531 con liste segments vuote, la dimensione dei segmenti e un riferimento per ciascun percorso virtuale. Verifica prima la corrispondenza con il catalogo, poi legge le copie locali con buffer da 64 KiB, controllando dimensione, identità, permessi, hash integrale e hash per segmento. Se qualsiasi verifica fallisce non restituisce il manifest. I file locali non sono modificati, né i loro percorsi vengono inclusi nell'albero finale. Occorre rivedere e vincolare separatamente il manifest risultante prima del mount. Limiti invariati: 32 oggetti, 4096 segmenti complessivi, massimo 8 MiB per segmento e 32 GiB teorici. Il laboratorio FUSE non annulla più un job già in esecuzione quando arriva un nuovo commit; i job in coda possono ancora essere sostituiti. La CI r533 e i collaudi con account reali devono essere verificati.
