# Signed metadata discovery and reviewed lazy tree preparation — r532 / 0.1.0

## English

The local Linux candidate `multi-backup-cloud-cache-view discover MANIFEST SHA256` discovers metadata through the existing signed, digest-pinned B-In cloud-folder-browse-v1 operation. It uses no direct provider transport. Google Drive, OneDrive, Dropbox and Box are eligible. The operator provisions one root and up to 31 additional folder scopes, each with a dedicated browse-read profile and independently pinned profile/config bytes. Each non-root folder must have an earlier parent index and must appear as an exact direct folder ID in that parent's complete snapshot. No automatic provisioning of unapproved descendants, arbitrary URL, provider cursor or raw recursive traversal.

Example manifest (replace every placeholder with independently established values):

```json
{
 "schema":1,"provider":"box","module_root":"/private/modules",
 "policy":"/private/policy.json","host":"/private/bin/multi-backup-plugin-host",
 "module_sha256":"MODULE_SHA256","principal_id":"12","drive_id":null,
 "timeout_seconds":300,"page_timeout_seconds":60,
 "folders":[
  {"id":"34","parent":null,"profile":"/private/root-browse.json",
   "profile_sha256":"ROOT_PROFILE_SHA256","config_sha256":"ROOT_CONFIG_SHA256"},
  {"id":"35","parent":0,"profile":"/private/child-browse.json",
   "profile_sha256":"CHILD_PROFILE_SHA256","config_sha256":"CHILD_CONFIG_SHA256"}
 ]
}
```

OneDrive requires the exact drive ID. Other providers use null. Profiles contain provider, access=browse-read and config path; the existing strict native configuration contains provider, principal_id, parent_id, optional drive_id and token_file path. Use owner-private files, canonical authority paths, trusted non-root UID and read-only credential. The coordinator snapshots pinned metadata configuration into a private temporary directory; credentials are not copied. The signed worker verifies actual credentials, account and folder, and independently lists the folder twice for each page. The coordinator verifies receipt scope, offsets, totals, continuation and digest, rejects duplicate IDs and reconstructs the full normalized snapshot digest. Page size 40, aggregate <=4096 returned items, <=1 MiB catalog and <=32 folders. Each worker timeout is bounded by the remaining overall deadline. The catalog is metadata only; remote names remain metadata, not trusted local paths. Different folder snapshots are not one atomic multi-folder provider snapshot.

```bash
umask 077
multi-backup-cloud-cache-view discover /private/discover.json MANIFEST_SHA256 > /private/catalog.json
```

Inspect the resulting catalog before independently pinning its exact bytes. It explicitly reports content_hashes_verified=false and mount_authorized=false. It contains no file content or credential. Do not reuse stale catalog evidence as a fresh remote attestation.

The separate `prepare-tree` command reviews an independently pinned catalog against an operator-supplied complete r531 lazy-tree manifest. The input JSON contains schema=1, catalog (absolute owner-private path), catalog_sha256, and tree (the complete r531 object). It requires matching provider/account/drive/module digest, direct parent ID, exact file ID/version/length and complete independently supplied segment pins. It does not derive hashes from metadata, automatically create credentials, derive arbitrary local paths, grant mount authority, or mount anything. Local path aliases are explicitly chosen by the operator. Segment hashes must come from an independent trusted source; syntactically valid pins are not proof of their provenance. Review and pin the resulting tree separately before invoking lazy-tree. The actual broker and lazy reader still validate the signed module, policy and content on acquisition.

```bash
umask 077
multi-backup-cloud-cache-view prepare-tree /private/prepare.json PREPARE_SHA256 > /private/tree.json
```

Use new private output filenames; shell redirection itself is not a create-only operation. No automatic mount or mutation. Unit tests cover wrong receipt authority/cursors/hash claims, changed file versions, wrong size and missing segment pins. A dedicated non-root synthetic dispatch test covers 41 items across two pages, one authorized child and snapshot reconstruction. r531 Rust, lifecycle and docs passed; the previous real lazy tree lab was cancelled by newer source. Exact r532 CI and live provider tests remain pending.

## Italiano

Il candidato discover acquisisce metadati tramite il browsing B-In firmato con digest esatto del modulo per Google Drive, OneDrive, Dropbox e Box. Il piano autorizza esplicitamente fino a 32 cartelle, ognuna con profilo e configurazione indipendentemente vincolati. Le sottocartelle devono risultare figli diretti nello snapshot del genitore già acquisito. Pagine da 40 elementi, verifica di offset, continuità, digest e ricostruzione dell'intero snapshot normalizzato; massimo 4096 elementi complessivi e 1 MiB di catalogo. Non vengono copiati token o scaricati contenuti. Gli snapshot delle varie cartelle non costituiscono una transazione atomica remota. Il comando prepare-tree verifica offline che l'albero proposto corrisponda esattamente agli oggetti del catalogo, con account, drive, cartella, ID, versione e dimensione coerenti, e richiede mappe complete di hash dei segmenti fornite indipendentemente. Il catalogo non autorizza il mount e non certifica i contenuti. I nomi locali sono alias scelti dall'operatore. Nessun montaggio o provisioning automatico di cartelle non autorizzate. Test sintetici e negativi aggiunti; CI r532 e account reali ancora da qualificare.
