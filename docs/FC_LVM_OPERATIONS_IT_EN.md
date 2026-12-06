# FC and LVM — operations / operazioni (preview)

This document contains public operator procedures only. No site names, credentials, actual WWPNs, production volume identifiers or private architecture details. Linux executes the storage operation; remote clients must not assume direct SAN access. All backup data remains encrypted with age.

## Modelli di configurazione / configuration models

| Profile | B-In | B-Out / R-In | R-Out |
|---|---|---|---|
| FC direct single path | RO quiesced whole LUN | Dedicated ext4/XFS mounted filesystem | Offline image or explicitly provisioned fully blank LUN preview |
| FC + LVM local | RO LV snapshot, pinned VG/LV and all FC leaves | Dedicated LV mount | New local LV with explicit confirmation and matching FC leaves |
| LVM local / cluster-local | RO LV snapshot | Dedicated ext4/XFS LV mount | New local LV |
| Shared-exclusive / HA-exclusive | RO snapshot, verified exclusive DLM or sanlock LV lock | Exclusively activated LV ext4/XFS | Offline image only |
| Cluster-shared | Exclusive immutable snapshot activation | Shared GFS2 lock_dlm, DLM VG, quorum and configured STONITH | Offline image only |

These are dedicated CLI preview paths, not generic server-dispatch readiness. For a shared VG the operator must already arrange reliable quorum, fencing, snapshot consistency, and resource admission. Checking lock state and STONITH configuration is not proof of actual fencing. Never simultaneously mount ext4/XFS on several hosts. Multipath, OCFS2, legacy clvmd, automatic cluster provisioning, clustered raw write and raw FC target provisioning are not qualified.

```mermaid
flowchart LR
  A[Direct FC LUN] --> B[RO immutable snapshot]
  C[Local or FC-backed PVs] --> D[VG / LV]
  D --> B
  B --> E[Pin identity and digest]
  E --> F[Encrypted age chunk store]
  F --> G[New offline image]
  F --> H[Explicit new local LV]
  D --> I[Verified mount]
  A --> I
  I --> J[New ciphertext archive]
  J --> K[Readback and final SHA marker]
  K --> L[New local restore directory]
```

## Input configuration example / esempio sorgente LVM

Use a private owner-only JSON file. The identifiers below are fictitious placeholders; replace them with independently checked actual values. Prepare and quiesce the origin outside Multi Backup, then create and activate a read-only snapshot according to local LVM/cluster policy. Do not select an active writable origin.

```json
{
  "volume": {
    "vg": "example_vg",
    "lv": "example_snapshot",
    "vg_uuid": "abcdef-abcd-abcd-abcd-abcd-abcd-abcdef",
    "lv_uuid": "123456-1234-1234-1234-1234-1234-123456",
    "bytes": 33554432,
    "mode": "local"
  },
  "sha256": "<independently calculated lowercase SHA-256>"
}
```

Modes: local, cluster-local, shared-exclusive, ha-exclusive, cluster-shared. For FC-backed LVM add an array `fc_backing` inside volume containing every direct FC block leaf, each with device, initiator_wwpn, target_wwpn, lun, expected_wwid and bytes. Use `fc-lvm-snapshot-backup` to require this binding. Partitions, aliases and multipath are currently rejected by this narrow FC profile.

```sh
multi-backup-native plugins lvm-snapshot-backup \
  --snapshot-json OWNER_ONLY.json --root STORE --identity AGE_KEY \
  --label backup --max-transfer-bps 10485760 --json
multi-backup-native plugins lvm-restore-image \
  --root STORE --identity AGE_KEY --id BACKUP_ID --destination NEW_DIR --json
```

## Output configuration / destinazione

For a local LV, use the same pinned volume fields without a snapshot digest, selecting the existing data LV rather than the origin snapshot. For direct FC, use device.kind=fc and device.device as the pinned FcDevice object; for FC-backed LVM use device.kind=fc-lvm and device.volume with a nonempty fc_backing list. Example:

```json
{
  "mountpoint": "/backup/example",
  "device": {
    "kind": "lvm",
    "volume": {
      "vg": "example_vg",
      "lv": "example_archive",
      "vg_uuid": "abcdef-abcd-abcd-abcd-abcd-abcd-abcdef",
      "lv_uuid": "123456-1234-1234-1234-1234-1234-123457",
      "bytes": 100663296,
      "mode": "local"
    }
  }
}
```

The exact root mount must already exist. The adapter opens and pins its directory descriptor, checks the block identity and mount ID repeatedly, encrypts in private local ciphertext staging, copies only new archive files, independently downloads and decrypt-verifies before publishing the checksum marker last. A detached mount cannot redirect writes to an underlying host directory. Failed incomplete objects are not overwritten or automatically deleted.

Install the exact signed provider package under an administrator-approved policy. Use private 0600 request JSON files. The archive data paths no longer execute in the static core. For example, the LVM B-Out request is:

```json
{
  "profile": "/private/lvm-profile.json",
  "source": "/private/source",
  "identity": "/private/age-key",
  "recipient": "AGE_RECIPIENT",
  "filename": "job.tar.gz.age",
  "confirm": "NEW-BLOCK-ARCHIVE:lvm:/backup/example/job.tar.gz.age",
  "max_transfer_bps": 10485760
}
```

R-In request:

```json
{
  "profile": "/private/lvm-profile.json",
  "identity": "/private/age-key",
  "filename": "job.tar.gz.age",
  "destination": "/private/new-recovery",
  "confirm": "NEW-BLOCK-RECOVERY:lvm:/private/new-recovery"
}
```

```sh
multi-backup-native plugins dynamic-execute --module-root "$MODULE_ROOT" \
  --policy "$POLICY" --host "$PLUGIN_HOST" --module lvm --role b-out \
  --request /private/b-out.json --timeout-seconds 120 --json
multi-backup-native plugins dynamic-execute --module-root "$MODULE_ROOT" \
  --policy "$POLICY" --host "$PLUGIN_HOST" --module lvm --role r-in \
  --request /private/r-in.json --timeout-seconds 120 --json
```

For FC use module fc and corresponding confirmation strings, with the appropriate FC or FC-backed LVM profile. The same key is required; archive staging remains encrypted. Restore plaintext only to an authorized new directory. A transfer cap limits actual copy/readback, not kernel writeback or every metadata operation. FC physical fabric acceptance remains pending. / Usare il modulo firmato e i JSON privati; i comandi statici di archivio sono ritirati. Le operazioni raw dirette restano separate.

## Cluster-shared / clustered storage

```mermaid
flowchart TD
  A[Corosync quorum and actual fencing] --> B[DLM lockspace]
  B --> C[Shared VG and LV lock]
  C --> D[GFS2 lock_dlm mount]
  D --> E[Node A unique ciphertext archive]
  D --> F[Node B unique ciphertext archive]
  E --> G[Readback and marker]
  F --> G
  C --> H[Exclusive RO snapshot on one node]
  H --> I[Encrypted B-In]
```

Shared activation is allowed only for GFS2 with explicit lock_dlm evidence in the kernel mount record, DLM shared VG, current Corosync quorum and configured STONITH. Local filesystems and lock_nolock are denied. This is a conservative preview and has not yet passed a real multi-node cluster/failover lab. If lock evidence is missing or changes during I/O, the operation fails closed; the external cluster still controls actual fencing.

## Direct local LV recovery / ripristino raw locale

An explicit new LV can be created only in a pinned local VG (local or cluster-local), with a new name starting mbrestore_, exact extent alignment and confirmation NEW-LV:VG_UUID/NEW_LV. The target JSON contains vg, vg_uuid, lv, mode and optionally fc_backing. The command creates a new LV with a unique recovery tag, verifies its UUID and block descriptor, holds exclusive access and the encrypted store GC lock, streams authenticated chunks and compares independent readback. It never writes an existing LV, does not auto-format, does not delete a failed target. Review any partial target before manual cleanup.

```sh
multi-backup-native plugins lvm-restore-new-lv --config OWNER_ONLY.json \
  --root STORE --identity AGE_KEY --id BACKUP_ID \
  --confirm-target NEW-LV:VG_UUID/NEW_LV --max-transfer-bps 10485760 --json
```

fc-lvm-restore-new-lv requires explicitly pinned FC backing devices. Raw FC direct recovery accepts an already provisioned, separately isolated, fully zero-filled LUN, after explicit confirmation BLANK-FC:WWPN:LUN:WWID:BYTES. The adapter holds an exclusive kernel descriptor, scans every byte before any write, writes authenticated chunks and compares independent readback. Array provisioning/zoning and true remote fencing remain separate. NVMe/TCP uses the same bounded blank-device recovery contract and an exact mounted ext4/XFS archive destination. Its real three-namespace kernel lab passed (47031501021), including nonblank denial and unmounted fallback denial. These operations remain Preview until the exact-source gate succeeds.

## Validation boundary

The prior FC synthetic topology and genuine age restore, and genuine Linux NVMe/TCP lab passed. Local LVM2 live CI uses a disposable loop-backed VG, real classic snapshot, ext4 and age, with wrong digest/mode/key/confirmation and missing mount denial, plus newly created LV block readback. The first live LVM run failed when classic COW segment allocation was reported as linear; the classifier now uses LV type and origin. CI 47022831786 passed the local real snapshot, archive destination and direct new LV recovery. This qualifies the bounded local path, not clustered failover. Final exact-source combined CI remains required. Physical equipment tests are optional, but synthetic parser checks do not certify a real clustered filesystem or fabric.
