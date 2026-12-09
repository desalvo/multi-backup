# OpenAFS signed field acceptance — r514

The historical static producer and restore tests are not current signed evidence. The owner-only `afs-real-cell.yml` workflow executes the reviewed SHA on a dedicated disposable OpenAFS VM; do not dispatch without the existing explicit approval and VM marker. The old pinned PR workflow remains historical and must not be interpreted as evidence for newer commits.

## Operator provision (separate from CI code)

On the disposable example.com cell, provision a dedicated non-root Unix/PAG identity and Kerberos principal. Give this identity only the required volume-dump administration authority on the lab fileserver, and exactly read/list (`rl`) rights on the isolated source mount. Do not use the unrestricted admin principal as a substitute. Attest an independently protected transport and snapshot consistency; fcrypt alone is not adequate modern transport. Enable client crypt protection and prepare the mount and keytab out of band. Do not copy production keys to the lab.

Create an owner-private directory and file `$HOME/.config/multi-backup/afs-field-fixture.json` (0600), or set MB_AFS_FIELD_FIXTURE to its canonical path. The file names an owner-private `mount_profile` in the AFS plugin's backup-read schema (cell, volume, numeric volume_id, mount, afs_id, worker_uid, identity_isolated_attested, protected_transport_attested, snapshot_attested). Provide a separate private keytab, archive recovery identity, exact source file and independent archive fixture. Measure the original bytes/digests before placing the fixtures on AFS; obtain genuine vnode and unique from fs getfid. The archive is a historical tar.gz.age encrypted for the supplied archive_identity, with a known restored member and independent member SHA256.

Example shape (placeholders, not valid credentials or pins):

```json
{
  "cell": "example.com",
  "disposable_lab": true,
  "identity_isolated_attested": true,
  "protected_transport_attested": true,
  "snapshot_attested": true,
  "principal": "mb-dump@EXAMPLE.COM",
  "keytab": "/absolute/private/lab.keytab",
  "mount_profile": "/absolute/private/afs-read-profile.json",
  "archive_identity": "/absolute/private/recovery.agekey",
  "source_file": {
    "filename": "source.bin", "vnode": 0, "unique": 0,
    "bytes": 0, "sha256": "INDEPENDENT_SHA256"
  },
  "archive": {
    "filename": "fixture.tar.gz.age", "vnode": 0, "unique": 0,
    "bytes": 0, "sha256": "INDEPENDENT_CIPHERTEXT_SHA256",
    "member": "fixture/content.bin", "member_sha256": "INDEPENDENT_MEMBER_SHA256"
  }
}
```

All numeric pins must be nonzero and the SHA256 values real. Missing fixture blocks certification; it is not a skip-success. The script runs inside a new PAG, acquires the pre-provisioned principal, signs/installs the exact compiled module using an ephemeral lab signer, verifies a real full dump in the encrypted chunk store, verifies an exact-file B-In and authentic historical R-In, tests wrong pins and duplicate recovery, and denies B-Out/R-Out. It never grants rights or creates remote volumes.

## Remaining field gates

Live incremental delta, SSH and agent transfer, independent content comparison of the new-volume restore, two-client write exclusivity, iCloud safe writes and production qualification remain separate. The local R-Out candidate is intentionally blocked by catalog policy. Do not relax that policy to obtain green CI.

## Italiano

Il laboratorio deve essere predisposto dal proprietario con identità non-root dedicata, PAG separato, token esatto, ACL r/l e autorità di dump limitata, mount e fixture misurate indipendentemente. Il file di provisioning mancante fa fallire la certificazione. La CI firmata di sola lettura non certifica incrementali reali, agenti/SSH, scritture né ripristino di volumi. La vecchia procedura statica resta consultabile nella storia Git e non è un fallback.
