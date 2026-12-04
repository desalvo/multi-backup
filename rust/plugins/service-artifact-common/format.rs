//! Narrow structural checks of operator-produced service artifacts. No live restore.
use std::{io::{Read,Cursor},collections::BTreeMap};
use zeroize::Zeroizing;
use serde_json::Value;
use sha2::{Digest,Sha256};
type Res<T>=crate::Res<T>;
fn tar_check(id:&str,data:&[u8])->Res<()>{
 let mut a=tar::Archive::new(Cursor::new(data));let mut m=BTreeMap::<String,Zeroizing<Vec<u8>>>::new();let mut total=0u64;
 for entry in a.entries()?{
  let mut e=entry?;let p=e.path()?.into_owned();let raw=p.to_str().ok_or("Non-UTF8 member")?;
  let n=raw.strip_prefix("./").unwrap_or(raw).trim_end_matches('/').to_owned();
  if !crate::adapter::safe_member(&n)||m.contains_key(&n)||m.len()>=4096{return Err("Unsafe or duplicate member".into());}
  let k=e.header().entry_type();if !k.is_file()&&!k.is_dir(){return Err("Special TAR member".into());}
  let len=e.size();total=total.checked_add(len).ok_or("Size overflow")?;if total>8*1024*1024||k.is_dir()&&len!=0{return Err("Inspection limit".into());}
  let mut b=Zeroizing::new(Vec::new());e.by_ref().take(len+1).read_to_end(&mut b)?;if b.len() as u64!=len{return Err("Truncated member".into());}m.insert(n,b);
 }
 let has=|n:&str|m.get(n).is_some_and(|b|!b.is_empty());
 match id{
 "ad"=>{if !has("backup.txt")||!has("private/sam.ldb")||!has("etc/smb.conf"){return Err("Samba domain backup layout required".into());}}
 "gworkspace"=>{if !m.iter().any(|(n,b)|!b.is_empty()&&(n.starts_with("Takeout/Drive/")||n.starts_with("Takeout/Mail/")||n.starts_with("Takeout/Calendar/"))){return Err("Google Takeout export required".into());}}
 "cmis"=>{
 let raw=m.get("cmis-object.json").ok_or("Missing CMIS metadata")?;if raw.len()>65536{return Err("Metadata too large".into());}
 let v:Value=serde_json::from_slice(raw)?;let prop=v.get("properties").and_then(Value::as_object).ok_or("CMIS properties required")?;
 for k in ["cmis:objectId","cmis:objectTypeId","cmis:name"]{if prop.get(k).and_then(|v|v.get("value")).and_then(Value::as_str).is_none_or(|v|v.is_empty()||v.len()>4096){return Err("Required CMIS property missing".into());}}
 if prop.get("cmis:baseTypeId").and_then(|v|v.get("value")).and_then(Value::as_str)!=Some("cmis:document"){return Err("Only document content export supported".into());}
 let content=m.get("content.bin").filter(|b|!b.is_empty()).ok_or("Missing content")?;
 if v.get("content_sha256").and_then(Value::as_str)!=Some(hex::encode(Sha256::digest(content.as_slice())).as_str())||v.get("content_bytes").and_then(Value::as_u64)!=Some(content.len() as u64){return Err("CMIS content mismatch".into());}
 }
 _=>return Err("Unknown format".into()),
 }Ok(())
}
pub fn validate(id:&str,data:&[u8])->Res<()>{
 if data.is_empty()||data.len()>8*1024*1024{return Err("Artifact size outside scope".into());}
 match id{
 "mssql"=>{if data.len()<1024||!data.starts_with(b"TAPE"){return Err("SQL Server MTF backup signature required".into());}Ok(())}
 "m365"=>{if data.len()<512||!data.starts_with(b"!BDN")||data.get(8..10)!=Some(b"SM".as_slice()){return Err("PST header required".into());}Ok(())}
 "ad"|"gworkspace"|"cmis"=>tar_check(id,data),
 _=>Err("Unknown format".into()),
 }
}
