# Multi Backup r390 — complete status matrix

37 legacy runtime providers + 53 approved expansion providers. R=READY (bounded compiled scope), R*=READY (signed Linux x86_64 local admin task only), PV=Preview (experimental, see evidence basis), L=lab_verified (not READY), C=candidate, PL=Planned, —=not applicable. The expansion matrix is not a signed runtime catalog. The exact compiled catalog will be validated by the source-bound CI export.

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
| Google Cloud Storage | PV | PV | PV | PV |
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
| Backblaze B2 native | PV | PV | PV | PV |
| Box | PV | PV | PV | PV |
| Seafile | PV | PV | PV | PV |
| XRootD / EOS | PV | PV | PV | PV |
| MongoDB | R* | — | — | R* |
| Redis / Valkey | R* | — | — | R* |
| Microsoft SQL Server | PV | — | — | PV |
| SQLite | R* | — | — | R* |
| etcd | R* | — | — | R* |
| LDAP / OpenLDAP / 389 DS | R* | — | — | R* |
| KVM / QEMU / libvirt | R* | — | — | R* |
| GitLab | PV | — | — | PV |

## Expansion tranche 3

| Plugin | B-In | B-Out | R-In | R-Out |
|---|---|---|---|---|
| Azure Files REST | PV | PV | PV | PV |
| OCI Object Storage native | PV | PV | PV | PV |
| pCloud | PV | PV | PV | PV |
| MEGA | PV | PV | PV | PV |
| Proton Drive | PV | PV | PV | PV |
| kDrive | PV | PV | PV | PV |
| Storj native | PV | PV | PV | PV |
| Sia | PV | PV | PV | PV |
| BeeGFS | PV | PV | PV | PV |
| OrangeFS / PVFS | PV | PV | PV | PV |
| DAOS | PV | PV | PV | PV |
| dCache | PV | PV | PV | PV |
| Optical / RDX media | — | R* | R* | — |
| Raw disk and partition images | R* | — | — | R* |
| OpenSearch / Elasticsearch | PV | — | — | PV |
| Cassandra / ScyllaDB | PV | — | — | PV |
| ClickHouse | R* | — | — | R* |
| InfluxDB | PV | — | — | PV |
| Active Directory / Samba AD | PV | — | — | PV |
| OpenStack Cinder / Glance / Nova | R* | — | — | R* |
| Hyper-V | R* | — | — | R* |
| XCP-ng / XenServer | PV | — | — | PV |
| Docker / Podman / OCI volumes | R* | — | — | R* |
| OCI registry / Harbor | R* | — | — | R* |
| Gitea / Forgejo | PV | — | — | PV |
| Bitbucket | R* | — | — | R* |
| Microsoft 365 | PV | — | — | PV |
| Google Workspace | PV | — | — | PV |
| IMAP / IMAPS | R* | — | — | R* |
| CMIS | PV | — | — | PV |
| Restic / Borg / Kopia import | R* | — | R* | — |

Evidence and per-provider scope: `PROVIDER_EXPANSION_BACKLOG.json`. Full combined automated report generated in documentation CI.

## Dynamic migration

90 providers / 284 roles. 59 independent dynamic candidates / 170 roles (23 with prior scoped lab evidence), plus 31 explicit legacy bridge candidates / 108 scoped roles; no fully static legacy provider, 2 iCloud, 2 HDFS and 2 AFS write roles still static; all 90 providers have a module; no planned expansion roles remain, all 102 previously Candidate expansion roles are now experimental Preview with source-bound CI evidence; migration states remain candidate until actual service qualification. Expansion: 64 ready_scoped (SQLite, Redis RDB, etcd, OpenLDAP MDB, raw-disk, libvirt, RDX-class media, Restic/Borg 1.x, HTTPS, explicit FTPS, single-writer Swift, local Azurite, MongoDB archive handoff, loop-mounted ext4 media, OpenZFS and Btrfs full trusted snapshots, rsync, Ceph RADOS, ClickHouse single-table Native handoff), 0 lab_verified, 92 preview, 0 candidate, 0 planned. Historical legacy 94 READY / 34 Preview remains unchanged. No production dynamic_qualified. See `PLUGIN_DYNAMIC_MIGRATION.json`.

## r384 experimental Preview evidence

All 102 expansion Preview roles are bounded experiments, not production qualification: 34 signed artifact handoff roles, 36 signed boundary roles, 32 unit guard roles. These levels are distinct; a passing negative test is not a successful provider operation. See `preview_evidence` in the backlog for exact source, job and limits. 34 historical Preview roles are separate. No runtime permission, fallback, scheduler or production gate is relaxed.

## r385 acceptance extension

New genuine tool-produced artifact reimport fixture for container, registry, Bitbucket bundle, OpenStack QCOW2 and Hyper-V VHDX (10 roles). Independent Docker load/export, Skopeo OCI import, Git clone/fsck, QEMU raw conversion and exact content checks after signed CLI/admin handoff. No external service/account or hypervisor orchestration qualification. Exact CI pending; no state promotion.

## r386 qualification progress

r385 native reimport job 145411044829: Docker native export/reimport and both protected routes passed, but the combined job failed at Skopeo archive chown. No READY promotion from a failed job. r386 avoids archive ownership restoration with an exact regular-file private OCI layout and splits all five provider labs into independent fail-fast-disabled matrix jobs. All 10 roles remain Preview pending successful job evidence. 136 total Preview roles remained at r386; real accounts/services and residual legacy bridges remain release gates.

## r387 qualification

Eight roles promoted: container, registry, bitbucket, openstack B-In/R-Out; independently successful r386 matrix jobs with distinct native and protected role markers. Hyper-V stays Preview. 156 READY (62 scoped), 128 Preview. Production dynamic qualification remains zero.

## r388 — RC requirements and corrected inventory

156 READY (94 historic +62 scoped), 126 Preview, 2 Candidate (Hyper-V changed source), 0 Planned. 90 modules; 278/284 signed candidates-or-better, 31 legacy bridges and 6 static roles; no production dynamic_qualified. All 90 independent signed modules and all 284 READY roles, complete production cluster/UI and independent AgID assessment required before RC. No downgrade of security gates.

## r390 qualification

158 READY (94 historic +64 scoped), 126 Preview, 0 Candidate/Planned. Hyper-V B-In/R-Out: genuine 9 MiB VHDX signed roundtrip and independent QEMU byte verification PASS in r388 dedicated job 145435804679. No VSS, full VM restore, or production qualification. HDFS r389 adds two internal candidate implementations, but broker continues to deny the two write roles; migration counts unchanged. Obsolete r385 matrix Hyper-V test still has an 8 MiB cap; preserve existing exact fixture pins until other four modules are requalified against consolidated fixture. No production gate bypass.


r397: 160 READY (94 historic +66 scoped), 124 Preview; IMAP two scoped roles promoted from exact r396 Dovecot native import and signed admin route job 145489189672. No remote mailbox fidelity or production certification.
