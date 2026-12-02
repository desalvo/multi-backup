# r223 — Local storage disaster recovery / ripristino storage locale

A VM/CT is replaceable; the authenticated native chunk store ID is derived from its existing randomly generated encrypted store key with domain-separated HMAC. It is not the path, the filesystem UUID, the VM ID or the public age recipient. Existing stores require no reformat or metadata migration. Copies of the same store have the same ID: two visible paths are ambiguous and fail closed.

## Before failure
Create and securely preserve an off-host registry and the original age identity:
```bash
multi-backup-native recovery create-registry --root /srv/backup --identity /private/age.txt --registry /private/registry.json
multi-backup-native recovery identify --root /srv/backup --identity /private/age.txt
```
The registry is owner-only JSON (0600). Keep the original credentials, control-plane PostgreSQL backups, job configuration and gateway configuration independently; registry alone is not a backup of these. New LXC setup generates it automatically. For a secondary store with the same original age identity, add an entity with kind store and its identify result. For a local POSIX directory you control, run recovery mark-directory as the service user to create a private .multi-backup-local-id file; record the returned ID, kind directory and previous_path. Do not mark untrusted or immutable read-only volumes; keep external providers separate. Add explicit search_roots that will exist on replacement host. Default Linux roots /mnt, /media and /srv are searched to depth three, with a 4096-directory cap. No symlink traversal, mount or disk probing, no scan of /. Mount the intended filesystems first. Keep the registry editable only by the service account and administrator. Directory marker is a locator, not cryptographic proof of directory contents. Validate permissions, ACLs and contents independently.

Example schema:
```json
{"schema":1,"entities":[{"id":"<64 lowercase hex characters from identify>","kind":"store","previous_path":"/srv/backup","primary":true}],"search_roots":["/mnt","/srv","/new/path"]}
```

## Replacement VM/CT
Fence/shut down the original server first and ensure exclusive attachment. Reattach disks/filesystems using the hypervisor or operating system, even at different paths. Preserve permissions, including numeric UID mapping inside unprivileged CTs. Copy registry and original identity securely to the new host. Run `multi-backup-native recovery discover --registry /private/registry.json --identity /private/age.txt` as the service account. It reports matched/moved/missing/ambiguous and scan errors, and returns nonzero if not complete. Explicitly narrow search roots or resolve duplicates; never automatically choose a replica or initialize a missing disk. Run `recovery resolve-root` with the same flags for the unique primary path.

Set MULTI_BACKUP_LOCAL_RECOVERY_REGISTRY to the protected registry file, and MULTI_BACKUP_AGE_IDENTITY_FILE to the original identity. At server startup the registry resolves the primary root before any cluster registration. The startup journal contains the reconciliation report. /readyz, backup listing and export recheck the selected store identity. If the mount moves again, restart and reconcile. An immutable vault path can be remapped only when explicitly registered as a marked directory. Configure systemd ReadWritePaths for exact reattached paths and maintain persistent mount ordering; do not relax sandbox globally. LXC wizard new/recover accepts the old key and registry, checks fencing confirmation, and adds exact recovered store path to its sandbox. No automatic init on recover.

The distributed executor currently persists absolute job paths: it is blocked when registry is enabled until job remapping and storage ownership transfer are explicitly reconciled. Restore PostgreSQL/control-plane settings separately. Do not assume automatic HA takeover or split-brain fencing. Generic block devices, iSCSI LUNs, RBD images, tape cartridges, DB instances and other local provider entities need their own identity adapter and acceptance tests; external storage remains host-independent, subject to valid credentials, original encryption keys and correct provider identity. Actual Proxmox VM/CT reattachment qualification pending.

## Italiano
Lo storage resta riutilizzabile anche se il mount cambia path. L'identificativo dello store è stabile e verificato con la chiave age originale; il registry registra anche directory marcate esplicitamente. Il server riconcilia gli elementi prima di partire, registra gli errori nel journal e non inizializza automaticamente un disco assente o diverso. Un duplicato viene bloccato. Conservare separatamente chiave age, registry, configurazioni e backup PostgreSQL. Il trasferimento dei job cluster, il fencing e gli adapter delle entità non POSIX non sono ancora automatici.

The startup scanner also reads Linux mountinfo to locate actual local ext4/XFS/Btrfs/ZFS and other allowlisted local mounts outside the standard roots. It excludes pseudo/network mounts and system mountpoints. Both identity and entity kind must match; generic markers cannot impersonate authenticated store IDs. Discovery remains bounded and read-only; a mount containing too many directories may require narrowing configured roots or removing unrelated mounts from the service namespace. LXC archive CI moves the actual store, verifies the same ID and encrypted backup roundtrip, checks duplicate and wrong-key denial, and restores the original path before other tests.
