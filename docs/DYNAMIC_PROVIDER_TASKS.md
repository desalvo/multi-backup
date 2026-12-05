# Signed dynamic provider requests — development r323

No compatibility with unused historical provider implementations is required.
Swift, HTTP/HTTPS, explicit FTPS, rsync and native RADOS no longer compile their protocol adapters into the core;
the only supported candidate CLI entry point is:

```sh
multi-backup-native plugins dynamic-execute --module-root PRIVATE_MODULES \
  --policy OWNER_ONLY_POLICY.json --module swift --role b-in \
  --host TRUSTED_ABSOLUTE_HOST --request OWNER_ONLY_REQUEST.json \
  --timeout-seconds 120 --json
```

All paths in the request are absolute and protected. Never put secrets into
JSON passed on the shell command line or diagnostics. A private profile names
credential files. The approved signer, native OS/CPU, SHA256, module version
and roles must match the locally provisioned policy. Missing/unapproved modules
fail closed. No static fallback. Linux task execution only pending native
sandbox and credential isolation qualification. Task ABI v2 returns a bounded JSON operational receipt to the authorized caller
when --json is requested. No receipt content is captured in diagnostics.
Independently verify the outputs; receipt data may contain private paths or
object identifiers, so protect it separately from anonymous support archives.

## Swift / swift (0.1.0, four roles)

B-In request: profile, object, etag, bytes, sha256, destination, recipient;
optional rate. R-In replaces recipient with identity (absolute age identity).
B-Out/R-Out: profile, object, archive, identity, bytes, sha256, confirm;
optional rate. Confirmation and independent readback requirements are
unchanged. Single pinned writer lock; no distributed fencing.

## HTTP/HTTPS / http (0.1.0, B-In and R-In)

B-In: profile, bytes, sha256, destination, recipient; optional rate.
R-In replaces recipient with identity. Strict TLS; no redirects, partial
response, generic writes, or plaintext HTTP. Unauthorized B-Out/R-Out fail.

## Italiano

Nessuna compatibilità con i vecchi plugin inutilizzati. Solo moduli nativi
firmati e approvati, nessun fallback statico. Per Swift e HTTP usare gli schemi
sopra, con file JSON e percorsi privati, ruoli espliciti e chiavi age separate.
La distribuzione firmata, il routing cluster, la GUI e il risultato
strutturato restano candidati; non è una release di produzione.

## Explicit FTPS / ftp-ftps and rsync (0.1.0, four roles each)

B-In/R-In follow the HTTP request schema. B-Out/R-Out use profile, archive,
identity, bytes, sha256, confirm and optional rate. FTPS returns the remote_path
assigned by the server, not a guessed object name. rsync requires pinned SSH
keys, private nonswappable RAM staging and a pinned owner-only remote parent.
Operational receipts are private authorized job metadata, never diagnostics.

## Native Ceph RADOS / rados (0.1.0, four roles)

B-In/R-In use the Swift read schema with numeric version in place of etag.
B-Out/R-Out use the Swift write schema. No network pacing is qualified; omit
rate. Requires exact FSID, pool ID, namespace, scoped nonadmin CephX, secure
msgr2 and native system librados. Receipt version must agree with independent
readback. Exclusive create and race checks remain mandatory.

## Azure Blob / azure-blob and Google Cloud Storage / gcs

Four roles per separately signed module. Read schema: profile, object, version
(string ETag/generation), bytes, sha256, destination, recipient or identity,
optional rate. Write schema: profile, object, archive, identity, bytes, sha256,
confirm, optional rate. Profiles must match module ID. Real Azure/GCS cloud
qualification remains outstanding; Azurite is a lab only.

## Removable media / removable

Four Linux mounted-media file roles; read/write schemas like FTPS with required
filename. The original device, mount, UUID, and detached/read-only rejection
remain mandatory. No partitioning or formatting in the module.

## Native ZFS and Btrfs / zfs, btrfs

B-In: profile, bytes, sha256, recipient, destination, optional rate.
B-Out: profile, filename, archive, identity, bytes, sha256, confirm, optional rate.
R-In: profile, filename, identity, bytes, sha256, destination, optional rate.
R-Out: profile, archive, identity, bytes, sha256, ciphertext_bytes,
ciphertext_sha256, confirm. Native full receive only; no forced overwrite.
Each profile must match the signed filesystem provider. Existing lab scope
retained; no automatic snapshot deletion or mount management.

## SQLite / sqlite (0.1.0, B-In and R-Out)

Linux candidate, sqlite3 online backup API, maximum 8 MiB snapshot. B-In
request: profile, recipient, destination (.age). Profile: ram_stage and
source, no destination. R-Out request: profile, archive, identity, bytes,
sha256, confirm (NEW-SQLITE:absolute-database-path). Profile: ram_stage and
destination, no source. Owner-private local database and canonical paths;
ramfs or tmpfs noswap. Online backup and integrity checks in RAM, age and
independent SHA verification, no overwrite. New destination plaintext is
intentional. WAL consistency and negative tests in dedicated live CI; no
production or other-platform claim.

## Redis / redis (0.1.0, B-In/R-Out)

Linux RDB candidate: source profile ram_stage, socket, socket_dev, socket_ino,
password_file, optional username; only owner-private local Unix socket.
B-In request profile, recipient, destination. R-Out profile ram_stage and
destination (.rdb), request profile, archive, identity, bytes, sha256,
confirm NEW-REDIS-RDB:absolute-path. Max 8 MiB. RDB native checker, no live
mutation or overwrite. AOF, Redis cluster and Valkey still unqualified.

## etcd / etcd (0.1.0, B-In/R-Out)

Linux candidate: source profile ram_stage, endpoint (HTTPS IPv4 loopback),
cluster_id (exact u64), ca, cert, key. B-In request profile, recipient,
destination. R-Out profile ram_stage, destination, name, peer_url (HTTPS
loopback), cluster_token; request profile, archive, identity, bytes, sha256,
confirm NEW-ETCD-DIR:absolute-path. Native offline restore into a new
single-member data directory, no overwrite or live-cluster contact. Maximum
8 MiB snapshot. Multi-member, revision bump/Kubernetes and newer version
qualification remain open.

## OpenLDAP / ldap (0.1.0, B-In/R-Out)

Linux offline MDB candidate, fixed standard schemas. Source profile ram_stage,
snapshot (private consistent offline data.mdb), snapshot_bytes, snapshot_sha256,
suffix (dc components); B-In request profile, recipient, destination. R-Out
profile ram_stage, destination, suffix; request profile, archive, identity,
bytes, sha256, confirm NEW-LDAP-MDB:absolute-directory:dc=example,dc=org.
Native slapcat and slapadd, LDIF encrypted with age, no overwrite or live
server access. 8 MiB initial scope. Configuration, ACL, replication, custom
schema and 389 DS remain unqualified. LDIF contains password hashes: never
include LDIF or receipts in support diagnostics.

## Dovecot / Cyrus mail-server (0.1.0, B-In/R-Out)

Independent mail-specific module, shared core SSH/chunk services. B-In:
profile, root, identity, label. R-Out: profile, config (pinned SSH output),
new_filename, root, identity, id, confirm. Native export and import remain
operator-controlled as before; R-Out stages an authenticated new export,
not an automatic mailbox merge. The established native Dovecot/Cyrus CI
is migrated to signed task execution. Prior READY is scoped historical
functional evidence, not certification of the new dynamic route.

## Libvirt / libvirt (0.1.0, B-In/R-Out)

Local Linux qemu:///system candidate. B-In profile source (private directory
containing exactly domain.xml and disk.qcow2), uuid, offline_attested, disk and
xml (objects bytes, sha256). Task profile, root, identity, label.
Only powered-off conventional BIOS x86_64, standalone virtio QCOW2 up to
64 GiB, no external backing, NIC, passthrough or snapshot chain. Verify
native state and inactive XML, read-only qemu-img check, pinned hashes
before publication to the encrypted chunk store. R-Out profile destination,
source_uuid, new_uuid, new_name, disk, xml; task profile, root, identity, id,
confirm NEW-LIBVIRT-PACKAGE:new-uuid:absolute-directory. Create-only verified
new disk and XML package; original domain XML is encrypted and preserved,
never replayed automatically. Native define is an operator step, no automatic
start or overwrite. Genuine QEMU/libvirt lab defines a fresh inactive
domain independently and verifies disk contents, not boot or live recovery.

## Local signed package lifecycle (Linux candidate)

The trusted local administrator approves an exact incoming manifest digest,
signer, version and roles in the separate private policy first. Install:
plugins dynamic-install --module-root PRIVATE_MODULES --policy OWNER_ONLY.json
--source-root PACKAGE_ROOT --host TRUSTED_HOST --module ID --digest SHA256
--confirm-target INSTALL:ID:SHA256. Update adds --previous-digest OLD_SHA256
and uses dynamic-update with UPDATE:ID:OLD_SHA256:SHA256. Drain live jobs
before update. Remove after policy withdrawal or revocation:
dynamic-remove --module-root PRIVATE_MODULES --policy OWNER_ONLY.json
--module ID --digest SHA256 --confirm-target REMOVE:ID:SHA256.
Only private exact package files are removed; backup and credentials are
not touched. Explicit rescan after change; unresolved transaction requires
administrator inspection. No cross-node or GUI package management certified.
