# Roadmap post-RC / Post-RC expansion roadmap

Approved / Approvata: 2026-12-06. **90 current providers + 70 planned = 160 target providers.** Current RC scope remains 90 / 284 applicable roles; 154 additional proposed roles are not available or qualified. The 11 shared capabilities are not additional plugins. Release numbers are planning targets, not dates.

## Terminology / Terminologia

B-In (Backup Input): acquire source data / acquisizione dalla sorgente.
B-Out (Backup Output): write encrypted archive / scrittura archivio cifrato.
R-In (Restore Input): read and verify stored archive / lettura e verifica archivio.
R-Out (Restore Output): recover to authorized destination / recupero nella destinazione autorizzata.

## Tranches

### 0.2.0 — tranche 4 — 15 planned providers, 36 proposed roles

| Plugin | Proposed roles | Scope / Perimetro |
|---|---|---|
| OpenBao / HashiCorp Vault (`openbao-vault`) | B-IN, R-OUT | Raft snapshots and isolated recovery / Snapshot Raft e recupero isolato |
| Keycloak (`keycloak`) | B-IN, R-OUT | Realm and consistent database / Realm e database consistente |
| AWS EBS (`aws-ebs`) | B-IN, R-OUT | Incremental block snapshots / Snapshot a blocchi incrementali |
| AWS RDS / Aurora (`aws-rds`) | B-IN, R-OUT | Managed database snapshots / Snapshot database gestiti |
| Azure VM / Managed Disks (`azure-vm`) | B-IN, R-OUT | Disk snapshots and isolated VMs / Snapshot dischi e VM isolate |
| Google Compute Engine (`gce`) | B-IN, R-OUT | Disk snapshots and instances / Snapshot dischi e istanze |
| NetApp ONTAP (`netapp-ontap`) | B-IN, B-OUT, R-IN, R-OUT | Volume snapshots and SnapMirror / Snapshot volumi e SnapMirror |
| TrueNAS (`truenas`) | B-IN, B-OUT, R-IN, R-OUT | ZFS snapshots and NAS configuration / Snapshot ZFS e configurazione NAS |
| Synology DSM (`synology-dsm`) | B-IN, B-OUT, R-IN, R-OUT | Configuration, packages and snapshots / Configurazioni, pacchetti e snapshot |
| Elasticsearch (`elasticsearch`) | B-IN, R-OUT | Native index snapshots / Snapshot indici nativi |
| Prometheus (`prometheus`) | B-IN, R-OUT | TSDB snapshots and configuration / Snapshot TSDB e configurazione |
| RabbitMQ (`rabbitmq`) | B-IN, R-OUT | Definitions and bounded message recovery / Definizioni e messaggi delimitati |
| Apache Kafka (`kafka`) | B-IN, R-OUT | Topics, messages and offsets / Topic, messaggi e offset |
| Home Assistant (`home-assistant`) | B-IN, R-OUT | Native backup and recovery / Backup e recupero nativo |
| Nutanix AHV (`nutanix-ahv`) | B-IN, R-OUT | Recovery points and new VMs / Recovery point e nuove VM |

### 0.3.0 — tranche 5 — 15 planned providers, 38 proposed roles

| Plugin | Proposed roles | Scope / Perimetro |
|---|---|---|
| Dell PowerScale / Isilon (`dell-powerscale`) | B-IN, B-OUT, R-IN, R-OUT | SnapshotIQ and SyncIQ / SnapshotIQ e SyncIQ |
| Pure Storage FlashArray (`pure-flasharray`) | B-IN, B-OUT, R-IN, R-OUT | Snapshots and new volumes / Snapshot e nuovi volumi |
| HPE Alletra (`hpe-alletra`) | B-IN, B-OUT, R-IN, R-OUT | Snapshots and volume recovery / Snapshot e recupero volumi |
| IBM Storage Virtualize (`ibm-storage-virtualize`) | B-IN, B-OUT, R-IN, R-OUT | FlashCopy and volume recovery / FlashCopy e recupero volumi |
| IBM Db2 (`ibm-db2`) | B-IN, R-OUT | Native database backup images / Immagini backup database |
| SAP HANA (`sap-hana`) | B-IN, R-OUT | Backup and tenant recovery / Backup e recupero tenant |
| Firebird (`firebird`) | B-IN, R-OUT | gbak/nbackup backups / Backup gbak/nbackup |
| Apache CouchDB (`couchdb`) | B-IN, R-OUT | Documents, attachments and revisions / Documenti, allegati e revisioni |
| Neo4j (`neo4j`) | B-IN, R-OUT | Graph dumps and backups / Dump e backup grafo |
| CockroachDB (`cockroachdb`) | B-IN, R-OUT | Distributed database backup / Backup database distribuito |
| Apache Solr (`solr`) | B-IN, R-OUT | Collection snapshots / Snapshot collezioni |
| HashiCorp Consul (`consul`) | B-IN, R-OUT | Configuration and state snapshots / Snapshot configurazione e stato |
| Apache ZooKeeper (`zookeeper`) | B-IN, R-OUT | Snapshots and transaction logs / Snapshot e transaction log |
| HashiCorp Nomad (`nomad`) | B-IN, R-OUT | Raft snapshots and jobs / Snapshot Raft e job |
| XCP-ng / Xen Orchestra (`xcp-ng`) | B-IN, R-OUT | VM export and recovery / Export e recupero VM |

### 0.4.0 — tranche 6 — 15 planned providers, 30 proposed roles

| Plugin | Proposed roles | Scope / Perimetro |
|---|---|---|
| WordPress (`wordpress`) | B-IN, R-OUT | Site, database and files / Sito, database e file |
| Moodle (`moodle`) | B-IN, R-OUT | Courses and full site / Corsi e sito completo |
| Drupal (`drupal`) | B-IN, R-OUT | Site, database and configuration / Sito, database e configurazione |
| Mattermost (`mattermost`) | B-IN, R-OUT | Messages and attachments / Messaggi e allegati |
| Rocket.Chat (`rocketchat`) | B-IN, R-OUT | Workspace and messages / Workspace e messaggi |
| Matrix / Synapse (`matrix-synapse`) | B-IN, R-OUT | Homeserver, media and keys / Homeserver, media e chiavi |
| Jenkins (`jenkins`) | B-IN, R-OUT | Jobs, pipelines and configuration / Job, pipeline e configurazioni |
| Grafana (`grafana`) | B-IN, R-OUT | Dashboards and data sources / Dashboard e datasource |
| Zabbix (`zabbix`) | B-IN, R-OUT | Monitoring and history database / Monitoraggio e database storico |
| NetBox (`netbox`) | B-IN, R-OUT | Inventory, database and media / Inventario, database e media |
| OPNsense (`opnsense`) | B-IN, R-OUT | Firewall configuration / Configurazioni firewall |
| pfSense (`pfsense`) | B-IN, R-OUT | Firewall configuration / Configurazioni firewall |
| MikroTik RouterOS (`mikrotik-routeros`) | B-IN, R-OUT | Router configuration and backup / Configurazione e backup router |
| OpenWrt (`openwrt`) | B-IN, R-OUT | Router configuration archive / Archivio configurazione router |
| Portainer (`portainer`) | B-IN, R-OUT | Configuration and stacks / Configurazioni e stack |

## Shared capabilities / Capacità condivise

| Capability | Target | Acceptance |
|---|---|---|
| PKCS#11 / HSM | 0.2.0 | SoftHSM then physical HSM; PIN, removal and recovery |
| KMIP | 0.3.0 | Mutual TLS lab and supported KMS; revocation |
| TPM 2.0 | 0.2.0 | swtpm then physical TPM; PCR and recovery |
| Windows VSS | 0.2.0 | Real Windows; writer failure, cleanup, restored files |
| macOS APFS snapshots | 0.2.0 | Real Intel/arm64; cleanup and independent restore |
| Kubernetes CSI VolumeSnapshot | 0.2.0 | Real CSI lab; new PVC content and failure cleanup |
| Redfish / IPMI | 0.3.0 | Simulator then BMC; fail-safe reset and isolation |
| PDU / smart power isolation | 0.2.0 | Certified physical PDU; reset, root compromise boundary and safe disconnect |
| S3 Glacier / Deep Archive | 0.2.0 | Disposable AWS bucket; state, checksum and cost control |
| SLURM | 0.3.0 | Real test cluster; resource limits and retry |

## Implementation gates

Verify API/version/license and real lab first; independent encrypted archives, create-only, exact target authority, native and hardened server tests, signed lifecycle and production gate. No production promotion from simulator or historical evidence. Provider snapshots alone are not portable DR. No automatic production networking or execution. All modules start planned and are not admitted. For four-role storage proposals, verify vendor support for an independent encrypted data plane; narrow unsupported roles transparently. Reuse shared adapters where appropriate; no static bridge. Prioritize self-hosted reproducible labs, then commercial tests with explicit budget/account authorization. Secret material must remain encrypted, with redacted logs and independent recovery. No release claims before exact-source and platform acceptance. Update all six IT/EN manuals and both brochures with a distinct planned catalogue. Canonical designs, acceptance and exclusions: [JSON](POST_RC_EXPANSION_ROADMAP.json).

## Tranche 7 — 0.5.0 — identity, passwords and authenticators

25 separate modules; 50 proposed roles. Supported native export and recovery must be verified before admission; feasibility-only providers may not offer portable backups. Similar products are deliberately separate.

| Plugin | Scope / Perimetro |
|---|---|
| Bitwarden (`bitwarden`) | Server and encrypted vault / Server e vault cifrato |
| Vaultwarden (`vaultwarden`) | Database, attachments and server keys / Database, allegati e chiavi server |
| privacyIDEA (`privacyidea`) | Token database, configuration and keys / Database token, configurazioni e chiavi |
| Bitwarden Authenticator (`bitwarden-authenticator`) | Token export and import / Export e import token |
| Aegis Authenticator (`aegis`) | Encrypted backups / Backup cifrato |
| 2FAS Auth (`2fas`) | Encrypted backup and recovery / Backup e recupero cifrato |
| Ente Auth (`ente-auth`) | Encrypted export / Export cifrato |
| FreeOTP+ (`freeotp-plus`) | Supported token export / Export token supportato |
| OTP Auth (`otp-auth`) | iOS/macOS backup / Backup iOS/macOS |
| Google Authenticator (`google-authenticator`) | Assisted transfer / Trasferimento assistito |
| Microsoft Authenticator (`microsoft-authenticator`) | Official assisted recovery / Recupero assistito ufficiale |
| Twilio Authy (`authy`) | Official assisted recovery / Recupero assistito ufficiale |
| KeePass / KeePassXC (`keepass`) | Encrypted KDBX database / Database KDBX cifrato |
| Passbolt (`passbolt`) | Database and server keys / Database e chiavi server |
| Psono (`psono`) | Database and configuration / Database e configurazione |
| authentik (`authentik`) | Database, media and SSO keys / Database, media e chiavi SSO |
| Authelia (`authelia`) | Configuration and MFA database / Configurazioni e database MFA |
| FreeIPA (`freeipa`) | Identity, Kerberos and CA / Identità, Kerberos e CA |
| Yubico Authenticator (`yubico-authenticator`) | Inventory and assisted recovery / Inventario e recupero assistito |
| Duo / Duo Mobile (`duo`) | Configuration and assisted MFA recovery / Configurazione e recupero MFA |
| Proton Authenticator (`proton-authenticator`) | Token backup and export / Backup ed export token |
| LastPass Authenticator (`lastpass-authenticator`) | Supported export and recovery / Export e recupero supportati |
| 1Password (`onepassword`) | Vault export and recovery / Export vault e recupero |
| LastPass (`lastpass`) | Authorized vault export / Export vault autorizzato |
| Keeper Password Manager (`keeper`) | Authorized vault backup / Backup vault autorizzato |

Explicit owner/admin authorization; separate encryption keys and recovery authority; no plaintext persistent staging/logging; no backup/export promise for non-exportable secrets or vendor-locked cloud backup. Synthetic fixtures only. Feasibility gates remain mandatory.

## Cross-cutting authentication and MFA / Autenticazione e MFA trasversale

Shared MFA broker applies to current and future providers. Prefer supported least-privilege tokens/service identities. When a provider mandates human interaction, park task in awaiting_authentication, notify authorized operator, resume only after valid bound challenge; do not bypass MFA. RC foundation required before claiming affected routes unattended or production-ready; new identity plugins remain post-RC.

See [MFA broker requirements IT/EN](AUTHENTICATION_MFA_ROADMAP.md). Official starting references: [Bitwarden encrypted exports](https://bitwarden.com/help/encrypted-export/), [Vaultwarden backup](https://github.com/dani-garcia/vaultwarden/wiki/Backing-up-your-vault), [privacyIDEA pi-manage](https://privacyidea.readthedocs.io/en/stable/installation/system/pi-manage.html), [Proton Authenticator](https://proton.me/support/authenticator), [1Password exports](https://support.1password.com/export/), [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252), [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628).
