# Current plugin readiness — qualified r242 / development r244

19 bounded READY, 15 Preview, 2 Planned. Same-source r242 integrated acceptance PASS: [46957987679](https://github.com/desalvo/multi-backup/actions/runs/46957987679), source `8d3f26b0b78a44603b2e709f7765aceaa3804c49`. [Installable RC bundle](https://github.com/desalvo/multi-backup/actions/runs/46957987679/artifacts/15649557453) and [compiled role matrix](https://github.com/desalvo/multi-backup/actions/runs/46957987679/artifacts/15648276914) available. Subsequent CI change requires HDFS Kerberos acceptance in the integrated provider gate; new-source qualification pending. No new integrated READY certification. The development catalog now contains 20 bounded READY candidates after PR #64; see the candidate evidence below. The table remains the last qualified baseline. Exact-source compiled matrix is generated and attached by scoped readiness workflow on every run and included in the qualified RC bundle. READY never means every role or vendor feature.

| Plugin | Default access | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|---|
| github | personal | preview | unsupported | unsupported | preview |
| dropbox | personal | preview | preview | preview | preview |
| icloud | personal | preview | preview | preview | preview |
| google-drive | personal | preview | preview | preview | planned |
| onedrive | personal | preview | preview | preview | planned |
| posix | hybrid | ready | ready | ready | ready |
| s3 | personal | ready | preview | preview | planned |
| webdav | personal | ready | ready | ready | planned |
| nfs | hybrid | ready | ready | ready | ready |
| smb | hybrid | ready | ready | ready | ready |
| cephfs | hybrid | ready | preview | preview | ready |
| glusterfs | hybrid | ready | ready | ready | ready |
| lustre | hybrid | ready | ready | ready | ready |
| gpfs | hybrid | preview | preview | preview | preview |
| hdfs | hybrid | preview | preview | preview | planned |
| afs | hybrid | preview | preview | preview | preview |
| alfresco | personal | preview | preview | preview | planned |
| owncloud | personal | preview | preview | preview | planned |
| nextcloud | personal | preview | preview | preview | planned |
| rbd | administrative (delegatable) | ready | unsupported | unsupported | ready |
| iscsi | administrative (delegatable) | ready | planned | planned | ready |
| fc | administrative (delegatable) | planned | planned | planned | planned |
| nvmeof | administrative (delegatable) | planned | planned | planned | planned |
| proxmox | administrative (delegatable) | preview | planned | planned | planned |
| pbs | administrative (delegatable) | preview | planned | planned | planned |
| kubernetes | hybrid | preview | unsupported | unsupported | planned |
| vmware | administrative (delegatable) | ready | unsupported | unsupported | ready |
| ovirt | administrative (delegatable) | preview | unsupported | unsupported | preview |
| mysql | hybrid | ready | unsupported | unsupported | ready |
| postgresql | hybrid | ready | unsupported | unsupported | ready |
| oracle | hybrid | ready | unsupported | unsupported | ready |
| ssh | hybrid | ready | planned | planned | planned |
| sshfs | hybrid | ready | ready | ready | ready |
| mail-server | hybrid | ready | unsupported | unsupported | planned |
| tape-library | administrative (delegatable) | unsupported | ready | ready | unsupported |
| anti-ransomware-vault | administrative (delegatable) | unsupported | ready | ready | unsupported |

New cloud-file-import, cloud-file-upload and cloud-file-recover commands use independently verified SHA256, private rclone configuration, age identity/recipient, optional rate-bps, max-bytes. No native remote plaintext restore, provider atomic write or account/API certification. HDFS requires Kerberos hdfs service principal and data_transfer_protection=privacy, no simple auth. Alfresco uses authorized HTTPS WebDAV (vendor=other); no native CMIS/REST metadata. HDFS real fixture is now required in the integrated provider gate; protocol WebDAV lab mandatory. No HDFS promotion until this exact-source gate passes and the bounded role audit is updated. FC/NVMe-oF remain Planned; no generic raw device write enabled.

## r243 development evidence

10 personal, 16 hybrid, 10 administrative default access classes. Backup/restore roles and technical readiness remain independent. Core resource/archival authorization rules and authenticated catalogue are implemented, but personal/delegated server execution, durable credentials and grants remain unqualified and disabled. HDFS dedicated real Kerberos lab passed [46966029914](https://github.com/desalvo/multi-backup/actions/runs/46966029914); B-In/B-Out/R-In promotion awaits the new integrated gate. R-Out stays Planned. Merge review [PR #57](https://github.com/desalvo/multi-backup/pull/57) is draft; branch diverges from main.

## r244 candidate — scoped HDFS gate passed

PR #64 merged at `c78a68e087b442fc911e5691818e2dd9d093f3d5` after [46997259373](https://github.com/desalvo/multi-backup/actions/runs/46997259373) completed all five jobs successfully. HDFS B-In/B-Out/R-In are READY in the development catalog, scoped to independently SHA256-pinned single-file Kerberos privacy transfers, unique age ciphertext upload and authenticated recovery. R-Out remains Planned; no native snapshot, ACL/xattr or remote plaintext restore. Candidate counts: 20 bounded READY, 14 Preview, 2 Planned (55.6% bounded READY). Certified baseline counts above remain 19/15/2 until complete same-source RC qualification. NVMe/TCP read-only/offline-image code and real lab passed independently but catalog role remains Planned until explicit role classification. FC, broader Preview scopes and personal/delegated job execution remain unqualified. PR #66 adds independently provisioned gateway/recovery credential tests and a protected projection reader; full platform and security qualification still required.
