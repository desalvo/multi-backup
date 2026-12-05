//! Native Seafile repository token API. No account-wide token or sharing links.
use crate::adapter::linux::{self as a,Provider,Object};
use serde::Deserialize;
use serde_json::Value;
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
#[derive(Deserialize)]#[serde(deny_unknown_fields)]
struct Config{origin:String,repo_id:String,directory:String}
pub(crate) struct Client{c:Config,auth:Zeroizing<String>,agent:ureq::Agent,write:bool}
fn uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_hexdigit()})}
fn digest(s:&str)->bool{s.len()==40&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn validate(c:&Config)->Result<()>{
    let u=url::Url::parse(&c.origin)?;
    if u.scheme()!="https"||u.host_str().is_none()||u.path()!="/"||!u.username().is_empty()||u.password().is_some()||
       u.query().is_some()||u.fragment().is_some()||u.as_str().trim_end_matches('/')!=c.origin||
       !uuid(&c.repo_id)||c.directory.len()>768||
       !c.directory.strip_prefix('/').is_some_and(|s|!s.is_empty()&&s.split('/').all(a::name_ok)){
        return Err("Canonical HTTPS origin, UUID library and dedicated directory required".into());
    }
    Ok(())
}
fn capability(c:&Config,v:&Value,upload:bool)->Result<String>{
    let s=v.as_str().ok_or("Missing Seafile capability URL")?;
    let u=url::Url::parse(s)?;let origin=url::Url::parse(&c.origin)?;
    if u.scheme()!="https"||u.origin()!=origin.origin()||!u.username().is_empty()||u.password().is_some()||u.fragment().is_some()||
       u.as_str()!=s||u.query().is_some(){return Err("Seafile capability must use canonical same-origin HTTPS".into());}
    let path=u.path();let prefix=if upload{"/seafhttp/upload-api/"}else{"/seafhttp/files/"};
    let suffix=path.strip_prefix(prefix).ok_or("Unapproved Seafile capability path")?;
    let mut parts=suffix.split('/');
    if !parts.next().is_some_and(uuid){return Err("Invalid Seafile capability token".into());}
    if upload{if parts.next().is_some(){return Err("Unexpected upload capability path".into());}}
    else{if !parts.next().is_some_and(a::name_ok)||parts.next().is_some(){return Err("Unexpected download capability filename".into());}}
    Ok(u.into())
}
fn object(v:&Value)->Result<Object>{
    let id=v["id"].as_str().filter(|x|digest(x)).ok_or("Missing Seafile content ID")?;
    let name=v["name"].as_str().filter(|s|a::name_ok(s)).ok_or("Invalid Seafile name")?;
    if v["type"]!="file"{return Err("Expected Seafile file".into());}
    Ok(Object{id:id.into(),version:id.into(),name:name.into(),bytes:v["size"].as_u64().ok_or("Missing Seafile size")?})
}
impl Client{
    fn get(&self,method:&str,params:&[(&str,&str)])->Result<Value>{
        let mut req=self.agent.get(&format!("{}/api/v2.1/via-repo-token/{method}/",self.c.origin)).set("Authorization",&self.auth);
        for (k,v) in params{req=req.query(k,v);}
        a::json_response(req.call().map_err(|_|"Seafile repository API failed")?)
    }
    fn dir(&self)->Result<Value>{
        let v=self.get("dir",&[("path",&self.c.directory),("recursive","0")])?;
        if v["user_perm"].as_str()!=Some(if self.write{"rw"}else{"r"})||
           !v["dir_id"].as_str().is_some_and(digest)||!v["dirent_list"].is_array(){
            return Err("Seafile role-specific library permissions or directory mismatch".into());
        }
        Ok(v)
    }
    fn path(&self,name:&str)->String{format!("{}/{}",self.c.directory,name)}
}
impl Provider for Client{
    fn connect(config:&[u8],token:&str,write:bool)->Result<Self>{
        let c:Config=serde_json::from_slice(config)?;validate(&c)?;
        let s=Self{c,auth:Zeroizing::new(format!("Token {token}")),agent:a::agent(),write};
        if s.get("repo-info",&[])?["repo_id"].as_str()!=Some(s.c.repo_id.as_str()){return Err("Seafile repository ID mismatch".into());}
        s.dir()?;Ok(s)
    }
    fn confirmation(&self,name:&str)->String{format!("NEW-SEAFILE:{}:{}:{}:{}",self.c.origin,self.c.repo_id,self.c.directory,name)}
    fn lookup(&self,name:&str,id:Option<&str>)->Result<Option<Object>>{
        let v=self.dir()?;let items=v["dirent_list"].as_array().ok_or("Missing Seafile directory entries")?;
        let matched:Vec<_>=items.iter().filter(|m|m["name"].as_str().is_some_and(|s|s.eq_ignore_ascii_case(name))).collect();
        if matched.is_empty(){return Ok(None);}
        if matched.len()!=1||matched[0]["name"].as_str()!=Some(name){return Err("Ambiguous Seafile name".into());}
        let o=object(matched[0])?;
        if id.is_some_and(|s|s!=o.id){return Err("Seafile content ID mismatch".into());}
        Ok(Some(o))
    }
    fn download(&self,o:&Object)->Result<ureq::Response>{
        let v=self.get("download-link",&[("path",&self.path(&o.name))])?;
        let url=Zeroizing::new(capability(&self.c,&v,false)?);
        self.agent.get(&url).set("Accept-Encoding","identity").call().map_err(|_|"Seafile content download failed".into())
    }
    fn create(&self,name:&str,data:&[u8])->Result<Object>{
        if !self.write{return Err("Read role cannot create".into());}
        let v=self.get("upload-link",&[("path",&self.c.directory),("from","api"),("replace","0")])?;
        let link=Zeroizing::new(capability(&self.c,&v,true)?);
        let (kind,body)=a::multipart(&[("parent_dir",&self.c.directory),("replace","0")],name,data)?;
        // Capability already authorizes this exact upload; never forward library token.
        let v=a::json_response(self.agent.post(&link).query("ret-json","1").set("Content-Type",&kind)
            .send_bytes(&body).map_err(|_|"Seafile upload uncertain; inspect target")?)?;
        let row=v.as_array().filter(|x|x.len()==1).and_then(|x|x.first()).ok_or("Uncertain Seafile upload receipt")?;
        let id=row["id"].as_str().filter(|s|digest(s)).ok_or("Missing created Seafile ID")?;
        if row["name"].as_str()!=Some(name)||row["size"].as_u64()!=Some(data.len() as u64){
            return Err("Seafile renamed or uncertain target; inspect; no retry".into());
        }
        Ok(Object{id:id.into(),version:id.into(),name:name.into(),bytes:data.len() as u64})
    }
}
#[cfg(test)]mod tests{
    use super::*;use serde_json::json;
    #[test]fn scope_and_capability_boundaries(){
        let mut c=Config{origin:"https://seafile.example.invalid".into(),repo_id:"12345678-1234-1234-1234-123456789abc".into(),directory:"/backup".into()};
        assert!(validate(&c).is_ok());
        let good="https://seafile.example.invalid/seafhttp/files/12345678-1234-1234-1234-123456789abc/file.bin";
        assert!(capability(&c,&json!(good),false).is_ok());
        for bad in ["http://seafile.example.invalid","https://seafile.example.invalid.evil.invalid","https://evil.invalid","https://user@seafile.example.invalid"]{
            assert!(capability(&c,&json!(good.replace(&c.origin,bad)),false).is_err());
        }
        assert!(capability(&c,&json!(good),true).is_err());
        c.directory="/backup/../other".into();assert!(validate(&c).is_err());
    }
}
