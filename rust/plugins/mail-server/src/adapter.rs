//! Mail-specific native export transport and staged recovery.
//! The SSH transport is shared source compiled into each signed module.
use multi_backup_core::{chunk_store::LogicalBackup,execution_policy::ExecutionLimits,protected_config};
use crate::{ssh_input,ssh_output};
use serde::Deserialize;
use sha2::{Digest,Sha256};
use std::path::Path;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailProfile {
    pub engine: MailEngine,
    pub mailbox: String,
    pub export_snapshot_attested: bool,
    pub ssh: ssh_input::Config,
    #[serde(default)] pub limits: ExecutionLimits,
}
#[derive(Debug,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum MailEngine { Dovecot, Cyrus }
impl MailEngine { fn id(&self)->&'static str { match self { Self::Dovecot=>"dovecot",Self::Cyrus=>"cyrus" } } }
fn safe_id(s:&str)->bool {
    !s.is_empty() && s.len()<=128 && s.as_bytes()[0].is_ascii_alphanumeric()
    && s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'|b'@'|b'+'))
}
impl MailProfile {
    pub fn load(path:&Path)->Result<Self>{
        let bytes=zeroize::Zeroizing::new(protected_config::read_owner_only(path,32_768)?);
        let profile:Self=serde_json::from_slice(&bytes)?;
        profile.validate()?;
        Ok(profile)
    }
    fn validate(&self)->Result<()> {
        self.limits.validate()?;
        if !self.export_snapshot_attested||!safe_id(&self.mailbox){
            return Err("Mailbox export needs explicit snapshot attestation and safe mailbox ID".into());
        }
        Ok(())
    }
}
pub fn backup_mail(profile:&MailProfile,root:&Path,identity:&Path,label:&str)->Result<LogicalBackup>{
    profile.validate()?;
    ssh_input::backup_file_with_limits(&profile.ssh,root,identity,label,
        &format!("mailboxes/{}/{}",profile.engine.id(),hex::encode(Sha256::digest(profile.mailbox.as_bytes()))),&profile.limits)
}
/// Stage an authenticated native mailbox export on an explicitly selected
/// recovery server; native Dovecot/Cyrus import is a separate operator step.
pub fn stage_mail_restore(profile:&MailProfile,destination:&mut ssh_output::Config,
    new_name:&str,root:&Path,identity:&Path,id:&str,confirm:&str)->Result<serde_json::Value>{
    profile.validate()?;
    if !new_name.ends_with(".tar")||profile.ssh.expected_bytes>8*1024*1024{return Err("Mail recovery requires a new native .tar export name and bounded 8 MiB profile".into());}
    let path=format!("{}/{}",destination.remote_directory,new_name);
    let engine=profile.engine.id();
    if confirm!=format!("NEW-MAIL:{}:{}:{}:{}:{}:{}",engine,profile.mailbox,
        destination.host,destination.port,destination.user,path){
        return Err("Confirm exact mail engine, source mailbox, recovery host, account and path".into());
    }
    if let Some(rate)=profile.limits.max_transfer_bytes_per_sec{
        destination.max_transfer_bps=Some(destination.max_transfer_bps.map_or(rate,|old|old.min(rate)));
    }
    let ns=format!("mailboxes/{}/{}",engine,hex::encode(Sha256::digest(profile.mailbox.as_bytes())));
    let target=format!("NEW-SFTP:{}:{}:{}:{}",destination.host,destination.port,destination.user,path);
    let mut receipt=ssh_output::restore_pinned_source(&profile.ssh,destination,new_name,
        root,identity,id,&ns,&target)?;
    receipt["provider"]=serde_json::json!("mail-server");
    receipt["engine"]=serde_json::json!(engine);
    receipt["mailbox"]=serde_json::json!(profile.mailbox);
    receipt["native_import_required"]=serde_json::json!(true);
    receipt["mailbox_restored"]=serde_json::json!(false);
    Ok(receipt)
}
