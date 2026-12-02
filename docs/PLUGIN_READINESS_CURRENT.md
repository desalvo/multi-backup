# Current plugin readiness — r242

19 bounded READY, 15 Preview, 2 Planned. Same-source r242 integrated acceptance PASS: [46957987679](https://github.com/desalvo/multi-backup/actions/runs/46957987679), source `8d3f26b0b78a44603b2e709f7765aceaa3804c49`. [Installable RC bundle](https://github.com/desalvo/multi-backup/actions/runs/46957987679/artifacts/15649557453) and [compiled role matrix](https://github.com/desalvo/multi-backup/actions/runs/46957987679/artifacts/15648276914) available. Subsequent CI change requires HDFS Kerberos acceptance in the integrated provider gate; new-source qualification pending. No new READY declaration. Exact-source compiled matrix is generated and attached by scoped readiness workflow on every run and included in the qualified RC bundle. READY never means every role or vendor feature.

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| github | preview | unsupported | unsupported | preview |
| dropbox | preview | preview | preview | preview |
| icloud | preview | preview | preview | preview |
| google-drive | preview | preview | preview | planned |
| onedrive | preview | preview | preview | planned |
| posix | ready | ready | ready | ready |
| s3 | ready | preview | preview | planned |
| webdav | ready | ready | ready | planned |
| nfs | ready | ready | ready | ready |
| smb | ready | ready | ready | ready |
| cephfs | ready | preview | preview | ready |
| glusterfs | ready | ready | ready | ready |
| lustre | ready | ready | ready | ready |
| gpfs | preview | preview | preview | preview |
| hdfs | preview | preview | preview | planned |
| afs | preview | preview | preview | preview |
| alfresco | preview | preview | preview | planned |
| owncloud | preview | preview | preview | planned |
| nextcloud | preview | preview | preview | planned |
| rbd | ready | unsupported | unsupported | ready |
| iscsi | ready | planned | planned | ready |
| fc | planned | planned | planned | planned |
| nvmeof | planned | planned | planned | planned |
| proxmox | preview | planned | planned | planned |
| pbs | preview | planned | planned | planned |
| kubernetes | preview | unsupported | unsupported | planned |
| vmware | ready | unsupported | unsupported | ready |
| ovirt | preview | unsupported | unsupported | preview |
| mysql | ready | unsupported | unsupported | ready |
| postgresql | ready | unsupported | unsupported | ready |
| oracle | ready | unsupported | unsupported | ready |
| ssh | ready | planned | planned | planned |
| sshfs | ready | ready | ready | ready |
| mail-server | ready | unsupported | unsupported | planned |
| tape-library | unsupported | ready | ready | unsupported |
| anti-ransomware-vault | unsupported | ready | ready | unsupported |

New cloud-file-import, cloud-file-upload and cloud-file-recover commands use independently verified SHA256, private rclone configuration, age identity/recipient, optional rate-bps, max-bytes. No native remote plaintext restore, provider atomic write or account/API certification. HDFS requires Kerberos hdfs service principal and data_transfer_protection=privacy, no simple auth. Alfresco uses authorized HTTPS WebDAV (vendor=other); no native CMIS/REST metadata. HDFS real fixture is now required in the integrated provider gate; protocol WebDAV lab mandatory. No HDFS promotion until this exact-source gate passes and the bounded role audit is updated. FC/NVMe-oF remain Planned; no generic raw device write enabled.
