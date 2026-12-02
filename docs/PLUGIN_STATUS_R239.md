# Plugin status snapshot — r238 application source / r239 extended tests

Source: `fbe8c5eac0080649a90938586b50dfbdeaa5f4a9`. Read directly from the native Rust catalog. Four role columns are independent; READY is restricted to the documented scope. No generic dispatcher expansion, no status promotion from a running test. Current installable candidate: [r236 RC bundle](https://github.com/desalvo/multi-backup/actions/runs/46948715725/artifacts/15642689538), source f2e160710b6453190e19ed97a5cffabef9b7346b, 36 original jobs and 18 mandatory families passed, recovery workflow success.

{"ready":16,"preview":12,"planned":8,"unsupported":0} (36 catalog IDs; not overall completion).
  
| ID | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| github | Preview | — | — | Preview |
| dropbox | Preview | Preview | Preview | Preview |
| icloud | Preview | Preview | Preview | Preview |
| google-drive | Planned | Planned | Planned | Planned |
| onedrive | Planned | Planned | Planned | Planned |
| posix | READY | READY | READY | READY |
| s3 | READY | Preview | Preview | Planned |
| webdav | READY | READY | READY | Planned |
| nfs | READY | READY | READY | READY |
| smb | READY | READY | READY | READY |
| cephfs | READY | Preview | Preview | READY |
| glusterfs | READY | READY | READY | READY |
| lustre | READY | READY | READY | READY |
| gpfs | Preview | Preview | Preview | Preview |
| hdfs | Planned | Planned | Planned | Planned |
| afs | Preview | Preview | Preview | Preview |
| alfresco | Planned | Planned | Planned | Planned |
| owncloud | Planned | Planned | Planned | Planned |
| nextcloud | Planned | Planned | Planned | Planned |
| rbd | READY | — | — | READY |
| iscsi | READY | Planned | Planned | READY |
| fc | Planned | Planned | Planned | Planned |
| nvmeof | Planned | Planned | Planned | Planned |
| proxmox | Preview | Planned | Planned | Planned |
| pbs | Preview | Planned | Planned | Planned |
| kubernetes | Preview | — | — | Planned |
| vmware | Preview | — | — | Preview |
| ovirt | Preview | — | — | Preview |
| mysql | READY | — | — | READY |
| postgresql | READY | — | — | READY |
| oracle | READY | — | — | READY |
| ssh | READY | Planned | Planned | Planned |
| sshfs | READY | READY | READY | READY |
| mail-server | Preview | — | — | Planned |
| tape-library | — | Preview | Preview | — |
| anti-ransomware-vault | — | READY | READY | — |

Separate verified evidence: real virtual LTFS and mhVTL both passed on r236 and r238; native Dovecot dsync and isolated Cyrus new-instance restore passed in r236 OpenSSH job 143669906404. Catalog tape and mail remain Preview pending a bounded role promotion. GPFS NFS/SMB compatibility passed, not IBM CES. The actual OKD virtual cluster is being qualified separately. VMware, oVirt, Patroni, Galera and iCloud are requalified through existing executable labs in this branch; no vendor-wide or real-account certification inferred. Physical hardware remains optional for both RC and production. This branch is CI-only and does not replace the RC candidate or restart its integrated gate.
