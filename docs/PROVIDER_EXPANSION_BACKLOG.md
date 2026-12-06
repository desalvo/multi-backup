# Provider coverage expansion — proposal after r281

All 53 providers and proposed roles were approved by the project owner on 2026-12-03. Tranches 1–3 are mandatory implementation backlog, not optional recommendations. This implementation backlog is deliberately separate from the current 37-provider RC catalog. Existing protocol variants do not become separate plugins unless native semantics require them. Individual role implementation state is tracked in the JSON file. No role is qualified without its own acceptance evidence. Do not inflate READY or hide outstanding roles by changing the existing denominator. Review roles before inclusion. For all roles, use authenticated encrypted data, least privilege, independent content verification, safe create-only writes, real vendor acceptance and signed lifecycle; no insecure FTP by default. Local removable media must preserve native macOS/Windows/Linux support and explicit physical-device identity; raw restore only to a separately approved blank device.

| Plugin | Area | Proposed roles | Priority | Qualification |
|---|---|---|---|---|
| Azure Blob Storage | object | B-In/B-Out/R-In/R-Out | high | Azurite then Azure real account; conditional create, version and immutable policies |
| Google Cloud Storage | object | B-In/B-Out/R-In/R-Out | high | generation preconditions, retention policy; fake-gcs-server plus real GCS |
| OpenStack Swift | object | B-In/B-Out/R-In/R-Out | high | Keystone scoped token, segments and conditional create; real Swift |
| Backblaze B2 native | object | B-In/B-Out/R-In/R-Out | high | native authorization, version IDs, Object Lock; isolated account |
| Azure Files REST | file | B-In/B-Out/R-In/R-Out | medium | share snapshots and conditional file creation; Azure field |
| FTP / FTPS | file | B-In/B-Out/R-In/R-Out | high | FTPS mandatory by default; plaintext FTP isolated opt-in; verify server exclusive semantics, never assume RNTO is no-clobber |
| rsync / rsync over SSH | file | B-In/B-Out/R-In/R-Out | high | dedicated SSH/daemon policies, encrypted output, no delete and no overwrite; real rsync |
| HTTP / HTTPS | file | B-IN,R-IN | high | HTTPS exact source, SHA and length; no generic write |
| Box | cloud | B-In/B-Out/R-In/R-Out | high | user OAuth and exact file/folder IDs, immutable revisions, live account |
| OCI Object Storage native | object | B-In/B-Out/R-In/R-Out | medium | native OCI auth; S3 compatibility already a separate profile |
| Seafile | cloud | B-In/B-Out/R-In/R-Out | high | native library and encrypted library semantics; real Community |
| pCloud | cloud | B-In/B-Out/R-In/R-Out | medium | live account, folder/object IDs |
| MEGA | cloud | B-In/B-Out/R-In/R-Out | medium | native account, client encryption, live account |
| Proton Drive | cloud | B-In/B-Out/R-In/R-Out | medium | native E2EE provider; live account and supported SDK |
| kDrive | cloud | B-In/B-Out/R-In/R-Out | medium | evaluate native API vs qualified WebDAV profile |
| Storj native | object | B-In/B-Out/R-In/R-Out | medium | native Uplink, scoped grants; S3 gateway is existing profile |
| Sia | object | B-In/B-Out/R-In/R-Out | low | decentralized storage, contract persistence and real recovery |
| Local and removable disks | media | B-In/B-Out/R-In/R-Out | high | USB/Thunderbolt/SD/internal, device ID, owner isolation, LUKS2/BitLocker/APFS; cross-platform |
| OpenZFS | filesystem | B-In/B-Out/R-In/R-Out | high | snapshot send/receive, incremental lineage, raw encrypted streams, new datasets |
| Btrfs | filesystem | B-In/B-Out/R-In/R-Out | high | read-only subvolume, send/receive, parent lineage, new subvolume |
| Ceph RADOS native | object | B-In/B-Out/R-In/R-Out | high | cephx minimal pool namespace scopes, exclusive create; real multi-node Ceph |
| BeeGFS | hpc | B-In/B-Out/R-In/R-Out | medium | real client, snapshot/consistency, metadata limits |
| OrangeFS / PVFS | hpc | B-In/B-Out/R-In/R-Out | low | real mount + distinct filesystem verification |
| DAOS | hpc | B-In/B-Out/R-In/R-Out | medium | native containers/objects, snapshots, access control |
| XRootD / EOS | hpc | B-In/B-Out/R-In/R-Out | high | XRootD/SciTokens/X.509, exact file identity and checksum; no assumed create semantics |
| dCache | hpc | B-In/B-Out/R-In/R-Out | medium | reuse XRootD/WebDAV where possible; native namespace/tape policy only if needed |
| Optical / RDX media | media | B-OUT,R-IN | medium | media identity, write-once sessions and readback |
| Raw disk and partition images | media | B-IN,R-OUT | high | GPT/MBR, partition ID, offline consistent image, new blank target; bare-metal |
| MongoDB | database | B-IN,R-OUT | high | logical dump/restore, replica set oplog and sharded consistency later |
| Redis / Valkey | database | B-IN,R-OUT | high | RDB, AOF and isolated recovery |
| Microsoft SQL Server | database | B-IN,R-OUT | high | native full/diff/log backup and restore, Linux/Windows |
| SQLite | database | B-IN,R-OUT | high | online backup API, integrity_check, new file |
| etcd | database | B-IN,R-OUT | high | snapshot save/restore, cluster identity, separate Kubernetes etcd |
| OpenSearch / Elasticsearch | database | B-IN,R-OUT | high | native snapshots and repository permissions; isolated restore |
| Cassandra / ScyllaDB | database | B-IN,R-OUT | medium | sstable snapshots, schema and topology |
| ClickHouse | database | B-IN,R-OUT | medium | native backup and restore, replicated scope |
| InfluxDB | database | B-IN,R-OUT | medium | version-aware native backup/restore |
| LDAP / OpenLDAP / 389 DS | directory | B-IN,R-OUT | high | LDIF/schema/ACL and isolated directory; sensitive secrets |
| Active Directory / Samba AD | directory | B-IN,R-OUT | high | system state/domain backup, authoritative vs nonauthoritative restore |
| OpenStack Cinder / Glance / Nova | virtualization | B-IN,R-OUT | high | volume/image backup and VM reconstruction, separate Swift transport |
| Hyper-V | virtualization | B-IN,R-OUT | high | VSS/export, checkpoints, new isolated VM |
| KVM / QEMU / libvirt | virtualization | B-IN,R-OUT | high | domain XML, consistent disk and new VM |
| XCP-ng / XenServer | virtualization | B-IN,R-OUT | medium | XAPI export, snapshot, isolated import |
| Docker / Podman / OCI volumes | application | B-IN,R-OUT | high | container config, volumes, images, no live database claim |
| OCI registry / Harbor | application | B-IN,R-OUT | high | digest-pinned manifests, blobs, multi-arch, referrers/signatures |
| GitLab | application | B-IN,R-OUT | high | repository, metadata, artifact/registry optional; self-hosted isolated test |
| Gitea / Forgejo | application | B-IN,R-OUT | high | native service backup and restore; repositories and metadata |
| Bitbucket | application | B-IN,R-OUT | medium | repository and API metadata; dedicated account |
| Microsoft 365 | saas | B-IN,R-OUT | high | Exchange/SharePoint/Teams object model, Graph, permissions and retention |
| Google Workspace | saas | B-IN,R-OUT | high | Gmail/Drive/Calendar APIs, export and safe item-level restore |
| IMAP / IMAPS | mail | B-IN,R-OUT | high | mailbox IDs, flags and message fidelity; no universal UID preservation |
| CMIS | document | B-IN,R-OUT | medium | repository-agnostic content and metadata; not duplicate Alfresco REST |
| Restic / Borg / Kopia import | interoperability | B-IN,R-IN | medium | read-only migration/restore; no claim of repository format compatibility |

## Existing protocol profiles, not new independent plugins

AWS S3, Wasabi, Cloudflare R2, OVH, Hetzner, Scaleway, DigitalOcean, RustFS, Garage, SeaweedFS and AIStore require separate compatibility evidence under S3 where supported; NAS vendors use SMB/NFS/SFTP/WebDAV, unless snapshot-native operations merit a plugin. Do not infer READY from nominal compatibility. Rclone virtual wrappers (crypt, alias, union, chunker, hasher) are not providers. Restic/Borg/Kopia are interoperability rather than remote destinations.

Sources: <https://rclone.org/>; <https://rclone.org/tiers/>; <https://restic.readthedocs.io/en/stable/>; <https://docs.openstack.org/cinder/latest/>; <https://xrootd.org/docs.html>; <https://www.mongodb.com/docs/manual/core/backups/>; <https://redis.io/docs/latest/management/persistence/>

## Approved post-RC roadmap (r439)

The 70 additional planned providers and 11 shared capabilities are recorded in [POST_RC_EXPANSION_ROADMAP.md](POST_RC_EXPANSION_ROADMAP.md). They do not change this 90-provider RC scope or the existing evidence denominator.
