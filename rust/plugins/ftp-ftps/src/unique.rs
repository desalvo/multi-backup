//! Narrow explicit FTPS create-only STOU transport. No plaintext credential
//! transmission, remote mutation fallback, ambient CA override or proxy.
use rustls::{ClientConfig,ClientConnection,RootCertStore,StreamOwned,
    pki_types::{CertificateDer,ServerName,pem::PemObject}};
use sha2::{Digest,Sha256};
use std::{io::{Read,Write},net::{TcpStream,SocketAddr,IpAddr,ToSocketAddrs},
    path::Path,sync::Arc,time::{Duration,Instant},thread};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
type Tls=StreamOwned<ClientConnection,TcpStream>;
const TIME:Duration=Duration::from_secs(60);
const MAX_LINE:usize=4096;
const MAX_REPLY_LINES:usize=32;
const MAX_DATA:usize=16*1024*1024;

fn roots()->Result<Arc<ClientConfig>>{
    // Fixed distro trust store, not SSL_CERT_FILE/DIR supplied by the caller.
    let path=["/etc/ssl/certs/ca-certificates.crt","/etc/pki/tls/certs/ca-bundle.crt"]
        .into_iter().map(Path::new).find(|p|p.is_file()).ok_or("System FTPS trust bundle unavailable")?;
    let size=std::fs::metadata(path)?.len();
    if size==0||size>8*1024*1024{return Err("Invalid system FTPS trust bundle".into());}
    let mut store=RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(path)?{store.add(cert?)?;}
    if store.is_empty(){return Err("Empty system FTPS trust bundle".into());}
    let config=ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()?.with_root_certificates(store).with_no_client_auth();
    Ok(Arc::new(config))
}
fn socket(addr:SocketAddr)->Result<TcpStream>{
    let s=TcpStream::connect_timeout(&addr,TIME)?;
    s.set_read_timeout(Some(TIME))?;s.set_write_timeout(Some(TIME))?;
    Ok(s)
}
fn tls(mut s:TcpStream,config:&Arc<ClientConfig>,name:&ServerName<'static>)->Result<Tls>{
    let mut conn=ClientConnection::new(config.clone(),name.clone())?;
    while conn.is_handshaking(){conn.complete_io(&mut s)?;}
    Ok(StreamOwned::new(conn,s))
}
fn line(r:&mut impl Read)->Result<String>{
    // No read-ahead across AUTH TLS; exact bounded CRLF lines only.
    let mut b=Vec::new();
    while b.len()<MAX_LINE{
        let mut v=[0u8;1];r.read_exact(&mut v)?;
        b.push(v[0]);
        if v[0]==b'\n'{
            if !b.ends_with(b"\r\n"){return Err("Malformed FTPS reply line".into());}
            b.truncate(b.len()-2);
            if b.iter().any(|c|*c<32||*c>126){return Err("Unsupported FTPS reply encoding".into());}
            return Ok(String::from_utf8(b)?);
        }
    }
    Err("FTPS reply line too long".into())
}
fn prefix(s:&str)->Result<(u16,u8)>{
    let b=s.as_bytes();
    if b.len()<4||!b[..3].iter().all(u8::is_ascii_digit)||!matches!(b[3],b' '|b'-'){
        return Err("Malformed FTPS reply".into());
    }
    Ok((s[..3].parse()?,b[3]))
}
fn reply(r:&mut impl Read)->Result<(u16,String)>{
    let first=line(r)?;let (code,sep)=prefix(&first)?;
    if sep==b' '{return Ok((code,first[4..].to_owned()));}
    let end=format!("{code:03} ");
    for _ in 1..MAX_REPLY_LINES{
        let next=line(r)?;
        if let Some(text)=next.strip_prefix(&end){return Ok((code,text.to_owned()));}
    }
    Err("FTPS multiline reply exceeds bound".into())
}
fn expect(r:&mut impl Read,allowed:&[u16])->Result<String>{
    let (code,text)=reply(r)?;
    if !allowed.contains(&code){return Err("Unexpected FTPS status".into());}
    Ok(text)
}
fn command(w:&mut impl Write,verb:&str,arg:Option<&str>)->Result<()>{
    if !matches!(verb,"AUTH"|"USER"|"PASS"|"PBSZ"|"PROT"|"CWD"|"PWD"|"TYPE"|"EPSV"|"PASV"|"STOU"|"RETR"){
        return Err("Unsupported FTPS command".into());
    }
    if arg.is_some_and(|s|s.is_empty()||s.len()>2048||!s.bytes().all(|b|(32..=126).contains(&b))){
        return Err("Invalid FTPS command argument".into());
    }
    let raw=Zeroizing::new(match arg{Some(s)=>format!("{verb} {s}\r\n"),None=>format!("{verb}\r\n")});
    w.write_all(raw.as_bytes())?;w.flush()?;Ok(())
}
fn cmd(t:&mut Tls,verb:&str,arg:Option<&str>,allowed:&[u16])->Result<String>{
    command(t,verb,arg)?;expect(t,allowed)
}
fn passive_port(text:&str,extended:bool)->Result<u16>{
    let (_,tail)=text.split_once('(').ok_or("Missing FTPS passive tuple")?;
    let (tuple,rest)=tail.split_once(')').ok_or("Missing FTPS passive tuple end")?;
    if !rest.trim_matches([' ','.']).is_empty(){return Err("Malformed FTPS passive reply".into());}
    let port=if extended{
        // Standard EPSV delimiter used by the admitted profile.
        let s=tuple.strip_prefix("|||").and_then(|s|s.strip_suffix('|')).ok_or("Unsupported EPSV tuple")?;
        if s.is_empty()||!s.bytes().all(|b|b.is_ascii_digit()){return Err("Invalid EPSV port".into());}
        s.parse::<u16>()?
    }else{
        let parts:Vec<u8>=tuple.split(',').map(str::parse::<u8>).collect::<std::result::Result<_,_>>()?;
        if parts.len()!=6{return Err("Invalid PASV tuple".into());}
        // Ignore server-advertised address; use authenticated control peer.
        u16::from(parts[4])*256+u16::from(parts[5])
    };
    if port==0{return Err("Invalid passive port".into());}Ok(port)
}
fn passive(t:&mut Tls,peer:IpAddr)->Result<TcpStream>{
    command(t,"EPSV",None)?;
    let (code,text)=reply(t)?;
    let port=if code==229{passive_port(&text,true)?}
        else if peer.is_ipv4()&&matches!(code,500|502|522){
            passive_port(&cmd(t,"PASV",None,&[227])?,false)?
        }else{return Err("FTPS passive mode refused".into());};
    socket(SocketAddr::new(peer,port))
}
fn unique_name(text:&str,prefix:&str)->Result<String>{
    let name=text.strip_prefix("FILE: ").ok_or("Missing server unique filename")?;
    if name.is_empty()||name.len()>128||name.contains("..")||!name.starts_with(prefix)||name==prefix||
        !name.as_bytes()[0].is_ascii_alphanumeric()||
        !name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_')){
        return Err("Invalid server unique filename".into());
    }Ok(name.to_owned())
}
fn login(addr:SocketAddr,cfg:&Arc<ClientConfig>,name:&ServerName<'static>,user:&str,password:&str,dir:&str)->Result<Tls>{
    let mut s=socket(addr)?;
    expect(&mut s,&[220])?;
    command(&mut s,"AUTH",Some("TLS"))?;
    expect(&mut s,&[234])?;
    let mut t=tls(s,cfg,name)?;
    // No USER/PASS before successful verified TLS.
    cmd(&mut t,"USER",Some(user),&[331])?;
    cmd(&mut t,"PASS",Some(password),&[230])?;
    cmd(&mut t,"PBSZ",Some("0"),&[200])?;
    cmd(&mut t,"PROT",Some("P"),&[200])?;
    cmd(&mut t,"CWD",Some(dir),&[250])?;
    let pwd=cmd(&mut t,"PWD",None,&[257])?;
    let quoted=format!("\"{dir}\"");
    if !pwd.strip_prefix(&quoted).is_some_and(|s|s.is_empty()||s.starts_with(' ')){
        return Err("FTPS directory identity mismatch".into());
    }
    cmd(&mut t,"TYPE",Some("I"),&[200])?;
    Ok(t)
}
fn close_data(t:&mut Tls)->Result<()>{
    t.conn.send_close_notify();t.flush()?;
    // Require authenticated end of data, never silently accept TLS truncation.
    let mut extra=[0u8;1];if t.read(&mut extra)?!=0{return Err("Unexpected FTPS data".into());}
    Ok(())
}
pub fn write_verified(host:&str,port:u16,dir:&str,prefix:&str,user:&str,password:&str,
    data:&[u8],sha:&str,rate:Option<u64>)->Result<String>{
    if data.is_empty()||data.len()>MAX_DATA||rate==Some(0)||hex::encode(Sha256::digest(data))!=sha{
        return Err("Invalid FTPS upload pin".into());
    }
    let host=host.strip_prefix('[').and_then(|s|s.strip_suffix(']')).unwrap_or(host);
    let name=ServerName::try_from(host.to_owned())?;
    let cfg=roots()?;
    let addresses:Vec<_>=(host,port).to_socket_addrs()?.take(9).collect();
    if addresses.is_empty()||addresses.len()>8{return Err("Invalid FTPS address set".into());}
    // Select one resolved peer and use it for the independent readback.
    // Do not retry an uncertain create operation on another peer.
    let addr=addresses[0];
    let mut control=login(addr,&cfg,&name,user,password,dir)?;
    let raw=passive(&mut control,addr.ip())?;
    let text=cmd(&mut control,"STOU",Some(prefix),&[125,150])?;
    let file=unique_name(&text,prefix)?;
    let mut data_tls=tls(raw,&cfg,&name)?;
    let started=Instant::now();let mut sent=0usize;
    for chunk in data.chunks(65536){
        data_tls.write_all(chunk)?;sent+=chunk.len();
        if let Some(rate)=rate{
            let target=Duration::from_secs_f64(sent as f64/rate as f64);
            if let Some(delay)=target.checked_sub(started.elapsed()){thread::sleep(delay);}
        }
    }
    close_data(&mut data_tls)?;drop(data_tls);
    expect(&mut control,&[226,250])?;drop(control);
    // Fresh authenticated control and protected data connection; no fixed STOR
    // or deletion even if a create succeeds but later verification fails.
    let mut control=login(addr,&cfg,&name,user,password,dir)?;
    let raw=passive(&mut control,addr.ip())?;
    cmd(&mut control,"RETR",Some(&file),&[125,150])?;
    let mut stream=tls(raw,&cfg,&name)?;
    let mut digest=Sha256::new();let mut n=0usize;
    let mut buf=Zeroizing::new([0u8;65536]);
    loop{
        let k=stream.read(&mut buf[..])?;if k==0{break;}
        n+=k;if n>data.len(){return Err("FTPS readback exceeds pin".into());}
        digest.update(&buf[..k]);
    }
    stream.conn.send_close_notify();stream.flush()?;drop(stream);
    expect(&mut control,&[226,250])?;
    if n!=data.len()||hex::encode(digest.finalize())!=sha{return Err("FTPS readback mismatch".into());}
    Ok(file)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn bounded_reply_and_exact_status(){
        assert_eq!(reply(&mut &b"220-ready\r\nmore\r\n220 OK\r\n"[..]).unwrap(),(220,"OK".into()));
        assert!(reply(&mut &b"220 bad\n"[..]).is_err());
        assert!(reply(&mut &b"220-bad\r\n221 other\r\n"[..]).is_err());
        assert!(reply(&mut vec![b'x';MAX_LINE+1].as_slice()).is_err());
        let mut out=Vec::new();assert!(command(&mut out,"STOU",Some("file\r\nDELE other")).is_err());
        assert!(command(&mut out,"STOR",Some("file")).is_err());assert!(out.is_empty());
    }
    #[test]fn passive_and_unique_names(){
        assert_eq!(passive_port("Entering extended passive mode (|||12345|).",true).unwrap(),12345);
        assert_eq!(passive_port("Entering passive mode (10,0,0,1,12,34).",false).unwrap(),3106);
        for bad in ["(|||0|)","(|||65536|)","(|||12|) more"]{assert!(passive_port(bad,true).is_err());}
        assert_eq!(unique_name("FILE: archive.age.123","archive.age").unwrap(),"archive.age.123");
        for bad in ["FILE: archive.age","FILE: archive.age/123","FILE: archive.age..1","FILE: other"]{
            assert!(unique_name(bad,"archive.age").is_err());
        }
    }
}
