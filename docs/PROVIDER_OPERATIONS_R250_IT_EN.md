# r250 provider operations (IT/EN)

## iSCSI
B-Out/R-In: use a pre-mounted dedicated ext4/XFS filesystem on an authorized iSCSI LUN. Pin the exact kernel /dev/disk/by-path/ip-...-iscsi-IQN-lun-N path, IQN, LUN number, serial/WWID and size. The owner-only JSON contains mountpoint and device.kind=iscsi, with device.device containing device, target_iqn, lun, expected_serial, bytes. No partition, duplicate SCSI path or block holder is accepted. The adapter checks the mount identity throughout, creates only new age ciphertext, reads it back and writes the completion checksum last. Set --max-transfer-bps; use iscsi-output-backup/restore, with the same options as fc-output-backup/restore. Do not mount local ext4/XFS simultaneously from multiple initiators. Raw restore to a newly provisioned local TGT LUN uses the existing separate iscsi-restore-new-tgt workflow.

B-Out/R-In: montare un filesystem ext4/XFS dedicato su LUN iSCSI autorizzata. Fissare path by-path, IQN, LUN, seriale/WWID e dimensione nel profilo JSON privato. Verifiche dell'identità del mount durante il trasferimento, archivio age nuovo, rilettura e checksum finale. Nessuna formattazione automatica; mai montare simultaneamente ext4/XFS da più initiator. Limite --max-transfer-bps. Il restore raw TGT è distinto.

## Dropbox revision recovery / recupero revisione
Save the exact upload receipt privately. Extract only its id, rev, bytes, sha256 and content_hash fields into an owner-only (0600) JSON file. Use the already-authorized personal Dropbox credential and the age identity:

```sh
umask 077
jq '{id,rev,bytes,sha256,content_hash}' upload-receipt.json > pinned.json
multi-backup-native plugins dropbox-restore-pinned --receipt pinned.json \
  --identity AGE_KEY --destination /authorized/new-directory \
  --max-transfer-bps 10485760 --json
```

The adapter requests the pinned revision and verifies identity, exact length, SHA256, Dropbox block hash and age before extracting to a new directory. No fallback to latest, no remote write. Unavailable or expired revisions fail closed. Local ciphertext stream acceptance is not evidence of live Dropbox OAuth or retention behavior.

Salvare privatamente la ricevuta, selezionare i cinque campi e usare la stessa identità autorizzata. Il ripristino non accetta una revisione più recente né sovrascrive destinazioni. Nessun token nei parametri. Il laboratorio locale non qualifica un account Dropbox reale.

## Scope of qualification
CephFS mounted archives passed genuine Rook 3 MON/3 OSD FUSE lab 47021310308 (separate ACL/xattr/PAX test does not qualify generic metadata). S3 pinned version B-In and Object Lock COMPLIANCE archive B-Out/R-In passed actual MinIO and Ceph RGW in the same run; ordinary unlocked buckets and plaintext restore are excluded. OpenAFS genuine KDC/VLDB/volserver FULL+incremental/new volume passed 43747477666; native adapter and real field fixture exactly match the historical blobs. AFS mounted archive roles remain Preview. PVE/PBS direct restore code exists but live VM/CT guest certification is pending.
