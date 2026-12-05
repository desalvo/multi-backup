//! Native pCloud OAuth API, fixed regional origin, numeric user/folder/file.
use crate::adapter::linux::{self as a,Provider,Object};
use serde::Deserialize;
use serde_json::Value;
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Config{region:String,user_id:u64,folder_id:u64,write_privilege_attested:bool}
pub(crate) struct Client{c:Config,origin:&'static str,auth:Zeroizing<String>,agent:ureq::Agent,write:bool}
fn origin(c:&Config)->Result<&'static str>{
    if c.user_id==0||c.folder_id==0{return Err("Explicit pCloud user and non-root folder ID required".into());}
    match c.region.as_str(){"eu"=>Ok("https://eapi.pcloud.com"),"us"=>Ok("https://api.pcloud.com"),_=>Err("Unknown pCloud region".into())}
}
fn result(r:ureq::Response)->Result<Value>{let v=a::json_response(r)?;if v["result"].as_u64()!=Some(0){return Err("pCloud API returned failure".into());}Ok(v)}
fn object(v:&Value,parent:u64)->Result<Object>{
    let id=v["fileid"].as_u64().filter(|v|*v>0).ok_or("Missing pCloud file ID")?;
    let hash=v["hash"].as_u64().ok_or("Missing pCloud content hash version")?;
    let name=v["name"].as_str().filter(|s|a::name_ok(s)).ok_or("Invalid pCloud filename")?;
    if v["isfolder"]!=false||v["ismine"]!=true||v["isshared"]!=false||
        v["parentfolderid"].as_u64()!=Some(parent)||v.get("deletedfileid").is_some(){
        return Err("pCloud file is not in selected dedicated folder".into());
    }
    Ok(Object{id:id.to_string(),version:hash.to_string(),name:name.into(),bytes:v["size"].as_u64().ok_or("Missing pCloud size")?})
}
fn content_url(v:&Value)->Result<String>{
    let host=v["hosts"].as_array().and_then(|x|x.first()).and_then(Value::as_str).ok_or("Missing pCloud download host")?;
    // Only vendor-controlled DNS suffix, HTTPS, no arbitrary returned host.
    let prefix=host.strip_suffix(".pcloud.com").ok_or("Unapproved pCloud download host")?;
    if prefix.is_empty()||prefix.len()>63||!prefix.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-'){return Err("Invalid pCloud download host".into());}
    let path=v["path"].as_str().ok_or("Missing pCloud download path")?;
    if !path.starts_with('/')||path.starts_with("//")||path.len()>4096||path.contains('\\')||path.chars().any(char::is_control){return Err("Invalid pCloud download path".into());}
    let u=url::Url::parse(&format!("https://{host}{path}"))?;
    if u.host_str()!=Some(host)||u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.fragment().is_some()||u.port().is_some(){return Err("Invalid pCloud download origin".into());}
    Ok(u.into())
}
impl Client{
    fn get(&self,method:&str,params:&[(&str,&str)])->Result<Value>{
        let mut req=self.agent.get(&format!("{}/{}",self.origin,method)).set("Authorization",&self.auth);
        for (k,v) in params{req=req.query(k,v);}
        result(req.call().map_err(|_|"pCloud authenticated API failed")?)
    }
    fn folder(&self)->Result<Value>{
        let v=self.get("listfolder",&[("folderid",&self.c.folder_id.to_string()),("recursive","0"),("nofiles","0")])?;
        let m=v.get("metadata").ok_or("Missing pCloud folder metadata")?;
        if m["folderid"].as_u64()!=Some(self.c.folder_id)||m["isfolder"]!=true||m["ismine"]!=true||m["isshared"]!=false||
            !m["contents"].is_array(){return Err("Dedicated pCloud owned unshared folder required".into());}
        Ok(m.clone())
    }
}
impl Provider for Client{
    fn connect(config:&[u8],token:&str,write:bool)->Result<Self>{
        let c:Config=serde_json::from_slice(config)?;let origin=origin(&c)?;
        if write&&!c.write_privilege_attested{return Err("Explicit dedicated pCloud write authority required".into());}
        let s=Self{c,origin,auth:Zeroizing::new(format!("Bearer {token}")),agent:a::agent(),write};
        if s.get("userinfo",&[])?["userid"].as_u64()!=Some(s.c.user_id){return Err("pCloud user ID mismatch".into());}
        s.folder()?;Ok(s)
    }
    fn confirmation(&self,name:&str)->String{format!("NEW-PCLOUD:{}:{}:{}:{}",self.c.region,self.c.user_id,self.c.folder_id,name)}
    fn lookup(&self,name:&str,id:Option<&str>)->Result<Option<Object>>{
        let folder=self.folder()?;let items=folder["contents"].as_array().ok_or("Missing folder contents")?;
        let matched:Vec<_>=items.iter().filter(|m|m["name"].as_str().is_some_and(|s|s.eq_ignore_ascii_case(name))).collect();
        if matched.is_empty(){return Ok(None);}
        if matched.len()!=1||matched[0]["name"].as_str()!=Some(name){return Err("Ambiguous pCloud name".into());}
        let o=object(matched[0],self.c.folder_id)?;
        if id.is_some_and(|s|a::number(s).is_none()||s!=o.id){return Err("pCloud file ID mismatch".into());}
        let stat=self.get("stat",&[("fileid",&o.id)])?;
        if object(&stat["metadata"],self.c.folder_id)?!=o{return Err("pCloud stat/list disagreement".into());}
        Ok(Some(o))
    }
    fn download(&self,o:&Object)->Result<ureq::Response>{
        let v=self.get("getfilelink",&[("fileid",&o.id),("forcedownload","1")])?;
        let link=Zeroizing::new(content_url(&v)?);
        // The returned capability URL is used without the OAuth header.
        self.agent.get(&link).set("Accept-Encoding","identity").call().map_err(|_|"pCloud content download failed".into())
    }
    fn create(&self,name:&str,data:&[u8])->Result<Object>{
        if !self.write{return Err("Read role cannot create".into());}
        let folder=self.c.folder_id.to_string();
        let (kind,body)=a::multipart(&[("folderid",&folder),("nopartial","1"),("renameifexists","1")],name,data)?;
        let v=result(self.agent.post(&format!("{}/uploadfile",self.origin)).set("Authorization",&self.auth)
            .set("Content-Type",&kind).send_bytes(&body).map_err(|_|"pCloud upload uncertain; inspect target")?)?;
        let rows=v["metadata"].as_array().filter(|x|x.len()==1).ok_or("Uncertain pCloud upload metadata")?;
        let o=object(&rows[0],self.c.folder_id)?;
        if o.name!=name||o.bytes!=data.len() as u64||v["fileids"].as_array().filter(|x|x.len()==1).and_then(|x|x[0].as_u64())!=a::number(&o.id){
            return Err("pCloud upload renamed or uncertain; inspect target; no retry".into());
        }
        Ok(o)
    }
}
#[cfg(test)]mod tests{
    use super::*;use serde_json::json;
    #[test]fn region_and_redirect_boundaries(){
        assert_eq!(origin(&Config{region:"eu".into(),user_id:1,folder_id:2,write_privilege_attested:false}).unwrap(),"https://eapi.pcloud.com");
        for host in ["evil.invalid","pcloud.com.evil.invalid","pcloud.com","x.pcloud.com@evil.invalid","x.y.pcloud.com"]{
            assert!(content_url(&json!({"hosts":[host],"path":"/token/file"})).is_err());
        }
        assert!(content_url(&json!({"hosts":["c63.pcloud.com"],"path":"/token/file"})).is_ok());
        assert!(content_url(&json!({"hosts":["c63.pcloud.com"],"path":"//evil.invalid/file"})).is_err());
    }
}
