# Plugin access matrix — r243

All 36 compiled provider IDs. Personal classification is eligibility, not permission to execute yet; an administrative profile never grants access to another person's personal credentials. The delegated POSIX output API is the only implemented administrative storage grant backend at this revision. Personal credential vault enroll/list/revoke implemented for GitHub, Dropbox, Google Drive, OneDrive; no use or scheduler enabled. Box is an auxiliary cloud-browser provider, not a catalog entry.

| Plugin | Personal | Admin | B-In | B-Out | R-In | R-Out | Delegated output |
|---|---|---|---|---|---|---|---|
| github | yes | yes | preview | unsupported | unsupported | preview | not_implemented |
| dropbox | yes | yes | preview | preview | preview | preview | not_implemented |
| icloud | yes | no | preview | preview | preview | preview | not_implemented |
| google-drive | yes | yes | preview | preview | preview | planned | not_implemented |
| onedrive | yes | yes | preview | preview | preview | planned | not_implemented |
| posix | restricted | yes | ready | ready | ready | ready | implemented_pg_quota_stream_pending |
| s3 | yes | yes | ready | preview | preview | planned | not_implemented |
| webdav | yes | yes | ready | ready | ready | planned | not_implemented |
| nfs | restricted | yes | ready | ready | ready | ready | not_implemented |
| smb | restricted | yes | ready | ready | ready | ready | not_implemented |
| cephfs | restricted | yes | ready | preview | preview | ready | not_implemented |
| glusterfs | restricted | yes | ready | ready | ready | ready | not_implemented |
| lustre | restricted | yes | ready | ready | ready | ready | not_implemented |
| gpfs | restricted | yes | preview | preview | preview | preview | not_implemented |
| hdfs | restricted | yes | preview | preview | preview | planned | not_implemented |
| afs | restricted | yes | preview | preview | preview | preview | not_implemented |
| alfresco | yes | yes | preview | preview | preview | planned | not_implemented |
| owncloud | yes | yes | preview | preview | preview | planned | not_implemented |
| nextcloud | yes | yes | preview | preview | preview | planned | not_implemented |
| rbd | no | yes | ready | unsupported | unsupported | ready | not_implemented |
| iscsi | no | yes | ready | planned | planned | ready | not_implemented |
| fc | no | yes | planned | planned | planned | planned | not_implemented |
| nvmeof | no | yes | planned | planned | planned | planned | not_implemented |
| proxmox | no | yes | preview | planned | planned | planned | not_implemented |
| pbs | no | yes | preview | planned | planned | planned | not_implemented |
| kubernetes | restricted | yes | preview | unsupported | unsupported | planned | not_implemented |
| vmware | no | yes | ready | unsupported | unsupported | ready | not_implemented |
| ovirt | no | yes | preview | unsupported | unsupported | preview | not_implemented |
| mysql | restricted | yes | ready | unsupported | unsupported | ready | not_implemented |
| postgresql | restricted | yes | ready | unsupported | unsupported | ready | not_implemented |
| oracle | restricted | yes | ready | unsupported | unsupported | ready | not_implemented |
| ssh | yes | yes | ready | planned | planned | planned | not_implemented |
| sshfs | yes | yes | ready | ready | ready | ready | not_implemented |
| mail-server | yes | yes | ready | unsupported | unsupported | planned | not_implemented |
| tape-library | no | yes | unsupported | ready | ready | unsupported | not_implemented |
| anti-ransomware-vault | no | yes | unsupported | ready | ready | unsupported | not_implemented |

Runtime classification and current readiness are available via authenticated GET /api/plugins/access. The separately generated compiled matrix in the RC is authoritative for readiness.
