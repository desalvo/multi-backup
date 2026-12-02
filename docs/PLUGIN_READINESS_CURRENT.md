# Current plugin readiness — r241

19 bounded READY, 13 Preview, 4 Planned. Actual same-source acceptance pending. Exact-source compiled matrix is generated and attached by scoped readiness workflow on every run. READY never means every role or vendor feature.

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
| hdfs | planned | planned | planned | planned |
| afs | preview | preview | preview | preview |
| alfresco | planned | planned | planned | planned |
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

New cloud-file-import, cloud-file-upload and cloud-file-recover commands use independently verified SHA256, private rclone configuration, age identity/recipient, optional rate-bps, max-bytes. No native remote plaintext restore, provider atomic write or account/API certification. Lab uses real rclone TLS WebDAV protocol for ownCloud/Nextcloud and synthetic Google/Microsoft transport.
