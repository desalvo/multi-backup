//! Task ABI v1 supplements the existing manifest/probe ABI. The role and
//! opaque request are supplied by an authorized local caller; no secrets are
//! passed in argv or captured by diagnostics. The worker is NOT an OS sandbox.
pub const MAX_REQUEST:usize=64*1024;
pub const MAX_RECEIPT:usize=64*1024;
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
/// Task ABI v2: bounded JSON operational receipt, never diagnostics.
/// Caller-owned buffers are disjoint and may not be retained.
pub type ExecuteV2=unsafe extern "C" fn(u32,*const u8,usize,*mut u8,usize,*mut usize)->i32;
/// # Safety
/// Caller provides a writable buffer of cap bytes and writable out_len.
pub unsafe fn encode_receipt(value:&serde_json::Value,out:*mut u8,cap:usize,out_len:*mut usize)->i32{
    if out.is_null()||out_len.is_null()||cap==0||cap>MAX_RECEIPT||!value.is_object(){return 2;}
    let Ok(bytes)=serde_json::to_vec(value) else{return 3;};
    if bytes.is_empty()||bytes.len()>cap{return 3;}
    unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());*out_len=bytes.len();}
    0
}
pub fn decode_receipt(bytes:&[u8])->Result<serde_json::Value,&'static str>{
    if bytes.is_empty()||bytes.len()>MAX_RECEIPT{return Err("Invalid task receipt size");}
    let value:serde_json::Value=serde_json::from_slice(bytes).map_err(|_|"Invalid task receipt JSON")?;
    if !value.is_object(){return Err("Expected task receipt object");}
    Ok(value)
}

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

#[cfg(test)]mod receipt_tests{
    use super::*;
    #[test]fn bounded_object_only(){
        let mut buf=[0u8;64];let mut len=0;
        let value=serde_json::json!({"success":true});
        assert_eq!(unsafe{encode_receipt(&value,buf.as_mut_ptr(),buf.len(),&mut len)},0);
        assert_eq!(decode_receipt(&buf[..len]).unwrap(),value);
        assert!(decode_receipt(b"[]").is_err());
        assert!(decode_receipt(&vec![0;MAX_RECEIPT+1]).is_err());
        assert_ne!(unsafe{encode_receipt(&value,buf.as_mut_ptr(),2,&mut len)},0);
    }
}
