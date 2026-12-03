//! Task ABI v1 supplements the existing manifest/probe ABI. The role and
//! opaque request are supplied by an authorized local caller; no secrets are
//! passed in argv or captured by diagnostics. The worker is NOT an OS sandbox.
pub const MAX_REQUEST:usize=64*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u32)]
pub enum Role{BackupInput=1,BackupOutput=2,RestoreInput=3,RestoreOutput=4}
impl Role{
    pub fn parse(s:&str)->Option<Self>{match s{
        "b-in"=>Some(Self::BackupInput),"b-out"=>Some(Self::BackupOutput),
        "r-in"=>Some(Self::RestoreInput),"r-out"=>Some(Self::RestoreOutput),_=>None
    }}
    pub fn as_str(self)->&'static str{match self{
        Self::BackupInput=>"b-in",Self::BackupOutput=>"b-out",Self::RestoreInput=>"r-in",Self::RestoreOutput=>"r-out"
    }}
}
/// A module must read at most len bytes, never retain ptr and never unwind
/// across the ABI. Status 0 = success; any other status fails closed.
pub type ExecuteV1=unsafe extern "C" fn(role:u32,ptr:*const u8,len:usize)->i32;

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn stable_role_contract(){
        for (i,s) in ["b-in","b-out","r-in","r-out"].into_iter().enumerate(){
            let role=Role::parse(s).unwrap();assert_eq!(role as u32,i as u32+1);assert_eq!(role.as_str(),s);
        }
        assert!(Role::parse("admin").is_none());
    }
}
