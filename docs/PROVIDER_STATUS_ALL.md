# Multi Backup r381 — complete status matrix

37 legacy runtime providers + 53 approved expansion providers. R=READY (bounded compiled scope), R*=READY (signed Linux x86_64 local admin task only), PV=Preview, L=lab_verified (not READY), C=candidate, PL=Planned, —=not applicable. The expansion matrix is not a signed runtime catalog. The exact compiled catalog will be validated by the source-bound CI export.

## Legacy compiled catalog (94 R, 34 PV, 20 unsupported)

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| github | R | — | — | PV |
| dropbox | PV | PV | PV | PV |
| icloud | PV | PV | PV | PV |
| google-drive | PV | PV | PV | PV |
| onedrive | PV | PV | PV | PV |
| posix | R | R | R | R |
| s3 | R | R | R | R |
| webdav | R | R | R | R |
| nfs | R | R | R | R |
| smb | R | R | R | R |
| cephfs | R | R | R | R |
| glusterfs | R | R | R | R |
| lustre | R | R | R | R |
| gpfs | PV | PV | PV | PV |
| hdfs | R | R | R | R |
| afs | R | PV | PV | R |
| alfresco | R | R | R | R |
| owncloud | R | R | R | R |
| nextcloud | R | R | R | R |
| rbd | R | R | R | R |
| iscsi | R | R | R | R |
| fc | PV | PV | PV | PV |
| lvm | R | R | R | R |
| nvmeof | R | R | R | R |
| proxmox | PV | PV | PV | PV |
| pbs | R | R | R | PV |
| kubernetes | R | — | — | R |
| vmware | R | — | — | R |
| ovirt | PV | — | — | PV |
| mysql | R | — | — | R |
| postgresql | R | — | — | R |
| oracle | R | — | — | R |
| ssh | R | R | R | R |
| sshfs | R | R | R | R |
| mail-server | R | — | — | R |
| tape-library | — | R | R | — |
| anti-ransomware-vault | — | R | R | — |

## Expansion tranche 1

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Azure Blob Storage | R* | R* | R* | R* |
| Google Cloud Storage | C | C | C | C |
| OpenStack Swift | R* | R* | R* | R* |
| FTP / FTPS | R* | R* | R* | R* |
| rsync / rsync over SSH | R* | R* | R* | R* |
| HTTP / HTTPS | R* | — | R* | — |
| Local and removable disks | R* | R* | R* | R* |
| OpenZFS | R* | R* | R* | R* |
| Btrfs | R* | R* | R* | R* |
| Ceph RADOS native | R* | R* | R* | R* |

## Expansion tranche 2

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Backblaze B2 native | C | PL | C | PL |
| Box | C | C | C | C |
| Seafile | C | C | C | C |
| XRootD / EOS | C | C | C | C |
| MongoDB | R* | — | — | R* |
| Redis / Valkey | R* | — | — | R* |
| Microsoft SQL Server | C | — | — | C |
| SQLite | R* | — | — | R* |
| etcd | R* | — | — | R* |
| LDAP / OpenLDAP / 389 DS | R* | — | — | R* |
| KVM / QEMU / libvirt | R* | — | — | R* |
| GitLab | C | — | — | C |

## Expansion tranche 3

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Azure Files REST | C | PL | C | PL |
| OCI Object Storage native | C | PL | C | PL |
| pCloud | C | C | C | C |
| MEGA | PL | PL | PL | PL |
| Proton Drive | PL | PL | PL | PL |
| kDrive | C | C | C | C |
| Storj native | C | PL | C | PL |
| Sia | C | PL | C | PL |
| BeeGFS | C | C | C | C |
| OrangeFS / PVFS | C | C | C | C |
| DAOS | C | C | C | C |
| dCache | C | C | C | C |
| Optical / RDX media | — | R* | R* | — |
| Raw disk and partition images | R* | — | — | R* |
| OpenSearch / Elasticsearch | C | — | — | C |
| Cassandra / ScyllaDB | C | — | — | C |
| ClickHouse | R* | — | — | R* |
| InfluxDB | C | — | — | C |
| Active Directory / Samba AD | C | — | — | C |
| OpenStack Cinder / Glance / Nova | C | — | — | C |
| Hyper-V | C | — | — | C |
| XCP-ng / XenServer | C | — | — | C |
| Docker / Podman / OCI volumes | C | — | — | C |
| OCI registry / Harbor | C | — | — | C |
| Gitea / Forgejo | C | — | — | C |
| Bitbucket | C | — | — | C |
| Microsoft 365 | C | — | — | C |
| Google Workspace | C | — | — | C |
| IMAP / IMAPS | C | — | — | C |
| CMIS | C | — | — | C |
| Restic / Borg / Kopia import | R* | — | R* | — |

Evidence and per-provider scope: `PROVIDER_EXPANSION_BACKLOG.json`. Full combined automated report generated in documentation CI.

## Dynamic migration

90 providers / 284 roles. 57 independent dynamic candidates / 152 roles (23 with prior scoped lab evidence), plus 31 explicit legacy bridge candidates / 108 scoped roles; no fully static legacy provider, 2 iCloud, 2 HDFS and 2 AFS write roles still static; 2 wholly planned providers / 8 roles plus 10 unimplemented write roles in five partially implemented expansion providers. Expansion: 54 ready_scoped (SQLite, Redis RDB, etcd, OpenLDAP MDB, raw-disk, libvirt, RDX-class media, Restic/Borg 1.x, HTTPS, explicit FTPS, single-writer Swift, local Azurite, MongoDB archive handoff, loop-mounted ext4 media, OpenZFS and Btrfs full trusted snapshots, rsync, Ceph RADOS, ClickHouse single-table Native handoff), 0 lab_verified, 84 candidate, 18 planned. Historical legacy 94 READY / 34 Preview remains unchanged. No production dynamic_qualified. See `PLUGIN_DYNAMIC_MIGRATION.json`.
