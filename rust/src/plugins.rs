//! Static native plugin contract for backup sources/destinations.
//!
//! No arbitrary dynamic libraries, scripts or executable plugins are loaded.
//! "Preview" means the provider has an existing dedicated Rust code path,
//! not that the common multi-plugin dispatch engine is integrated.
//! Catalog/plan are read-only: no credentials, network or data operations.
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Unsupported,
    Planned,
    Preview,
    Experimental,
    Ready,
}
impl Stage {
    pub fn listed(self) -> bool { self != Self::Unsupported }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Backup,
    Restore,
}
impl Mode {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "backup" => Ok(Self::Backup),
            "restore" => Ok(Self::Restore),
            _ => Err("Mode must be backup or restore".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataKind {
    Files,
    ObjectStore,
    BlockDevice,
    BlockTransport,
    ProtectedVault,
    DistributedFilesystem,
    DocumentRepository,
    Virtualization,
    Cluster,
    Database,
    RemoteShell,
    TapeLibrary,
    Mailboxes,
    SourceControl,
}
/// Preflight profiles are descriptive and cannot grant disk or vault writes.
/// A future executor must independently verify snapshot origin and device
/// identity before any network-block target is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyProfile {
    General,
    SnapshotBlockDevice,
    ImmutableRecoveryVault,
}
/// External dependencies are policy gates, never permission to bundle vendor
/// code or auto-request elevated cloud scopes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessGate {
    ExternalProtocolOrMountedClient,
    LicensedExternalClient,
    OAuthScopeReview,
}
/// Operator-mounted open-protocol CES exports. No native IBM GPFS client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpfsAccess {
    CesNfs,
    CesSmb,
}
impl GpfsAccess {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "ces-nfs" => Ok(Self::CesNfs),
            "ces-smb" => Ok(Self::CesSmb),
            _ => Err("GPFS access must be ces-nfs or ces-smb".into()),
        }
    }
}
const GPFS_CES_ACCESS: &[GpfsAccess] = &[GpfsAccess::CesNfs,GpfsAccess::CesSmb];
/// LVM over iSCSI/FC is a policy *profile*, not a separate transport or
/// a claim that a shared VG can be activated on multiple uncoordinated hosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LvmMode {
    Local,
    ClusterLocal,
    SharedExclusive,
    HaExclusive,
    ClusterShared,
}
impl LvmMode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "local" => Ok(Self::Local),
            "cluster-local" => Ok(Self::ClusterLocal),
            "shared-exclusive" => Ok(Self::SharedExclusive),
            "ha-exclusive" => Ok(Self::HaExclusive),
            "cluster-shared" => Ok(Self::ClusterShared),
            _ => Err("LVM mode must be local, cluster-local, shared-exclusive, ha-exclusive or cluster-shared".into()),
        }
    }
    fn clustered(self) -> bool {
        matches!(self, Self::ClusterLocal | Self::HaExclusive | Self::ClusterShared)
    }
}
const SAN_LVM_MODES: &[LvmMode] = &[
    LvmMode::Local, LvmMode::ClusterLocal, LvmMode::SharedExclusive,
    LvmMode::HaExclusive, LvmMode::ClusterShared,
];
/// Default provisioning classification, independent of technical readiness.
/// Delegated use is possible even for an administrative provider. This field
/// is informational; it is never sufficient authorization to execute a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessScope { Personal, Hybrid, Administrative }

const fn default_access_scope(id: &str) -> AccessScope {
    match id.as_bytes() {
        b"github" | b"dropbox" | b"icloud" | b"google-drive" | b"onedrive" |
        b"s3" | b"webdav" | b"alfresco" | b"owncloud" | b"nextcloud" =>
            AccessScope::Personal,
        b"rbd" | b"iscsi" | b"fc" | b"lvm" | b"nvmeof" | b"proxmox" | b"pbs" |
        b"vmware" | b"ovirt" | b"tape-library" | b"anti-ransomware-vault" =>
            AccessScope::Administrative,
        _ => AccessScope::Hybrid,
    }
}

/// The context is chosen explicitly; an administrator also has a personal
/// context, and does not inherit ownership of somebody else's credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceContext { Personal, Delegated, Administrative }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceRole { BackupInput, BackupOutput, RestoreInput, RestoreOutput }

impl ResourceRole {
    pub fn stage(self, plugin: &PluginDescriptor) -> Stage {
        match self {
            Self::BackupInput => plugin.backup_input,
            Self::BackupOutput => plugin.backup_output,
            Self::RestoreInput => plugin.restore_input,
            Self::RestoreOutput => plugin.restore_output,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceAction { Use(ResourceRole), Manage, Delegate }

/// All inputs to this policy must be resolved from authenticated server state,
/// NOT request-supplied owner IDs, roles, administrator flags or grants.
/// The resource identifier must identify the exact immutable profile version.
/// Authorization here does not replace provider ACL, credential ownership,
/// runtime isolation, technical execution admission or write confirmation.
#[derive(Clone, Copy, Debug)]
pub struct ResourceActor<'a> {
    pub principal: &'a str,
    pub administrator: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum ResourceOwnership<'a> { Personal(&'a str), Shared }

#[derive(Clone, Copy, Debug)]
pub struct ResourceBinding<'a> {
    pub id: &'a str,
    pub plugin: &'a str,
    pub ownership: ResourceOwnership<'a>,
    pub allowed_roles: &'a [ResourceRole],
}
#[derive(Clone, Copy, Debug)]
pub struct ResourceGrant<'a> {
    pub principal: &'a str,
    pub resource_id: &'a str,
    pub plugin: &'a str,
    pub roles: &'a [ResourceRole],
}

fn valid_policy_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 512 && id.trim() == id &&
        !id.chars().any(char::is_control)
}

/// Pure, deny-by-default authorization foundation. Does not read credentials
/// or execute jobs. A caller must separately enforce stage/runtime readiness.
pub fn authorize_resource(actor: ResourceActor<'_>, context: ResourceContext,
    resource: ResourceBinding<'_>, action: ResourceAction,
    grants: &[ResourceGrant<'_>]) -> bool {
    let Some(plugin) = find(resource.plugin) else { return false; };
    if !valid_policy_id(actor.principal) || !valid_policy_id(resource.id) {
        return false;
    }
    if let ResourceAction::Use(role) = action {
        if !role.stage(plugin).listed() || !resource.allowed_roles.contains(&role) {
            return false;
        }
    }
    match (resource.ownership, context, action) {
        (ResourceOwnership::Personal(owner), ResourceContext::Personal,
            ResourceAction::Use(_) | ResourceAction::Manage) =>
            valid_policy_id(owner) && owner == actor.principal &&
                plugin.access_scope != AccessScope::Administrative,
        (ResourceOwnership::Shared, ResourceContext::Administrative, _) =>
            actor.administrator,
        (ResourceOwnership::Shared, ResourceContext::Delegated, ResourceAction::Use(role)) =>
            grants.iter().any(|grant| grant.principal == actor.principal &&
                grant.resource_id == resource.id && grant.plugin == resource.plugin &&
                grant.roles.contains(&role)),
        _ => false,
    }
}

/// Archive ownership is separate from the storage resource. A personal
/// archive written onto delegated shared storage remains personal. Permission
/// to read from a tape or vault is NOT permission to read every archive on it.
#[derive(Clone, Copy, Debug)]
pub enum ArchiveOwnership<'a> { Personal(&'a str), Administrative }

#[derive(Clone, Copy, Debug)]
pub struct ArchiveBinding<'a> {
    pub id: &'a str,
    pub storage_resource_id: &'a str,
    pub ownership: ArchiveOwnership<'a>,
}
#[derive(Clone, Copy, Debug)]
pub struct ArchiveReadGrant<'a> {
    pub principal: &'a str,
    pub archive_id: &'a str,
    pub storage_resource_id: &'a str,
}

/// Resource permission and archive permission must both pass. Grants are
/// resolved by the trusted server, never supplied by a requesting client.
/// This is a policy primitive; cryptographic key access and restore target
/// authorization must be checked independently by the eventual dispatcher.
pub fn authorize_archive_read(actor: ResourceActor<'_>, context: ResourceContext,
    resource: ResourceBinding<'_>, archive: ArchiveBinding<'_>,
    resource_grants: &[ResourceGrant<'_>], archive_grants: &[ArchiveReadGrant<'_>]) -> bool {
    if !valid_policy_id(archive.id) || archive.storage_resource_id != resource.id ||
        !authorize_resource(actor, context, resource, ResourceAction::Use(ResourceRole::RestoreInput), resource_grants) {
        return false;
    }
    match archive.ownership {
        ArchiveOwnership::Personal(owner) =>
            valid_policy_id(owner) && actor.principal == owner &&
                matches!(context, ResourceContext::Personal | ResourceContext::Delegated),
        ArchiveOwnership::Administrative =>
            (context == ResourceContext::Administrative && actor.administrator) ||
            (context == ResourceContext::Delegated &&
                archive_grants.iter().any(|grant| grant.principal == actor.principal &&
                    grant.archive_id == archive.id && grant.storage_resource_id == resource.id)),
    }
}

#[cfg(test)]
mod resource_access_tests {
    use super::*;
    use ResourceAction::*;
    use ResourceContext::*;
    use ResourceRole::*;
    const ALL: &[ResourceRole] = &[BackupInput, BackupOutput, RestoreInput, RestoreOutput];
    const ALICE: ResourceActor<'static> = ResourceActor { principal: "oidc:alice", administrator: false };
    const ADMIN: ResourceActor<'static> = ResourceActor { principal: "local:admin", administrator: true };
    const BOB: ResourceActor<'static> = ResourceActor { principal: "oidc:bob", administrator: false };

    #[test]
    fn catalog_has_exact_default_access_classes() {
        let count = |scope| CATALOG.iter().filter(|p| p.access_scope == scope).count();
        assert_eq!((count(AccessScope::Personal), count(AccessScope::Hybrid),
                    count(AccessScope::Administrative)), (10, 16, 11));
        for id in ["github", "dropbox", "icloud", "google-drive", "onedrive",
                   "owncloud", "nextcloud", "webdav", "alfresco", "s3"] {
            assert_eq!(find(id).unwrap().access_scope, AccessScope::Personal);
        }
    }
    #[test]
    fn personal_backup_and_restore_are_symmetric_and_admin_is_not_owner() {
        for actor in [ALICE, ADMIN] {
            let resource = ResourceBinding { id: "profile:1:v1", plugin: "posix",
                ownership: ResourceOwnership::Personal(actor.principal), allowed_roles: ALL };
            for role in ALL {
                assert!(authorize_resource(actor, Personal, resource, Use(*role), &[]));
                assert!(!authorize_resource(BOB, Personal, resource, Use(*role), &[]));
                assert!(!authorize_resource(actor, Administrative, resource, Use(*role), &[]));
                assert!(!authorize_resource(actor, Delegated, resource, Use(*role), &[]));
            }
            assert!(authorize_resource(actor, Personal, resource, Manage, &[]));
            assert!(!authorize_resource(actor, Personal, resource, Delegate, &[]));
        }
        let private = ResourceBinding { id: "alice:s3:v1", plugin: "s3",
            ownership: ResourceOwnership::Personal(ALICE.principal), allowed_roles: ALL };
        for context in [Personal, Delegated, Administrative] {
            assert!(!authorize_resource(ADMIN, context, private, Use(BackupInput), &[]));
            assert!(!authorize_resource(ADMIN, context, private, Manage, &[]));
        }
    }
    #[test]
    fn delegated_tape_and_vault_usage_never_grants_administration() {
        for plugin in ["tape-library", "anti-ransomware-vault"] {
            let resource = ResourceBinding { id: "shared:v1", plugin,
                ownership: ResourceOwnership::Shared, allowed_roles: &[BackupOutput, RestoreInput] };
            let grant = ResourceGrant { principal: ALICE.principal, resource_id: resource.id,
                plugin, roles: &[BackupOutput, RestoreInput] };
            for role in [BackupOutput, RestoreInput] {
                assert!(authorize_resource(ALICE, Delegated, resource, Use(role), &[grant]));
                assert!(!authorize_resource(BOB, Delegated, resource, Use(role), &[grant]));
                assert!(!authorize_resource(ALICE, Personal, resource, Use(role), &[grant]));
                assert!(!authorize_resource(ALICE, Administrative, resource, Use(role), &[grant]));
                assert!(authorize_resource(ADMIN, Administrative, resource, Use(role), &[]));
            }
            for action in [Manage, Delegate] {
                assert!(!authorize_resource(ALICE, Delegated, resource, action, &[grant]));
                assert!(authorize_resource(ADMIN, Administrative, resource, action, &[]));
            }
            assert!(!authorize_resource(ADMIN, Administrative, resource, Use(RestoreOutput), &[]));
            let stale = ResourceBinding { id: "shared:v2", ..resource };
            assert!(!authorize_resource(ALICE, Delegated, stale, Use(RestoreInput), &[grant]));
        }
    }
    #[test]
    fn delegated_archive_storage_does_not_grant_access_to_other_archives() {
        let resource = ResourceBinding { id: "shared:v1", plugin: "tape-library",
            ownership: ResourceOwnership::Shared, allowed_roles: &[BackupOutput, RestoreInput] };
        let grant = ResourceGrant { principal: ALICE.principal, resource_id: resource.id,
            plugin: resource.plugin, roles: &[BackupOutput, RestoreInput] };
        let own = ArchiveBinding { id: "alice-backup", storage_resource_id: resource.id,
            ownership: ArchiveOwnership::Personal(ALICE.principal) };
        let other = ArchiveBinding { id: "bob-backup",
            ownership: ArchiveOwnership::Personal(BOB.principal), ..own };
        let system = ArchiveBinding { id: "system-backup",
            ownership: ArchiveOwnership::Administrative, ..own };
        assert!(authorize_archive_read(ALICE, Delegated, resource, own, &[grant], &[]));
        assert!(!authorize_archive_read(ALICE, Delegated, resource, other, &[grant], &[]));
        assert!(!authorize_archive_read(ADMIN, Administrative, resource, own, &[], &[]));
        assert!(!authorize_archive_read(ALICE, Delegated, resource, system, &[grant], &[]));
        assert!(authorize_archive_read(ADMIN, Administrative, resource, system, &[], &[]));
        let archive_grant = ArchiveReadGrant { principal: ALICE.principal,
            archive_id: system.id, storage_resource_id: resource.id };
        assert!(authorize_archive_read(ALICE, Delegated, resource, system, &[grant], &[archive_grant]));
        assert!(!authorize_archive_read(ALICE, Delegated, resource, system, &[], &[archive_grant]));
        let foreign = ArchiveBinding { storage_resource_id: "another:v1", ..system };
        assert!(!authorize_archive_read(ALICE, Delegated, resource, foreign, &[grant], &[archive_grant]));
    }
    #[test]
    fn role_resource_and_provider_grants_do_not_cross_boundaries() {
        let resource = ResourceBinding { id: "shared:v1", plugin: "posix",
            ownership: ResourceOwnership::Shared, allowed_roles: &[BackupInput, BackupOutput] };
        let grant = ResourceGrant { principal: ALICE.principal, resource_id: resource.id,
            plugin: resource.plugin, roles: &[BackupInput] };
        assert!(authorize_resource(ALICE, Delegated, resource, Use(BackupInput), &[grant]));
        assert!(!authorize_resource(ALICE, Delegated, resource, Use(BackupOutput), &[grant]));
        assert!(!authorize_resource(ALICE, Delegated, resource, Use(RestoreOutput), &[grant]));
        let wrong_plugin = ResourceGrant { plugin: "nfs", ..grant };
        assert!(!authorize_resource(ALICE, Delegated, resource, Use(BackupInput), &[wrong_plugin]));
        assert!(!authorize_resource(ALICE, Delegated, resource, Use(BackupInput), &[]));
        let unknown = ResourceBinding { plugin: "unknown", ..resource };
        assert!(!authorize_resource(ADMIN, Administrative, unknown, Manage, &[]));
        let empty = ResourceActor { principal: "", administrator: true };
        assert!(!authorize_resource(empty, Administrative, resource, Manage, &[]));
    }
}

/// The same stable plugin ID is used in both directions. Each capability is
/// declared separately: backup input -> restore output and backup output ->
/// restore input; this does not imply that either direction is implemented.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PluginDescriptor {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: DataKind,
    pub access_scope: AccessScope,
    pub backup_input: Stage,
    pub backup_output: Stage,
    pub restore_input: Stage,
    pub restore_output: Stage,
    pub consistency: &'static str,
    pub notes: &'static str,
    /// Narrow Ready promise: empty for any unqualified provider. No general provider certification.
    pub ready_scope: Option<&'static str>,
    /// Resource policy schema is shared; runtime support must be verified per adapter.
    pub load_policy: &'static str,
    pub safety: SafetyProfile,
    pub access_gate: AccessGate,
    pub gpfs_access: &'static [GpfsAccess],
    /// A nonempty list is supported only by iSCSI/FC SAN LVM profiles;
    /// raw LUNs omit the LVM mode and remain separately snapshot-gated.
    pub lvm_modes: &'static [LvmMode],
}
impl PluginDescriptor {
    const fn new(id: &'static str, title: &'static str, kind: DataKind,
                 backup_source: Stage, backup_target: Stage,
                 consistency: &'static str, notes: &'static str) -> Self {
        Self {
            id, title, kind,
            access_scope: default_access_scope(id),
            ready_scope: None,
            load_policy: "execution_limits_v1; endpoint enforcement varies; unsupported limits must not be silently accepted",
            backup_input: backup_source,
            backup_output: backup_target,
            restore_input: backup_target,
            restore_output: backup_source,
            consistency, notes,
            access_gate: AccessGate::ExternalProtocolOrMountedClient,
            gpfs_access: &[],
            lvm_modes: &[],
            safety: match kind {
                DataKind::BlockDevice | DataKind::BlockTransport =>
                    SafetyProfile::SnapshotBlockDevice,
                DataKind::ProtectedVault => SafetyProfile::ImmutableRecoveryVault,
                _ => SafetyProfile::General,
            },
        }
    }
    const fn with_ready_scope(mut self, scope:&'static str) -> Self {
        self.ready_scope=Some(scope);
        self
    }
    const fn with_access_gate(mut self, gate: AccessGate) -> Self {
        self.access_gate = gate;
        self
    }
    /// A source adapter does not automatically imply a destination restore.
    const fn with_restore_output_stage(mut self, stage:Stage)->Self{
        self.restore_output=stage;
        self
    }
    const fn with_gpfs_ces(mut self) -> Self {
        self.gpfs_access = GPFS_CES_ACCESS;
        self
    }
    const fn with_san_lvm(mut self) -> Self {
        self.lvm_modes = SAN_LVM_MODES;
        self
    }
    pub fn input_stage(self, mode: Mode) -> Stage {
        match mode { Mode::Backup => self.backup_input, Mode::Restore => self.restore_input }
    }
    pub fn output_stage(self, mode: Mode) -> Stage {
        match mode { Mode::Backup => self.backup_output, Mode::Restore => self.restore_output }
    }
}
// Preview is restricted to dedicated existing commands; the generic planner
// MUST NOT execute them, even for two Preview plugins.
// Role eligibility and implementation/readiness are separate.
const NONE: Stage = Stage::Unsupported;
const PLAN: Stage = Stage::Planned;
const PREVIEW: Stage = Stage::Preview;
const READY: Stage = Stage::Ready;
const EXPERIMENTAL: Stage = Stage::Experimental;
pub const CATALOG: &[PluginDescriptor] = &[
    PluginDescriptor::new("github", "GitHub scoped repository mirror", DataKind::SourceControl, READY, NONE,
        "Authenticated one-repository Git mirror and encrypted metadata, offline fsck", "Bounded public repository Git mirror and separate metadata acceptance, verified offline recovery. Preview private personal repository create-only R-Out: clean SHA1 Git objects, bounded heads/tags, Actions disabled, atomic absent-ref leases and independent readback; actual Git local acceptance, GitHub API field pending. LFS, private organizations and metadata/Actions recovery not qualified").with_restore_output_stage(PREVIEW)
        .with_ready_scope("github_public_scoped_git_mirror_metadata_age_offline_fsck; no private-org/nonempty-lfs/remote-repository-write"),
    PluginDescriptor::new("dropbox", "Dropbox", DataKind::Files, PREVIEW, PREVIEW,
        "File ID+revision and content hash",
        "B-In read by file-id/revision and hash; dedicated Rust B-Out accepts only verified age archives, create-only upload sessions, no auto-rename or overwrite, then confirms independent remote metadata id/rev/hash; dedicated pinned-revision ciphertext R-In verifies exact file ID/revision/bytes, independent SHA256 and Dropbox hash before age recovery into a new directory; real account end-to-end qualification pending"),
    PluginDescriptor::new("icloud", "Apple iCloud Drive (rclone 2FA external backend)", DataKind::Files, PREVIEW, PREVIEW,
        "Exact iCloud Drive remote file with independently pinned SHA256; age ciphertext and verified new random remote archive",
        "PREVIEW only: B-In single remote iCloud Drive file -> age-encrypted local create-only object without plaintext temp; B-Out verified age ciphertext -> random new iCloud Drive object with readback SHA256. Operator supplies private rclone iclouddrive config and renews Apple 2FA trust token. No iCloud Photos writes, no CloudKit, no native Apple API/atomic remote create-only guarantee, and no Apple-account end-to-end field certification"),
    PluginDescriptor::new("google-drive", "Google Drive", DataKind::Files, PREVIEW, PREVIEW,
        "Exact remote byte file, independently pinned SHA256, streaming age import and authenticated ciphertext retrieval",
        "Dedicated rclone cloud-file commands, owner-private OAuth configuration, unique ciphertext upload and independent readback; bounded native create-only plaintext R-Out candidate with independent readback. No native revisions/metadata/ACL or real account qualification").with_access_gate(AccessGate::OAuthScopeReview).with_restore_output_stage(PREVIEW),
    PluginDescriptor::new("onedrive", "OneDrive / SharePoint drive", DataKind::Files, PREVIEW, PREVIEW,
        "Exact remote byte file, independently pinned SHA256, streaming age import and authenticated ciphertext retrieval",
        "Dedicated rclone cloud-file commands, owner-private OAuth configuration, unique ciphertext upload and independent readback; bounded native create-only plaintext R-Out candidate with independent readback. No native revisions/metadata/ACL or real account qualification").with_access_gate(AccessGate::OAuthScopeReview).with_restore_output_stage(PREVIEW),
    PluginDescriptor::new("posix", "Local POSIX regular-file data (content-only)", DataKind::Files, READY, READY,
        "Quiesced source tree; file-content-only, no metadata/ACL/xattr/symlink fidelity",
        "READY ONLY for a quiesced local tree of ordinary readable files, including nested files, age ciphertext, parity repair and new-directory content restore. Deliberately refuses symlink/special source files; empty directories, file modes, timestamps, ownership, ACLs, xattrs, hardlink identities and live application consistency are NOT captured. Not a general-purpose complete POSIX filesystem backup")
        .with_ready_scope("content_only_quiesced_regular_files; no ACL/xattr/owner/mode/timestamps/hardlinks/symlinks/empty dirs"),
    PluginDescriptor::new("s3", "S3 pinned object and versioned Object Lock archive", DataKind::ObjectStore, READY, READY,
        "Single existing version-pinned object + independently attested byte length/SHA256, encrypted immutable import",
        "READY for one immutable version-pinned object imported into age chunks and Object Lock COMPLIANCE ciphertext archive backup/recovery through dedicated s3-vault commands on genuine MinIO and Ceph RGW. Dedicated single-object plaintext R-Out to a distinct approved versioned recovery bucket with signed conditional create and independent version readback on MinIO and Ceph RGW. Not general unlocked-bucket backup, bulk listing, object ACL/metadata, multi-version backup or claims for untested vendors")
        .with_restore_output_stage(READY)
        .with_ready_scope("minio_version_pinned_single_object_sha256_age_import_object_lock_archive_bout_rin_ceph_rgw_conditional_new_version_rout; no batch/ACL/metadata/general-unlocked-backup/untested-vendors"),
    PluginDescriptor::new("webdav", "WebDAV authenticated HTTPS archive + frozen davfs2 source", DataKind::Files, READY, READY,
        "Authenticated HTTPS WebDAV mounted RO quiesced source; create-only ciphertext PUT, independent remote GET and decrypted NEW local recovery",
        "READY ONLY: attested quiescent davfs2 RO mount regular-file bytes and native HTTPS Basic Auth encrypted archive + independent GET SHA256 + NEW local restore. Dedicated single-file bounded R-Out on qualified single-process rclone and Apache mod_dav_fs using RFC 4918 exclusive resource or collection lock, token PUT, independent SHA256 readback and UNLOCK. Generic ciphertext B-Out and marker publication use the same tested exclusive locking and independent readback. NOT general server compatibility, shared/HA lock authority, ACL/ETag/xattr fidelity or large/resumable files")
        .with_restore_output_stage(READY)
        .with_ready_scope("webdav_authenticated_ro_davfs2_bytes_create_only_https_ciphertext_put_get_exclusive_lock_single_file_rout_apache_collection; no HA/ACL/ETag/resumable"),
    PluginDescriptor::new("nfs", "NFSv3 genuine kernel mount byte-content", DataKind::Files, READY, READY,
        "Authorized exact read-only NFSv3 client with external frozen source, complete ordinary-file bytes and incremental Rust age chunks",
        "READY ONLY NFSv3 localhost real nfsd exported share with independently attested RO mount and quiescent regular-file FULL/INC, integrity check, create-only NEW RW mounted restore, ciphertext-only B-Out and independent age readback. NOT NFSv4/krb5, server snapshot, ACL/xattr/owner/mode fidelity, multi-host HA/fencing, production network resilience")
        .with_ready_scope("nfsv3_kernel_export_attested_frozen_regular_file_full_inc_new_restore_ciphertext_bout; no nfs4/kerberos/ACL/xattr/ha"),
    PluginDescriptor::new("smb", "Samba SMB3 authenticated mounted byte-content", DataKind::Files, READY, READY,
        "Actual Samba SMB3 local daemon and authenticated kernel CIFS RO/RW mounts, stable ordinary-file bytes, age and new-path recovery",
        "READY ONLY authenticated SMB3.0 real CIFS client source, frozen ordinary-file bytes FULL/INC, age-integrity, NEW RW restore and encrypted ciphertext archive B-Out readback. NOT Windows ADS/ACL, durable handle/snapshot, NTFS ACL/owner, remote multipath, production HA or multi-SMB dialect interoperability")
        .with_ready_scope("samba_smb3_authenticated_cifs_attested_regular_file_full_inc_new_restore_ciphertext_bout; no ADS/ACL/snapshots/ha"),
    PluginDescriptor::new("cephfs", "CephFS regular-file content and encrypted archive (genuine Rook client)", DataKind::Files, READY, READY,
        "Attested read-only CephFS snapshot/mount, only ordinary file content to age chunks and create-only directory recovery",
        "READY limited to bytes of regular files on an exact verified CephFS mount with independent frozen snapshot attestation; encrypted restore into a NEW directory. Genuine Rook three-OSD FUSE client also qualifies mounted create-only ciphertext B-Out and verified R-In. No automatic MDS snapshot barrier, ACL/xattr/uid/gid/mode/empty directory fidelity through generic executor, physical fault/fencing or coordinated multi-FS consistency")
        .with_restore_output_stage(READY)
        .with_ready_scope("cephfs_snapshot_attested_mounted_regular_file_content_create_only_ciphertext_bout_rin; no atomic-multi-fs/generic-metadata/physical-fault"),
    PluginDescriptor::new("glusterfs", "GlusterFS live daemon and FUSE regular bytes", DataKind::Files, READY, READY,
        "Actual GlusterFS server with single disposable volume, verified FUSE RO/RW client, frozen FULL/INC and age new-path recovery",
        "READY ONLY real single-node GlusterFS volume with authenticated/authorized FUSE mounts, quiesced regular-file FULL/INC, create-only isolated restore and encrypted ciphertext B-Out with age readback. NOT GFID topology recreation, rebalance, distributed multi-node replicas, ACL/xattr/owner/mode fidelity, quorum, brick failure or HA")
        .with_ready_scope("glusterfs_single_node_real_fuse_mount_attested_regular_file_full_inc_restore_ciphertext_bout; no GFID/multi-node/ACL/xattr/HA"),
    PluginDescriptor::new("lustre", "Lustre real Rocky9 MDT/OST regular-file bytes", DataKind::DistributedFilesystem, READY, READY,
        "Real genuine KVM Lustre MDT and OST quiesced file-content full to age; create-only restore and ciphertext archive mounted B-Out",
        "READY only: stable regular-file bytes on authorized real QEMU Lustre MDT/OST client, age encrypted FULL, byte-identical NEW path restore and create-only mounted ciphertext B-Out + age readback. NO coordinated online MDT/OST atomic snapshot, full UID/GID/ACL/xattr/mtime, stripe recreation, physical host failure, HA/fencing")
        .with_ready_scope("lustre_qemu_mdt_ost_quiesced_regular_file_bytes_new_restore_ciphertext_archive; no ACL/xattr/stripes/online-atomic-HA"),
    PluginDescriptor::new("gpfs", "IBM Storage Scale / GPFS via NFS-SMB (PROTOCOL PREVIEW)", DataKind::DistributedFilesystem, PREVIEW, PREVIEW,
        "Client protocol compatibility with NFSv3/v4 or SMB3 mount; source consistency proved separately",
        "Optional RC NFS/SMB protocol client preview only. Generic NFS and Samba tests do NOT certify IBM GPFS native ACLs, snapshot, CES failover or IBM filesystem metadata. Mounted CES-protocol NFS/SMB encrypted create-only B-Out preview; real IBM CES field qualification separately deferred.")
        .with_gpfs_ces(),
    PluginDescriptor::new("hdfs", "Hadoop HDFS Kerberos single-file transfer", DataKind::DistributedFilesystem, READY, READY,
        "Native HDFS rclone protocol with Kerberos service principal and data transfer privacy, exact byte file and pinned SHA256",
        "READY scoped to Kerberos HDFS privacy-protected, independently SHA256-pinned single-file import, unique ciphertext upload and authenticated retrieval; dedicated native R-Out of bounded raw age single-file payload with pinned trusted Hadoop SDK helper, exact Kerberos principal, NameNode create(overwrite=false), hsync and independent byte readback. No native HDFS snapshots, ACL/xattrs, namespace metadata, erasure coding, HA or simple-auth fallback").with_restore_output_stage(READY)
        .with_ready_scope("hdfs_kerberos_privacy_pinned_single_file_age_import_ciphertext_upload_retrieval_native_create_false_rout; no namespace snapshot/ACL/HA/large files"),
    PluginDescriptor::new("afs", "Andrew File System / OpenAFS scoped volume recovery", DataKind::DistributedFilesystem, READY, PREVIEW,
        "AFS cell+volume IDs and VLDB inventory; read-only/backup volume snapshot, vos full/incremental dump chain and ACLs",
        "READY for genuine Kerberos KDC, VLDB and volserver with encrypted full/incremental volume dump chain and isolated new-volume byte-identical recovery on unchanged native AFS module. Mounted ciphertext B-Out/R-In remain Preview; no blanket cell/ACL/HA guarantee").with_ready_scope("openafs_real_kdc_vldb_volserver_full_incremental_age_new_volume_restore; no generic cell/ACL/HA qualification"),
    PluginDescriptor::new("alfresco", "Alfresco Content Services", DataKind::DocumentRepository, READY, READY,
        "Native HTTPS REST node and parent UUID, independently pinned byte length/digest, age ciphertext and readback",
        "READY scoped to actual Alfresco Community native REST single-document B-In and new document R-Out up to 8 MiB, create-only authenticated ciphertext node B-Out and pinned ciphertext R-In up to 16 MiB, independent SHA256 and no overwrite/autorename. Lab identity administrator; least-privilege delegated deployment, versions, types/aspects, ACLs, whole repository and generic dispatch not qualified").with_restore_output_stage(READY)
        .with_ready_scope("alfresco_community_rest_uuid_pinned_age_sha256_all_four_roles; no delegated field/versions/ACL/whole repository"),
    PluginDescriptor::new("owncloud", "ownCloud", DataKind::Files, READY, READY,
        "Exact remote byte file, independently pinned SHA256, streaming age import and authenticated ciphertext retrieval",
        "READY scoped to genuine product-attested ownCloud HTTPS conditional create-only encrypted archive B-Out/R-In, independently pinned single root-file B-In and explicit bounded 8 MiB create-only R-Out with independent SHA256 readback. No native revisions/metadata/ACL, larger remote plaintext restores, or server dispatch").with_restore_output_stage(READY)
        .with_ready_scope("owncloud_native_product_status_https_conditional_create_age_ciphertext_put_get_pinned_single_file_bin_bounded_8mib_rout; no revisions/metadata/ACL/larger remote restore/server dispatch"),
    PluginDescriptor::new("nextcloud", "Nextcloud", DataKind::Files, READY, READY,
        "Exact remote byte file, independently pinned SHA256, streaming age import and authenticated ciphertext retrieval",
        "READY scoped to genuine product-attested Nextcloud HTTPS conditional create-only encrypted archive B-Out/R-In, independently pinned single root-file B-In and explicit bounded 8 MiB create-only R-Out with independent SHA256 readback. No native revisions/metadata/ACL, larger remote plaintext restores, or server dispatch").with_restore_output_stage(READY)
        .with_ready_scope("nextcloud_native_product_status_https_conditional_create_age_ciphertext_put_get_pinned_single_file_bin_bounded_8mib_rout; no revisions/metadata/ACL/larger remote restore/server dispatch"),
    PluginDescriptor::new("rbd", "Ceph RBD pinned snapshot and encrypted archive image", DataKind::BlockDevice, READY, READY,
        "Exact numeric RBD snapshot ID + independent size/SHA256, encrypted full export and NEW RBD image readback",
        "READY for one complete immutable RBD snapshot export using actual rbd, authenticated age store and CREATE-ONLY different RBD image verified by independent block readback. Dedicated ciphertext archive image B-Out/R-In with pinned FSID, image ID, SHA256 and independent readback passed genuine Rook Ceph; no online VM/CT quiesce, CBT/diff, incremental chains, mirroring, namespaces or production fencing")
        .with_restore_output_stage(READY)
        .with_ready_scope("ceph_rbd_pinned_snapshot_full_image_new_image_readback_ciphertext_image_bout_rin; no guest-consistency/diff/fencing"),
    PluginDescriptor::new("iscsi", "iSCSI LUN and mounted archive (loopback TGT isolated)", DataKind::BlockTransport, READY, READY,
        "Pinned read-only kernel IQN/LUN serial and SHA256 -> age archive -> NEW isolated local TGT LUN",
        "READY only on dedicated Linux lab TGT + initiator: pinned source RO LUN, kernel IQN/LUN WWID/bytes/SHA256, age backup, create-new isolated local TGT target+LUN with byte-for-byte independent readback. Mounted encrypted archive B-Out/R-In on dedicated pinned iSCSI ext4 LUN qualified in genuine TGT target and initiator lab. No arbitrary SAN B-Out, CHAP/multipath, virtual machine quiesce, distributed LVM or physical fencing")
        .with_san_lvm().with_restore_output_stage(READY)
        .with_ready_scope("linux_tgt_loopback_readonly_pinned_snapshot_new_lun_readback_ext4_ciphertext_bout_rin; no remote-san/CHAP/multipath/fencing"),
    PluginDescriptor::new("fc", "Fibre Channel raw and LVM-backed (preview)", DataKind::BlockTransport, PREVIEW, PREVIEW,
        "Externally quiesced read-only FC LUN, pinned initiator/target WWPN, LUN, WWID, bytes and SHA256",
        "Dedicated Linux CLI preview: authenticated kernel FC topology and read-only block descriptor, encrypted full snapshot and NEW offline raw image recovery. B-Out/R-In encrypted archives on pinned FC ext4/XFS or FC-backed LVM mount; LVM snapshots use the dedicated LVM adapter. Explicit R-Out to separately provisioned fully zero-filled isolated LUN with exclusive descriptor and readback. Synthetic topology and stream tests only; no actual FC fabric, multipath, zoning or array provisioning qualification. Generic dispatch remains disabled").with_san_lvm(),
    PluginDescriptor::new("lvm", "LVM local and clustered (bounded local READY candidate)", DataKind::BlockDevice, READY, READY,
        "Pinned VG/LV UUIDs, quiescent RO snapshot; verified exclusive lvmlockd lock for shared VG",
        "Dedicated Linux CLI: encrypted snapshot B-In, offline image recovery, encrypted archive B-Out/R-In on exact mounted LV. Local and externally fenced clustered profiles, guarded shared GFS2/DLM archive mount preview; explicit local new-LV raw recovery. No automated fencing or clustered raw provisioning. Generic dispatch disabled").with_san_lvm()
        .with_ready_scope("linux_lvm2_local_classic_snapshot_age_new_lv_readback_ext4_ciphertext_bout_rin; no clustered/fc/thin/automatic-fencing qualification"),
    PluginDescriptor::new("nvmeof", "NVMe/TCP single-controller namespace (bounded READY candidate)", DataKind::BlockTransport, READY, READY,
        "Externally quiesced read-only namespace, pinned NQN, NSID, WWID, bytes and SHA256",
        "Genuine Linux three-namespace loopback lab: read-only snapshot, offline image, explicitly isolated blank namespace raw restore and exact ext4 mounted encrypted archive B-Out/R-In. No RDMA/FC, multipath, automatic provisioning or generic dispatch").with_restore_output_stage(READY)
        .with_ready_scope("linux_nvme_tcp_pinned_single_controller_readonly_namespace_age_import_blank_target_readback_ext4_ciphertext_bout_rin; no multipath/RDMA/FC/automatic-provisioning"),
    // Keep the historical "proxmox" ID for backward compatibility with
    // saved jobs, but never conflate a PVE hypervisor with a PBS datastore.
    PluginDescriptor::new("proxmox", "Proxmox Virtual Environment (PVE)", DataKind::Virtualization, PREVIEW, PREVIEW,
        "QEMU VM and native LXC CT inventory with explicit snapshot/suspend/stop modes",
        "PVE B-In preview uses real completed UPID status, TLS media list, node-local pvesm path and independently pinned archive bytes/SHA256 before age backup; offline create-only recovery. Preview native VM/CT create-only guest restore and node-local dir-storage encrypted B-Out/R-In; real PVE field certification pending").with_restore_output_stage(PREVIEW),
    PluginDescriptor::new("pbs", "Proxmox Backup Server (PBS)", DataKind::Virtualization, READY, READY,
        "Distinct PBS datastore and snapshot groups for VM/CT/host backup archives",
        "READY scoped to genuine PBS 4.2 one unencrypted VM .img.fidx source, exact snapshot/file inventory, pinned TLS fingerprint, independent byte length/SHA256, encrypted full import and byte-identical create-only OFFLINE image recovery; B-Out/R-In new host snapshot group with padded age ciphertext image, distinct non-admin writer/recovery principals, pinned receipt and independent restore. CT pxar, PBS-encrypted VM images, native VM/CT restore candidate remains Preview pending isolated PVE/PBS field validation; production fencing unqualified").with_restore_output_stage(PREVIEW)
        .with_ready_scope("pbs_4_2_distinct_nonadmin_host_ciphertext_archive_bout_rin_pinned_receipt_vm_disk_bin_pinned_tls_offline_readback; no VM/CT native restore, encrypted PBS source or CT pxar"),
    PluginDescriptor::new("kubernetes", "Kubernetes / OpenShift / OKD / KubeVirt", DataKind::Cluster, READY, NONE,
        "Explicit namespace and resource list via trusted HTTPS; bounded paginated encrypted inventories with stable resourceVersion and request pacing",
        "Preview: dedicated cluster-resource-backup captures selected Deployment, StatefulSet, PVC, Service, Route and KubeVirt VM manifests into age storage. Does not read Secret objects or VM disk data. READY scoped only to real Kubernetes kind HTTPS Service list backup and create-only ordinary internal ClusterIP Services to a different namespace with server dry-run and distinct RBAC restore principal. Other manifest types remain Preview; no workloads, PVC bytes, CSI snapshot, etcd or OKD cluster qualification").with_restore_output_stage(READY)
        .with_ready_scope("kubernetes_kind_https_scoped_service_manifest_age_create_only_clusterip_rbac; no workloads/PVC/CSI/etcd/OKD"),
    PluginDescriptor::new("vmware", "VMware vSphere", DataKind::Virtualization, READY, NONE,
        "Offline vSphere OVF+VMDK full export through verified govmomi/govc into age-encrypted chunks",
        "READY scoped to official govc/vcsim TLS simulator and real qemu VMDK byte verification: powered-off exact MoRef, encrypted OVF/VMDK, separate import principal creates a NEW powered-off VM, no overwrite or autostart. Actual vCenter/ESXi, guest boot, VADP/CBT and online snapshots unverified; CT disabled; NO guest-agent/container-runtime CT fallback.")
        .with_restore_output_stage(READY)
        .with_ready_scope("vmware_govc_vcsim_offline_ovf_vmdk_new_poweredoff_vm; no physical-vcenter/guest-boot/VADP/CBT/CT"),
    PluginDescriptor::new("ovirt", "oVirt / RHV", DataKind::Virtualization, PREVIEW, NONE,
        "VM-only Engine API READY backup and versioned imageio disk download", "Native read-only IMAGEIO VM disk B-In needs independently preissued READY Engine backup and matching transfer URL, VM/disk UUIDs, SHA256+byte count and trusted HTTPS; records one QCOW2 disk in age store, with offline create-only recovery. NO native VM restore, no multi-disk/OVF completeness, no VM create/start, CT disabled (oVirt has no native supported CT). NO guest-agent/container-runtime CT fallback"),
    PluginDescriptor::new("mysql", "MariaDB 11.4 / MySQL 8.4 single-DB FULL logical", DataKind::Database, READY, NONE,
        "One InnoDB database FULL single-transaction dump streamed into age store and restored into NEW target",
        "READY for MariaDB 11.4 or Oracle MySQL 8.4 single-database transactional logical FULL dump/create-only new database recovery with binary+row verification and wrong credentials/overwrite denial. No MySQL GTID/binlog PITR, global users/grants, coordinated cluster Galera restore, concurrent DDL consistency or cross-version portability")
        .with_ready_scope("mariadb11_mysql84_single_database_full_innodb_create_only; no GTID/PITR/globals/online-DDL"),
    PluginDescriptor::new("postgresql", "PostgreSQL 16 (single DB FULL logical Ready scope)", DataKind::Database, READY, NONE,
        "One PostgreSQL 16 database FULL pg_dump custom format and create-only pg_restore; never all-cluster readiness",
        "READY ONLY for an isolated PostgreSQL 16 single-database, logical FULL dump and encrypted age roundtrip to a NEW database, with nonzero exit/credentials/overwrite denied. No --owner/--acl; no cluster roles, globals, tablespaces permissions, PITR under Patroni, online DDL, all-cluster recovery, cross-version portability, or three-host physical HA. Separate PostgreSQL WAL/PITR integration is not certified by this scoped Ready status")
        .with_ready_scope("postgresql16_single_database_full_logical_create_only; no roles/owners/ACLs/globals/cluster-PITR/online-DDL"),
    PluginDescriptor::new("oracle", "Oracle Free RMAN media preservation (not live DB restore)", DataKind::Database, READY, NONE,
        "Pre-generated nonempty RMAN .bkp piece files -> age-encrypted archive -> new local RMAN piece directory",
        "READY only for complete, validated, ordinary .bkp media piece files: age encrypt, verify and create-new local media restore with exact file bytes. Real Oracle Free RMAN RESTORE VALIDATE and separate PDB/CDB/SCN-PITR lab exercised, but native provider does NOT orchestrate Oracle DB restore/recovery. No RAC, ASM, TDE, online DB PITR orchestration, proprietary binaries or production claim")
        .with_restore_output_stage(READY)
        .with_ready_scope("oracle_rman_media_pieces_new_directory_age_verified; not database-restore/RAC/ASM/TDE"),
    PluginDescriptor::new("ssh", "OpenSSH pinned input and encrypted output", DataKind::RemoteShell, READY, READY,
        "Trusted known_hosts, expected one remote file SHA256/length, authenticated encrypted Rust B-In",
        "READY scoped to pinned SSH known_hosts single remote file with independent length/SHA256 and age import; dedicated shell SSH or Unix shell-less SFTP encrypted create-only archive B-Out/R-In with bounded transfer and independent readback in a genuine OpenSSH lab. Dedicated R-Out via pinned OpenSSH SFTP v3 exclusive create, bounded single file, independent authenticated readback; regular SSH and forced internal-sftp tested. Verified multichunk stream (real 12 MiB test), configured cap 256 MiB; no resume or arbitrary-size qualification. No recursive source, legacy SCP restore, arbitrary remote shell or application-consistent source")
        .with_restore_output_stage(READY)
        .with_ready_scope("openssh_known_hosts_one_pinned_remote_file_sha256_age_import_ciphertext_ssh_sftp_bout_rin_exclusive_sftp_single_file_rout; no recursive-sftp/legacy-scp/application-snapshot"),
    PluginDescriptor::new("sshfs", "SSHFS exact mounted RO/RW bytes and encrypted archive", DataKind::Files, READY, READY,
        "Pinned SSH host key, exact FUSE SSHFS RO/RW mount, age chunks, create-only NEW remote directory and ciphertext B-Out",
        "READY only on authenticated SSHFS real FUSE source with exact verified mount, RO quiescence attest and regular-file bytes; age backup, NEW RW SSHFS restore, create-only encrypted archive and independent remote readback. No ACL/xattr/owner/mode fidelity, server-side snapshots, symlink traversal, remote host compromise protection or SFTP recursive native adapter")
        .with_ready_scope("sshfs_fuse_attested_regular_file_bytes_new_rw_restore_ciphertext_bout; no ACL/xattr/remote-snapshot/root-immunity"),
    PluginDescriptor::new("mail-server", "Dovecot / Cyrus mailbox export via pinned SSH", DataKind::Mailboxes, READY, NONE,
        "Administrator-generated immutable native mailbox export, exact SHA256 and length, encrypted SSH import",
        "READY scoped to actual Dovecot dsync and isolated Cyrus native export, pinned SSH SHA256/length and age-encrypted import. Bounded two-step R-Out: exclusive authenticated SFTP staging with verified readback, followed by operator-controlled native Dovecot dsync or isolated Cyrus cold import; real mailbox content and metadata verified. Stage receipt alone is not mailbox restoration. No automated agent dispatch, in-place recovery or individual Cyrus mailbox merge")
        .with_restore_output_stage(READY)
        .with_ready_scope("dovecot_dsync_cyrus_cold_export_pinned_ssh_age_import_sftp_stage_and_native_isolated_mail_rout; no automated-agent/in-place/individual-Cyrus-merge"),
    PluginDescriptor::new("tape-library", "Tape library via operator-mounted LTFS", DataKind::TapeLibrary, NONE, READY,
        "Verified encrypted tar.gz.age, attested volume identity, create-only archive, readback, completion receipt and read-only inventory",
        "READY scoped to actual reference LTFS FUSE file-backed media: exact mount, unique verified ciphertext write/read, operator-managed multi-cartridge segments, wrong volume/write-protect/no-clobber/corruption negatives. Separate native SCSI changer CLI verified on mhVTL. No automatic end-of-medium, autonomous/distributed robotics, combined LTFS-over-SCSI or physical hardware qualification")
        .with_ready_scope("reference_ltfs_fuse_single_and_multicartridge_age_roundtrip; no combined-LTFS-SCSI/auto-EOM/physical-certification"),
    PluginDescriptor::new("anti-ransomware-vault", "S3 WORM vault (MinIO Object Lock scope)",
        DataKind::ProtectedVault, NONE, READY,
        "Independent provider-enforced S3 COMPLIANCE retention, immutable version IDs, writer/recovery credentials, age restore",
        "READY ONLY for genuine MinIO versioned COMPLIANCE Object Lock ciphertext ingest and protected manifest, pinned version+age recovery with two separate nonadmin IAM principals in real lab. Local append-only vault is NOT equivalent to WORM; root/host compromise, provider operator, retention policy bypass, physical/geo independence and other S3 vendors are NOT certified. Never claim ransomware immunity")
        .with_ready_scope("minio_s3_object_lock_compliance_ciphertext_versioned_recovery; no root-immune/physical-DR"),
];

pub fn find(id: &str) -> Option<&'static PluginDescriptor> {
    CATALOG.iter().find(|x| x.id == id)
}
pub fn catalog_for(mode: Mode, input: bool) -> Vec<&'static PluginDescriptor> {
    CATALOG.iter().filter(|x| {
        if input { x.input_stage(mode).listed() } else { x.output_stage(mode).listed() }
    }).collect()
}
#[derive(Debug, Serialize)]
pub struct Plan {
    pub mode: Mode,
    pub source_plugin: &'static str,
    pub destination_plugin: &'static str,
    pub source_stage: Stage,
    pub destination_stage: Stage,
    pub executable: bool,
    /// Explicit compiled experimental path exists for this pair, but its
    /// complete provider metadata/consistency semantics are not certified.
    pub preview_executable: bool,
    pub reason: &'static str,
    pub confirmation_required_before_writes: bool,
    /// Declarative planning only: neither actual locks nor a storage array
    /// snapshot are acquired by the plugin planner.
    pub input_lvm_mode: Option<LvmMode>,
    pub output_lvm_mode: Option<LvmMode>,
    pub input_gpfs_access: Option<GpfsAccess>,
    pub output_gpfs_access: Option<GpfsAccess>,
    pub required_preflight: Vec<&'static str>,
}
/// Planning never executes a plugin; it is a safe capability check. In
/// particular, Preview != Ready and no arbitrary command or plug-in is run.
pub fn plan(mode: Mode, source_id: &str, destination_id: &str) -> Result<Plan, String> {
    plan_lvm(mode, source_id, destination_id, None, None)
}

/// Validate the declarative SAN LVM mode of each endpoint independently.
/// This intentionally performs NO mount, VG activation, fencing or write.
pub fn plan_lvm(mode: Mode, source_id: &str, destination_id: &str,
                input_lvm_mode: Option<LvmMode>,
                output_lvm_mode: Option<LvmMode>) -> Result<Plan, String> {
    plan_profiles(mode,source_id,destination_id,input_lvm_mode,output_lvm_mode,None,None)
}
/// Only describe prerequisites. NEVER mount storage, launch SSH or write data.
pub fn plan_profiles(mode: Mode, source_id: &str, destination_id: &str,
                     input_lvm_mode: Option<LvmMode>, output_lvm_mode: Option<LvmMode>,
                     input_gpfs_access: Option<GpfsAccess>,
                     output_gpfs_access: Option<GpfsAccess>) -> Result<Plan, String> {
    let source = find(source_id).ok_or_else(|| format!("Unknown plugin: {source_id}"))?;
    let destination = find(destination_id).ok_or_else(|| format!("Unknown plugin: {destination_id}"))?;
    let source_stage = source.input_stage(mode);
    let destination_stage = destination.output_stage(mode);
    if !source_stage.listed() {
        return Err(format!("{source_id} cannot be used as a {} input", match mode {
            Mode::Backup => "backup", Mode::Restore => "restore"
        }));
    }
    if !destination_stage.listed() {
        return Err(format!("{destination_id} cannot be used as a {} output", match mode {
            Mode::Backup => "backup", Mode::Restore => "restore"
        }));
    }
    let mut required_preflight = Vec::new();
    for (plugin, layout, gpfs_mode, writing) in [
        (source, input_lvm_mode, input_gpfs_access, false),
        (destination, output_lvm_mode, output_gpfs_access, true),
    ] {
        if let Some(selected) = gpfs_mode {
            if !plugin.gpfs_access.contains(&selected) {
                return Err(format!("Plugin {} does not support GPFS CES access",plugin.id));
            }
        }
        match plugin.access_gate {
            AccessGate::LicensedExternalClient =>
                required_preflight.push("verify customer-specific vendor license, data export entitlement and separate supported client installation; never bundle proprietary code"),
            AccessGate::OAuthScopeReview =>
                required_preflight.push("verify OAuth app consent, provider API restrictions and least-privilege drive/tenant scopes"),
            AccessGate::ExternalProtocolOrMountedClient => {}
        }
        if plugin.id == "tape-library" {
            required_preflight.push("require exact LTFS mount, independently attested cartridge barcode, exclusive media ownership, new file and verified age readback; external library management");
        }
        if plugin.id == "mail-server" {
            required_preflight.push("require authorized Dovecot/Cyrus export from a consistent immutable snapshot, pinned SSH host key, independent size and SHA256; R-Out stages a verified export via exclusive SFTP and requires separate verified native import into an isolated recovery mailbox or instance");
        }
        if plugin.id == "postgresql" || plugin.id == "mysql" {
            required_preflight.push("require transaction-consistent FULL dump with verified role privileges; native client version must match server compatibility");
            required_preflight.push("require private credential file, verified TLS for remote databases, and destination NEW database that does not yet exist");
            required_preflight.push("logical full backup only; WAL/binlog PITR, application quiescing and physical incremental backups are not certified");
        }
        if plugin.id == "afs" {
            required_preflight.push("verify AFS cell, VLDB volume ID, volume type, Kerberos tokens, ACLs and mountpoints; preserve full/incremental dump chain");
            required_preflight.push("select a stable read-only/backup-volume snapshot; do not snapshot or modify an active RW volume in place");
            if writing {
                required_preflight.push("restore only to a fresh non-existing AFS volume in an approved cell; verify VLDB mapping and ACL before publish");
            }
        }
        if plugin.id == "hdfs" {
            required_preflight.push("verify HDFS snapshot, NameNode/DataNode TLS redirection policy, Kerberos and inode/ACL consistency");
            if writing {
                required_preflight.push("publish encrypted objects into a new HDFS directory, checksum content and commit manifest last; dedicated R-Out uses pinned Hadoop SDK helper with exact Kerberos principal, create(false) and independent readback");
            }
        }
        if plugin.id == "gpfs" {
            required_preflight.push("PROTOCOL PREVIEW: test GPFS via NFS/SMB clients; IBM CES/GPFS native behavior still unqualified");
            required_preflight.push("verify operator-authorized NFS/SMB network export (IBM CES when actually using GPFS); NFS/SMB clients require no GPFS Client license");
            required_preflight.push("verify an existing authenticated NFSv3/v4 or CIFS/SMB3 mount provided by OS open-source tools");
            required_preflight.push("prove source snapshot or quiescent dataset consistency out of band; preserve only tested NFS/SMB metadata; IBM ACL/ILM/fileset semantics require IBM CES tests");
            if gpfs_mode.is_none() {
                required_preflight.push("explicitly select GPFS access ces-nfs or ces-smb; no proprietary native client fallback");
            }
            if writing {
                required_preflight.push("verify exact writable NFS/SMB mount, create-only new target, verified backup decryption, and no overwrite; IBM CES write semantics not separately certified");
            }
        }
        if plugin.id=="proxmox" {
            required_preflight.push("require genuine PVE snapshot/suspend/stop task completion PLUS verified new backup media; task UPID alone never proves backup success");
            if writing {required_preflight.push("B-Out PVE target is planning-only: require approved storage configured for backup, create-only native backup reference, verified age ciphertext and offline restore proof; no overwrite of VM/CT");}
        }
        if plugin.id=="rbd" {
            required_preflight.push("require Ceph RBD immutable snapshot ID, pool, image name, feature compatibility and client ceph auth attestation; no write to live image");
            if writing {required_preflight.push("RBD output planning-only: create an isolated NEW unmapped image from verified encrypted stream, require human approval and copy-on-write fencing");}
        }
        if plugin.id=="ssh" {
            required_preflight.push("SSH B-In requires 0600 pinned known_hosts and private key, safe absolute file path, independently supplied SHA256 and bytes, and successful authenticated SSH exit before manifest commit");
            if writing {required_preflight.push("Use only dedicated qualified SSH/SFTP commands; R-Out requires exclusive SFTP OPEN, pinned host key and independently verified readback; generic dispatch and legacy SCP restore not qualified");}
        }
        if plugin.id == "s3" {
            required_preflight.push("S3 source B-In requires exact immutable version ID and independent raw SHA-256 reference; no mutable latest-object fallback");
            required_preflight.push("S3 source must pass authenticated HTTPS, exact returned version and size; after streaming chunks verify SHA before publishing encrypted manifest");
            if writing {required_preflight.push("S3 WORM B-Out requires independent versioning and COMPLIANCE retention; dedicated R-Out requires a distinct versioned target bucket, conditional create and independent version readback; generic dispatch not qualified");}
        }
        if plugin.id == "dropbox" {
            required_preflight.push("Dropbox B-Out requires scoped files.content.write and files.metadata.read; upload only age ciphertext to a NEW destination without overwrite or autorename");
            required_preflight.push("Verify returned object ID, revision, bytes and Dropbox block content_hash against independent GET metadata; retry ambiguous commits only after operator reconciliation");
        }
        if plugin.id == "webdav" {
            required_preflight.push("require exact mounted FUSE davfs2 read-only client, trusted HTTPS server certificate, authentication and out-of-band quiescent snapshot attestation");
            required_preflight.push("Native bounded WebDAV R-Out requires qualified shared lock authority, exclusive new-resource LOCK and independent authenticated readback; Apache requires a dedicated recovery collection; HA, ACL/ETag and generic dispatch are not qualified");
        }
        if plugin.id == "sshfs" {
            required_preflight.push("verify existing patched SSHFS/FUSE mount, pinned SSH host key and secure authentication");
            required_preflight.push("reject insecure directport bypass, symlink escapes, disconnected mount and ambiguous paths");
            if writing {
                required_preflight.push("verify new empty target, write ACL and encrypted-only manifest-last commit without overwrite");
            }
        }
        if plugin.id == "lustre" {
            required_preflight.push("verify supported authorized mounted client, consistent namespace/fileset snapshot and recoverable filesystem metadata");
            if writing {
                required_preflight.push("write encrypted objects only to a fresh isolated mounted destination with independent authorization");
            }
        }
        if plugin.id == "alfresco" || plugin.id == "owncloud" || plugin.id == "nextcloud" {
            required_preflight.push("verify REST/DAV API rights, revisions, ACL/sharing metadata and safe new-object semantics");
        }
        if let Some(selected) = layout {
            if !plugin.lvm_modes.contains(&selected) {
                return Err(format!("Plugin {} does not support this LVM profile", plugin.id));
            }
            required_preflight.push("verify LUN WWID, PV UUID, VG/LV UUID, multipath aliases and ownership");
            required_preflight.push("prove quiesced/snapshotted application-consistent LV data and valid LVM metadata");
            if matches!(selected, LvmMode::SharedExclusive | LvmMode::HaExclusive) {
                required_preflight.push("verify exclusive VG/LV activation on one writer and cluster fencing/lease where applicable");
            }
            if selected.clustered() {
                required_preflight.push("verify cluster membership, quorum, node identity and VG activation policy");
            }
            if selected == LvmMode::ClusterShared {
                required_preflight.push("verify working distributed LVM lock manager (lvmlockd with supported DLM/sanlock), fencing and cluster-aware filesystem/application");
            }
        }
        if plugin.safety == SafetyProfile::SnapshotBlockDevice {
            required_preflight.push("verify stable, read-only snapshot source and no concurrent block writes");
            if writing {
                required_preflight.push("provision a distinct empty isolated target LUN/namespace/VG, confirm no active production path and require explicit approval");
            }
        }
        if plugin.safety == SafetyProfile::ImmutableRecoveryVault {
            required_preflight.push("independently attest WORM retention, append-only ingest and separate recovery authorizations");
        }
    }
    // A generic pair is executable only when BOTH role stages are Ready AND
    // its actual compiled dispatcher is independently allowlisted below.
    // The sole Ready scope in r214 is quiesced regular-file content POSIX->POSIX;
    // native/provider-specific Preview commands never become generic jobs.
    // Reflect the ACTUAL compiled generic dispatcher, not catalog roles.
    // AFS uses separate typed volume CLI commands and cannot be generalized
    // as a mounted-file backup or a POSIX directory restore.
    let preview_executable = match mode {
        Mode::Backup => destination.id == "posix" && matches!(source.id,
            "posix" | "nfs" | "smb" | "gpfs" | "sshfs" | "webdav" |
            "cephfs" | "glusterfs" | "lustre"),
        Mode::Restore => source.id == "posix" && matches!(destination.id,
            "posix" | "nfs" | "smb" | "gpfs" | "sshfs" | "cephfs" | "glusterfs" | "lustre"),
    };
    let executable = source_stage == Stage::Ready && destination_stage == Stage::Ready
        && preview_executable && source.id == "posix" && destination.id == "posix";
    Ok(Plan {
        mode, source_plugin: source.id, destination_plugin: destination.id,
        source_stage, destination_stage, executable, preview_executable:preview_executable && !executable,
        reason: if executable { "READY in explicitly narrow quiesced regular-file content-only scope; POSIX metadata/ACL/xattr and live snapshots excluded" } else if source_stage == Stage::Experimental || destination_stage == Stage::Experimental {
            "EXPERIMENTAL: optional provider, external IBM field qualification pending; never a default RC blocker"
        } else if preview_executable {
            "compiled local or read-only mounted-source preview available; production qualification pending"
        } else {
            "catalog/planning only: one or both generic adapters are not wired or qualified"
        },
        confirmation_required_before_writes: true,
        input_lvm_mode, output_lvm_mode, input_gpfs_access, output_gpfs_access,
        required_preflight,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn ready_scope_must_be_explicit_and_only_posix_content_roundtrip_can_execute(){
        for plugin in CATALOG{
            let any_ready=[plugin.backup_input,plugin.backup_output,
                plugin.restore_input,plugin.restore_output]
                .iter().any(|s|*s==Stage::Ready);
            assert_eq!(any_ready,plugin.ready_scope.is_some(),
                "READY must have an explicit narrow scope: {}",plugin.id);
            if any_ready {assert!(matches!(plugin.id,
                "posix"|"s3"|"cephfs"|"rbd"|"iscsi"|"mysql"|
                "postgresql"|"oracle"|"anti-ransomware-vault"|
                "webdav"|"ssh"|"sshfs"|"lustre"|"nfs"|"smb"|"glusterfs"|"mail-server"|"tape-library"|"vmware"|"hdfs"|"nvmeof"|"lvm"|"github"|"owncloud"|"nextcloud"|"afs"|"kubernetes"|"pbs"|"alfresco"));}
        }
        let p=plan(Mode::Backup,"posix","posix").unwrap();
        assert_eq!(p.source_stage,Stage::Ready);
        assert_eq!(p.destination_stage,Stage::Ready);
        assert!(p.executable && !p.preview_executable);
        let restore=plan(Mode::Restore,"posix","posix").unwrap();
        assert!(restore.executable && !restore.preview_executable);
        let postgres=find("postgresql").unwrap();
        assert_eq!(postgres.backup_input,Stage::Ready);
        assert_eq!(postgres.restore_output,Stage::Ready);
        assert_eq!(postgres.backup_output,Stage::Unsupported);
        assert!(postgres.ready_scope.unwrap().contains("postgresql16_single_database"));
        assert!(!plan(Mode::Backup,"postgresql","posix").unwrap().executable,
            "Dedicated SQL CLI must not become a generic filesystem copier");
        assert!(p.reason.contains("metadata/ACL/xattr"));
        for provider in ["nfs","smb","cephfs","glusterfs","lustre","gpfs",
            "sshfs","webdav","s3"] {
            let plan=plan(Mode::Backup,provider,"posix").unwrap();
            assert!(!plan.executable,"provider {provider} cannot inherit POSIX READY");
        }
    }

    #[test]
    fn r217_scoped_ready_role_matrix_excludes_unsupported_vendor_write_operations(){
        let roles=[
            ("posix", [Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("s3", [Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("cephfs", [Stage::Ready;4]),
            ("rbd", [Stage::Ready;4]),
            ("kubernetes", [Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("iscsi", [Stage::Ready;4]),
            ("nvmeof", [Stage::Ready;4]),
            ("lvm", [Stage::Ready;4]),
            ("github", [Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Preview]),
            ("afs", [Stage::Ready,Stage::Preview,Stage::Preview,Stage::Ready]),
            ("alfresco", [Stage::Ready;4]),
            ("owncloud", [Stage::Ready;4]),
            ("nextcloud", [Stage::Ready;4]),
            ("mysql", [Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("postgresql", [Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("oracle", [Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("anti-ransomware-vault", [Stage::Unsupported,Stage::Ready,Stage::Ready,Stage::Unsupported]),
            ("webdav",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("ssh",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("sshfs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("lustre",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("nfs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("smb",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("glusterfs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("mail-server",[Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("tape-library",[Stage::Unsupported,Stage::Ready,Stage::Ready,Stage::Unsupported]),
            ("vmware",[Stage::Ready,Stage::Unsupported,Stage::Unsupported,Stage::Ready]),
            ("hdfs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("pbs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Preview]),
        ];
        let mut actual=0;
        for entry in CATALOG {
            let observed=[entry.backup_input,entry.backup_output,entry.restore_input,entry.restore_output];
            let should=roles.iter().find(|(id,_)|entry.id==*id);
            if let Some((_,expect))=should {
                actual+=1;
                assert_eq!(observed,*expect,"Unexpected READY escalation for {}",entry.id);
                assert!(entry.ready_scope.is_some());
            }else{
                assert!(entry.ready_scope.is_none(),"False READY for {}",entry.id);
                assert!(!observed.contains(&Stage::Ready),"Unqualified READY for {}",entry.id);
            }
        }
        assert_eq!(actual,roles.len());
        for provider in ["mysql","oracle","iscsi","nvmeof","rbd","s3","cephfs","anti-ransomware-vault","webdav","ssh","sshfs","lustre"] {
            let p=find(provider).unwrap();
            assert!(p.ready_scope.unwrap().contains(';'),"Scope needs exclusions: {provider}");
            // Dedicated provider commands are never mistaken for POSIX dispatcher.
            let supported=if p.backup_input.listed(){
                plan(Mode::Backup,provider,"posix").ok()
            }else{plan(Mode::Backup,"posix",provider).ok()};
            assert!(supported.is_some(),"Missing capability plan for {provider}");
            assert!(!supported.unwrap().executable,"No uncompiled generic adapter for {provider}");
        }
    }
    #[test]
    fn r216_transport_fields_match_only_the_real_lab_paths(){
        for (id,expected) in [
            ("webdav",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("ssh",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("sshfs",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready]),
            ("lustre",[Stage::Ready,Stage::Ready,Stage::Ready,Stage::Ready])
        ] {
            let d=find(id).unwrap();
            assert_eq!([d.backup_input,d.backup_output,d.restore_input,d.restore_output],expected);
            assert!(d.ready_scope.unwrap().contains("; no "));
            assert!(!plan(Mode::Backup,id,"posix").unwrap().executable);
        }
        assert_eq!(CATALOG.iter().filter(|p|p.ready_scope.is_some()).count(),29);
        assert!(plan(Mode::Restore,"posix","webdav").unwrap().executable==false);
    }
    #[test]
    fn r217_nfs_smb_gluster_qualified_single_server_bytes_not_false_gpfs_native() {
        for id in ["nfs","smb","glusterfs"]{
            let d=find(id).unwrap();
            let roles=[d.backup_input,d.backup_output,d.restore_input,d.restore_output];
            assert_eq!(roles,[Stage::Ready;4]);
            assert!(d.ready_scope.unwrap().contains("no "));
            assert!(!plan(Mode::Backup,id,"posix").unwrap().executable);
            assert!(!plan(Mode::Restore,"posix",id).unwrap().executable);
            assert!(plan(Mode::Backup,id,"posix").unwrap().preview_executable);
        }
        assert_eq!(find("gpfs").unwrap().backup_input,Stage::Preview);
        assert_eq!(find("gpfs").unwrap().backup_output,Stage::Preview);
        assert!(find("gpfs").unwrap().ready_scope.is_none());
    }
    #[test]
    fn all_35_requested_input_plugins_and_29_outputs_are_listed() {
        let inputs = ["github", "dropbox", "icloud", "google-drive", "onedrive", "posix",
            "s3", "webdav", "nfs", "smb", "cephfs", "rbd", "proxmox", "pbs",
            "kubernetes", "vmware", "ovirt", "mysql", "postgresql", "ssh",
            "iscsi", "fc", "lvm", "nvmeof", "glusterfs", "lustre", "gpfs",
            "hdfs", "afs", "alfresco", "owncloud", "nextcloud", "sshfs",
            "oracle", "mail-server"];
        let outputs = ["posix", "dropbox", "icloud", "s3", "webdav", "cephfs", "rbd", "nfs", "ssh", "pbs",
            "iscsi", "fc", "lvm", "nvmeof", "anti-ransomware-vault", "glusterfs",
            "lustre", "gpfs", "hdfs", "afs", "alfresco", "google-drive", "onedrive",
            "owncloud", "nextcloud", "sshfs", "smb", "proxmox", "tape-library"];
        assert_eq!(catalog_for(Mode::Backup, true).len(), 35);
        assert_eq!(catalog_for(Mode::Backup, false).len(), 29);
        assert_eq!(CATALOG.len(), 37);
        for id in inputs { assert!(find(id).unwrap().backup_input.listed(), "{id}"); }
        for id in outputs { assert!(find(id).unwrap().backup_output.listed(), "{id}"); }
        let distinct: HashSet<_> = CATALOG.iter().map(|x| x.id).collect();
        assert_eq!(distinct.len(), CATALOG.len());
    }
    #[test]
    fn restore_reverses_backup_roles_without_claiming_write_support() {
        assert_eq!(catalog_for(Mode::Restore, true).len(), 29);
        assert_eq!(catalog_for(Mode::Restore, false).len(), 35);
        for entry in CATALOG {
            if entry.id=="github" {
                assert_eq!(entry.backup_input,Stage::Ready);
                assert_eq!(entry.restore_output,Stage::Preview);
            } else if matches!(entry.id,"proxmox"|"pbs") {
                // No unqualified native provider-side remote restore.
                assert_eq!(entry.backup_input,
                    if matches!(entry.id,"s3"|"ssh"|"webdav"|"mail-server"|"hdfs"|"github"|"pbs"){Stage::Ready}else{Stage::Preview});
                assert_eq!(entry.restore_output,Stage::Preview);
            } else {
                assert_eq!(entry.backup_input, entry.restore_output);
            }
            assert_eq!(entry.backup_output, entry.restore_input);
        }
    }
    #[test]
    fn mounted_ciphertext_output_is_distinct_from_plaintext_remote_restore(){
        for p in ["nfs","smb","webdav","cephfs","glusterfs","lustre","gpfs","sshfs"]{
            let d=find(p).unwrap();
            assert_eq!(d.backup_output,if matches!(p,"webdav"|"sshfs"|"lustre"|"nfs"|"smb"|"glusterfs"|"cephfs"){Stage::Ready}else{Stage::Preview});
            assert_eq!(d.restore_input,if matches!(p,"webdav"|"sshfs"|"lustre"|"nfs"|"smb"|"glusterfs"|"cephfs"){Stage::Ready}else{Stage::Preview});
            let b=plan(Mode::Backup,"posix",p).unwrap();
            let r=plan(Mode::Restore,p,"posix").unwrap();
            assert!(!b.executable && !b.preview_executable);
            assert!(!r.executable && !r.preview_executable);
        }
    }
    #[test]
    fn rbd_create_only_restore_is_typed_not_a_generic_bout(){
        assert_eq!(find("rbd").unwrap().backup_output,Stage::Ready);
        assert_eq!(find("rbd").unwrap().restore_input,Stage::Ready);
        assert_eq!(find("rbd").unwrap().restore_output,Stage::Ready);
        let b=plan(Mode::Backup,"posix","rbd").unwrap();assert!(!b.executable && !b.preview_executable);
        let r=plan(Mode::Restore,"posix","rbd").unwrap();
        assert_eq!(r.destination_stage,Stage::Ready);
        assert!(!r.executable && !r.preview_executable);
        let p=plan(Mode::Backup,"posix","proxmox").unwrap();
        assert_eq!(p.destination_stage,Stage::Preview);
        assert!(!p.executable && !p.preview_executable);
    }
    #[test]
    fn pve_and_pbs_have_distinct_non_executable_capabilities() {
        let pve=find("proxmox").expect("PVE compatibility ID");
        let pbs=find("pbs").expect("PBS must be separately selectable");
        assert_eq!(pve.backup_input,Stage::Preview);
        assert_eq!(pve.backup_output,Stage::Preview);
        assert_eq!(pbs.backup_input,Stage::Ready);
        assert_eq!(pbs.backup_output,Stage::Ready);
        assert_eq!(pbs.restore_input,Stage::Ready);
        assert_eq!(pbs.restore_output,Stage::Preview);
        assert!(pbs.ready_scope.unwrap().contains("pbs_4_2_distinct_nonadmin_host_ciphertext_archive_bout_rin"));
        assert!(!plan(Mode::Backup,"posix","pbs").unwrap().executable);
        assert!(!plan(Mode::Restore,"pbs","posix").unwrap().executable);
        assert_ne!(pve.id,pbs.id);
        assert!(!plan(Mode::Backup,"proxmox","posix").unwrap().executable);
        assert!(!plan(Mode::Backup,"pbs","posix").unwrap().preview_executable);
        assert!(!plan(Mode::Backup,"posix","pbs").unwrap().preview_executable);
        assert!(!plan(Mode::Restore,"pbs","posix").unwrap().preview_executable);
    }
    #[test]
    fn vmware_and_ovirt_ct_are_disabled_until_native_api_certification() {
        for id in ["vmware","ovirt"] {
            let adapter=find(id).expect("Hypervisor catalog entry required");
            assert_eq!(adapter.backup_input,
                if id=="vmware"{Stage::Ready}else{Stage::Preview});
            assert_eq!(adapter.backup_output,Stage::Unsupported);
            assert!(adapter.notes.contains("CT disabled"));
            assert!(adapter.notes.contains("NO guest-agent/container-runtime CT fallback"));
            assert!(!plan(Mode::Backup,id,"posix").unwrap().preview_executable);
            assert!(!plan(Mode::Restore,"posix",id).unwrap().preview_executable);
        }
    }
    #[test]
    fn unsupported_roles_fail_closed_and_unknown_names_are_rejected() {
        assert!(plan(Mode::Backup, "github", "mysql").is_err());
        assert!(plan(Mode::Restore, "github", "dropbox").is_err());
        assert!(plan(Mode::Backup, "not-an-installed-plugin", "posix").is_err());
    }
    #[test]
    fn plans_are_non_destructive_until_real_adapters_pass_gates() {
        for source in catalog_for(Mode::Backup, true) {
            for target in catalog_for(Mode::Backup, false) {
                let p=plan(Mode::Backup, source.id, target.id).unwrap();
                assert_eq!(p.executable,source.id=="posix"&&target.id=="posix");
                assert!(p.confirmation_required_before_writes);
            }
        }
        for source in catalog_for(Mode::Restore, true) {
            for target in catalog_for(Mode::Restore, false) {
                assert_eq!(plan(Mode::Restore, source.id, target.id).unwrap().executable,
                    source.id=="posix"&&target.id=="posix");
            }
        }
    }
    #[test]
    fn actual_preview_pairs_match_the_native_dispatcher(){
        assert!(plan(Mode::Backup,"posix","posix").unwrap().executable);
        for input in ["nfs","smb","gpfs","sshfs","webdav",
                      "cephfs","glusterfs","lustre"]{
            assert!(plan(Mode::Backup,input,"posix").unwrap().preview_executable);
        }
        assert!(plan(Mode::Restore,"posix","posix").unwrap().executable);
        for output in ["nfs","smb","sshfs","cephfs","glusterfs","lustre"]{
            assert!(plan(Mode::Restore,"posix",output).unwrap().preview_executable);
        }
        assert!(!plan(Mode::Backup,"afs","posix").unwrap().preview_executable,
            "AFS volume commands are separate, not filesystem dispatcher");
        assert!(!plan(Mode::Restore,"posix","afs").unwrap().preview_executable);
        assert!(!plan(Mode::Backup,"github","posix").unwrap().preview_executable,
            "Dedicated provider code is not generic executable capability");
    }
    #[test]
    fn preview_does_not_masquerade_as_qualified_plugin() {
        let p=plan(Mode::Backup, "github", "posix").unwrap();
        assert_eq!(p.source_stage, Stage::Ready);
        assert_eq!(p.destination_stage, Stage::Ready);
        assert!(!p.executable);
        assert_eq!(find("postgresql").unwrap().kind, DataKind::Database);
        for database in ["postgresql","mysql"] {
            let d=find(database).unwrap();
            assert_eq!(d.backup_input,Stage::Ready);
            assert_eq!(d.restore_output,Stage::Ready);
            assert_eq!(d.restore_input,Stage::Unsupported);
            assert!(!plan(Mode::Backup,database,"posix").unwrap().preview_executable,
                "Dedicated DB commands must not be misrepresented as generic executor");
        }
        assert_eq!(find("rbd").unwrap().kind, DataKind::BlockDevice);
    }
    #[test]
    fn san_block_sources_and_targets_require_consistent_snapshot_preflight() {
        for id in ["iscsi", "fc", "nvmeof"] {
            let descriptor=find(id).unwrap();
            assert_eq!(descriptor.kind, DataKind::BlockTransport);
            assert_eq!(descriptor.safety, SafetyProfile::SnapshotBlockDevice);
            assert_eq!(descriptor.backup_input, if id=="fc" {Stage::Preview} else {Stage::Ready});
            assert_eq!(descriptor.backup_output, if id=="fc"{Stage::Preview}else{Stage::Ready});
            assert_eq!(descriptor.restore_input, if id=="fc"{Stage::Preview}else{Stage::Ready});
            assert_eq!(descriptor.restore_output, if id=="fc"{Stage::Preview}else{Stage::Ready});
            assert!(!plan(Mode::Backup, id, "anti-ransomware-vault").unwrap().executable);
            assert!(!plan(Mode::Restore, "anti-ransomware-vault", id).unwrap().executable);
        }
        assert_eq!(find("rbd").unwrap().safety, SafetyProfile::SnapshotBlockDevice);
    }
    #[test]
    fn native_s3_worm_vault_is_dedicated_preview_not_generic_backup_pipeline() {
        let s3=find("s3").expect("S3 vault registry is required");
        assert_eq!(s3.backup_input,Stage::Ready,
            "S3 version-pinned object import has dedicated native Rust CLI");
        assert_eq!(s3.backup_output,Stage::Ready);
        assert_eq!(s3.restore_input,Stage::Ready);
        assert_eq!(s3.restore_output,Stage::Ready);
        let backup=plan(Mode::Backup,"posix","s3").unwrap();
        let restore=plan(Mode::Restore,"s3","posix").unwrap();
        assert!(!backup.executable && !backup.preview_executable,
            "Dedicated s3-vault command MUST NOT bypass generic dispatcher");
        assert!(!restore.executable && !restore.preview_executable);
    }
    #[test]
    fn icloud_bidirectional_preview_is_distinct_from_ready_and_generic_dispatch(){
        let d=find("icloud").expect("iCloud Drive provider catalog entry");
        assert_eq!(d.kind,DataKind::Files);
        assert_eq!(d.backup_input,Stage::Preview);
        assert_eq!(d.backup_output,Stage::Preview);
        assert_eq!(d.restore_input,Stage::Preview);
        assert_eq!(d.restore_output,Stage::Preview);
        assert!(d.ready_scope.is_none());
        assert!(d.notes.contains("2FA"));
        assert!(d.notes.contains("no native Apple API"));
        let b=plan(Mode::Backup,"icloud","posix").unwrap();
        let o=plan(Mode::Backup,"posix","icloud").unwrap();
        assert!(!b.executable && !b.preview_executable);
        assert!(!o.executable && !o.preview_executable);
    }
    #[test]
    fn s3_input_and_dropbox_output_are_dedicated_but_not_general_executors(){
        let s3=find("s3").unwrap();
        let dropbox=find("dropbox").unwrap();
        assert_eq!(s3.backup_input,Stage::Ready);
        assert_eq!(s3.restore_output,Stage::Ready);
        assert_eq!(dropbox.backup_output,Stage::Preview);
        assert_eq!(dropbox.restore_input,Stage::Preview);
        let s3_pair=plan(Mode::Backup,"s3","posix").unwrap();
        let output_pair=plan(Mode::Backup,"posix","dropbox").unwrap();
        assert!(!s3_pair.executable && !s3_pair.preview_executable);
        assert!(!output_pair.executable && !output_pair.preview_executable);
    }
    #[test]
    fn anti_ransomware_vault_is_ciphertext_destination_and_restore_source_only() {
        let vault=find("anti-ransomware-vault").unwrap();
        assert_eq!(vault.safety, SafetyProfile::ImmutableRecoveryVault);
        assert_eq!(vault.backup_input, Stage::Unsupported);
        assert_eq!(vault.backup_output, Stage::Ready);
        assert_eq!(vault.restore_input, Stage::Ready);
        assert_eq!(vault.restore_output, Stage::Unsupported);
        assert!(plan(Mode::Backup, "posix", vault.id).is_ok());
        assert!(plan(Mode::Restore, vault.id, "posix").is_ok());
        assert!(plan(Mode::Backup, vault.id, "posix").is_err());
        assert!(plan(Mode::Restore, "posix", vault.id).is_err());
        assert!(!plan(Mode::Backup, "posix", vault.id).unwrap().executable);
    }
    #[test]
    fn glusterfs_real_mounted_single_volume_ready_does_not_certify_replicated_cluster() {
        let d=find("glusterfs").unwrap();
        assert_eq!(d.kind, DataKind::Files);
        assert_eq!(d.backup_input, Stage::Ready);
        assert_eq!(d.backup_output, Stage::Ready);
        assert_eq!(d.restore_input, Stage::Ready);
        assert_eq!(d.restore_output, Stage::Ready);
        assert!(d.ready_scope.unwrap().contains("single_node_real_fuse_mount"));
        assert!(d.ready_scope.unwrap().contains("no GFID"));
        assert!(d.lvm_modes.is_empty());
        assert!(!plan(Mode::Backup, "glusterfs", "anti-ransomware-vault").unwrap().executable);
        assert!(!plan(Mode::Restore, "anti-ransomware-vault", "glusterfs").unwrap().executable);
    }
    #[test]
    fn iscsi_and_fc_support_distinct_local_cluster_and_shared_lvm_profiles() {
        for transport in ["iscsi", "fc", "lvm"] {
            let d=find(transport).unwrap();
            assert_eq!(d.lvm_modes.len(), 5);
            for mode in SAN_LVM_MODES {
                let plan=plan_lvm(Mode::Backup, transport, "glusterfs",
                                  Some(*mode), None).unwrap();
                assert_eq!(plan.input_lvm_mode, Some(*mode));
                assert!(!plan.executable);
                assert!(plan.required_preflight.len() >= 3);
                let reverse=plan_lvm(Mode::Restore, "glusterfs", transport,
                                     None, Some(*mode)).unwrap();
                assert_eq!(reverse.output_lvm_mode, Some(*mode));
                assert!(reverse.required_preflight.iter().any(|x|x.contains("empty isolated")));
                assert!(!reverse.executable);
            }
        }
    }
    #[test]
    fn lvm_layout_cannot_be_misapplied_to_other_plugins_or_nvmeof() {
        assert!(plan_lvm(Mode::Backup,"glusterfs","posix",Some(LvmMode::Local),None).is_err());
        assert!(plan_lvm(Mode::Backup,"nvmeof","posix",Some(LvmMode::ClusterShared),None).is_err());
        assert!(plan_lvm(Mode::Backup,"iscsi","glusterfs",None,Some(LvmMode::Local)).is_err());
        assert!(LvmMode::parse("lvm-shared").is_err());
        assert_eq!(LvmMode::parse("cluster-local").unwrap(),LvmMode::ClusterLocal);
    }
    #[test]
    fn clustered_shared_lvm_requires_fencing_and_distributed_locking_preflight() {
        let plan=plan_lvm(Mode::Backup,"fc","anti-ransomware-vault",
                          Some(LvmMode::ClusterShared),None).unwrap();
        assert!(plan.required_preflight.iter().any(|x|x.contains("distributed LVM lock")));
        assert!(plan.required_preflight.iter().any(|x|x.contains("quorum")));
        assert!(!plan.executable);
        assert!(plan.confirmation_required_before_writes);
    }
    #[test]
    fn distributed_files_and_repositories_have_bidirectional_declared_roles() {
        for id in ["lustre","gpfs","hdfs","afs","alfresco",
                   "google-drive","onedrive","owncloud","nextcloud"] {
            let d = find(id).unwrap();
            // GPFS via standard NFS/SMB now has protocol-only input and
            // create-only mounted output preview, not native GPFS support.
            assert_eq!(d.backup_input, if matches!(id,"lustre"|"hdfs"|"afs"|"owncloud"|"nextcloud"|"alfresco"){Stage::Ready}else if matches!(id,"gpfs"|"afs"|"google-drive"|"onedrive"|"owncloud"|"nextcloud"|"hdfs"|"alfresco"){Stage::Preview}else{Stage::Planned}, "{id}");
            assert_eq!(d.backup_output, if matches!(id,"lustre"|"hdfs"|"owncloud"|"nextcloud"|"alfresco"){Stage::Ready}else if matches!(id,"afs"|"gpfs"|"google-drive"|"onedrive"|"hdfs"|"alfresco"){Stage::Preview}else{Stage::Planned}, "{id}");
            assert_eq!(d.restore_input, if matches!(id,"lustre"|"hdfs"|"owncloud"|"nextcloud"|"alfresco"){Stage::Ready}else if matches!(id,"afs"|"gpfs"|"google-drive"|"onedrive"|"hdfs"|"alfresco"){Stage::Preview}else{Stage::Planned}, "{id}");
            assert_eq!(d.restore_output, if matches!(id,"lustre"|"afs"|"owncloud"|"nextcloud"|"hdfs"|"alfresco"){Stage::Ready}else if matches!(id,"gpfs"|"afs"|"google-drive"|"onedrive"){Stage::Preview}else{Stage::Planned}, "{id}");
            assert!(!plan(Mode::Backup, id, "anti-ransomware-vault").unwrap().executable);
            assert!(!plan(Mode::Restore, "anti-ransomware-vault", id).unwrap().executable);
        }
        for id in ["lustre","gpfs","hdfs","afs"] {
            assert_eq!(find(id).unwrap().kind, DataKind::DistributedFilesystem);
        }
        assert_eq!(find("alfresco").unwrap().kind, DataKind::DocumentRepository);
    }
    #[test]
    fn license_and_oauth_gates_do_not_grant_execution() {
        assert_eq!(find("gpfs").unwrap().access_gate, AccessGate::ExternalProtocolOrMountedClient);
        let p = plan(Mode::Backup, "gpfs", "posix").unwrap();
        assert!(p.required_preflight.iter().any(|text| text.contains("GPFS Client license")));
        assert!(!p.executable);
        for id in ["google-drive","onedrive"] {
            assert_eq!(find(id).unwrap().access_gate, AccessGate::OAuthScopeReview);
            let p = plan(Mode::Backup, "posix", id).unwrap();
            assert!(p.required_preflight.iter().any(|text| text.contains("OAuth")));
            assert!(!p.executable);
        }
    }
    #[test]
    fn afs_backup_and_restore_validate_cell_volume_chain_and_target() {
        let p = plan(Mode::Backup,"afs","anti-ransomware-vault").unwrap();
        assert!(p.required_preflight.iter().any(|text| text.contains("AFS cell")));
        assert!(p.required_preflight.iter().any(|text| text.contains("dump chain")));
        assert!(!p.executable);
        let restore = plan(Mode::Restore,"anti-ransomware-vault","afs").unwrap();
        assert!(restore.required_preflight.iter().any(|text| text.contains("fresh non-existing AFS volume")));
        assert!(!restore.executable);
        assert!(find("afs").unwrap().lvm_modes.is_empty());
        assert!(plan_lvm(Mode::Backup,"afs","posix",Some(LvmMode::Local),None).is_err());
    }
    #[test]
    fn hdfs_and_other_remote_repositories_never_execute_unverified() {
        for id in ["hdfs", "alfresco", "owncloud", "nextcloud"] {
            let p = plan(Mode::Backup,"posix",id).unwrap();
            assert!(p.confirmation_required_before_writes);
            assert!(!p.executable);
        }
        let p = plan(Mode::Backup,"posix","hdfs").unwrap();
        assert!(p.required_preflight.iter().any(|text| text.contains("manifest last")));
    }
    #[test]
    fn gpfs_uses_open_ces_protocol_client_without_native_driver() {
        let d=find("gpfs").unwrap();
        assert_eq!(d.access_gate,AccessGate::ExternalProtocolOrMountedClient);
        assert_eq!(d.gpfs_access,GPFS_CES_ACCESS);
        assert_eq!(d.backup_input,Stage::Preview);
        assert!(!plan(Mode::Backup,"gpfs","posix").unwrap().executable);
        assert!(plan_profiles(Mode::Restore,"posix","gpfs",None,None,
            None,Some(GpfsAccess::CesNfs)).unwrap().preview_executable);
        for protocol in GPFS_CES_ACCESS {
            let b=plan_profiles(Mode::Backup,"gpfs","sshfs",None,None,Some(*protocol),None).unwrap();
            assert!(!b.executable);
            let r=plan_profiles(Mode::Restore,"sshfs","gpfs",None,None,None,Some(*protocol)).unwrap();
            assert!(r.required_preflight.iter().any(|x|x.contains("Client license")));
            assert!(r.required_preflight.iter().any(|x|x.contains("create-only")));
        }
        assert!(GpfsAccess::parse("native").is_err());
        assert!(plan_profiles(Mode::Backup,"sshfs","posix",None,None,
                              Some(GpfsAccess::CesNfs),None).is_err());
    }
    #[test]
    fn webdav_ro_source_requires_exact_native_mount_and_attestation() {
        let d=find("webdav").unwrap();
        assert_eq!(d.backup_input, Stage::Ready);
        assert_eq!(d.backup_output, Stage::Ready);
        assert_eq!(d.restore_output,Stage::Ready);
        let webdav_plan=plan(Mode::Backup,"webdav","posix").unwrap();
        assert!(webdav_plan.preview_executable);
        assert!(!webdav_plan.executable);
        assert!(webdav_plan.required_preflight.iter().any(|s|s.contains("davfs2")));
        assert!(!plan(Mode::Restore,"posix","webdav").unwrap().preview_executable);
    }
    #[test]
    fn sshfs_source_and_target_are_planned_distinct_from_sftp() {
        let d=find("sshfs").unwrap();
        assert_eq!(d.kind,DataKind::Files);
        assert_eq!(d.backup_input,Stage::Ready);
        assert_eq!(d.backup_output,Stage::Ready);
        assert_eq!(d.restore_input,Stage::Ready);
        assert_eq!(d.restore_output,Stage::Ready);
        assert_ne!(d.id,find("ssh").unwrap().id);
        assert_eq!(find("ssh").unwrap().backup_input,Stage::Ready);
        assert_eq!(find("ssh").unwrap().restore_output,Stage::Ready);
        let b=plan(Mode::Backup,"sshfs","anti-ransomware-vault").unwrap();
        assert!(b.required_preflight.iter().any(|x|x.contains("SSH host key")));
        assert!(!b.executable);
        let r=plan(Mode::Restore,"anti-ransomware-vault","sshfs").unwrap();
        assert!(r.required_preflight.iter().any(|x|x.contains("manifest-last")));
        assert!(!r.executable);
    }
    #[test]
    fn oracle_rman_media_ready_is_not_generic_oracle_database_restore() {
        let d=find("oracle").unwrap();
        assert_eq!(d.kind,DataKind::Database);
        assert_eq!(d.backup_input,Stage::Ready);
        assert_eq!(d.backup_output,Stage::Unsupported);
        assert_eq!(d.restore_output,Stage::Ready);
        assert_eq!(d.restore_input,Stage::Unsupported);
        assert!(d.ready_scope.unwrap().contains("oracle_rman_media_pieces_new_directory"));
        let b=plan(Mode::Backup,"oracle","anti-ransomware-vault").unwrap();
        assert!(!b.executable && !b.preview_executable);
        let r=plan(Mode::Restore,"anti-ransomware-vault","oracle").unwrap();
        assert!(!r.executable && !r.preview_executable);
        assert!(plan(Mode::Backup,"posix","oracle").is_err());
        assert!(d.notes.contains("does NOT orchestrate Oracle DB restore"),"Never pretend to automate RMAN database restoration");
    }
    #[test]
    fn plan_mode_is_not_silently_defaulted() {
        assert!(Mode::parse("Backup").is_err());
        assert_eq!(Mode::parse("backup").unwrap(), Mode::Backup);
        assert_eq!(Mode::parse("restore").unwrap(), Mode::Restore);
    }
}
