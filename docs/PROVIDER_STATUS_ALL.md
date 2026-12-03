# Multi Backup r338 — complete status matrix

37 legacy runtime providers + 53 approved expansion providers. R=READY (bounded compiled scope), PV=Preview, L=lab_verified (not READY), C=candidate, PL=Planned, —=not applicable. The expansion matrix is not a signed runtime catalog. The exact compiled catalog will be validated by the source-bound CI export.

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
| Azure Blob Storage | L | L | L | L |
| Google Cloud Storage | C | C | C | C |
| OpenStack Swift | L | L | L | L |
| FTP / FTPS | L | L | L | L |
| rsync / rsync over SSH | L | L | L | L |
| HTTP / HTTPS | L | — | L | — |
| Local and removable disks | L | L | L | L |
| OpenZFS | L | L | L | L |
| Btrfs | L | L | L | L |
| Ceph RADOS native | L | L | L | L |

## Expansion tranche 2

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Backblaze B2 native | PL | PL | PL | PL |
| Box | PL | PL | PL | PL |
| Seafile | PL | PL | PL | PL |
| XRootD / EOS | PL | PL | PL | PL |
| MongoDB | PL | — | — | PL |
| Redis / Valkey | L | — | — | L |
| Microsoft SQL Server | PL | — | — | PL |
| SQLite | L | — | — | L |
| etcd | L | — | — | L |
| LDAP / OpenLDAP / 389 DS | L | — | — | L |
| KVM / QEMU / libvirt | L | — | — | L |
| GitLab | PL | — | — | PL |

## Expansion tranche 3

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Azure Files REST | PL | PL | PL | PL |
| OCI Object Storage native | PL | PL | PL | PL |
| pCloud | PL | PL | PL | PL |
| MEGA | PL | PL | PL | PL |
| Proton Drive | PL | PL | PL | PL |
| kDrive | PL | PL | PL | PL |
| Storj native | PL | PL | PL | PL |
| Sia | PL | PL | PL | PL |
| BeeGFS | PL | PL | PL | PL |
| OrangeFS / PVFS | PL | PL | PL | PL |
| DAOS | PL | PL | PL | PL |
| dCache | PL | PL | PL | PL |
| Optical / RDX media | — | L | L | — |
| Raw disk and partition images | L | — | — | L |
| OpenSearch / Elasticsearch | PL | — | — | PL |
| Cassandra / ScyllaDB | PL | — | — | PL |
| ClickHouse | PL | — | — | PL |
| InfluxDB | PL | — | — | PL |
| Active Directory / Samba AD | PL | — | — | PL |
| OpenStack Cinder / Glance / Nova | PL | — | — | PL |
| Hyper-V | PL | — | — | PL |
| XCP-ng / XenServer | PL | — | — | PL |
| Docker / Podman / OCI volumes | PL | — | — | PL |
| OCI registry / Harbor | PL | — | — | PL |
| Gitea / Forgejo | PL | — | — | PL |
| Bitbucket | PL | — | — | PL |
| Microsoft 365 | PL | — | — | PL |
| Google Workspace | PL | — | — | PL |
| IMAP / IMAPS | PL | — | — | PL |
| CMIS | PL | — | — | PL |
| Restic / Borg / Kopia import | L | — | L | — |

Evidence and per-provider scope: `PROVIDER_EXPANSION_BACKLOG.json`. Full combined automated report generated in documentation CI.

## Dynamic migration

90 providers / 284 applicable roles. 23 independent dynamic candidates / 64 roles (21 candidates with previous signed laboratory evidence; MySQL Galera rerun pending). 32 legacy providers / 118 roles still compiled; 35 expansion providers / 102 roles planned. Expansion: 50 lab_verified, 4 candidate, 102 planned. Legacy scoped readiness: 94 READY, 34 Preview; mail-server historical READY is not dynamic production qualification. No provider is yet fully dynamic_qualified for production. See `PLUGIN_DYNAMIC_MIGRATION.json`.
