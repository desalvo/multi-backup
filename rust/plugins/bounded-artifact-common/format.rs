//! Bounded structural inspection only. No extraction or live service access.
use std::{collections::BTreeMap,io::{Cursor,Read}};
use serde_json::Value;
use sha2::{Digest,Sha256};
use zeroize::Zeroizing;
type Res<T>=crate::Res<T>;
type Members=BTreeMap<String,Zeroizing<Vec<u8>>>;
const MAX:usize=8*1024*1024;
fn safe(s:&str,xen:bool)->bool{
 !s.is_empty()&&s.len()<=1024&&!s.starts_with('/')&&!s.contains('\\')&&s.split('/').all(|c|
 !c.is_empty()&&c!="."&&c!=".."&&!c.chars().any(|v|v.is_control())&&
 (!c.contains(':')||(xen&&c.strip_prefix("Ref:").is_some_and(|n|!n.is_empty()&&n.bytes().all(|b|b.is_ascii_digit())))))
}
fn members(data:&[u8],xen:bool)->Res<Members>{
 let mut archive=tar::Archive::new(Cursor::new(data));let mut out=Members::new();let mut total=0usize;
 for item in archive.entries()?{
  let mut e=item?;let p=e.path()?.into_owned();let raw=p.to_str().ok_or("Non-UTF8 TAR member")?;
  let n=raw.strip_prefix("./").unwrap_or(raw).trim_end_matches('/').to_owned();
  if !safe(&n,xen)||out.contains_key(&n)||out.len()>=4096{return Err("Unsafe or duplicate TAR member".into());}
  let k=e.header().entry_type();if !k.is_file()&&!k.is_dir(){return Err("Special TAR member".into());}
  let size=usize::try_from(e.size())?;total=total.checked_add(size).ok_or("Size overflow")?;
  if total>MAX||k.is_dir()&&size!=0{return Err("TAR inspection limit".into());}
  let mut bytes=Zeroizing::new(Vec::new());
  e.by_ref().take((size+1) as u64).read_to_end(&mut bytes)?;
  if bytes.len()!=size{return Err("TAR member truncated".into());}out.insert(n,bytes);
 }Ok(out)
}
fn get<'a>(m:&'a Members,n:&str)->Res<&'a [u8]>{
 let b=m.get(n).ok_or("Missing member")?;if b.is_empty(){return Err("Empty required member".into());}Ok(b.as_slice())
}
fn object(b:&[u8])->Res<Value>{
 if b.len()>1024*1024{return Err("JSON too large".into());}
 let v:Value=serde_json::from_slice(b)?;if !v.is_object(){return Err("Object required".into());}Ok(v)
}
fn descriptor(m:&Members,v:&Value)->Res<()>{
 let h=v.get("digest").and_then(Value::as_str).and_then(|d|d.strip_prefix("sha256:")).ok_or("SHA256 required")?;
 if h.len()!=64||!h.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Bad digest".into());}
 let b=get(m,&format!("blobs/sha256/{h}"))?;
 if v.get("size").and_then(Value::as_u64)!=Some(b.len() as u64)||hex::encode(Sha256::digest(b))!=h{return Err("Descriptor mismatch".into());}Ok(())
}
fn tar_check(id:&str,data:&[u8])->Res<()>{
 let m=members(data,id=="xen")?;
 match id{
 "opensearch"=>{if get(&m,"index.latest")?.len()!=8||!m.iter().any(|(n,b)|n.strip_prefix("index-").is_some_and(|v|!v.is_empty()&&v.bytes().all(|x|x.is_ascii_digit()))&&!b.is_empty())||!m.iter().any(|(n,b)|n.starts_with("indices/")&&!b.is_empty()){return Err("Snapshot layout required".into());}}
 "cassandra"=>{get(&m,"schema.cql")?;if !m.iter().any(|(n,b)|!b.is_empty()&&n.strip_suffix("-Data.db").is_some_and(|p|get(&m,&format!("{p}-Statistics.db")).is_ok())){return Err("Paired SSTable components required".into());}}
 "influxdb"=>{let mut manifests=m.iter().filter(|(n,_)|n.ends_with(".manifest"));let (_,b)=manifests.next().ok_or("Missing manifest")?;object(b)?;if manifests.next().is_some()||!m.iter().any(|(n,b)|n.ends_with(".tar.gz")&&b.starts_with(&[0x1f,0x8b])){return Err("Manifest and gzip payload required".into());}}
 "xen"=>{if !get(&m,"ova.xml")?.windows(7).any(|b|b==b"<value>")||!m.iter().any(|(n,b)|n.starts_with("Ref:")&&n.contains('/')&&!b.is_empty()){return Err("XVA metadata and chunks required".into());}}
 "container"=>{let raw=get(&m,"manifest.json")?;if raw.len()>1024*1024{return Err("Manifest too large".into());}
 let list:Vec<Value>=serde_json::from_slice(raw)?;if list.len()!=1{return Err("Exactly one image required".into());}
 let v=&list[0];let c=v.get("Config").and_then(Value::as_str).ok_or("Missing config")?;
 if !safe(c,false){return Err("Unsafe config".into());}object(get(&m,c)?)?;
 let layers=v.get("Layers").and_then(Value::as_array).ok_or("Missing layers")?;
 if layers.is_empty()||layers.len()>256{return Err("Layer count outside scope".into());}
 for l in layers{let n=l.as_str().ok_or("Invalid layer")?;if !safe(n,false){return Err("Unsafe layer".into());}get(&m,n)?;}}
 "registry"=>{if object(get(&m,"oci-layout")?)?.get("imageLayoutVersion").and_then(Value::as_str)!=Some("1.0.0"){return Err("OCI layout required".into());}
 let index=object(get(&m,"index.json")?)?;let list=index.get("manifests").and_then(Value::as_array).ok_or("Missing manifests")?;
 if index.get("schemaVersion").and_then(Value::as_u64)!=Some(2)||list.is_empty()||list.len()>256{return Err("Invalid index".into());}
 for d in list{descriptor(&m,d)?;}for(n,b)in &m{if let Some(h)=n.strip_prefix("blobs/sha256/"){if h.len()!=64||hex::encode(Sha256::digest(b.as_slice()))!=h{return Err("Blob mismatch".into());}}}}
 _=>return Err("Unknown format".into()),
 }Ok(())
}
fn qcow(data:&[u8])->Res<()>{
 if data.len()<104||!data.starts_with(b"QFI\xfb"){return Err("QCOW2 header required".into());}
 let a=|n:usize|u32::from_be_bytes(data[n..n+4].try_into().unwrap());
 let b=|n:usize|u64::from_be_bytes(data[n..n+8].try_into().unwrap());
 let ver=a(4);let bits=a(20);let size=b(24);
 if !matches!(ver,2|3)||b(8)!=0||a(16)!=0||!(9..=21).contains(&bits)||size==0||size>1024*1024*1024*1024||a(32)!=0||
 (ver==3&&(b(72)!=0||a(100)<104||a(100) as usize>data.len())){return Err("Unsupported, encrypted or externally backed QCOW2".into());}Ok(())
}
fn vhdx(data:&[u8])->Res<()>{
 if !data.starts_with(b"vhdxfile")||[65536usize,131072].iter().any(|&p|data.get(p..p+4)!=Some(b"head".as_slice()))||
 [196608usize,262144].iter().any(|&p|data.get(p..p+4)!=Some(b"regi".as_slice())){return Err("VHDX signatures required".into());}Ok(())
}
fn bundle(data:&[u8])->Res<()>{
 let end=data.windows(2).position(|b|b==b"\n\n").filter(|p|*p<=65536).ok_or("Bundle header required")?;
 let mut lines=std::str::from_utf8(&data[..end])?.lines();let ver=lines.next().ok_or("Version required")?;
 if !matches!(ver,"# v2 git bundle"|"# v3 git bundle"){return Err("Bundle v2/v3 required".into());}
 let mut refs=0;for line in lines{
 if line=="@object-format=sha1"||line=="@object-format=sha256"{if ver!="# v3 git bundle"{return Err("Invalid capability".into());}continue;}
 let(h,r)=line.split_once(' ').ok_or("Ref required")?;
 if !matches!(h.len(),40|64)||!h.bytes().all(|b|b.is_ascii_hexdigit())||!(r=="HEAD"||r.starts_with("refs/"))||r.chars().any(|c|c.is_control()||c.is_whitespace())||r.contains(".."){return Err("Standalone bundle required".into());}
 refs+=1;if refs>4096{return Err("Ref limit".into());}}
 if refs==0||data.get(end+2..end+6)!=Some(b"PACK".as_slice()){return Err("Missing pack".into());}Ok(())
}
fn mbox(data:&[u8])->Res<()>{
 if data.contains(&0)||!data.ends_with(b"\n"){return Err("LF mbox required".into());}
 let mut messages=0usize;let mut headers=false;let mut fields=0usize;
 for line in data.split(|b|*b==b'\n'){
 if line.starts_with(b"From "){if headers||line.len()<12{return Err("Invalid delimiter".into());}messages+=1;if messages>4096{return Err("Message limit".into());}headers=true;fields=0;continue;}
 if messages==0{return Err("Missing initial delimiter".into());}
 if headers{if line.is_empty(){if fields==0{return Err("Missing headers".into());}headers=false;}
 else if line.first().is_some_and(|b|matches!(*b,b' '|b'\t')){if fields==0{return Err("Invalid continuation".into());}}
 else{let pos=line.iter().position(|b|*b==b':').ok_or("Invalid header")?;if pos==0||!line[..pos].iter().all(|b|b.is_ascii_alphanumeric()||*b==b'-'){return Err("Invalid header name".into());}fields+=1;}}
 }if headers||messages==0{return Err("Incomplete mbox".into());}Ok(())
}
pub fn validate(id:&str,data:&[u8])->Res<()>{
 if data.is_empty()||data.len()>MAX{return Err("Artifact exceeds bound".into());}
 match id{"openstack"=>qcow(data),"hyperv"=>vhdx(data),"bitbucket"=>bundle(data),"imap"=>mbox(data),
 "opensearch"|"cassandra"|"influxdb"|"xen"|"container"|"registry"=>tar_check(id,data),_=>Err("Unknown provider".into())}
}
